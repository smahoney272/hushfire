//! The blocks an account made: its list, and undoing one
//! ([ADR 0047](../../../../docs/adr/0047-blocks-between-accounts.md)). They're made in rooms.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use crate::account::protocol::AccountRefused;
use crate::account::session::CurrentSession;
use crate::moderation::blocks;
use crate::moderation::protocol::Block;
use crate::{AppState, db};

use super::{AccountError, no, unavailable};

/// `GET /api/account/blocks`: whom the signed-in account has blocked, latest first.
pub(super) async fn list(
    State(state): State<AppState>,
    current: CurrentSession,
) -> Result<Json<Vec<Block>>, AccountError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let made = blocks::made_by(&mut tx, tenant, current.account)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(made))
}

/// `DELETE /api/account/blocks/{block}`: undoes one of them.
pub(super) async fn undo(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(block): Path<Uuid>,
) -> Result<StatusCode, AccountError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let undone = blocks::unblock(&mut tx, tenant, current.account, block)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    if undone {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(no(AccountRefused::NotFound))
    }
}
