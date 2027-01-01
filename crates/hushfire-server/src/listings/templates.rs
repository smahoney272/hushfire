//! What someone says in a game they list, kept to say again or shared in a space
//! ([ADR 0140](../../../../docs/adr/0140-listing-templates.md)).
//!
//! Visibility: someone's own are shown only to them. One that's shared is shown to whoever runs games in that space or its
//! groups, with what whoever shared it is called there, and to nobody else. One that's published is shown to whoever runs games
//! anywhere here ([ADR 0144](../../../../docs/adr/0144-publishing-templates.md)), and they aren't told whose it is.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::{Json, Router, routing::get, routing::post};
use serde::Serialize;
use uuid::Uuid;

use super::protocol::{KeepingTemplate, Keeps, Listing, Saying, Template, Templates};
use super::{is_playable, may_say, may_write, words_of};
use crate::AppState;
use crate::db;
use crate::moderation::audit::{NewEntry, log};
use crate::moderation::form::{self, Refused, ReportMade, ThingReport, may_report, refuse};
use crate::moderation::store::{NewReport, Tx, announce, file_report};
use crate::moderation::{About, Audited, Someone};
use crate::room::protocol::ReportRefused;
use crate::safety::{Audience, Policy};
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, allowed, begin, check_place_name, unavailable};
use crate::spaces::store::{access, entry, space_of};
use crate::spaces::{GroupId, Permission, Place, SpaceId};
use crate::tenant::TenantId;

/// The most someone can keep for themself.
const MOST_KEPT: i64 = 20;
/// The most a space can share.
const MOST_SHARED: i64 = 50;
/// The most of those published that are shown, the last first.
const SHOWN: i64 = 50;

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/spaces/{space}/templates",
            get(in_space).post(keep_in_space),
        )
        .route(
            "/api/groups/{group}/templates",
            get(in_group).post(keep_in_group),
        )
        .route("/api/templates/{template}/remove", post(remove))
        .route("/api/templates/{template}/report", post(report))
}

/// `GET /api/spaces/{space}/templates`: what someone who runs games there can start a listing from.
async fn in_space(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
) -> Result<Json<Templates>, No> {
    list(&state, me, Place::Space(SpaceId(space))).await
}

/// `GET /api/groups/{group}/templates`: the same for a group, with those shared in its space.
async fn in_group(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(group): Path<Uuid>,
) -> Result<Json<Templates>, No> {
    list(&state, me, Place::Group(GroupId(group))).await
}

#[expect(clippy::struct_excessive_bools, reason = "each is a column of its own")]
#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    name: String,
    says: sqlx::types::Json<Saying>,
    weeks: Option<i16>,
    shared: bool,
    everyone: bool,
    hidden: bool,
    mine: bool,
    by: Option<String>,
}

async fn list(state: &AppState, me: Uuid, place: Place) -> Result<Json<Templates>, No> {
    let tenant = &state.tenant.id;
    let mut tx = begin(state).await?;
    allowed(state, &mut tx, me, place, Permission::RunGames).await?;
    let space = space_of(&mut tx, tenant, place).await?;
    let space = space.ok_or(No(SpaceRefused::NotFound))?;
    // Those who only run a group's games may have no say in its space.
    let theirs = access(&mut tx, tenant, me, Place::Space(space)).await?;
    let moderates = theirs.is_some_and(|theirs| theirs.may(Permission::Moderate));
    let mut rows: Vec<Row> = sqlx::query_as(
        "SELECT t.id, t.name, t.says, t.weeks, t.scope IS NOT NULL AS shared, t.everyone,
                t.hidden_by IS NOT NULL AS hidden, t.account = $2 AS mine, m.name AS by
         FROM listing_templates AS t
         LEFT JOIN scope_members AS m ON m.tenant = $1 AND m.scope = t.scope AND m.account = t.account
         WHERE t.tenant = $1 AND NOT t.everyone AND (t.scope = $3 OR (t.scope IS NULL AND t.account = $2))
         ORDER BY shared, lower(t.name), t.name, t.id",
    )
    .bind(tenant.as_str())
    .bind(me)
    .bind(space.0)
    .fetch_all(&mut *tx)
    .await?;
    let publishes = state.packs.publishes_setups();
    let games = games_in(state, place, space).await?;
    let for_all: Vec<Row> = sqlx::query_as(
        "SELECT id, name, says, weeks, false AS shared, everyone, hidden_by IS NOT NULL AS hidden,
                account = $2 AS mine, NULL AS by
         FROM listing_templates
         WHERE tenant = $1 AND everyone
           AND (account = $2 OR ($3 AND hidden_by IS NULL AND says ->> 'game' = ANY($4)))
         ORDER BY kept_at DESC, id LIMIT $5",
    )
    .bind(tenant.as_str())
    .bind(me)
    .bind(publishes)
    .bind(games)
    .bind(SHOWN)
    .fetch_all(&mut *tx)
    .await?;
    rows.extend(for_all);
    let templates = rows.into_iter().map(|row| Template {
        id: row.id,
        name: row.name,
        says: row.says.0,
        weeks: row.weeks.and_then(|weeks| u8::try_from(weeks).ok()),
        keeps: match (row.everyone, row.shared) {
            (true, _) => Keeps::Everyone,
            (false, true) => Keeps::Space,
            (false, false) => Keeps::Mine,
        },
        by: row.by,
        mine: row.mine,
        removes: row.mine || (row.shared && moderates),
        hidden: row.hidden,
    });
    Ok(Json(Templates {
        publishes,
        templates: templates.collect(),
    }))
}

/// The games that can be listed in a place.
async fn games_in(state: &AppState, place: Place, space: SpaceId) -> Result<Vec<String>, No> {
    let policy = state.rules.read_in(place).await?;
    let Some(audience) = super::audience_in(&policy) else {
        return Ok(Vec::new());
    };
    let mut games = Vec::new();
    for game in state
        .games
        .offered_in(Some(space))
        .await
        .map_err(unavailable)?
    {
        if is_playable(state, Some(space), audience, &game).await? {
            games.push(game);
        }
    }
    Ok(games)
}

/// `POST /api/spaces/{space}/templates`.
async fn keep_in_space(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(given): Json<KeepingTemplate>,
) -> Result<StatusCode, No> {
    keep(&state, me, Place::Space(SpaceId(space)), given).await
}

/// `POST /api/groups/{group}/templates`.
async fn keep_in_group(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(group): Path<Uuid>,
    Json(given): Json<KeepingTemplate>,
) -> Result<StatusCode, No> {
    keep(&state, me, Place::Group(GroupId(group)), given).await
}

/// Keeps what someone could list in a place now, in place of their own there with the same name. Sharing one takes running
/// the space's games.
async fn keep(
    state: &AppState,
    me: Uuid,
    place: Place,
    given: KeepingTemplate,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let mut tx = begin(state).await?;
    if given.weeks.is_some_and(|weeks| !(1..=4).contains(&weeks)) {
        return Err(No(SpaceRefused::BadListing));
    }
    let listing = Listing {
        starts_at: db::now(&mut tx).await? + 60 * 60,
        says: given.says,
        address: None,
        repeats: None,
        later: false,
        template: None,
    };
    let (mut says, _) = may_say(state, &mut tx, me, place, &listing).await?;
    let mut policy = state.rules.read_in(place).await?;
    let mut audience = super::audience_in(&policy).ok_or(No(SpaceRefused::BadAudience))?;
    let everyone = given.keeps == Keeps::Everyone;
    if everyone {
        if !state.packs.publishes_setups() {
            return Err(No(SpaceRefused::NotAllowed));
        }
        // Someone else's game could be anywhere, and for anyone.
        says.area = None;
        says.cost = None;
        says.stream = None;
        if !is_playable(state, None, audience, &says.game).await? {
            return Err(No(SpaceRefused::BadListing));
        }
        policy = Policy::clone(&*state.rules.read().await.map_err(unavailable)?);
        audience = Audience::Mixed;
        says.title = check_place_name(state, &mut tx, &policy, audience, &says.title).await?;
        may_write(state, &policy, audience, words_of(&says))?;
    }
    let name = check_place_name(state, &mut tx, &policy, audience, &given.name).await?;
    let scope = if given.keeps == Keeps::Space {
        let space = space_of(&mut tx, tenant, place).await?;
        let space = space.ok_or(No(SpaceRefused::NotFound))?;
        // It locks the space, so two at once can't both be the last.
        allowed(
            state,
            &mut tx,
            me,
            Place::Space(space),
            Permission::RunGames,
        )
        .await?;
        Some(space.0)
    } else {
        None
    };
    // An account's own row is locked for the same reason.
    sqlx::query("SELECT 1 FROM accounts WHERE tenant = $1 AND id = $2 FOR UPDATE")
        .bind(tenant.as_str())
        .bind(me)
        .execute(&mut *tx)
        .await?;
    let others: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM listing_templates
         WHERE tenant = $1 AND scope IS NOT DISTINCT FROM $3 AND ($3 IS NOT NULL OR account = $2) AND everyone = $5
           AND (account, name) <> ($2, $4)",
    )
    .bind(tenant.as_str())
    .bind(me)
    .bind(scope)
    .bind(&name)
    .bind(everyone)
    .fetch_one(&mut *tx)
    .await?;
    if others >= scope.map_or(MOST_KEPT, |_| MOST_SHARED) {
        return Err(No(SpaceRefused::TooManyTemplates));
    }
    let done = sqlx::query(
        "INSERT INTO listing_templates (tenant, account, scope, name, says, weeks, everyone)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (tenant, account, scope, everyone, name)
         DO UPDATE SET says = excluded.says, weeks = excluded.weeks, kept_at = now()
         WHERE listing_templates.tenant = $1 AND listing_templates.hidden_by IS NULL",
    )
    .bind(tenant.as_str())
    .bind(me)
    .bind(scope)
    .bind(&name)
    .bind(sqlx::types::Json(&says))
    .bind(given.weeks.map(i16::from))
    .bind(everyone)
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() == 0 {
        // A moderator hid the one it would take the place of.
        return Err(No(SpaceRefused::NameBlocked));
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/templates/{template}/remove`: deletes one, for whoever kept it or a moderator of the space it's shared in.
async fn remove(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let gone = No(SpaceRefused::NotFound);
    let mut tx = begin(&state).await?;
    let found: Option<(Uuid, Option<Uuid>, String)> = sqlx::query_as(
        "SELECT account, scope, name FROM listing_templates WHERE tenant = $1 AND id = $2",
    )
    .bind(tenant.as_str())
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let (by, scope, name) = found.ok_or(gone)?;
    if by != me {
        let place = Place::Space(SpaceId(scope.ok_or(gone)?));
        let theirs = access(&mut tx, tenant, me, place).await?.ok_or(gone)?;
        if !theirs.may(Permission::Moderate) {
            return Err(gone);
        }
        let role = theirs.acted_as(Permission::Moderate);
        let entry = NewEntry {
            thing: Some(name),
            ..entry(place, me, role, Audited::TemplateRemoved, Some(by))
        };
        log(&mut tx, tenant, &entry).await?;
    }
    sqlx::query("DELETE FROM listing_templates WHERE tenant = $1 AND id = $2")
        .bind(tenant.as_str())
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What a report about one that's published names it as.
fn thing(id: Uuid) -> String {
    format!("template:{id}")
}

/// `POST /api/templates/{template}/report`: reports one that's published to the instance's team. Whoever published it isn't
/// told.
///
/// # Errors
///
/// Refuses one that says too much, a template that isn't published or is their own, and an account that has made too many
/// reports today.
async fn report(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
    Json(given): Json<ThingReport>,
) -> Result<(StatusCode, Json<ReportMade>), Refused> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant)
        .await
        .map_err(form::unavailable)?;
    let words = may_report(&mut tx, tenant, me, &given.words).await?;
    let found: Option<(Uuid, String, sqlx::types::Json<Saying>)> = sqlx::query_as(
        "SELECT account, name, says FROM listing_templates
         WHERE tenant = $1 AND id = $2 AND everyone AND hidden_by IS NULL AND account <> $3",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(me)
    .fetch_optional(&mut *tx)
    .await
    .map_err(form::unavailable)?;
    let (account, name, says) = found.ok_or_else(|| refuse(ReportRefused::NotHere))?;
    let report = NewReport {
        place: None,
        room: None,
        reporter: Some(Someone::Account(me)),
        about: About::Pack(thing(id)),
        subject: Some(Someone::Account(account)),
        photo: None,
        category: given.category,
        words,
        evidence: serde_json::json!({ "version": 1, "template": { "name": name, "says": says } }),
    };
    let made = file_report(&mut tx, tenant, &report).await;
    let made = made.map_err(form::unavailable)?;
    tx.commit().await.map_err(form::unavailable)?;
    announce(made, report.category);
    Ok((StatusCode::CREATED, Json(ReportMade { report: made })))
}

/// The published template a case is about, if it's still shown.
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
        "SELECT id FROM listing_templates
         WHERE tenant = $1 AND everyone AND hidden_by IS NULL AND 'template:' || id::text IN (
             SELECT about_id FROM reports
             WHERE tenant = $1 AND about = 'pack' AND (id = $2 OR part_of = $2))
         LIMIT 1",
    )
    .bind(tenant.as_str())
    .bind(case)
    .fetch_optional(&mut **tx)
    .await
}

/// Hides the published template an action is about, if it's about one, from everyone else.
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
        "UPDATE listing_templates SET hidden_by = $2
         WHERE tenant = $1 AND everyone AND hidden_by IS NULL AND id::text = (
             SELECT content FROM moderation_actions
             WHERE tenant = $1 AND id = $2 AND kind = 'hide-setup')",
    )
    .bind(tenant.as_str())
    .bind(action)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Shows what an action hid again, now that it's been undone.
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
        "UPDATE listing_templates SET hidden_by = NULL WHERE tenant = $1 AND hidden_by = $2",
    )
    .bind(tenant.as_str())
    .bind(action)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// What someone kept to list again, as their own copy of their details has it.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct TemplateData {
    /// What they call it.
    pub name: String,
    /// The space it's shared in, if it is.
    pub space: Option<String>,
    /// Whether it's published for everyone.
    pub published: bool,
    /// What a listing made from it says.
    pub says: sqlx::types::Json<Saying>,
}

/// Those an account kept or shared.
pub(crate) async fn of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<TemplateData>, sqlx::Error> {
    sqlx::query_as(
        "SELECT t.name, s.name AS space, t.everyone AS published, t.says FROM listing_templates AS t
         LEFT JOIN scopes AS s ON s.tenant = $1 AND s.id = t.scope
         WHERE t.tenant = $1 AND t.account = $2 ORDER BY t.kept_at, t.id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}
