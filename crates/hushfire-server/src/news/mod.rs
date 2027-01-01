//! News: what's happened that someone would want to know, such as a seat kept for them
//! ([ADR 0131](../../../../docs/adr/0131-news.md)).
//!
//! Visibility: someone's news is only theirs. News of a game is left out if they couldn't be shown the game now, so it
//! never tells them of a block or an age, and once it has stopped being true.

mod email;
pub mod protocol;
mod store;

use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router, middleware};
use sqlx::{Postgres, Transaction};
use tokio::time::interval;
use uuid::Uuid;

use crate::AppState;
use crate::account::session;
use crate::db::TenantTx;
use crate::listings;
use crate::listings::protocol::{ListingView, SeatState};
use crate::messages;
use crate::spaces::Place;
use crate::spaces::routes::{No, SignedIn, begin};
use crate::tenant::TenantId;
pub use email::send_news;
pub(crate) use store::choices as choices_of;

use protocol::{NewsItem, NewsKind, SeenNews};

/// How often what's due by email is looked for.
const EVERY: Duration = Duration::from_secs(60);

type Tx<'a> = Transaction<'a, Postgres>;

/// The routes, if people have accounts here.
pub fn routes(state: &AppState) -> Router<AppState> {
    if !state.tenant.settings.accounts.on() {
        return Router::new();
    }
    let own = Router::new()
        .route("/api/news", get(news))
        .route("/api/news/seen", post(seen))
        .route("/api/news/choices", get(email::choices).post(email::choose))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            session::same_origin,
        ));
    // A mail service isn't on this site. What's in the email is all it has.
    own.route("/api/news/stop/{key}", post(email::stop))
}

/// `GET /api/news`: what's happened, the latest first.
async fn news(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
) -> Result<Json<Vec<NewsItem>>, No> {
    let mut tx = begin(&state).await?;
    let rows = store::of(&mut tx, &state.tenant.id, me).await?;
    true_still(&state, &mut tx, me, rows).await.map(Json)
}

/// What of someone's news still holds, as they may be shown it now.
async fn true_still(
    state: &AppState,
    tx: &mut TenantTx,
    me: Uuid,
    rows: Vec<store::Row>,
) -> Result<Vec<NewsItem>, No> {
    let about: Vec<Uuid> = rows.iter().filter_map(|row| row.listing).collect();
    let games = listings::shown_to(state, tx, me, &about).await?;
    let theirs = |row: &store::Row| row.thread.filter(|_| row.kind == NewsKind::TeamAnswered);
    let threads: Vec<Uuid> = rows.iter().filter_map(theirs).collect();
    let moderated = messages::moderated(tx, &state.tenant.id, me, &threads).await?;
    let still = |row: store::Row| {
        let game = row.listing.and_then(|id| games.get(&id)).cloned();
        let asking = u32::try_from(row.asking).unwrap_or(u32::MAX);
        let holds = match &game {
            Some(game) => holds(row.kind, game, asking),
            None => {
                row.listing.is_none()
                    && row.stands
                    && theirs(&row).is_none_or(|id| moderated.contains(&id))
            }
        };
        holds.then_some(NewsItem {
            id: row.id,
            kind: row.kind,
            at: row.at,
            seen: row.seen,
            asking: if row.kind == NewsKind::Asked {
                asking
            } else {
                0
            },
            game,
            thread: row.thread,
            title: row.title,
            starts_at: row.starts_at,
        })
    };
    Ok(rows.into_iter().filter_map(still).collect())
}

/// Whether something that happened is still so, by how the game looks to them now.
fn holds(kind: NewsKind, game: &ListingView, asking: u32) -> bool {
    let has = |seat| game.seat == Some(seat);
    match kind {
        NewsKind::Offered => has(SeatState::Offered),
        NewsKind::Invited => has(SeatState::Invited),
        NewsKind::Accepted => has(SeatState::Playing),
        NewsKind::Waitlisted => has(SeatState::Waiting),
        NewsKind::Refused => has(SeatState::Refused),
        NewsKind::Missed => has(SeatState::Missed),
        NewsKind::Asked => game.mine && asking > 0,
        NewsKind::Check => game.still_coming == Some(false),
        NewsKind::Soon => game.mine || has(SeatState::Playing),
        NewsKind::Moved => [
            SeatState::Asked,
            SeatState::Playing,
            SeatState::Waiting,
            SeatState::Offered,
        ]
        .into_iter()
        .any(has),
        // Once they have a seat, or had one, it isn't new to them.
        NewsKind::Listed | NewsKind::Found => !game.mine && game.seat.is_none(),
        NewsKind::Removed
        | NewsKind::Befriend
        | NewsKind::Befriended
        | NewsKind::Messaged
        | NewsKind::TeamWrote
        | NewsKind::TeamAnswered => false,
    }
}

/// `POST /api/news/seen`: notes which of theirs someone has seen.
async fn seen(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Json(SeenNews { ids }): Json<SeenNews>,
) -> Result<StatusCode, No> {
    let mut tx = begin(&state).await?;
    store::see(&mut tx, &state.tenant.id, me, &ids).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Tells people something about a listed game.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn tell(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    accounts: &[Uuid],
    (listing, kind): (Uuid, NewsKind),
) -> Result<(), sqlx::Error> {
    if accounts.is_empty() {
        return Ok(());
    }
    store::add(tx, tenant, accounts, listing, kind).await
}

/// Tells an account something about another, by the name it knows the other by.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn tell_of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    (account, friend): (Uuid, Uuid),
    kind: NewsKind,
) -> Result<(), sqlx::Error> {
    store::add_of(tx, tenant, (account, friend), kind, None).await
}

/// The same, where the account knows the other by this name.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn tell_as(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    (account, other): (Uuid, Uuid),
    (kind, name): (NewsKind, &str),
) -> Result<(), sqlx::Error> {
    store::add_of(tx, tenant, (account, other), kind, Some(name)).await
}

/// Tells an account of what a space's moderators and a member write to each other, by the name of whoever wrote.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn tell_thread(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    (thread, kind, name): (Uuid, NewsKind, &str),
) -> Result<(), sqlx::Error> {
    store::add_thread(tx, tenant, account, (thread, kind, name)).await
}

/// Sends news by email or Discord message as it's due, until the server stops.
pub(crate) async fn keep_sending(state: AppState) {
    let mut every = interval(EVERY);
    loop {
        every.tick().await;
        if state.rooms.leads()
            && let Err(No(why)) = send_news(&state).await
        {
            tracing::warn!(?why, "could not send people their news");
        }
    }
}

/// Tells everyone with a part in a listed game that it starts at another time.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn moved(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    listing: Uuid,
) -> Result<(), sqlx::Error> {
    store::moved(tx, tenant, listing).await
}

/// Tells everyone with a part in a listed game, but `by`, that `by` is taking it down. Call it before that's done.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn taken_down(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    listing: Uuid,
    by: Uuid,
) -> Result<(), sqlx::Error> {
    store::taken_down(tx, tenant, (Some(listing), None), by).await
}

/// The same for every game in a place, and in a space's groups.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn all_taken_down(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    place: Place,
    by: Uuid,
) -> Result<(), sqlx::Error> {
    store::taken_down(tx, tenant, (None, Some(place)), by).await
}

/// Reminds people of the games that are near.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn remind(tx: &mut Tx<'_>, tenant: &TenantId) -> Result<(), sqlx::Error> {
    store::remind(tx, tenant).await
}

/// Forgets old news.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn sweep(tx: &mut Tx<'_>, tenant: &TenantId) -> Result<(), sqlx::Error> {
    store::sweep(tx, tenant).await
}
