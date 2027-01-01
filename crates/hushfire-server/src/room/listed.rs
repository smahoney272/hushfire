//! The room of a listed game ([ADR 0116](../../../../docs/adr/0116-joining-a-listed-game.md)). Whoever runs the game
//! opens it a little before the start, and only they and those who have a seat can come in.
//!
//! They come as their account, with the age it has, so nobody's asked for that again.

use std::collections::BTreeSet;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use hushfire_board::SetupChanges;
use uuid::Uuid;

use super::identity::check;
use super::protocol::{Admission, Introduction, JoinError};
use super::{Arrival, NewRoom, Refused, ask_in, open, refuse, spend, unavailable};
use crate::client::ClientAddress;
use crate::limits::Limited;
use crate::room::hosting::Hosting;
use crate::{AppState, account, db, listings, setup};

/// How long before the start its room can be opened, in seconds.
const EARLY: i64 = 15 * 60;

/// `POST /api/listings/{listing}/room`: comes into a listed game's room, and opens it first for whoever runs the game.
///
/// # Errors
///
/// Returns a [`Refusal`](super::protocol::Refusal) if they have no part in the game, it isn't open yet, or anything
/// keeps them out of the room.
pub(crate) async fn enter(
    State(state): State<AppState>,
    client: ClientAddress,
    headers: HeaderMap,
    Path(listing): Path<Uuid>,
    Json(who): Json<Introduction>,
) -> Result<(StatusCode, Json<Admission>), Refused> {
    let missing = || refuse(JoinError::NotFound);
    let arriving = account::arriving(&state, &headers).await;
    let arriving = arriving.map_err(|_| refuse(JoinError::Unavailable))?;
    let arriving = arriving.ok_or_else(|| refuse(JoinError::NoSeat))?;
    let account = arriving.account;
    let intro = check(&who).map_err(refuse)?;
    let mut tx = db::begin(&state.db, &state.tenant.id)
        .await
        .map_err(unavailable)?;
    let game = listings::game_of(&state, &mut tx, account, listing).await;
    // It has logged why by the time it's an error.
    let game = game.map_err(|_| refuse(JoinError::Unavailable))?;
    let game = game.ok_or_else(missing)?;
    let now = db::now(&mut tx).await.map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    let arrival = Arrival {
        intro,
        who: arriving.who,
        account: Some(account),
    };
    let admission = if let Some(room) = game.room {
        spend(&state, client, Limited::Join).await?;
        let id = room.parse().map_err(|_| missing())?;
        let key = ask_in(&state, &id, arrival, false).await?;
        Admission { room, key }
    } else {
        if !game.mine || now < game.starts_at - EARLY {
            return Err(refuse(JoinError::NotYet));
        }
        if !setup::is_open(&state).await.map_err(unavailable)? {
            return Err(refuse(JoinError::NotOpen));
        }
        let new = NewRoom {
            by: arrival,
            hosting: Hosting::read(&state, Some(game.place.into()), None).await?,
            game: Some(game.plays),
            rules: !game.narrated,
            // Its listing says nothing of these, so it's played as it comes.
            modifiers: BTreeSet::new(),
            changes: SetupChanges::default(),
            spread_teams: false,
            without: BTreeSet::new(),
            restore: None,
            listing: Some(listing),
            party: None,
            league: None,
        };
        open(&state, client, new).await?
    };
    Ok((StatusCode::CREATED, Json(admission)))
}
