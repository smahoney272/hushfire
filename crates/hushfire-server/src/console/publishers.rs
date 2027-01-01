//! Who an operator trusts to publish packs without waiting
//! ([ADR 0146](../../../../docs/adr/0146-trusted-pack-publishers.md)).

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use super::protocol::{ConsoleRefused, PublisherRow, Trusting};
use super::{Operator, Refused, no, unavailable};
use crate::moderation::audit::{NewEntry, log};
use crate::moderation::{Actor, Audited, Role, Scope, Someone, team};
use crate::packs::publishers;
use crate::{AppState, db};

/// `GET /api/console/publishers`: everyone who's trusted, the longest first.
///
/// # Errors
///
/// Refuses anyone but an operator.
pub(super) async fn trusted(
    State(state): State<AppState>,
    _: Operator,
) -> Result<Json<Vec<PublisherRow>>, Refused> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let all = publishers::all(&mut tx, tenant).await;
    tx.commit().await.map_err(unavailable)?;
    let row = |p: publishers::Publisher| PublisherRow {
        account: p.account,
        address: p.address,
    };
    Ok(Json(
        all.map_err(unavailable)?.into_iter().map(row).collect(),
    ))
}

/// `POST /api/console/publishers`: trusts someone with an account, or stops. What they've published stays.
///
/// # Errors
///
/// Refuses anyone but an operator, and someone with no account.
pub(super) async fn change(
    State(state): State<AppState>,
    Operator(by): Operator,
    Json(asked): Json<Trusting>,
) -> Result<StatusCode, Refused> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let who = team::find(&mut tx, tenant, asked.who.trim())
        .await
        .map_err(unavailable)?
        .ok_or(no(ConsoleRefused::NoAccount))?;
    let changed = publishers::trust(&mut tx, tenant, who, asked.trusted).await;
    if changed.map_err(unavailable)? {
        let entry = NewEntry {
            scope: Scope::Instance,
            by: Actor::Person(Someone::Account(by), Role::Operator),
            action: if asked.trusted {
                Audited::PublisherTrusted
            } else {
                Audited::PublisherUntrusted
            },
            target: Some(Someone::Account(who)),
            thing: None,
            before: None,
            after: None,
            reason: None,
            report: None,
        };
        log(&mut tx, tenant, &entry).await.map_err(unavailable)?;
    }
    tx.commit().await.map_err(unavailable)?;
    Ok(StatusCode::NO_CONTENT)
}
