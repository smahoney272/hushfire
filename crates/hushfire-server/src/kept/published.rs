//! Setups published for everyone on the instance ([ADR 0142](../../../../docs/adr/0142-publishing-setups.md)).
//!
//! Visibility: anyone signed in is shown them, but those of games made for adults only if they're one. Nobody is told who
//! published one, except that they did it themself.

use std::collections::BTreeSet;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Json, Router, middleware, routing::get, routing::post};
use hushfire_board::SetupChanges;
use hushfire_board::board::changed_limits;
use hushfire_board::catalog::Entry;
use sqlx::types::Json as Stored;
use uuid::Uuid;

use super::fits;
use super::plays::{self, Liked, key};
use super::protocol::{
    KeptSetup, Players, PublishRefusal, PublishRefused, PublishedSetup, PublishedSetups,
};
use super::store::{Row, modifiers};
use crate::account::session;
use crate::db;
use crate::moderation::form::{Refused, ReportMade, ThingReport, may_report, refuse, unavailable};
use crate::moderation::store::{NewReport, Tx, announce, file_report};
use crate::moderation::{About, Someone};
use crate::room::protocol::ReportRefused;
use crate::safety::{AgeBand, Audience};
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, begin, check_place_name, unavailable as cant};
use crate::tenant::TenantId;
use crate::{AppState, friends};

/// The most an account can have published at once.
const MOST: i64 = 20;
/// The most it can publish in a day.
const MOST_A_DAY: i64 = 5;
/// The most that are shown, the last published first.
const SHOWN: i64 = 500;

/// The routes, if people have accounts here.
pub(crate) fn routes(state: &AppState) -> Router<AppState> {
    if !state.tenant.settings.accounts.on() {
        return Router::new();
    }
    Router::new()
        .route("/api/setups", get(all).post(publish))
        .route("/api/setups/like", post(plays::like))
        .route("/api/setups/{setup}/remove", post(remove))
        .route("/api/setups/{setup}/report", post(report))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            session::same_origin,
        ))
}

/// Why one wasn't published or removed, and its status.
pub(super) struct Cant(pub(super) PublishRefused);

impl From<No> for Cant {
    fn from(No(why): No) -> Self {
        Self(match why {
            SpaceRefused::SignedOut => PublishRefused::SignedOut,
            SpaceRefused::BadName => PublishRefused::BadSetup,
            SpaceRefused::NameBlocked | SpaceRefused::Impersonates => PublishRefused::NameBlocked,
            _ => PublishRefused::Unavailable,
        })
    }
}

impl From<sqlx::Error> for Cant {
    fn from(error: sqlx::Error) -> Self {
        No::from(error).into()
    }
}

impl IntoResponse for Cant {
    fn into_response(self) -> Response {
        let status = match self.0 {
            PublishRefused::SignedOut => StatusCode::UNAUTHORIZED,
            PublishRefused::NotFound => StatusCode::NOT_FOUND,
            PublishRefused::NotHere => StatusCode::FORBIDDEN,
            PublishRefused::BadSetup | PublishRefused::NameBlocked => StatusCode::BAD_REQUEST,
            PublishRefused::ThereAlready | PublishRefused::TooMany => StatusCode::CONFLICT,
            PublishRefused::TooManyToday => StatusCode::TOO_MANY_REQUESTS,
            PublishRefused::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        };
        (status, Json(PublishRefusal { reason: self.0 })).into_response()
    }
}

/// One that's published.
#[derive(sqlx::FromRow)]
struct Published {
    /// Nothing if a game comes with it.
    id: Option<Uuid>,
    mine: bool,
    hidden: bool,
    at: i64,
    played: String,
    #[sqlx(flatten)]
    row: Row,
}

/// How many can play a game with these changes, or nothing if it can't be played like that.
fn players(game: &Entry, setup: &KeptSetup) -> Option<Players> {
    if !game.takes(&setup.modifiers) {
        return None;
    }
    let limits = changed_limits(game, &setup.changes).ok()?;
    Some(Players {
        least: limits.least,
        most: limits.most,
    })
}

/// `GET /api/setups`: the setups everyone's games come with, and those people have published.
async fn all(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
) -> Result<Json<PublishedSetups>, Cant> {
    let tenant = &state.tenant.id;
    let offered = state.games.offered().await.map_err(cant)?;
    let catalog = state.packs.catalog_in(None).await.map_err(cant)?;
    let mut tx = begin(&state).await?;
    let who = friends::person(&mut tx, tenant, me).await?;
    let who = who.ok_or(Cant(PublishRefused::SignedOut))?;
    let audience = match who.age.band {
        AgeBand::Adult => Audience::AdultsOnly,
        _ => Audience::Mixed,
    };
    let rows: Vec<Published> = sqlx::query_as(
        "SELECT id, account IS NOT DISTINCT FROM $2 AS mine, hidden_by IS NOT NULL AS hidden,
                extract(epoch FROM made_at)::bigint AS at, played, name, game, modifiers, changes
         FROM published_setups WHERE tenant = $1 AND (hidden_by IS NULL OR account = $2)
         ORDER BY made_at DESC, id LIMIT $3",
    )
    .bind(tenant.as_str())
    .bind(me)
    .bind(SHOWN)
    .fetch_all(&mut *tx)
    .await?;
    let shipped: Vec<Published> = offered.iter().filter_map(|id| as_it_comes(id)).collect();
    let keys: Vec<String> = shipped
        .iter()
        .chain(&rows)
        .map(|row| row.played.clone())
        .collect();
    let liked = plays::of(&mut tx, tenant, me, &keys).await?;
    let publishes = state.packs.publishes_setups();
    let playable = |id: &str| {
        let game = catalog.find(id).filter(|_| offered.iter().any(|g| g == id));
        game.filter(|game| audience.suits(game.pack().rating))
    };
    let shown = rows.into_iter().filter(|row| row.mine || publishes);
    let setups = shipped.into_iter().chain(shown).filter_map(|row| {
        let liked = liked.get(&row.played).copied().unwrap_or_default();
        view(playable(&row.row.game), row, liked)
    });
    Ok(Json(PublishedSetups {
        publishes,
        setups: setups.collect(),
    }))
}

/// A game as it comes, which nobody published.
fn as_it_comes(game: &str) -> Option<Published> {
    let row = Row {
        name: String::new(),
        game: game.to_owned(),
        modifiers: Vec::new(),
        changes: Stored(SetupChanges::default()),
    };
    Some(Published {
        id: None,
        mine: false,
        hidden: false,
        at: 0,
        played: key(game, &BTreeSet::new(), &row.changes.0)?,
        row,
    })
}

/// One as it's shown, unless it can't be played now. Whoever published it can still take it out.
fn view(game: Option<&Entry>, row: Published, liked: Liked) -> Option<PublishedSetup> {
    let setup = KeptSetup::from(row.row);
    let players = game.and_then(|game| players(game, &setup));
    if players.is_none() && !row.mine {
        return None;
    }
    let asks = game.map_or_default(|game| game.asks(&setup.changes));
    Some(PublishedSetup {
        id: row.id,
        key: row.played,
        players,
        roles: asks.roles,
        complex: asks.complex,
        mine: row.mine,
        hidden: row.hidden,
        at: row.at,
        plays: liked.times.unsigned_abs(),
        likes: u32::try_from(liked.likes).unwrap_or(u32::MAX),
        played: liked.mine.is_some(),
        liked: liked.mine.unwrap_or_default(),
        setup,
    })
}

/// `POST /api/setups`: publishes one for everyone. It has to change something, and be one that can be played here.
async fn publish(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Json(given): Json<KeptSetup>,
) -> Result<StatusCode, Cant> {
    let tenant = &state.tenant.id;
    let bad = || Cant(PublishRefused::BadSetup);
    if !state.packs.publishes_setups() {
        return Err(Cant(PublishRefused::NotHere));
    }
    let mut setup = fits(given).ok_or_else(bad)?;
    let offered = state.games.offered().await.map_err(cant)?;
    let catalog = state.packs.catalog_in(None).await.map_err(cant)?;
    let game = catalog.find(&setup.game);
    let game = game.filter(|game| offered.iter().any(|id| id == game.id()));
    game.and_then(|game| players(game, &setup))
        .ok_or_else(bad)?;
    if setup.modifiers.is_empty() && setup.changes.is_empty() {
        return Err(Cant(PublishRefused::ThereAlready));
    }
    let played = key(&setup.game, &setup.modifiers, &setup.changes).ok_or_else(bad)?;
    let policy = state.rules.read().await.map_err(cant)?;
    let mut tx = begin(&state).await?;
    // Anyone could read its name, so it's checked as it is where minors are.
    setup.name = check_place_name(&state, &mut tx, &policy, Audience::Mixed, &setup.name).await?;
    // Two at once would each count the others.
    sqlx::query("SELECT 1 FROM accounts WHERE tenant = $1 AND id = $2 FOR UPDATE")
        .bind(tenant.as_str())
        .bind(me)
        .execute(&mut *tx)
        .await?;
    let (all, today): (i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE made_at > now() - interval '1 day')
         FROM published_setups WHERE tenant = $1 AND account = $2",
    )
    .bind(tenant.as_str())
    .bind(me)
    .fetch_one(&mut *tx)
    .await?;
    if all >= MOST {
        return Err(Cant(PublishRefused::TooMany));
    }
    if today >= MOST_A_DAY {
        return Err(Cant(PublishRefused::TooManyToday));
    }
    let done = sqlx::query(
        "INSERT INTO published_setups (tenant, account, name, game, modifiers, changes, played)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (tenant, played) WHERE hidden_by IS NULL DO NOTHING",
    )
    .bind(tenant.as_str())
    .bind(me)
    .bind(&setup.name)
    .bind(&setup.game)
    .bind(modifiers(&setup))
    .bind(Stored(&setup.changes))
    .bind(played)
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() == 0 {
        return Err(Cant(PublishRefused::ThereAlready));
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/setups/{setup}/remove`: takes out one of their own. What others copied from it stays theirs.
async fn remove(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, Cant> {
    let mut tx = begin(&state).await?;
    let tenant = &state.tenant.id;
    let gone: Option<String> = sqlx::query_scalar(
        "DELETE FROM published_setups WHERE tenant = $1 AND id = $2 AND account = $3 AND hidden_by IS NULL
         RETURNING played",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(me)
    .fetch_optional(&mut *tx)
    .await?;
    let key = gone.ok_or(Cant(PublishRefused::NotFound))?;
    plays::forget(&mut tx, tenant, &key).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What a report about one names it as. A pack's is its fingerprint, which never looks like this.
fn thing(id: Uuid) -> String {
    format!("setup:{id}")
}

/// `POST /api/setups/{setup}/report`: reports one to the instance's team. Whoever published it isn't told.
///
/// # Errors
///
/// Refuses one that says too much, a setup that isn't there or is their own, and an account that has made too many reports
/// today.
async fn report(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
    Json(given): Json<ThingReport>,
) -> Result<(StatusCode, Json<ReportMade>), Refused> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let words = may_report(&mut tx, tenant, me, &given.words).await?;
    let found: Option<(Option<Uuid>, String, String)> = sqlx::query_as(
        "SELECT account, name, game FROM published_setups
         WHERE tenant = $1 AND id = $2 AND hidden_by IS NULL AND account IS DISTINCT FROM $3",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(me)
    .fetch_optional(&mut *tx)
    .await
    .map_err(unavailable)?;
    let (account, name, game) = found.ok_or_else(|| refuse(ReportRefused::NotHere))?;
    let report = NewReport {
        place: None,
        room: None,
        reporter: Some(Someone::Account(me)),
        about: About::Pack(thing(id)),
        subject: account.map(Someone::Account),
        photo: None,
        category: given.category,
        words,
        evidence: serde_json::json!({ "version": 1, "setup": { "name": name, "game": game } }),
    };
    let made = file_report(&mut tx, tenant, &report).await;
    let made = made.map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    announce(made, report.category);
    Ok((StatusCode::CREATED, Json(ReportMade { report: made })))
}

/// The published setup a case is about, if it's still shown.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn to_hide(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    case: Uuid,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT id FROM published_setups
         WHERE tenant = $1 AND hidden_by IS NULL AND 'setup:' || id::text IN (
             SELECT about_id FROM reports
             WHERE tenant = $1 AND about = 'pack' AND (id = $2 OR part_of = $2))
         LIMIT 1",
    )
    .bind(tenant.as_str())
    .bind(case)
    .fetch_optional(&mut **tx)
    .await
}

/// Hides the published setup an action is about from everyone else.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn hide(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE published_setups SET hidden_by = $2
         WHERE tenant = $1 AND hidden_by IS NULL AND id::text = (
             SELECT content FROM moderation_actions
             WHERE tenant = $1 AND id = $2 AND kind = 'hide-setup')",
    )
    .bind(tenant.as_str())
    .bind(action)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Shows what an action hid again, now that it's been undone. If someone has published the same setup since, that one stays
/// and this one goes.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn show_again(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM published_setups AS p WHERE p.tenant = $1 AND p.hidden_by = $2 AND EXISTS (
             SELECT 1 FROM published_setups AS o
             WHERE o.tenant = $1 AND o.played = p.played AND o.hidden_by IS NULL)",
    )
    .bind(tenant.as_str())
    .bind(action)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE published_setups SET hidden_by = NULL WHERE tenant = $1 AND hidden_by = $2",
    )
    .bind(tenant.as_str())
    .bind(action)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
