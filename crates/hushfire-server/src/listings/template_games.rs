//! What became of the games someone listed from each template
//! ([ADR 0155](../../../../docs/adr/0155-narrator-insights.md)).
//!
//! Visibility: only whoever listed them, whoever's template it was. It's kept only if they keep their games.

use std::collections::BTreeMap;

use axum::Json;
use axum::extract::State;
use serde::Serialize;
use uuid::Uuid;

use super::protocol::{TemplateRan, TemplateWon};
use crate::AppState;
use crate::db::TenantTx;
use crate::moderation::store::Tx;
use crate::spaces::routes::{No, SignedIn, begin};
use crate::tenant::TenantId;

/// Writes down how the games that started over a day ago went, for the templates they were made from. It's called just
/// before their listings go, once their records are written.
pub(super) async fn write(tx: &mut TenantTx, tenant: &TenantId) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO template_games (tenant, listing, account, template, starts_at, seats, taken, came, gave_up, absent)
         SELECT $1, l.id, l.made_by, l.template, l.starts_at, (l.says->>'seats')::integer,
                (SELECT count(*) FROM listing_seats AS s
                 WHERE s.tenant = $1 AND s.listing = l.id AND s.state = 'playing'),
                count(*) FILTER (WHERE r.became = 'came'), count(*) FILTER (WHERE r.became = 'gave-up'),
                count(*) FILTER (WHERE r.became = 'absent')
         FROM listings AS l
         JOIN accounts AS a ON a.tenant = $1 AND a.id = l.made_by AND a.keeps_games
         LEFT JOIN game_records AS r ON r.tenant = $1 AND r.listing = l.id AND r.account <> l.made_by
         WHERE l.tenant = $1 AND l.template IS NOT NULL AND l.hidden_by IS NULL
           AND l.starts_at < now() - interval '1 day'
         GROUP BY l.id, l.made_by, l.template, l.starts_at, l.says
         ON CONFLICT (tenant, listing) DO NOTHING",
    )
    .bind(tenant.as_str())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Forgets them, for someone who doesn't keep their games any more.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn forget(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM template_games WHERE tenant = $1 AND account = $2")
        .bind(tenant.as_str())
        .bind(account)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct Row {
    template: Uuid,
    name: String,
    game: String,
    pack: Option<String>,
    listed: i64,
    seats: i64,
    taken: i64,
    came: i64,
    gave_up: i64,
    absent: i64,
    decided: i64,
}

/// `GET /api/account/templates`: how someone's own games went, by the template they listed them from. One they can't
/// use any more isn't there.
pub(super) async fn own(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
) -> Result<Json<Vec<TemplateRan>>, No> {
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT t.id AS template, t.name, t.says->>'game' AS game, max(g.pack) AS pack, count(*) AS listed,
                sum(o.seats) AS seats, sum(o.taken) AS taken, sum(o.came) AS came, sum(o.gave_up) AS gave_up,
                sum(o.absent) AS absent, coalesce(sum(g.decided), 0)::bigint AS decided
         FROM template_games AS o JOIN listing_templates AS t ON t.tenant = $1 AND t.id = o.template
         LEFT JOIN LATERAL (
             SELECT max(p.pack) AS pack, count(*) FILTER (WHERE p.drawn OR cardinality(p.sides) > 0) AS decided
             FROM past_games AS p
             WHERE p.tenant = $1 AND p.listing = o.listing AND p.game = t.says->>'game') AS g ON true
         WHERE o.tenant = $1 AND o.account = $2
           AND (t.account = $2 OR (t.everyone AND t.hidden_by IS NULL) OR EXISTS (
               SELECT 1 FROM scope_members AS m WHERE m.tenant = $1 AND m.scope = t.scope AND m.account = $2))
         GROUP BY t.id, t.name, t.says ORDER BY count(*) DESC, lower(t.name), t.id",
    )
    .bind(tenant.as_str())
    .bind(me)
    .fetch_all(&mut *tx)
    .await?;
    let won: Vec<(Uuid, Option<String>, i64)> = sqlx::query_as(
        "SELECT o.template, w.side, count(*) FROM template_games AS o
         JOIN listing_templates AS t ON t.tenant = $1 AND t.id = o.template
         JOIN past_games AS p ON p.tenant = $1 AND p.listing = o.listing AND p.game = t.says->>'game'
         CROSS JOIN LATERAL unnest(CASE WHEN p.drawn THEN ARRAY[NULL::text] ELSE p.sides END) AS w(side)
         WHERE o.tenant = $1 AND o.account = $2 GROUP BY o.template, w.side ORDER BY count(*) DESC, w.side",
    )
    .bind(tenant.as_str())
    .bind(me)
    .fetch_all(&mut *tx)
    .await?;
    let mut sides: BTreeMap<Uuid, Vec<TemplateWon>> = BTreeMap::new();
    for (template, side, games) in won {
        let won = TemplateWon { side, games };
        sides.entry(template).or_default().push(won);
    }
    let ran = rows.into_iter().map(|row| TemplateRan {
        won: sides.remove(&row.template).unwrap_or_default(),
        name: row.name,
        game: row.game,
        pack: row.pack,
        listed: row.listed,
        seats: row.seats,
        taken: row.taken,
        came: row.came,
        gave_up: row.gave_up,
        absent: row.absent,
        decided: row.decided,
    });
    Ok(Json(ran.collect()))
}

/// How a game someone listed from a template went, as their own copy of their details has it.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct TemplateGameData {
    /// The template.
    pub template: String,
    /// When it started, in seconds since 1970.
    pub starts_at: i64,
    /// How many seats there were.
    pub seats: i32,
    /// How many were taken.
    pub taken: i32,
    /// How many people came.
    pub came: i32,
    /// How many gave up their seat late.
    pub gave_up: i32,
    /// How many didn't come.
    pub absent: i32,
}

/// Those of an account, the latest first.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<TemplateGameData>, sqlx::Error> {
    sqlx::query_as(
        "SELECT t.name AS template, extract(epoch FROM o.starts_at)::bigint AS starts_at, o.seats, o.taken, o.came,
                o.gave_up, o.absent
         FROM template_games AS o JOIN listing_templates AS t ON t.tenant = $1 AND t.id = o.template
         WHERE o.tenant = $1 AND o.account = $2 ORDER BY o.starts_at DESC, o.listing",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}
