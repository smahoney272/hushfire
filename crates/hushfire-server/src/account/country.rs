//! An account's rough country ([ADR 0175](../../../../docs/adr/0175-stricter-settings-by-country.md)): looked up once from
//! the connection when it's made, in the operator's own place database, and its owner's to correct.
//!
//! Visibility: only its owner is told it. Nobody else is, operators and moderators included.

use axum::Json;
use axum::extract::State;
use uuid::Uuid;

use super::protocol::{AccountRefused, AccountView, ChoosingCountry, CountryKept};
use super::session::CurrentSession;
use super::{AccountError, manage, no, store, unavailable};
use crate::AppState;
use crate::client::ClientAddress;
use crate::db::{self, TenantTx};
use crate::moderation::audit::{self, NewEntry};
use crate::moderation::{Actor, Audited, Scope, Someone};
use crate::safety::{Country, stricter_somewhere};
use crate::tenant::TenantId;

/// The country a new account is probably in, if the instance can tell.
pub(super) fn of_connection(state: &AppState, client: ClientAddress) -> Option<Country> {
    state.accounts.places.as_ref()?.country(client.0?)
}

/// What an account's owner is told of it. Nothing where it's neither kept nor used.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(super) async fn kept(
    tx: &mut TenantTx,
    tenant: &TenantId,
    row: &store::AccountRow,
) -> Result<Option<CountryKept>, sqlx::Error> {
    let matters = row.country.is_some() || stricter_somewhere(tx, tenant).await?;
    Ok(matters.then_some(CountryKept { code: row.country }))
}

/// `POST /api/account/country`: corrects the signed-in account's country, or clears it. The rules for it hold at once.
///
/// # Errors
///
/// Refuses a request that isn't signed in.
pub async fn choose(
    State(state): State<AppState>,
    current: CurrentSession,
    Json(ChoosingCountry { country }): Json<ChoosingCountry>,
) -> Result<Json<AccountView>, AccountError> {
    let tenant = &state.tenant.id;
    let me = current.account;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let had = store::account(&mut tx, tenant, me).await;
    let had = had
        .map_err(unavailable)?
        .ok_or(no(AccountRefused::SignedOut))?;
    let mut rooms = Vec::new();
    if had.country != country {
        store::set_country(&mut tx, tenant, me, country)
            .await
            .map_err(unavailable)?;
        // It says that they did, for whoever looks into someone who keeps moving. It doesn't say where.
        let entry = NewEntry {
            scope: Scope::Instance,
            by: Actor::System,
            action: Audited::CountryChanged,
            target: Some(Someone::Account(me)),
            thing: None,
            before: None,
            after: None,
            reason: None,
            report: None,
        };
        audit::log(&mut tx, tenant, &entry)
            .await
            .map_err(unavailable)?;
        rooms = rooms_of(&mut tx, tenant, me).await.map_err(unavailable)?;
    }
    let view = manage::view(&mut tx, tenant, me).await?;
    tx.commit().await.map_err(unavailable)?;
    state.rooms.refresh_all(&rooms).await;
    Ok(Json(view))
}

async fn rooms_of(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar("SELECT room FROM room_people WHERE tenant = $1 AND account = $2")
        .bind(tenant.as_str())
        .bind(account)
        .fetch_all(&mut **tx)
        .await
}
