//! Which of the games the instance file enables are offered. The console can only narrow it.

use std::collections::BTreeMap;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use super::protocol::{ConsoleRefused, GameOffer};
use super::{Operator, Refused, no, unavailable};
use crate::AppState;
use crate::games::ChangeGames;

/// `GET /api/console/games`: every game the file enables, in its order.
///
/// # Errors
///
/// Refuses anyone but an operator.
pub(super) async fn games(
    State(state): State<AppState>,
    _: Operator,
) -> Result<Json<Vec<GameOffer>>, Refused> {
    let offered = state.games.offered().await.map_err(unavailable)?;
    let enabled = state.games.enabled().await.map_err(unavailable)?;
    let offer = |game| GameOffer {
        offered: offered.contains(&game),
        game,
    };
    Ok(Json(enabled.into_iter().map(offer).collect()))
}

/// `POST /api/console/games`: offers games or stops, for rooms and games that haven't started.
///
/// # Errors
///
/// Refuses anyone but an operator, a game the file doesn't enable, and turning off the last one.
pub(super) async fn change(
    State(state): State<AppState>,
    Operator(by): Operator,
    Json(asked): Json<Vec<GameOffer>>,
) -> Result<StatusCode, Refused> {
    let changes: BTreeMap<_, _> = asked.into_iter().map(|o| (o.game, o.offered)).collect();
    state
        .games
        .change(by, &changes)
        .await
        .map_err(|error| match error {
            ChangeGames::NoGames => no(ConsoleRefused::NoGames),
            ChangeGames::NotEnabled => no(ConsoleRefused::OutOfDate),
            ChangeGames::Games(error) => unavailable(error),
        })?;
    Ok(StatusCode::NO_CONTENT)
}
