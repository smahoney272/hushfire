//! Matchmaking: waiting for enough people to play a game the rules run, and going to its room
//! ([ADR 0126](../../../../../docs/adr/0126-matchmaking.md)).
//!
//! Visibility: someone who's waiting is told how many people they'd play with, and never who. Anyone kept apart from
//! them isn't counted. They meet in the room, whose doors are its own: age, bans and blocks are asked about again there.

mod gather;
pub(crate) mod store;

use std::collections::BTreeSet;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Json, Router, middleware};
use hushfire_board::SetupChanges;
use hushfire_board::board::changed_limits;
use uuid::Uuid;

use super::hosting::Hosting;
use super::identity::check;
use super::protocol::{Admission, Introduction, JoinError, QuickPlay, WaitingToPlay};
use super::{
    Arrival, NewRoom, Refused, ask_in, asked_for, barred, open, part_of_opener, refuse, spend,
    unavailable,
};
use crate::account::{self, session};
use crate::client::ClientAddress;
use crate::config::OnlineRooms;
use crate::limits::Limited;
use crate::safety::{Audience, Person};
use crate::{AppState, db, setup};
use store::{Row, Wants};

/// The longest language tag, in characters.
const MAX_LANGUAGE: usize = 8;

/// The routes, if the instance has games strangers can find.
pub(crate) fn routes(state: &AppState) -> Router<AppState> {
    let settings = &state.tenant.settings;
    if settings.rooms.online != OnlineRooms::Public || !settings.accounts.on() {
        return Router::new();
    }
    Router::new()
        .route("/api/quick-play", post(wait))
        .route("/api/quick-play/look", post(look))
        .route("/api/quick-play/leave", post(leave))
        .route("/api/quick-play/room", post(enter))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            session::same_origin,
        ))
}

/// Who's asking. Only someone signed in can wait, since there's nothing else to know them by.
async fn asking(state: &AppState, headers: &HeaderMap) -> Result<(Uuid, Person), Refused> {
    let arriving = account::arriving(state, headers).await;
    let arriving = arriving.map_err(|_| refuse(JoinError::Unavailable))?;
    let arriving = arriving.ok_or_else(|| refuse(JoinError::NoSeat))?;
    Ok((arriving.account, arriving.who))
}

/// The fewest and the most who can play a game here, if the rules can run it for this audience.
async fn takes(
    state: &AppState,
    game: &str,
    audience: Audience,
) -> Result<(usize, usize), Refused> {
    let offered = state.games.offered().await.map_err(unavailable)?;
    let catalog = state.packs.catalog_in(None).await.map_err(unavailable)?;
    let game = asked_for(&catalog, &offered, Some(game), audience).map_err(refuse)?;
    part_of_opener(game, true, false).map_err(refuse)?;
    let limits = changed_limits(game, &SetupChanges::default());
    let limits = limits.map_err(|_| refuse(JoinError::BadGame))?;
    Ok((limits.least.into(), limits.most.into()))
}

/// Whom rooms here can be for, by its name in the database.
fn read_audience(name: &str) -> Result<Audience, Refused> {
    Audience::parse(name).map_err(unavailable)
}

/// `POST /api/quick-play`: starts waiting for a game.
///
/// # Errors
///
/// Returns a [`Refusal`](super::protocol::Refusal) if they can't play that here.
async fn wait(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(given): Json<QuickPlay>,
) -> Result<Json<Option<WaitingToPlay>>, Refused> {
    let (me, who) = asking(&state, &headers).await?;
    if !setup::is_open(&state).await.map_err(unavailable)? {
        return Err(refuse(JoinError::NotOpen));
    }
    let policy = state.rules.read().await.map_err(unavailable)?;
    let audience = policy.guest_room(Some(given.audience));
    let audience = audience.map_err(|_| refuse(JoinError::BadAudience))?;
    policy
        .enter_place(who, audience)
        .map_err(|rule| refuse(barred(rule)))?;
    takes(&state, &given.game, audience).await?;
    let main = given.language.split('-').next().unwrap_or_default();
    let language: String = main.chars().filter(char::is_ascii_alphabetic).collect();
    let wants = Wants {
        game: given.game,
        audience: audience.as_str().to_owned(),
        language: language.to_lowercase().chars().take(MAX_LANGUAGE).collect(),
    };
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    store::wait(&mut tx, tenant, me, &wants)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    looked(&state, me).await.map(Json)
}

/// `POST /api/quick-play/look`: how it's going, which also says they're still there. Answers nothing if they aren't
/// waiting any more.
async fn look(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Option<WaitingToPlay>>, Refused> {
    let (me, _) = asking(&state, &headers).await?;
    looked(&state, me).await.map(Json)
}

/// `POST /api/quick-play/leave`: stops waiting, or gives up a game that's ready.
async fn leave(State(state): State<AppState>, headers: HeaderMap) -> Result<StatusCode, Refused> {
    let (me, _) = asking(&state, &headers).await?;
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    store::leave(&mut tx, tenant, me)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    Ok(StatusCode::NO_CONTENT)
}

/// What someone waits for or was put together for, if they still are.
async fn found(state: &AppState, me: Uuid) -> Result<Option<Row>, Refused> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let row = store::find(&mut tx, tenant, me)
        .await
        .map_err(unavailable)?;
    // By itself, before anyone's looked through, so nobody holds this while they wait for someone else's.
    store::seen(&mut tx, tenant, me)
        .await
        .map_err(unavailable)?;
    match row {
        Some(row) => {
            tx.commit().await.map_err(unavailable)?;
            Ok(Some(row))
        }
        // They were away too long. Being seen now doesn't put them back.
        None => Ok(None),
    }
}

/// Puts together whoever can be, and says how it's going for one of them.
async fn looked(state: &AppState, me: Uuid) -> Result<Option<WaitingToPlay>, Refused> {
    let Some(Row { wants, party, room }) = found(state, me).await? else {
        return Ok(None);
    };
    let audience = read_audience(&wants.audience)?;
    let (least, most) = takes(state, &wants.game, audience).await?;
    let said = |people: usize, ready: bool, room: Option<String>| WaitingToPlay {
        game: wants.game.clone(),
        audience,
        language: wants.language.clone(),
        people,
        least,
        ready,
        room,
    };
    if party.is_some() {
        return Ok(Some(said(least, true, room)));
    }
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let waiting = store::waiting(&mut tx, tenant, &wants)
        .await
        .map_err(unavailable)?;
    let apart = store::apart(&mut tx, tenant, &waiting)
        .await
        .map_err(unavailable)?;
    let chosen = gather::gather(&waiting, &apart, least, most);
    if let Some(chosen) = &chosen {
        store::put_together(&mut tx, tenant, chosen)
            .await
            .map_err(unavailable)?;
    }
    tx.commit().await.map_err(unavailable)?;
    let ready = chosen.is_some_and(|chosen| chosen.contains(&me));
    let mine = waiting.iter().find(|one| one.account == me);
    // Someone else's app may have just put them together, and the next look says so.
    let people = mine.map_or(least, |me| {
        gather::around(*me, &waiting, &apart, most).len()
    });
    Ok(Some(said(people, ready, None)))
}

/// `POST /api/quick-play/room`: goes to the room of those they were put with, and opens it if nobody has.
///
/// # Errors
///
/// Returns a [`Refusal`](super::protocol::Refusal) if they haven't been put with anyone, or anything keeps them out.
async fn enter(
    State(state): State<AppState>,
    client: ClientAddress,
    headers: HeaderMap,
    Json(who): Json<Introduction>,
) -> Result<(StatusCode, Json<Admission>), Refused> {
    let (me, person) = asking(&state, &headers).await?;
    let intro = check(&who).map_err(refuse)?;
    let arrival = || Arrival {
        intro: intro.clone(),
        who: person,
        account: Some(me),
    };
    let row = found(&state, me).await?;
    let row = row.ok_or_else(|| refuse(JoinError::NoSeat))?;
    let party = row.party.ok_or_else(|| refuse(JoinError::NotYet))?;
    let admission = if let Some(room) = row.room {
        come_in(&state, client, room, arrival()).await?
    } else {
        let audience = read_audience(&row.wants.audience)?;
        let new = NewRoom {
            by: arrival(),
            hosting: Hosting::read(&state, None, Some(audience)).await?,
            game: Some(row.wants.game),
            rules: true,
            modifiers: BTreeSet::new(),
            changes: SetupChanges::default(),
            spread_teams: false,
            without: BTreeSet::new(),
            restore: None,
            listing: None,
            party: Some(party),
            league: None,
        };
        match open(&state, client, new).await {
            Ok(admission) => admission,
            // Another of them may have opened it just now, since there can't be two.
            Err(refused) => match found(&state, me).await?.and_then(|row| row.room) {
                Some(room) => come_in(&state, client, room, arrival()).await?,
                None => return Err(refused),
            },
        }
    };
    Ok((StatusCode::CREATED, Json(admission)))
}

async fn come_in(
    state: &AppState,
    client: ClientAddress,
    room: String,
    arrival: Arrival,
) -> Result<Admission, Refused> {
    spend(state, client, Limited::Join).await?;
    let id = room.parse().map_err(|_| refuse(JoinError::NotFound))?;
    let key = ask_in(state, &id, arrival, false).await?;
    Ok(Admission { room, key })
}
