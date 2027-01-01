//! The games people have played ([ADR 0151](../../../../docs/adr/0151-your-games-and-what-others-see.md)).
//!
//! Visibility: only someone themself is shown their games, and a space's members how one went if it lets them. A game is kept once everything hidden in it has been shown, so
//! this never says anything its players don't know. Others in it are named only as friends, or as a space both are in
//! names its members.

pub(crate) mod notes;
pub mod protocol;
mod recaps;
mod sharing;
mod space;
mod store;

use std::collections::BTreeMap;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router, middleware};
use uuid::Uuid;

use crate::AppState;
use crate::account::session;
use crate::db::TenantTx;
use crate::moderation::blocks;
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, begin};
use crate::spaces::store::access;
use crate::spaces::{Permission, Place, SpaceId, members};
use protocol::{KeepsGames, YourGame, YourGames};

pub use notes::NoteData;
pub(crate) use recaps::of_space;
pub use store::PastGameData;
pub(crate) use store::{Ended, forget, keep, of_account, sweep};

/// The most games someone is shown, the latest ones.
const MOST: i64 = 2000;

/// The routes, if people have accounts here.
pub fn routes(state: &AppState) -> Router<AppState> {
    if !state.tenant.settings.accounts.on() {
        return Router::new();
    }
    Router::new()
        .route("/api/account/games", get(own).post(choose))
        .route("/api/account/games/{game}/leave", post(leave))
        .route("/api/account/games/{game}/recap", get(recaps::own))
        .route("/api/account/games/{game}/note", post(notes::write))
        .route("/api/account/games/{game}/share", post(sharing::choose))
        .route("/api/recaps/{link}", get(sharing::recap))
        .route("/api/recaps/{link}/replay", get(sharing::moments))
        .route("/api/account/notes/{note}/report", post(notes::report))
        .route("/api/account/games/{game}/replay", get(recaps::own_replay))
        .route("/api/account/games/{game}/chapters", get(recaps::chapters))
        .route("/api/spaces/{space}/recaps", post(recaps::choose))
        .route("/api/spaces/{space}/stats", get(space::stats))
        .route("/api/spaces/{space}/games", get(recaps::there))
        .route(
            "/api/spaces/{space}/games/{game}/recap",
            get(recaps::one_there),
        )
        .route(
            "/api/spaces/{space}/games/{game}/replay",
            get(recaps::replay_there),
        )
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            session::same_origin,
        ))
}

/// What someone calls each of these people: a friend, or whom a space they share shows them. Anyone else isn't there, nor
/// is anyone with a block between them.
async fn names(
    state: &AppState,
    tx: &mut TenantTx,
    me: Uuid,
    whom: &[Uuid],
) -> Result<BTreeMap<Uuid, String>, No> {
    let tenant = &state.tenant.id;
    let mut names = BTreeMap::new();
    for space in store::spaces_of(tx, tenant, me).await? {
        let place = Place::Space(SpaceId(space));
        let theirs = access(tx, tenant, me, place).await?;
        if !theirs.is_some_and(|access| access.may(Permission::TakePart)) {
            continue;
        }
        let shown = members::members(tx, tenant, place, false, false).await?;
        let shown: BTreeMap<Uuid, String> = shown.into_iter().map(|m| (m.id, m.name)).collect();
        for (account, member) in store::members_among(tx, tenant, space, whom).await? {
            if let Some(name) = shown.get(&member) {
                names.insert(account, name.clone());
            }
        }
    }
    // What they call a friend is what they'd look for.
    names.extend(store::friends_among(tx, tenant, me, whom).await?);
    for blocked in blocks::between(tx, tenant, me, whom).await? {
        names.remove(&blocked);
    }
    Ok(names)
}

/// `GET /api/account/games`.
async fn own(State(state): State<AppState>, SignedIn(me): SignedIn) -> Result<Json<YourGames>, No> {
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    let keeps = store::keeps(&mut tx, tenant, me).await?;
    let games = store::played(&mut tx, tenant, me, MOST).await?;
    let past: Vec<Uuid> = games.iter().map(|game| game.past).collect();
    let others = store::others(&mut tx, tenant, me, &past).await?;
    let mut whom: Vec<Uuid> = others.iter().map(|(_, account)| *account).collect();
    whom.sort_unstable();
    whom.dedup();
    let names = names(&state, &mut tx, me, &whom).await?;
    tx.commit().await?;
    let places: BTreeMap<Uuid, usize> = names.keys().copied().zip(0..).collect();
    let mut with: BTreeMap<Uuid, Vec<usize>> = BTreeMap::new();
    for (past, account) in others {
        if let Some(place) = places.get(&account) {
            with.entry(past).or_default().push(*place);
        }
    }
    let games = games.into_iter().map(|row| YourGame {
        with: with.remove(&row.past).unwrap_or_default(),
        id: row.id,
        game: row.game,
        pack: row.pack,
        modifiers: row.modifiers,
        setup: row.setup,
        players: row.players,
        narrated: row.narrated,
        started_at: row.started_at,
        minutes: row.minutes,
        sides: row.sides,
        drawn: row.drawn,
        ended: (!row.ran).then_some(row.ended),
        recap: row.recap.is_some(),
    });
    Ok(Json(YourGames {
        keeps,
        games: games.collect(),
        people: names.into_values().collect(),
    }))
}

/// `POST /api/account/games`.
async fn choose(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Json(KeepsGames { keeps }): Json<KeepsGames>,
) -> Result<StatusCode, No> {
    let mut tx = begin(&state).await?;
    store::choose(&mut tx, &state.tenant.id, me, keeps).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/account/games/{game}/leave`: takes someone out of one of their games.
async fn leave(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(game): Path<Uuid>,
) -> Result<StatusCode, No> {
    let mut tx = begin(&state).await?;
    if !store::leave(&mut tx, &state.tenant.id, me, game).await? {
        return Err(No(SpaceRefused::NotFound));
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
