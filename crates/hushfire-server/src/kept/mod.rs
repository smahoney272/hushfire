//! Setups people keep to play again, with their account or shared in a space
//! ([ADR 0103](../../../../docs/adr/0103-keeping-setups.md)).
//!
//! One names a game, never a version of its pack. So it's kept as it was given, and whether it can still be
//! played is for the app and the room to say when it's used. Those published for everyone are in [`published`].

pub(crate) mod plays;
pub mod protocol;
pub(crate) mod published;
mod store;

use std::collections::BTreeSet;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use hushfire_board::board::changed_limits;
use uuid::Uuid;

use crate::AppState;
use crate::account::protocol::AccountRefused;
use crate::account::session::CurrentSession;
use crate::account::{AccountError, no, unavailable as account_unavailable};
use crate::db;
use crate::moderation::Audited;
use crate::moderation::audit::{NewEntry, log};
use crate::room::identity::{showable, tidy};
use crate::safety::Audience;
use crate::spaces::groups;
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{
    No, SignedIn, allowed, audience_of, begin, check_place_name, unavailable,
};
use crate::spaces::store::entry;
use crate::spaces::{GroupId, Permission, Place, SpaceId};
use protocol::{KeptSetup, RemovingSetup, SharedSetup};

/// The longest name for one, in characters.
const MAX_NAME: usize = 40;
/// The longest a game's identifier or a modifier's can be.
const MAX_ID: usize = 100;
/// The most modifiers one can have.
const MAX_MODIFIERS: usize = 50;
/// The most room its changes take, as JSON.
const MAX_CHANGES: usize = 16 * 1024;
/// The most an account can keep.
const MOST_KEPT: i64 = 50;
/// The most a space can share.
const MOST_SHARED: i64 = 100;

/// The routes for an account's own, for its routes to guard with their own.
pub(crate) fn account_routes() -> Router<AppState> {
    Router::new()
        .route("/api/account/setups", get(kept).post(keep))
        .route("/api/account/setups/remove", post(forget))
}

/// The routes for a space's, for its routes to guard with their own.
pub(crate) fn space_routes() -> Router<AppState> {
    Router::new()
        .route("/api/spaces/{space}/setups", get(shared).post(share))
        .route("/api/spaces/{space}/setups/remove", post(remove))
        .route("/api/groups/{group}/setups", get(shared_with_group))
}

/// A setup with its name tidied, or `None` if it can't be kept. What it changes isn't looked at.
fn fits(mut setup: KeptSetup) -> Option<KeptSetup> {
    setup.name = tidy(&setup.name);
    let named = setup.name.chars().any(char::is_alphanumeric)
        && setup.name.chars().count() <= MAX_NAME
        && showable(&setup.name);
    let changes = serde_json::to_string(&setup.changes).ok()?;
    let small = setup.game.len() <= MAX_ID
        && setup.modifiers.len() <= MAX_MODIFIERS
        && setup.modifiers.iter().all(|m| m.as_str().len() <= MAX_ID)
        && changes.len() <= MAX_CHANGES;
    (named && small).then_some(setup)
}

/// `GET /api/account/setups`: those the signed-in account keeps, by name.
async fn kept(
    State(state): State<AppState>,
    current: CurrentSession,
) -> Result<Json<Vec<KeptSetup>>, AccountError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant)
        .await
        .map_err(account_unavailable)?;
    let kept = store::of_account(&mut tx, tenant, current.account).await;
    let kept = kept.map_err(account_unavailable)?;
    tx.commit().await.map_err(account_unavailable)?;
    Ok(Json(kept))
}

/// `POST /api/account/setups`: keeps one, in place of any with the same name.
async fn keep(
    State(state): State<AppState>,
    current: CurrentSession,
    Json(given): Json<KeptSetup>,
) -> Result<StatusCode, AccountError> {
    let setup = fits(given).ok_or_else(|| no(AccountRefused::BadSetup))?;
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant)
        .await
        .map_err(account_unavailable)?;
    let done = store::keep(&mut tx, tenant, current.account, &setup, MOST_KEPT).await;
    if !done.map_err(account_unavailable)? {
        return Err(no(AccountRefused::TooManySetups));
    }
    tx.commit().await.map_err(account_unavailable)?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/account/setups/remove`: deletes one.
async fn forget(
    State(state): State<AppState>,
    current: CurrentSession,
    Json(RemovingSetup { name }): Json<RemovingSetup>,
) -> Result<StatusCode, AccountError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant)
        .await
        .map_err(account_unavailable)?;
    store::forget(&mut tx, tenant, current.account, &name)
        .await
        .map_err(account_unavailable)?;
    tx.commit().await.map_err(account_unavailable)?;
    Ok(StatusCode::NO_CONTENT)
}

/// `GET /api/spaces/{space}/setups`: those shared there, for someone who runs its games.
async fn shared(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
) -> Result<Json<Vec<SharedSetup>>, No> {
    let space = SpaceId(space);
    list(&state, me, Place::Space(space)).await
}

/// `GET /api/groups/{group}/setups`: those shared in the group's space, for someone who runs the group's games.
async fn shared_with_group(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(group): Path<Uuid>,
) -> Result<Json<Vec<SharedSetup>>, No> {
    list(&state, me, Place::Group(GroupId(group))).await
}

async fn list(state: &AppState, me: Uuid, place: Place) -> Result<Json<Vec<SharedSetup>>, No> {
    let tenant = &state.tenant.id;
    let mut tx = begin(state).await?;
    let access = allowed(state, &mut tx, me, place, Permission::RunGames).await?;
    let space = match place {
        Place::Space(space) => space,
        Place::Group(group) => {
            let about = groups::about(&mut tx, tenant, group).await?;
            about.ok_or(No(SpaceRefused::NotFound))?.space
        }
    };
    let in_space = matches!(place, Place::Space(_));
    let moderates = in_space && access.may(Permission::Moderate);
    let rows = store::of_space(&mut tx, tenant, space).await?;
    tx.commit().await?;
    let shared = rows.into_iter().map(|row| SharedSetup {
        removes: in_space && (moderates || row.shared_by == Some(me)),
        by: row.by,
        setup: row.setup,
    });
    Ok(Json(shared.collect()))
}

/// `POST /api/spaces/{space}/setups`: shares one, in place of their own with the same name. It has to be one
/// that can be played there.
async fn share(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(given): Json<KeptSetup>,
) -> Result<StatusCode, No> {
    let space = SpaceId(space);
    let place = Place::Space(space);
    let mut setup = fits(given).ok_or(No(SpaceRefused::BadSetup))?;
    let policy = state.rules.read_in(place).await?;
    let audience = audience_of(&policy).unwrap_or(Audience::Mixed);
    let playable = is_playable(&state, space, audience, &setup).await?;
    let mut tx = begin(&state).await?;
    allowed(&state, &mut tx, me, place, Permission::RunGames).await?;
    if !playable {
        return Err(No(SpaceRefused::BadSetup));
    }
    setup.name = check_place_name(&state, &mut tx, &policy, audience, &setup.name).await?;
    let tenant = &state.tenant.id;
    match store::share(&mut tx, tenant, space, me, &setup, MOST_SHARED).await? {
        store::Shared::Done => {}
        store::Shared::Full => return Err(No(SpaceRefused::TooManySetups)),
        store::Shared::NameTaken => return Err(No(SpaceRefused::SetupNameTaken)),
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn is_playable(
    state: &AppState,
    space: SpaceId,
    audience: Audience,
    setup: &KeptSetup,
) -> Result<bool, No> {
    let offered = state.games.offered_in(Some(space)).await;
    if !offered.map_err(unavailable)?.contains(&setup.game) {
        return Ok(false);
    }
    let catalog = state.packs.catalog_in(Some(space)).await;
    let catalog = catalog.map_err(unavailable)?;
    let modifiers: &BTreeSet<_> = &setup.modifiers;
    Ok(catalog.find(&setup.game).is_some_and(|game| {
        audience.suits(game.pack().rating)
            && game.takes(modifiers)
            && changed_limits(game, &setup.changes).is_ok()
    }))
}

/// `POST /api/spaces/{space}/setups/remove`: takes one out, for whoever shared it or a moderator there.
async fn remove(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(RemovingSetup { name }): Json<RemovingSetup>,
) -> Result<StatusCode, No> {
    let space = SpaceId(space);
    let place = Place::Space(space);
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    let access = allowed(&state, &mut tx, me, place, Permission::TakePart).await?;
    let Some(by) = store::shared_by(&mut tx, tenant, space, &name).await? else {
        return Ok(StatusCode::NO_CONTENT);
    };
    if by != Some(me) {
        if !access.may(Permission::Moderate) {
            return Err(No(SpaceRefused::NotAllowed));
        }
        let role = access.acted_as(Permission::Moderate);
        let entry = NewEntry {
            thing: Some(name.clone()),
            ..entry(place, me, role, Audited::SetupRemoved, by)
        };
        log(&mut tx, tenant, &entry).await?;
    }
    store::unshare(&mut tx, tenant, space, &name).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
