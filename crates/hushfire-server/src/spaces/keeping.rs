//! A space keeping what's written in it, and how its games went, for less time than the instance does
//! ([ADR 0177](../../../../docs/adr/0177-choosing-how-long-things-are-kept.md)).

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use super::protocol::{KeepsFor, SpaceRefused};
use super::routes::{No, SignedIn, allowed, begin};
use super::store::entry;
use super::{Permission, Place, SpaceId};
use crate::db::TenantTx;
use crate::moderation::Audited;
use crate::moderation::audit::{NewEntry, log};
use crate::tenant::TenantId;
use crate::{AppState, retention};

/// How long a space keeps things for, if it chose.
pub(super) async fn of(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
) -> Result<KeepsFor, sqlx::Error> {
    sqlx::query_as(
        "SELECT keep_chat_days AS chat, keep_games_days AS games FROM scopes WHERE tenant = $1 AND id = $2",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .fetch_one(&mut **tx)
    .await
}

/// `POST /api/spaces/{space}/keeping`: changes that. What's older than they say now is deleted at once.
pub(super) async fn choose(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(asked): Json<KeepsFor>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let place = Place::Space(SpaceId(space));
    let mut tx = begin(&state).await?;
    let access = allowed(&state, &mut tx, me, place, Permission::ChangeSettings).await?;
    let fine = |days: i16| (1..=365).contains(&days);
    if ![asked.chat, asked.games].into_iter().flatten().all(fine) {
        return Err(No(SpaceRefused::BadDays));
    }
    let before = of(&mut tx, tenant, SpaceId(space)).await?;
    if asked != before {
        sqlx::query(
            "UPDATE scopes SET keep_chat_days = $3, keep_games_days = $4 WHERE tenant = $1 AND id = $2",
        )
        .bind(tenant.as_str())
        .bind(space)
        .bind(asked.chat)
        .bind(asked.games)
        .execute(&mut *tx)
        .await?;
        retention::sooner(&mut tx, tenant).await?;
        let role = access.acted_as(Permission::ChangeSettings);
        let entry = NewEntry {
            before: Some(serde_json::json!({ "keeps": before })),
            after: Some(serde_json::json!({ "keeps": asked })),
            ..entry(place, me, role, Audited::KeepingChanged, None)
        };
        log(&mut tx, tenant, &entry).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
