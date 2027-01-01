//! The routes for a signed-in browser's sessions: signing out, WebSocket tickets, and seeing and
//! ending the account's other sessions. What a session is, and its cookie, are in
//! [`session`](crate::account::session).

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use uuid::Uuid;

use crate::account::protocol::{AccountRefused, SessionView, Ticket};
use crate::account::secret::Token;
use crate::account::session::CurrentSession;
use crate::tenant::TenantId;
use crate::valkey::{Valkey, ValkeyError};
use crate::{AppState, db};

use super::seats::may_play;
use super::{AccountError, TICKET_TTL, no, session, store, unavailable};

/// `POST /api/auth/sign-out`: ends this session, everywhere it's checked, at once.
///
/// # Errors
///
/// Fails if the database can't be reached.
pub async fn sign_out(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AccountError> {
    if let Some(token) = session::token(&headers) {
        let tenant = &state.tenant.id;
        let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
        store::end_session_by_token(&mut tx, tenant, &token.hash())
            .await
            .map_err(unavailable)?;
        tx.commit().await.map_err(unavailable)?;
    }
    Ok(session::with_cookie(
        StatusCode::NO_CONTENT.into_response(),
        session::clear_cookie(),
    ))
}

/// `POST /api/auth/ticket`: a ticket that signs in one WebSocket connection. The app asks for it
/// with its cookie, which another site can't, and sends it as the connection's first message.
///
/// # Errors
///
/// Refuses a request that isn't signed in, and a banned account.
pub async fn ticket(
    State(state): State<AppState>,
    current: CurrentSession,
) -> Result<Json<Ticket>, AccountError> {
    may_play(&state, current.account).await?;
    let ticket = Token::random().map_err(unavailable)?;
    let key = state
        .tenant
        .id
        .key(&format!("ticket:{}", ticket.hash_hex()));
    state
        .valkey
        .put(&key, &current.account.to_string(), TICKET_TTL)
        .await
        .map_err(unavailable)?;
    Ok(Json(Ticket {
        ticket: ticket.expose().to_owned(),
    }))
}

/// The account a WebSocket ticket signs in, if it's good. It works once.
///
/// # Errors
///
/// Returns an error if Valkey doesn't answer.
pub async fn redeem_ticket(
    valkey: &Valkey,
    tenant: &TenantId,
    ticket: &str,
) -> Result<Option<Uuid>, ValkeyError> {
    let Some(ticket) = Token::parse(ticket) else {
        return Ok(None);
    };
    let key = tenant.key(&format!("ticket:{}", ticket.hash_hex()));
    let account = valkey.take(&key).await?;
    Ok(account.and_then(|text| text.parse().ok()))
}

/// `GET /api/account/sessions`: where the account is signed in.
///
/// # Errors
///
/// Refuses a request that isn't signed in.
pub async fn sessions(
    State(state): State<AppState>,
    current: CurrentSession,
) -> Result<Json<Vec<SessionView>>, AccountError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let rows = store::sessions(&mut tx, tenant, current.account)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    let views = rows
        .into_iter()
        .map(|row| SessionView {
            current: row.id == current.session,
            id: row.id,
            device: row.device,
            place: row.place,
            created: row.created,
            last_used: row.last_used,
        })
        .collect();
    Ok(Json(views))
}

/// `DELETE /api/account/sessions/{session}`: ends one of the account's sessions.
///
/// # Errors
///
/// Refuses a request that isn't signed in, and a session the account doesn't have.
pub async fn end_session(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(session): Path<Uuid>,
) -> Result<Response, AccountError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let ended = store::end_session(&mut tx, tenant, current.account, session)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    if !ended {
        return Err(no(AccountRefused::NotFound));
    }
    let response = StatusCode::NO_CONTENT.into_response();
    Ok(if session == current.session {
        session::with_cookie(response, session::clear_cookie())
    } else {
        response
    })
}

/// `POST /api/account/sessions/end-others`: ends every session but this one.
///
/// # Errors
///
/// Refuses a request that isn't signed in.
pub async fn end_other_sessions(
    State(state): State<AppState>,
    current: CurrentSession,
) -> Result<StatusCode, AccountError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    store::end_sessions(&mut tx, tenant, current.account, Some(current.session))
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    Ok(StatusCode::NO_CONTENT)
}
