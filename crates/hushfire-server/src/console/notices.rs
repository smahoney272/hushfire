//! Telling everyone something: an announcement, or that a restart is planned.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use super::protocol::{Announcing, ConsoleRefused, PlanningRestart};
use super::{Operator, Refused, no, unavailable};
use crate::AppState;
use crate::notices::{NoticeError, Notices};

/// `GET /api/console/notices`: what everyone is told now.
///
/// # Errors
///
/// Refuses anyone but an operator.
pub(super) async fn notices(
    State(state): State<AppState>,
    _: Operator,
) -> Result<Json<Notices>, Refused> {
    state.notices.read().await.map(Json).map_err(unavailable)
}

/// `POST /api/console/announcement`: announces something in place of what was, or removes it.
///
/// # Errors
///
/// Refuses anyone but an operator, and one that says nothing, or is too long.
pub(super) async fn announce(
    State(state): State<AppState>,
    Operator(by): Operator,
    Json(asked): Json<Announcing>,
) -> Result<StatusCode, Refused> {
    let words = asked.words.as_deref();
    let done = state.notices.announce(by, words, asked.hours).await;
    done.map_err(refusal)?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/console/restart`: warns everyone of a restart, or calls it off. The operator restarts
/// the server.
///
/// # Errors
///
/// Refuses anyone but an operator, and one too far ahead.
pub(super) async fn plan_restart(
    State(state): State<AppState>,
    Operator(by): Operator,
    Json(asked): Json<PlanningRestart>,
) -> Result<StatusCode, Refused> {
    let done = state.notices.plan_restart(by, asked.minutes).await;
    done.map_err(refusal)?;
    Ok(StatusCode::NO_CONTENT)
}

fn refusal(error: NoticeError) -> Refused {
    match error {
        NoticeError::NoWords => no(ConsoleRefused::NoWords),
        NoticeError::TooLong => no(ConsoleRefused::TooLong),
        // The app offers only times that are fine.
        NoticeError::BadTime => no(ConsoleRefused::OutOfDate),
        NoticeError::Database(error) => unavailable(error),
    }
}
