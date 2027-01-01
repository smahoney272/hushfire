//! The games an instance tells anyone about, account or not
//! ([ADR 0150](../../../../docs/adr/0150-public-feed-of-listings.md)).
//!
//! Visibility: everything here is public. A listing gets in only through [`Looking::shown`], as someone with no
//! account would be shown it, and says nothing of any person.

use std::time::Duration;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::http::header::{ACCESS_CONTROL_ALLOW_ORIGIN, CACHE_CONTROL, CONTENT_TYPE};
use axum::response::{IntoResponse, Response};
use uuid::Uuid;

use super::protocol::{Feed, FeedGame, FeedInstance, ListingView, ListsGames};
use super::store::{self, Among, Asked};
use super::{Looking, PAGE, audience_in, entry};
use crate::AppState;
use crate::db::{self, TenantTx};
use crate::moderation::Audited;
use crate::moderation::audit::{NewEntry, log};
use crate::safety::{Age, AgeBand, AgeGiven, Audience, Person};
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, allowed, begin, unavailable};
use crate::spaces::{Permission, Place, SpaceId};

/// The most games in it.
const MOST: usize = 500;
/// How long an answer is given out again, so asking often costs little.
const KEPT: Duration = Duration::from_mins(1);

/// Whether the instance has a feed.
pub(crate) fn has_feed(state: &AppState) -> bool {
    super::listed_here(state) && state.tenant.settings.rooms.feed
}

/// Whether the games listed in a place are in it.
pub(crate) async fn in_feed_now(
    state: &AppState,
    tx: &mut TenantTx,
    place: Place,
) -> Result<bool, sqlx::Error> {
    Ok(has_feed(state) && store::in_feed(tx, &state.tenant.id, place).await?)
}

/// What the feed says of a listing.
fn told(listing: ListingView, origin: &str) -> FeedGame {
    let says = listing.says;
    FeedGame {
        id: listing.id,
        url: format!("{origin}/games/{}", listing.id),
        title: says.title,
        game: says.game,
        space: listing.space,
        audience: listing.audience,
        starts_at: listing.starts_at,
        minutes: says.minutes,
        seats: says.seats,
        free: listing.free,
        narrated: says.narrated,
        talking: says.talking,
        experience: says.experience,
        language: says.language,
        costs: says.cost.is_some(),
    }
}

/// The games of one space that anyone can be told of, the soonest first, whether or not it's in the feed.
pub(super) async fn games_of(
    state: &AppState,
    tx: &mut TenantTx,
    space: Uuid,
    most: usize,
    origin: &str,
) -> Result<Vec<FeedGame>, No> {
    games(state, tx, (Among::OneSpace(space), most), origin).await
}

/// The games among some that anyone can be told of, the soonest first.
async fn games(
    state: &AppState,
    tx: &mut TenantTx,
    (among, most): (Among, usize),
    origin: &str,
) -> Result<Vec<FeedGame>, No> {
    // Someone nobody knows anything about. No account has this id.
    let nobody = Uuid::nil();
    let age = Age {
        band: AgeBand::Adult,
        given: AgeGiven::Declared,
    };
    let mut looking = Looking::of(state, nobody, Person::guest(age));
    let asked = Asked {
        in_person: Some(false),
        among,
        as_of: db::now(tx).await?,
        ..Asked::default()
    };
    let page = i64::try_from(PAGE).unwrap_or(i64::MAX);
    let (mut games, mut after) = (Vec::new(), None);
    loop {
        let rows = store::next(tx, &state.tenant.id, nobody, &asked, after, page).await?;
        let last = rows.len() < PAGE;
        after = rows.last().map(store::Row::at);
        for row in rows {
            let made = (row.place(), row.made_by);
            let Some(listing) = looking.shown(tx, row).await? else {
                continue;
            };
            // Nobody's told where teenagers are, and no minor is put in front of everyone.
            let by = looking.makers.get(&made).copied().flatten();
            let grown = by.is_some_and(|(by, _)| by.band == AgeBand::Adult);
            if listing.audience == Audience::TeensOnly || !grown {
                continue;
            }
            games.push(told(listing, origin));
            if games.len() == most {
                return Ok(games);
            }
        }
        if last {
            return Ok(games);
        }
    }
}

/// The feed as JSON, at most a minute old.
async fn kept(state: &AppState) -> Result<String, No> {
    let key = state.tenant.id.key("feed");
    if let Some(kept) = state.valkey.peek(&key).await.map_err(unavailable)? {
        return Ok(kept);
    }
    // Every instance with accounts has one, and there's no feed without them.
    let origin = state.accounts.origin.as_deref();
    let origin = origin.ok_or(No(SpaceRefused::NotFound))?;
    let mut tx = begin(state).await?;
    let feed = Feed {
        version: 1,
        instance: FeedInstance {
            name: state.tenant.settings.identity.name.clone(),
            url: origin.to_owned(),
        },
        made_at: db::now(&mut tx).await?,
        games: games(state, &mut tx, (Among::TheFeeds, MOST), origin).await?,
    };
    let body = serde_json::to_string(&feed).map_err(unavailable)?;
    let put = state.valkey.put(&key, &body, KEPT).await;
    put.map_err(unavailable)?;
    Ok(body)
}

/// The games in it, for something else of ours that tells anyone about them.
pub(crate) async fn in_the_feed(state: &AppState) -> Result<Vec<FeedGame>, No> {
    let feed: Feed = serde_json::from_str(&kept(state).await?).map_err(unavailable)?;
    Ok(feed.games)
}

/// `GET /api/feed`: the listed games of the spaces that chose to be in it, for anyone.
pub(super) async fn feed(State(state): State<AppState>) -> Result<Response, No> {
    let body = kept(&state).await?;
    let headers = [
        (CONTENT_TYPE, "application/json"),
        (CACHE_CONTROL, "public, max-age=60"),
        // It's the same for everyone and names nobody, so any site's page can read it.
        (ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
    ];
    Ok((headers, body).into_response())
}

/// `POST /api/spaces/{space}/in-feed`: whether the games listed there are in the feed.
pub(super) async fn set_in_feed(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(ListsGames { on }): Json<ListsGames>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let place = Place::Space(SpaceId(space));
    let policy = state.rules.read_in(place).await?;
    let mut tx = begin(&state).await?;
    let access = allowed(&state, &mut tx, me, place, Permission::ChangeSettings).await?;
    if on && !store::lists_games(&mut tx, tenant, place).await? {
        return Err(No(SpaceRefused::ListsNoGames));
    }
    if on && audience_in(&policy).is_none_or(|audience| audience == Audience::TeensOnly) {
        return Err(No(SpaceRefused::BadAudience));
    }
    if store::set_in_feed(&mut tx, tenant, SpaceId(space), on).await? {
        let role = access.acted_as(Permission::ChangeSettings);
        let entry = NewEntry {
            after: Some(serde_json::json!({ "in_feed": on })),
            ..entry(place, me, role, Audited::ListingGamesChanged, None)
        };
        log(&mut tx, tenant, &entry).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
