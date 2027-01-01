//! Listed games that repeat ([ADR 0138](../../../../docs/adr/0138-games-that-repeat.md)).
//!
//! Visibility: each session is a listing like any other, which also says how often it's played. The rest of a series, such
//! as why its next session couldn't be listed, is only for whoever runs it.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use super::protocol::{Listing, Regular, Repeats, Saying, SeriesView};
use super::seats::regulars;
use super::{DAYS_AHEAD, make_in, may_say};
use crate::AppState;
use crate::db::TenantTx;
use crate::moderation::store::Tx;
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, begin};
use crate::spaces::{GroupId, Place, SpaceId};
use crate::tenant::TenantId;

/// The most series an account can have.
const MOST_SERIES: i64 = 10;

/// Starts a series with a listing that was just made.
pub(super) async fn start(
    tx: &mut TenantTx,
    tenant: &TenantId,
    listing: Uuid,
    repeats: &Repeats,
) -> Result<(), No> {
    if !(1..=4).contains(&repeats.weeks) {
        return Err(No(SpaceRefused::BadListing));
    }
    // Whoever made the listing has their account's row locked by now, so two at once can't both be the last.
    let made: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO game_series (tenant, scope, made_by, weeks, starts, zone, says, address, template)
         SELECT $1, l.scope, l.made_by, $3, l.starts_at AT TIME ZONE z.name, z.name, l.says, l.address, l.template
         FROM listings AS l
         CROSS JOIN (SELECT coalesce((SELECT name FROM pg_timezone_names WHERE name = $4), 'UTC') AS name) AS z
         WHERE l.tenant = $1 AND l.id = $2
           AND (SELECT count(*) FROM game_series AS q WHERE q.tenant = $1 AND q.made_by = l.made_by) < $5
         RETURNING id",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .bind(i16::from(repeats.weeks))
    .bind(&repeats.zone)
    .bind(MOST_SERIES)
    .fetch_optional(&mut **tx)
    .await?;
    let made = made.ok_or(No(SpaceRefused::TooManyListings))?;
    belongs(tx, tenant, listing, made).await?;
    Ok(())
}

/// Notes that a listing is one of a series.
async fn belongs(
    tx: &mut TenantTx,
    tenant: &TenantId,
    listing: Uuid,
    series: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE listings SET series = $3 WHERE tenant = $1 AND id = $2")
        .bind(tenant.as_str())
        .bind(listing)
        .bind(series)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Has the sessions after a listing say what it says now. If it has just been moved, they're counted from it too, unless
/// a later one is listed already.
pub(super) async fn follow(
    tx: &mut TenantTx,
    tenant: &TenantId,
    listing: Uuid,
    moved: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE game_series AS q
         SET says = l.says, address = l.address, tried_at = NULL,
             starts = CASE WHEN move.on THEN l.starts_at AT TIME ZONE q.zone ELSE q.starts END,
             session = CASE WHEN move.on THEN 0 ELSE q.session END
         FROM listings AS l
         CROSS JOIN LATERAL (
             SELECT $3 AND NOT EXISTS (
                 SELECT 1 FROM listings AS o
                 WHERE o.tenant = $1 AND o.series = l.series AND o.made_at > l.made_at) AS on
         ) AS move
         WHERE q.tenant = $1 AND l.tenant = $1 AND l.id = $2 AND q.id = l.series",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .bind(moved)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Ends the series a listing is one of, if any, and leaves the listing.
pub(super) async fn end_of(
    tx: &mut TenantTx,
    tenant: &TenantId,
    listing: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM game_series WHERE tenant = $1 AND id = (
             SELECT series FROM listings WHERE tenant = $1 AND id = $2)",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Ends every series in a space and its groups.
pub(super) async fn end_all(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM game_series AS q USING scopes AS p
         WHERE q.tenant = $1 AND p.tenant = $1 AND p.id = q.scope AND coalesce(p.parent, p.id) = $2",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Lists no more of the series a listing is one of, now that an action hid it.
pub(super) async fn hide(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    listing: Uuid,
    action: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE game_series SET hidden_by = $3 WHERE tenant = $1 AND hidden_by IS NULL AND id = (
             SELECT series FROM listings WHERE tenant = $1 AND id = $2)",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .bind(action)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Lists its next sessions again, now that the action's been undone.
pub(super) async fn show_again(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE game_series SET hidden_by = NULL WHERE tenant = $1 AND hidden_by = $2")
        .bind(tenant.as_str())
        .bind(action)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Lists the next session of each series that needs one: once the last one's time has come, or it has been called off. One
/// that couldn't be listed is tried again each hour, and its series goes after a month of that.
pub(super) async fn list_next(state: &AppState) -> Result<(), No> {
    let tenant = &state.tenant.id;
    let mut tx = begin(state).await?;
    sqlx::query(
        "DELETE FROM game_series WHERE tenant = $1 AND stuck_since < now() - interval '30 days'",
    )
    .bind(tenant.as_str())
    .execute(&mut *tx)
    .await?;
    let due: Vec<Uuid> = sqlx::query_scalar(
        "SELECT q.id FROM game_series AS q
         WHERE q.tenant = $1 AND q.hidden_by IS NULL
           AND (q.tried_at IS NULL OR q.tried_at < now() - interval '1 hour')
           AND ((q.starts + q.session * q.weeks * interval '7 days') AT TIME ZONE q.zone <= now()
                OR NOT EXISTS (SELECT 1 FROM listings AS l
                               WHERE l.tenant = $1 AND l.series = q.id AND l.starts_at > now()))
         ORDER BY q.id LIMIT 50",
    )
    .bind(tenant.as_str())
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    for id in due {
        // Each by itself, so that one that can't be listed doesn't stop the others.
        let mut tx = begin(state).await?;
        if let Some(next) = next(&mut tx, tenant, id).await? {
            let session = next.session;
            let stuck = match list(state, &mut tx, id, next).await {
                Ok(()) => None,
                Err(No(SpaceRefused::Unavailable)) => return Err(No(SpaceRefused::Unavailable)),
                Err(No(why)) => Some(why),
            };
            note(&mut tx, tenant, (id, session), stuck).await?;
        }
        tx.commit().await?;
    }
    Ok(())
}

/// The next session of a series.
#[derive(sqlx::FromRow)]
struct Next {
    scope: Uuid,
    /// Whether that's a group.
    group: bool,
    made_by: Uuid,
    session: i32,
    starts_at: i64,
    says: sqlx::types::Json<Saying>,
    address: Option<String>,
    template: Option<Uuid>,
}

/// The first session after the last one listed that's still to come, unless it's too far ahead to list yet.
async fn next(tx: &mut TenantTx, tenant: &TenantId, id: Uuid) -> Result<Option<Next>, sqlx::Error> {
    sqlx::query_as(
        "SELECT q.scope, p.kind = 'group' AS group, q.made_by, n.session, extract(epoch FROM at.at)::bigint AS starts_at,
                q.says, q.address, q.template
         FROM game_series AS q
         JOIN scopes AS p ON p.tenant = $1 AND p.id = q.scope
         CROSS JOIN LATERAL (
             SELECT greatest(q.session + 1, floor(extract(epoch FROM (now() AT TIME ZONE q.zone) - q.starts)
                                                  / (q.weeks * 604800))::int) AS from) AS f
         CROSS JOIN LATERAL generate_series(f.from, f.from + 2) AS n(session)
         CROSS JOIN LATERAL (
             SELECT (q.starts + n.session * q.weeks * interval '7 days') AT TIME ZONE q.zone AS at) AS at
         WHERE q.tenant = $1 AND q.id = $2 AND at.at BETWEEN now() + interval '1 minute' AND now() + make_interval(days => $3)
         ORDER BY n.session LIMIT 1
         FOR UPDATE OF q",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(i32::try_from(DAYS_AHEAD).unwrap_or(i32::MAX))
    .fetch_optional(&mut **tx)
    .await
}

/// Lists it, if whoever runs the series could list it themselves now.
async fn list(state: &AppState, tx: &mut TenantTx, series: Uuid, next: Next) -> Result<(), No> {
    let place = if next.group {
        Place::Group(GroupId(next.scope))
    } else {
        Place::Space(SpaceId(next.scope))
    };
    let listing = Listing {
        starts_at: next.starts_at,
        says: next.says.0,
        address: next.address,
        repeats: None,
        later: false,
        template: next.template,
    };
    let said = may_say(state, tx, next.made_by, place, &listing).await?;
    let made = make_in(
        state,
        tx,
        (place, next.made_by),
        (next.starts_at, next.template),
        said,
    )
    .await?;
    belongs(tx, &state.tenant.id, made, series).await?;
    regulars::keep_seats(state, tx, made).await
}

/// Notes that a session was listed, or why it couldn't be.
async fn note(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (series, session): (Uuid, i32),
    stuck: Option<SpaceRefused>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE game_series
         SET session = CASE WHEN $4::jsonb IS NULL THEN $3 ELSE session END, stuck = $4,
             stuck_since = CASE WHEN $4 IS NOT NULL THEN coalesce(stuck_since, now()) END,
             tried_at = CASE WHEN $4 IS NOT NULL THEN now() END
         WHERE tenant = $1 AND id = $2",
    )
    .bind(tenant.as_str())
    .bind(series)
    .bind(session)
    .bind(stuck.map(sqlx::types::Json))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// A series, as it's kept.
#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    title: String,
    language: String,
    space: String,
    weeks: i16,
    listings: Vec<Uuid>,
    next: Option<i64>,
    regulars: sqlx::types::Json<Vec<Regular>>,
    stuck: Option<sqlx::types::Json<SpaceRefused>>,
    hidden: bool,
}

/// `GET /api/series`: the games someone runs that repeat.
pub(super) async fn own(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
) -> Result<Json<Vec<SeriesView>>, No> {
    let mut tx = begin(&state).await?;
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT q.id, q.says->>'title' AS title, q.says->>'language' AS language, s.name AS space, q.weeks,
                q.stuck, q.hidden_by IS NOT NULL AS hidden, up.listings, up.next,
                (SELECT coalesce(jsonb_agg(jsonb_build_object('id', r.id, 'called', r.called) ORDER BY r.since, r.id), '[]')
                 FROM regulars AS r WHERE r.tenant = $1 AND r.series = q.id) AS regulars
         FROM game_series AS q
         JOIN scopes AS p ON p.tenant = $1 AND p.id = q.scope
         JOIN scopes AS s ON s.tenant = $1 AND s.id = coalesce(p.parent, p.id)
         CROSS JOIN LATERAL (
             SELECT coalesce(array_agg(l.id ORDER BY l.starts_at, l.id), '{}') AS listings,
                    extract(epoch FROM min(l.starts_at))::bigint AS next
             FROM listings AS l
             WHERE l.tenant = $1 AND l.series = q.id AND l.starts_at > now() AND l.hidden_by IS NULL) AS up
         WHERE q.tenant = $1 AND q.made_by = $2 ORDER BY up.next, q.id",
    )
    .bind(state.tenant.id.as_str())
    .bind(me)
    .fetch_all(&mut *tx)
    .await?;
    let shown = rows.into_iter().map(|row| SeriesView {
        id: row.id,
        title: row.title,
        language: row.language,
        space: row.space,
        weeks: u8::try_from(row.weeks).unwrap_or(1),
        listings: row.listings,
        next: row.next,
        regulars: row.regulars.0,
        stuck: row.stuck.map(|why| why.0),
        hidden: row.hidden,
    });
    Ok(Json(shown.collect()))
}

/// `POST /api/series/{series}/stop`: lists no more of someone's own series. What's listed already stays.
pub(super) async fn stop(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, No> {
    let mut tx = begin(&state).await?;
    let ended =
        sqlx::query("DELETE FROM game_series WHERE tenant = $1 AND id = $2 AND made_by = $3")
            .bind(state.tenant.id.as_str())
            .bind(id)
            .bind(me)
            .execute(&mut *tx)
            .await?;
    if ended.rows_affected() == 0 {
        return Err(No(SpaceRefused::NotFound));
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
