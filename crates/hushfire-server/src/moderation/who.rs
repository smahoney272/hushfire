//! Who handles reports: the instance's team everywhere, and whoever moderates a space or a group in it
//! ([ADR 0056](../../../../docs/adr/0056-queues-for-spaces-and-groups.md)).

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use uuid::Uuid;

use super::desk::{ModerationError, no, unavailable};
use super::protocol::ModerationRefused;
use super::store::Tx;
use super::{Actor, Role, Scope, Someone, team};
use crate::account::AccountError;
use crate::account::protocol::AccountRefused;
use crate::account::session::CurrentSession;
use crate::spaces::store::access;
use crate::spaces::{Permission, Place};
use crate::tenant::TenantId;
use crate::{AppState, db};

/// Someone signed in, who may be able to handle a case. That depends on whose queue the case is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handler {
    /// Their account.
    pub account: Uuid,
    /// Their role in the instance's team, unless they only read its log.
    pub team: Option<Role>,
}

impl Handler {
    /// Who they are to something in `scope`, if they may deal with it. Whoever moderates a place acts there
    /// for the place, even if they're in the instance's team too.
    pub(super) async fn over(
        self,
        tx: &mut Tx<'_>,
        tenant: &TenantId,
        scope: &Scope,
    ) -> Result<Option<Moderator>, sqlx::Error> {
        let account = self.account;
        if let Some(place) = Place::of(scope)
            && let Some(access) = access(tx, tenant, account, place).await?
            && let Some(role) = access.own_role(Permission::Moderate)
        {
            return Ok(Some(Moderator {
                account,
                role,
                place: Some(place),
            }));
        }
        Ok(self.team.map(|role| Moderator {
            account,
            role,
            place: None,
        }))
    }
}

impl FromRequestParts<AppState> for Handler {
    type Rejection = ModerationError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let current = CurrentSession::from_request_parts(parts, state).await;
        let account = current.map_err(account_error)?.account;
        let tenant = &state.tenant.id;
        let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
        let role = team::role_of(&mut tx, tenant, account).await;
        tx.commit().await.map_err(unavailable)?;
        // An auditor only reads the audit log.
        let team = role.map_err(unavailable)?.filter(|r| *r != Role::Auditor);
        Ok(Self { account, team })
    }
}

/// Someone acting as a moderator. Extracting it takes the instance's team, and refuses everyone else,
/// auditors included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moderator {
    /// Their account.
    pub account: Uuid,
    /// The role they act in.
    pub role: Role,
    /// The space or group they act for, or `None` for the instance.
    pub place: Option<Place>,
}

impl Moderator {
    pub(crate) const fn actor(self) -> Actor {
        Actor::Person(Someone::Account(self.account), self.role)
    }

    /// Where what they do counts.
    pub(super) fn scope(self) -> Scope {
        self.place.map_or(Scope::Instance, Scope::from)
    }
}

impl From<Moderator> for Handler {
    fn from(me: Moderator) -> Self {
        Self {
            account: me.account,
            team: me.place.is_none().then_some(me.role),
        }
    }
}

impl FromRequestParts<AppState> for Moderator {
    type Rejection = ModerationError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let who = Handler::from_request_parts(parts, state).await?;
        let role = who.team.ok_or(no(ModerationRefused::NotAllowed))?;
        Ok(Self {
            account: who.account,
            role,
            place: None,
        })
    }
}

pub(crate) const fn account_error(error: AccountError) -> ModerationError {
    no(match error {
        AccountError::Refused(AccountRefused::SignedOut) => ModerationRefused::SignedOut,
        _ => ModerationRefused::Unavailable,
    })
}
