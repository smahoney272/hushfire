//! What a space's games add up to, for its moderators ([ADR 0154](../../../../docs/adr/0154-space-stats.md)).
//!
//! Visibility: whoever moderates the space by a role in it, and nobody else, the instance's team included. It names nobody.
//! A number that so few people make up that it could point at one of them is only said to be small.

use axum::Json;
use axum::extract::{Path, State};
use uuid::Uuid;

use super::protocol::{GameCounted, SpaceStats, TurnedOut};
use crate::AppState;
use crate::db::TenantTx;
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, begin};
use crate::spaces::store::access;
use crate::spaces::{Permission, Place, SpaceId};
use crate::tenant::TenantId;

/// How many weeks of games are counted.
const WEEKS: i32 = 12;
/// The fewest people, or seats, that are counted instead of only being said to be few.
const FEWEST: i64 = 5;
/// The most games and setups that are listed.
const MOST: i64 = 10;

/// `GET /api/spaces/{space}/stats`.
pub(super) async fn stats(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
) -> Result<Json<SpaceStats>, No> {
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    let theirs = access(&mut tx, tenant, me, Place::Space(SpaceId(space))).await?;
    let theirs = theirs.ok_or(No(SpaceRefused::NotFound))?;
    if theirs.own_role(Permission::Moderate).is_none() {
        // Someone who can't be there isn't told that there's anything to see.
        let there = theirs.may(Permission::TakePart);
        return Err(No(if there {
            SpaceRefused::NotAllowed
        } else {
            SpaceRefused::NotFound
        }));
    }
    let (members, joined, active): (i64, i64, i64) = people(&mut tx, tenant, space).await?;
    Ok(Json(SpaceStats {
        weeks: weeks(&mut tx, tenant, space).await?,
        games: games(&mut tx, tenant, space).await?,
        members,
        joined,
        active: (active >= FEWEST).then_some(active),
        turnout: turnout(&mut tx, tenant, space).await?,
    }))
}

/// How many games were played in each of the last weeks, this one first. A week is seven days back from now, so that it's
/// the same wherever whoever's looking lives.
async fn weeks(tx: &mut TenantTx, tenant: &TenantId, space: Uuid) -> Result<Vec<i64>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(g.id) FROM generate_series(0, $3 - 1) AS week
         LEFT JOIN (past_games AS g JOIN scopes AS s ON s.tenant = $1 AND s.id = g.scope AND $2 IN (s.id, s.parent))
           ON g.tenant = $1 AND g.started_at <= now() - week * interval '7 days'
              AND g.started_at > now() - (week + 1) * interval '7 days'
         GROUP BY week ORDER BY week",
    )
    .bind(tenant.as_str())
    .bind(space)
    .bind(WEEKS)
    .fetch_all(&mut **tx)
    .await
}

/// The games and setups played most in those weeks.
async fn games(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: Uuid,
) -> Result<Vec<GameCounted>, sqlx::Error> {
    sqlx::query_as(
        "SELECT g.game, (array_agg(g.pack ORDER BY g.started_at DESC))[1] AS pack, g.setup, count(*) AS games
         FROM past_games AS g JOIN scopes AS s ON s.tenant = $1 AND s.id = g.scope AND $2 IN (s.id, s.parent)
         WHERE g.tenant = $1 AND g.started_at > now() - $3 * interval '7 days'
         GROUP BY g.game, g.setup ORDER BY count(*) DESC, g.game, g.setup NULLS FIRST LIMIT $4",
    )
    .bind(tenant.as_str())
    .bind(space)
    .bind(WEEKS)
    .bind(MOST)
    .fetch_all(&mut **tx)
    .await
}

/// How many are in the space, how many of them came in the last 30 days, and how many were in a game there in those days.
async fn people(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: Uuid,
) -> Result<(i64, i64, i64), sqlx::Error> {
    sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE m.joined_at > now() - interval '30 days'),
                count(*) FILTER (WHERE EXISTS (
                    SELECT 1 FROM past_seats AS p JOIN past_games AS g ON g.tenant = $1 AND g.id = p.past
                    JOIN scopes AS s ON s.tenant = $1 AND s.id = g.scope AND $2 IN (s.id, s.parent)
                    WHERE p.tenant = $1 AND p.account = m.account AND g.started_at > now() - interval '30 days'))
         FROM scope_members AS m WHERE m.tenant = $1 AND m.scope = $2",
    )
    .bind(tenant.as_str())
    .bind(space)
    .fetch_one(&mut **tx)
    .await
}

/// How many of those with a seat in a listed game came, or nothing if there were too few to say.
async fn turnout(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: Uuid,
) -> Result<Option<TurnedOut>, sqlx::Error> {
    let all: TurnedOut = sqlx::query_as(
        "SELECT coalesce(sum(came), 0) AS came, coalesce(sum(gave_up), 0) AS gave_up, coalesce(sum(absent), 0) AS absent
         FROM turnouts WHERE tenant = $1 AND scope = $2 AND starts_at > now() - $3 * interval '7 days'",
    )
    .bind(tenant.as_str())
    .bind(space)
    .bind(WEEKS)
    .fetch_one(&mut **tx)
    .await?;
    Ok((all.came + all.gave_up + all.absent >= FEWEST).then_some(all))
}
