//! Someone's profile page, as others see it ([ADR 0151](../../../../docs/adr/0151-your-games-and-what-others-see.md)).
//!
//! Visibility: a page is reached only from where two people know each other: as friends, in a space they share, or from a
//! game they played lately. It calls them what they're called there, and has no address that works for anyone else. Whoever
//! the rules keep out, or there's a block with, is told there's nothing there. It names only games everyone here is offered:
//! one that only a space has would say which space they're in.

pub mod protocol;
mod store;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router, middleware};
use uuid::Uuid;

use crate::AppState;
use crate::account::protocol::PronounsFor;
use crate::account::{kudos, photo, profile, session};
use crate::db::TenantTx;
use crate::friends::{self, protocol::Befriending};
use crate::listings;
use crate::safety::{Age, AgeBand, Audience, Decision, Other, Policy, Question, Tie};
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, audience_of, begin, unavailable};
use crate::tenant::TenantId;
use protocol::{GamePlayed, OwnShown, PersonView, Reliable, Shows};

pub(crate) use store::chosen;

/// The most games someone can leave out.
const MOST_HIDDEN: usize = 200;
/// The longest a game's id can be.
const LONGEST_ID: usize = 200;

/// The routes, if people have accounts here.
pub fn routes(state: &AppState) -> Router<AppState> {
    if !state.tenant.settings.accounts.on() {
        return Router::new();
    }
    Router::new()
        .route("/api/account/shown", get(own).post(choose))
        .route("/api/friends/{friend}/profile", get(friend))
        .route("/api/friends/played/{mate}/profile", get(mate))
        .route("/api/spaces/{space}/members/{member}/profile", get(member))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            session::same_origin,
        ))
}

/// The games everyone here is offered, that someone this old could play.
async fn offered(state: &AppState, age: Age) -> Result<Vec<String>, No> {
    let audience = if age.band == AgeBand::Adult {
        Audience::AdultsOnly
    } else {
        Audience::Mixed
    };
    let offered = state.games.offered().await.map_err(unavailable)?;
    let catalog = state.packs.catalog_in(None).await.map_err(unavailable)?;
    let suits = |id: &String| {
        let game = catalog.find(id);
        game.is_some_and(|game| audience.suits(game.pack().rating))
    };
    Ok(offered.into_iter().filter(suits).collect())
}

/// Where two people know each other, for what's shown in some places and not others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Known {
    /// As friends, or from a game.
    Around,
    /// In a space.
    InSpace {
        /// Whether whoever's looking is shown photos there.
        photos: bool,
    },
}

/// Whose page to put together, and who for.
struct Page<'a> {
    whom: Uuid,
    called: String,
    /// Where they know each other.
    met: Known,
    /// Whether they're shown which games it was.
    history: bool,
    /// The games it could name.
    among: &'a [String],
}

async fn page(
    tx: &mut TenantTx,
    tenant: &TenantId,
    page: Page<'_>,
) -> Result<PersonView, sqlx::Error> {
    let Page { whom, .. } = page;
    let shows = store::chosen(tx, tenant, whom).await?;
    let profile = profile::of(tx, tenant, whom).await?;
    let mut games = if page.history && shows.games {
        store::games(tx, tenant, whom, page.among).await?
    } else {
        Vec::new()
    };
    games.retain(|played| !shows.hidden.contains(&played.game));
    let thanked = if shows.kudos {
        kudos::of(tx, tenant, whom).await?
    } else {
        Vec::new()
    };
    let thanked = thanked.into_iter().map(|one| (one.kind, one.count));
    let record = if shows.record {
        listings::record_of(tx, tenant, whom).await?
    } else {
        None
    };
    let photo = if page.met == (Known::InSpace { photos: true }) {
        photo::of(tx, tenant, whom).await?
    } else {
        None
    };
    let pronouns = match profile.pronouns_for {
        PronounsFor::Everyone => profile.pronouns,
        PronounsFor::Spaces => profile.pronouns.filter(|_| page.met != Known::Around),
        PronounsFor::Nobody => None,
    };
    Ok(PersonView {
        name: page.called,
        pronouns,
        picture: profile.picture,
        photo,
        describes: shows.describes,
        games,
        kudos: kudos::shown(&thanked.collect()),
        reliable: record.map(|record| Reliable {
            gave_up: record.gave_up,
            absent: record.absent,
        }),
    })
}

/// Someone's page for whoever knows them as `called`, if the rules where they met let them see it.
async fn seen(
    state: &AppState,
    me: Uuid,
    (whom, called, shared): (Uuid, String, bool),
    policy: &Policy,
) -> Result<Json<PersonView>, No> {
    let tenant = &state.tenant.id;
    let gone = No(SpaceRefused::NotFound);
    let mut tx = begin(state).await?;
    let who = friends::person(&mut tx, tenant, me).await?;
    let who = who.ok_or(No(SpaceRefused::SignedOut))?;
    let of = friends::other(&mut tx, tenant, me, whom).await?;
    let of = of.ok_or(gone)?;
    if policy.decide(who, Question::SeeProfile { of }) != Decision::Allow {
        return Err(gone);
    }
    let history = policy.decide(who, Question::SeeHistory { of }) == Decision::Allow;
    let met = if shared {
        let audience = audience_of(policy).unwrap_or(Audience::Mixed);
        Known::InSpace {
            photos: policy.shows_photos(who.age.band, audience),
        }
    } else {
        Known::Around
    };
    let among = offered(state, who.age).await?;
    let page = page(
        &mut tx,
        tenant,
        Page {
            whom,
            called,
            met,
            history,
            among: &among,
        },
    );
    Ok(Json(page.await?))
}

/// `GET /api/friends/{friend}/profile`.
async fn friend(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<Json<PersonView>, No> {
    let policy = state.rules.read().await.map_err(unavailable)?;
    let mut tx = begin(&state).await?;
    let found = friends::friend(&mut tx, &state.tenant.id, me, id).await?;
    let (whom, called) = found.ok_or(No(SpaceRefused::NotFound))?;
    drop(tx);
    seen(&state, me, (whom, called, false), &policy).await
}

/// `GET /api/friends/played/{mate}/profile`: someone they played with in the last 30 days.
async fn mate(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<Json<PersonView>, No> {
    let met = friends::met(&state, me, Befriending::Played(id)).await?;
    let met = met.ok_or(No(SpaceRefused::NotFound))?;
    seen(&state, me, (met.whom, met.called, false), &met.policy).await
}

/// `GET /api/spaces/{space}/members/{member}/profile`.
async fn member(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((space, member)): Path<(Uuid, Uuid)>,
) -> Result<Json<PersonView>, No> {
    let met = friends::met(&state, me, Befriending::Member { space, member }).await?;
    let met = met.ok_or(No(SpaceRefused::NotFound))?;
    seen(&state, me, (met.whom, met.called, true), &met.policy).await
}

/// `GET /api/account/shown`.
async fn own(State(state): State<AppState>, SignedIn(me): SignedIn) -> Result<Json<OwnShown>, No> {
    let tenant = &state.tenant.id;
    let policy = state.rules.read().await.map_err(unavailable)?;
    let mut tx = begin(&state).await?;
    let who = friends::person(&mut tx, tenant, me).await?;
    let who = who.ok_or(No(SpaceRefused::SignedOut))?;
    let friend = Other {
        band: who.age.band,
        tie: Tie::Friends,
        blocked: false,
        country: who.country,
    };
    let history = policy.decide(who, Question::SeeHistory { of: friend }) == Decision::Allow;
    let among = offered(&state, who.age).await?;
    let games: Vec<GamePlayed> = store::games(&mut tx, tenant, me, &among).await?;
    let name = profile::of(&mut tx, tenant, me).await?.name;
    let page = Page {
        whom: me,
        called: name.unwrap_or_default(),
        met: Known::Around,
        history,
        among: &among,
    };
    Ok(Json(OwnShown {
        shows: store::chosen(&mut tx, tenant, me).await?,
        games,
        page: self::page(&mut tx, tenant, page).await?,
        games_kept_back: !history,
    }))
}

/// `POST /api/account/shown`.
async fn choose(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Json(mut shows): Json<Shows>,
) -> Result<StatusCode, No> {
    shows.hidden.sort_unstable();
    shows.hidden.dedup();
    let long = shows.hidden.iter().any(|id| id.len() > LONGEST_ID);
    if shows.hidden.len() > MOST_HIDDEN || long {
        return Err(No(SpaceRefused::NotFound));
    }
    let mut tx = begin(&state).await?;
    store::choose(&mut tx, &state.tenant.id, me, &shows).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
