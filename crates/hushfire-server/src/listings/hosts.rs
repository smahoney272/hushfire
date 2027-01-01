//! A page for whoever runs a listed game, in the space it's in ([ADR 0137](../../../../docs/adr/0137-pages-for-hosts.md)).
//!
//! Visibility: it's reached from a game, so it's shown to whoever is shown that game. It says what they wrote for this space
//! and the games they list there. Nothing says what they do in another.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::Serialize;
use uuid::Uuid;

use super::protocol::{HostLink, HostView, HostWords, OwnHostWords};
use super::seats::shown;
use super::{Looking, audience_in, store};
use crate::AppState;
use crate::db::TenantTx;
use crate::moderation::store::Tx;
use crate::names::Verdict;
use crate::room::identity::{showable, tidy};
use crate::room::words::{self, ListedSites};
use crate::safety::{Audience, Decision, Person, Policy, Question};
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, allowed, begin};
use crate::spaces::store::space_of;
use crate::spaces::{Permission, Place, SpaceId};
use crate::tenant::TenantId;

/// The longest they can write about themselves, in characters.
const MAX_ABOUT: usize = 500;
/// The most links they can have.
const MOST_LINKS: usize = 3;
/// The longest a link can be, in characters.
const MAX_LINK: usize = 200;
/// How many of their games are shown.
const GAMES: i64 = 10;

/// What someone wrote for a space.
#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    about: String,
    links: Vec<String>,
    hidden: bool,
}

async fn row(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (space, account): (SpaceId, Uuid),
) -> Result<Option<Row>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, about, links, hidden_by IS NOT NULL AS hidden FROM hosts
         WHERE tenant = $1 AND scope = $2 AND account = $3",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(account)
    .fetch_optional(&mut **tx)
    .await
}

/// Whether an address someone wrote works as a link for whoever's looking, where they are.
pub(super) fn opens(
    state: &AppState,
    policy: &Policy,
    (who, audience): (Person, Audience),
    link: &str,
) -> bool {
    let works = |listed| {
        let asked = Question::PostLink { audience, listed };
        policy.decide(who, asked) == Decision::Allow
    };
    !words::links(link, state.rooms.listed_sites(), works).is_empty()
}

/// `GET /api/listings/{listing}/host`: whoever runs a listed game, as someone who's shown it may see them.
pub(super) async fn host(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<Json<HostView>, No> {
    let tenant = &state.tenant.id;
    let gone = No(SpaceRefused::NotFound);
    let mut tx = begin(&state).await?;
    let (listing, place, by) = shown(&state, &mut tx, me, id).await?.ok_or(gone)?;
    let space = space_of(&mut tx, tenant, place).await?.ok_or(gone)?;
    let mut looking = Looking::new(&state, &mut tx, me).await?;
    let mut games = Vec::new();
    for id in store::run_by(&mut tx, tenant, (space, by), GAMES).await? {
        if let Some(row) = store::one(&mut tx, tenant, me, id).await?
            && let Some(view) = looking.shown(&mut tx, row).await?
        {
            games.push(view);
        }
    }
    let wrote = row(&mut tx, tenant, (space, by)).await?;
    let wrote = wrote.filter(|wrote| !wrote.hidden);
    let policy = state.rules.read_in(Place::Space(space)).await?;
    let opens = |link: &str| opens(&state, &policy, (looking.who, listing.audience), link);
    let (about, links) = wrote.map_or_default(|one| (one.about, one.links));
    let links = links.into_iter().map(|url| HostLink {
        opens: opens(&url),
        url,
    });
    Ok(Json(HostView {
        name: listing.by,
        space: listing.space,
        mine: listing.mine,
        trusted: listing.trusted,
        kudos: listing.kudos,
        about,
        links: links.collect(),
        games,
    }))
}

/// `GET /api/spaces/{space}/host`: what someone who runs games in a space wrote about themselves there.
pub(super) async fn own(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
) -> Result<Json<OwnHostWords>, No> {
    let space = SpaceId(space);
    let mut tx = begin(&state).await?;
    allowed(
        &state,
        &mut tx,
        me,
        Place::Space(space),
        Permission::RunGames,
    )
    .await?;
    let wrote = row(&mut tx, &state.tenant.id, (space, me)).await?;
    Ok(Json(wrote.map_or_default(|wrote| OwnHostWords {
        words: HostWords {
            about: wrote.about,
            links: wrote.links,
        },
        hidden: wrote.hidden,
    })))
}

/// `POST /api/spaces/{space}/host`: changes it. New words are shown even if a moderator hid the ones before.
pub(super) async fn write(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(given): Json<HostWords>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let place = Place::Space(SpaceId(space));
    let mut tx = begin(&state).await?;
    allowed(&state, &mut tx, me, place, Permission::RunGames).await?;
    let HostWords { about, links } = fits(&given).ok_or(No(SpaceRefused::BadHostWords))?;
    let policy = state.rules.read_in(place).await?;
    let audience = audience_in(&policy).ok_or(No(SpaceRefused::BadAudience))?;
    for said in links.iter().chain([&about]) {
        if state.names.text(said, policy.name_rules(audience)) != Verdict::Allow {
            return Err(No(SpaceRefused::NameBlocked));
        }
    }
    let before = row(&mut tx, tenant, (SpaceId(space), me)).await?;
    // What a moderator hid isn't shown again by saving it again.
    if before.is_some_and(|was| was.hidden && was.about == about && was.links == links) {
        return Ok(StatusCode::NO_CONTENT);
    }
    sqlx::query(
        "INSERT INTO hosts (tenant, scope, account, about, links) VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (tenant, scope, account) DO UPDATE SET about = $4, links = $5, hidden_by = NULL
         WHERE hosts.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(space)
    .bind(me)
    .bind(about)
    .bind(links)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Whether this is an address that could be opened somewhere, and nothing else.
pub(super) fn is_link(link: &str) -> bool {
    words::links(link, &ListedSites::default(), |_| true) == [link]
        && link.chars().count() <= MAX_LINK
}

/// What someone wrote, tidied, or `None` if it can't be that. A link that couldn't be opened anywhere isn't one.
fn fits(given: &HostWords) -> Option<HostWords> {
    let about = tidy(&given.about);
    let mut links: Vec<String> = Vec::new();
    for link in given.links.iter().map(|link| link.trim()) {
        if link.is_empty() || links.iter().any(|one| one == link) {
            continue;
        }
        if !is_link(link) {
            return None;
        }
        links.push(link.to_owned());
    }
    let told = about.chars().count() <= MAX_ABOUT && (about.is_empty() || showable(&about));
    (told && links.len() <= MOST_LINKS).then_some(HostWords { about, links })
}

/// What a report about a listing keeps of what its host wrote, if they wrote anything that's shown.
pub(super) async fn evidence(
    tx: &mut TenantTx,
    tenant: &TenantId,
    who: (SpaceId, Uuid),
) -> Result<Option<serde_json::Value>, sqlx::Error> {
    let wrote = row(tx, tenant, who).await?;
    let wrote = wrote.filter(|one| !one.hidden && (!one.about.is_empty() || !one.links.is_empty()));
    Ok(
        wrote
            .map(|one| serde_json::json!({ "id": one.id, "about": one.about, "links": one.links })),
    )
}

/// What the host in a case wrote, if it's still shown.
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
        "SELECT id FROM hosts WHERE tenant = $1 AND hidden_by IS NULL AND id::text IN (
             SELECT evidence->'host'->>'id' FROM reports
             WHERE tenant = $1 AND about = 'listing' AND (id = $2 OR part_of = $2))
         LIMIT 1",
    )
    .bind(tenant.as_str())
    .bind(case)
    .fetch_optional(&mut **tx)
    .await
}

/// Hides what the host an action is about wrote.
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
        "UPDATE hosts SET hidden_by = $2 WHERE tenant = $1 AND hidden_by IS NULL AND id::text = (
             SELECT content FROM moderation_actions
             WHERE tenant = $1 AND id = $2 AND kind = 'hide-host')",
    )
    .bind(tenant.as_str())
    .bind(action)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Shows what an action hid again, unless they've written something else since, now that it's been undone.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn show_again(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE hosts SET hidden_by = NULL WHERE tenant = $1 AND hidden_by = $2")
        .bind(tenant.as_str())
        .bind(action)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// What an account wrote about itself in a space, in its own download.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct HostData {
    /// The space.
    pub space: String,
    /// What it wrote.
    pub about: String,
    /// Its links.
    pub links: Vec<String>,
}

/// What an account wrote about itself in each space.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<HostData>, sqlx::Error> {
    sqlx::query_as(
        "SELECT s.name AS space, h.about, h.links FROM hosts AS h
         JOIN scopes AS s ON s.tenant = $1 AND s.id = h.scope
         WHERE h.tenant = $1 AND h.account = $2 ORDER BY s.name, h.id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}
