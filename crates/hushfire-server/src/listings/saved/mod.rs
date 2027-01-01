//! Searches people save, what's new in each, and a link to one for a calendar app
//! ([ADR 0114](../../../../../docs/adr/0114-saved-searches.md)).
//!
//! Visibility: a saved search is its owner's alone. A calendar link is a secret that shows whoever has it the
//! games its owner would be shown, as things are when it's asked, and nothing about its owner. A link that isn't
//! one, or was turned off, is answered as if it never was.

mod calendar;
mod store;

use std::collections::BTreeSet;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use uuid::Uuid;

use super::protocol::{
    CalendarLink, Listed, ListingView, Order, SavedSearch, Saving, SearchTells, Wanted,
};
use super::search::{Asked, look};
use super::{Looking, PAGE, store as listings};
use crate::AppState;
use crate::account::secret::Token;
use crate::db::{self, TenantTx};
use crate::room::identity::{showable, tidy};
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, begin, unavailable};
use store::{Doing, Row, Which};

/// The most an account can save.
const MOST_SAVED: i64 = 10;
/// The longest name for one, in characters.
const MAX_NAME: usize = 40;
/// The most room what's wanted takes, as JSON.
const MAX_WANTED: usize = 2 * 1024;
/// The most games a calendar link has.
const MOST_ON_CALENDAR: usize = 4 * PAGE;

/// The routes for someone's own, for the listings' routes to guard with theirs.
pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/searches", get(saved).post(save))
        .route("/api/searches/{search}/seen", post(seen))
        .route("/api/searches/{search}/remove", post(remove))
        .route("/api/searches/{search}/tells", post(tells))
        .route("/api/searches/{search}/link", post(link))
        .route("/api/searches/{search}/unlink", post(unlink))
}

/// The route a calendar app asks, which has only the link.
pub(super) fn calendar_route() -> Router<AppState> {
    Router::new().route("/api/calendars/{link}", get(feed))
}

impl Row {
    fn asked(&self, now: i64) -> Asked {
        Asked::new(&self.wanted, Order::Soonest, "", self.utc_offset, now)
    }
}

/// `GET /api/searches`: someone's own, each with how many listings are new since they last looked.
async fn saved(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
) -> Result<Json<Vec<SavedSearch>>, No> {
    let mut tx = begin(&state).await?;
    let now = db::now(&mut tx).await?;
    let mut looking = Looking::new(&state, &mut tx, me).await?;
    let mut searches = Vec::new();
    for row in store::find(&mut tx, &state.tenant.id, Which::Of(me)).await? {
        let asked = Asked {
            since: Some(row.seen_at),
            ..row.asked(now)
        };
        let (found, _) = look(&mut looking, &mut tx, &asked, None, PAGE).await?;
        // Their own are never news to them.
        let new = found.iter().filter(|(found, _)| !found.listing.mine);
        searches.push(SavedSearch {
            id: row.id,
            new: u32::try_from(new.count()).unwrap_or(u32::MAX),
            name: row.name,
            wanted: row.wanted.0,
            linked: row.linked,
            tells: row.tells,
        });
    }
    Ok(Json(searches))
}

/// A search with its name tidied, or `None` if it can't be saved.
fn fits(given: Saving) -> Option<Saving> {
    let name = tidy(&given.name);
    let named = name.chars().any(char::is_alphanumeric)
        && name.chars().count() <= MAX_NAME
        && showable(&name);
    // A month on the calendar is about now, and would soon be over.
    let wanted = Wanted {
        from: None,
        until: None,
        ..given.wanted
    };
    let json = serde_json::to_string(&wanted).ok()?;
    // Postgres can't keep this in JSON.
    let kept = json.len() <= MAX_WANTED && !json.contains("\\u0000");
    (named && kept).then_some(Saving {
        name,
        wanted,
        utc_offset: given.utc_offset,
    })
}

/// `POST /api/searches`.
async fn save(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Json(given): Json<Saving>,
) -> Result<(StatusCode, Json<Listed>), No> {
    let search = fits(given).ok_or(No(SpaceRefused::BadSearch))?;
    let mut tx = begin(&state).await?;
    let what = (search.name.as_str(), &search.wanted, search.utc_offset);
    let made = store::save(&mut tx, &state.tenant.id, me, what, MOST_SAVED).await?;
    let id = made.ok_or(No(SpaceRefused::TooManySearches))?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(Listed { id })))
}

/// Does something to one of someone's own.
async fn act(state: &AppState, me: Uuid, id: Uuid, doing: Doing<'_>) -> Result<StatusCode, No> {
    let mut tx = begin(state).await?;
    if !store::act(&mut tx, &state.tenant.id, (me, id), doing).await? {
        return Err(No(SpaceRefused::NotFound));
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/searches/{search}/seen`: they've looked, so what's there isn't new.
async fn seen(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, No> {
    act(&state, me, id, Doing::Seen).await
}

/// `POST /api/searches/{search}/tells`: whether new games it finds are in their news.
async fn tells(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
    Json(SearchTells { on }): Json<SearchTells>,
) -> Result<StatusCode, No> {
    act(&state, me, id, Doing::Tell(on)).await
}

/// Whose searches find a listing, of those that tell of new ones. Nobody who couldn't be shown it is among them.
pub(super) async fn who_wants(
    state: &AppState,
    tx: &mut TenantTx,
    listing: Uuid,
) -> Result<Vec<Uuid>, No> {
    let now = db::now(tx).await?;
    let mut found = BTreeSet::new();
    for row in store::find(tx, &state.tenant.id, Which::Telling).await? {
        let asked = row.asked(now);
        let who = row.account;
        if found.contains(&who) {
            continue;
        }
        let Some(game) = listings::fits(tx, &state.tenant.id, who, &asked, listing).await? else {
            continue;
        };
        // Whom it's for isn't in the listing, so the search left that to be asked here.
        let view = Looking::new(state, tx, who).await?.shown(tx, game).await?;
        let suits = |view: &ListingView| {
            !view.mine && asked.audience.is_none_or(|only| only == view.audience)
        };
        if view.as_ref().is_some_and(suits) {
            found.insert(who);
        }
    }
    Ok(found.into_iter().collect())
}

/// `POST /api/searches/{search}/remove`: deletes one, and its link with it.
async fn remove(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, No> {
    act(&state, me, id, Doing::Remove).await
}

/// `POST /api/searches/{search}/link`: gives one a new calendar link, which is shown this once. Any it had stops.
async fn link(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<Response, No> {
    let token = Token::random().map_err(unavailable)?;
    act(&state, me, id, Doing::Link(Some(&token))).await?;
    let link = CalendarLink {
        path: format!("/api/calendars/{}.ics", token.expose()),
    };
    Ok(([(CACHE_CONTROL, "no-store")], Json(link)).into_response())
}

/// `POST /api/searches/{search}/unlink`: stops its calendar link.
async fn unlink(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, No> {
    act(&state, me, id, Doing::Link(None)).await
}

/// `GET /api/calendars/{link}`: the games of the search a link is for.
async fn feed(State(state): State<AppState>, Path(link): Path<String>) -> Result<Response, No> {
    let gone = No(SpaceRefused::NotFound);
    let token = Token::parse(link.strip_suffix(".ics").unwrap_or(&link)).ok_or(gone)?;
    let mut tx = begin(&state).await?;
    let found = store::find(&mut tx, &state.tenant.id, Which::Linked(&token)).await?;
    let row = found.into_iter().next().ok_or(gone)?;
    let now = db::now(&mut tx).await?;
    let mut looking = Looking::new(&state, &mut tx, row.account).await?;
    let asked = row.asked(now);
    let (found, _) = look(&mut looking, &mut tx, &asked, None, MOST_ON_CALENDAR).await?;
    let listings: Vec<_> = found.into_iter().map(|(found, _)| found.listing).collect();
    // Every instance with accounts has one, and there are no searches without them.
    let origin = state.accounts.origin.as_deref().ok_or(gone)?;
    let instance = (state.tenant.settings.identity.name.as_str(), origin);
    let file = calendar::calendar(&row.name, instance, &listings, now);
    let headers = [
        (CONTENT_TYPE, "text/calendar; charset=utf-8"),
        (CACHE_CONTROL, "no-store"),
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ];
    Ok((headers, file).into_response())
}
