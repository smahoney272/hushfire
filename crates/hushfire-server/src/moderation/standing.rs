//! What people outside the team can see over HTTP: how their reports stand, what was done to them,
//! and appealing. Guests have no account, so a report and an action can each be reached by its id,
//! which is random and given only to the person it's for
//! ([ADR 0046](../../../../docs/adr/0046-cases-statements-and-appeals.md)).

use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router, middleware};
use uuid::Uuid;

use super::desk::{self, ModerationError, no, said, statement, unavailable};
use super::protocol::{Appealing, ModerationRefused, ReportProgress, Statement};
use super::{actions, appeals, bans, cases, handover, photos, queues, words};
use crate::account::session::{self, CurrentSession};
use crate::account::{AccountError, age, unavailable as account_unavailable};
use crate::room::protocol::Words;
use crate::{AppState, db};

/// The longest way to reply, in characters.
const MOST_IN_A_LINE: usize = 300;

/// The routes for moderation. The team's, and an account's own, exist only if there are accounts.
pub fn routes(state: &AppState) -> Router<AppState> {
    let open = Router::new()
        .route("/api/reports/{report}", get(progress))
        .route("/api/actions/{action}", get(told))
        .route("/api/actions/{action}/appeal", post(appeal));
    if !state.tenant.settings.accounts.on() {
        return open;
    }
    let signed_in = Router::new()
        .route("/api/account/actions", get(mine))
        .route("/api/account/actions/{action}/seen", post(seen))
        .route("/api/account/reports", get(my_reports))
        .route("/api/moderation", get(desk::desk))
        .route("/api/moderation/cases/{case}", get(desk::case))
        .route(
            "/api/moderation/cases/{case}/photos/{report}",
            get(photos::show),
        )
        .route("/api/moderation/cases/{case}/claim", post(desk::claim))
        .route("/api/moderation/cases/{case}/release", post(desk::release))
        .route("/api/moderation/cases/{case}/up", post(queues::pass_up))
        .route("/api/spaces/{space}/moderation", get(queues::of_space))
        .route("/api/groups/{group}/moderation", get(queues::of_group))
        .route("/api/spaces/{space}/bans", post(bans::from_space))
        .route("/api/groups/{group}/bans", post(bans::from_group))
        .route("/api/moderation/cases/{case}/actions", post(desk::act))
        .route("/api/moderation/cases/{case}/close", post(desk::close))
        .route("/api/moderation/cases/{case}/name", post(desk::allow_name))
        .route("/api/moderation/cases/{case}/hold", post(desk::hold))
        .route(
            "/api/moderation/cases/{case}/evidence",
            post(handover::evidence),
        )
        .route(
            "/api/moderation/cases/{case}/referrals",
            post(handover::refer),
        )
        .route("/api/moderation/cases/{case}/record", post(desk::record))
        .route(
            "/api/moderation/cases/{case}/names",
            post(desk::known_names),
        )
        .route("/api/moderation/actions/{action}/lift", post(desk::lift))
        .route("/api/moderation/appeals/{action}", post(desk::decide))
        .route("/api/moderation/ages/{account}", post(age::agree))
        .route("/api/moderation/words", get(words::read))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            session::same_origin,
        ));
    open.merge(signed_in)
}

/// `GET /api/reports/{report}`: how a report stands, for whoever made it.
///
/// # Errors
///
/// Refuses an id that isn't a report's.
pub async fn progress(
    State(state): State<AppState>,
    Path(report): Path<Uuid>,
) -> Result<Json<ReportProgress>, ModerationError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let found = cases::progress(&mut tx, tenant, report).await;
    tx.commit().await.map_err(unavailable)?;
    let found = found.map_err(unavailable)?;
    found.map(Json).ok_or(no(ModerationRefused::NotFound))
}

/// `GET /api/actions/{action}`: what was done to someone and why, for them.
///
/// # Errors
///
/// Refuses an id that isn't an action's, or is a private note's.
pub async fn told(
    State(state): State<AppState>,
    Path(action): Path<Uuid>,
) -> Result<Json<Statement>, ModerationError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let found = statement(&mut tx, tenant, action).await?;
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(found))
}

/// `POST /api/actions/{action}/appeal`: appeals, within six months. Only a ban from a space can be appealed
/// twice.
///
/// # Errors
///
/// Refuses an appeal that says nothing, comes too late, or isn't one they can make.
pub async fn appeal(
    State(state): State<AppState>,
    Path(action): Path<Uuid>,
    Json(given): Json<Appealing>,
) -> Result<(StatusCode, Json<Statement>), ModerationError> {
    let words = said(&given.words, Words::MOST)?;
    let contact = given.contact.as_ref().map(|c| c.0.trim());
    let contact = contact.filter(|c| !c.is_empty());
    if contact.is_some_and(|c| c.chars().count() > MOST_IN_A_LINE) {
        return Err(no(ModerationRefused::TooLong));
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let told = appeals::appeal(&mut tx, tenant, action, words, contact, now)
        .await
        .map_err(unavailable)?
        .map_err(no)?;
    tx.commit().await.map_err(unavailable)?;
    tracing::info!(%action, "an appeal was made");
    Ok((StatusCode::CREATED, Json(told)))
}

/// `GET /api/account/actions`: what was done to the signed-in account, the latest first.
///
/// # Errors
///
/// Refuses a request that isn't signed in.
pub async fn mine(
    State(state): State<AppState>,
    current: CurrentSession,
) -> Result<Json<Vec<Statement>>, AccountError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant)
        .await
        .map_err(account_unavailable)?;
    let told = actions::statements_of(&mut tx, tenant, current.account).await;
    tx.commit().await.map_err(account_unavailable)?;
    Ok(Json(told.map_err(account_unavailable)?))
}

/// `POST /api/account/actions/{action}/seen`: the signed-in account has seen what was done to it.
///
/// # Errors
///
/// Refuses a request that isn't signed in.
pub async fn seen(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(action): Path<Uuid>,
) -> Result<StatusCode, AccountError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant)
        .await
        .map_err(account_unavailable)?;
    let seen = actions::see(&mut tx, tenant, action, Some(current.account), None).await;
    seen.map_err(account_unavailable)?;
    tx.commit().await.map_err(account_unavailable)?;
    Ok(StatusCode::NO_CONTENT)
}

/// `GET /api/account/reports`: how the signed-in account's reports stand, the latest first.
///
/// # Errors
///
/// Refuses a request that isn't signed in.
pub async fn my_reports(
    State(state): State<AppState>,
    current: CurrentSession,
) -> Result<Json<Vec<ReportProgress>>, AccountError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant)
        .await
        .map_err(account_unavailable)?;
    let made = cases::progress_of(&mut tx, tenant, current.account).await;
    tx.commit().await.map_err(account_unavailable)?;
    Ok(Json(made.map_err(account_unavailable)?))
}
