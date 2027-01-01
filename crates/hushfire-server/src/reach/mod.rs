//! Who can reach someone, and who sees what they do ([ADR 0136](../../../../docs/adr/0136-who-sees-what.md)).
//!
//! Visibility: only someone themself sees what they chose. Whoever it keeps out is refused, or shown nothing, as they'd be
//! for any other reason. Being in a game is all that's ever said about one: not which, with whom, or how it goes.

pub mod protocol;
mod store;

use std::collections::BTreeMap;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router, middleware};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::AppState;
use crate::account::session;
use crate::db::TenantTx;
use crate::friends::{self, protocol::Befriending};
use crate::safety::{Decision, Policy, Question, Tie};
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, begin};
use crate::tenant::TenantId;
use protocol::{Doing, Reach};

/// The routes, if people have accounts here.
pub fn routes(state: &AppState) -> Router<AppState> {
    if !state.tenant.settings.accounts.on() {
        return Router::new();
    }
    Router::new()
        .route("/api/account/reach", get(own).post(choose))
        .route("/api/spaces/{space}/members/{member}/doing", get(member))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            session::same_origin,
        ))
}

/// `GET /api/account/reach`.
async fn own(State(state): State<AppState>, SignedIn(me): SignedIn) -> Result<Json<Reach>, No> {
    let mut tx = begin(&state).await?;
    Ok(Json(chosen(&mut tx, &state.tenant.id, me).await?))
}

/// `POST /api/account/reach`.
async fn choose(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Json(reach): Json<Reach>,
) -> Result<StatusCode, No> {
    let mut tx = begin(&state).await?;
    store::choose(&mut tx, &state.tenant.id, me, reach).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `GET /api/spaces/{space}/members/{member}/doing`: what a member lets this one see of them.
async fn member(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((space, member)): Path<(Uuid, Uuid)>,
) -> Result<Json<Doing>, No> {
    let met = friends::met(&state, me, Befriending::Member { space, member }).await?;
    let met = met.ok_or(No(SpaceRefused::NotFound))?;
    let mut tx = begin(&state).await?;
    let mut seen = doing(&mut tx, &state.tenant.id, &met.policy, (me, &[met.whom])).await?;
    Ok(Json(seen.remove(&met.whom).unwrap_or_default()))
}

/// What an account chose, or what it is until it does.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn chosen(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Reach, sqlx::Error> {
    let found = store::of(tx, tenant, &[account]).await?;
    Ok(found.get(&account).copied().unwrap_or_default())
}

/// Whether someone is playing or running a game online.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn in_game(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<bool, sqlx::Error> {
    Ok(!store::in_game(tx, tenant, &[account]).await?.is_empty())
}

/// What each of these people lets an account see of them. Those with nothing to see aren't there.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn doing(
    tx: &mut TenantTx,
    tenant: &TenantId,
    policy: &Policy,
    (me, whom): (Uuid, &[Uuid]),
) -> Result<BTreeMap<Uuid, Doing>, sqlx::Error> {
    let mut seen: BTreeMap<Uuid, Doing> = BTreeMap::new();
    for playing in store::in_game(tx, tenant, whom).await? {
        seen.entry(playing).or_default().in_game = true;
    }
    for (other, name) in store::in_common(tx, tenant, me, whom).await? {
        seen.entry(other).or_default().in_common.push(name);
    }
    let Some(who) = friends::person(tx, tenant, me).await? else {
        return Ok(BTreeMap::new());
    };
    let about: Vec<Uuid> = seen.keys().copied().collect();
    let choices = store::of(tx, tenant, &about).await?;
    let mut shown = BTreeMap::new();
    for (whom, mut doing) in seen {
        let Some(of) = friends::other(tx, tenant, me, whom).await? else {
            continue;
        };
        if whom == me || policy.decide(who, Question::SeeDoing { of }) != Decision::Allow {
            continue;
        }
        let reach = choices.get(&whom).copied().unwrap_or_default();
        doing.in_game &= reach.status.include(of.tie);
        if !reach.friends.include(of.tie) {
            doing.in_common.clear();
        }
        shown.insert(whom, doing);
    }
    Ok(shown)
}

/// Those of some people, each with how an account knows them, whom it can ask to be friends as far as they chose.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn may_ask(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
    whom: &[(Uuid, Tie)],
) -> Result<Vec<Uuid>, sqlx::Error> {
    let accounts: Vec<Uuid> = whom.iter().map(|(account, _)| *account).collect();
    let choices = store::of(tx, tenant, &accounts).await?;
    let may = |(account, tie): &&(Uuid, Tie)| {
        let reach = choices.get(account).copied().unwrap_or_default();
        reach.requests.include(*tie)
    };
    Ok(whom
        .iter()
        .filter(may)
        .map(|(account, _)| *account)
        .collect())
}
