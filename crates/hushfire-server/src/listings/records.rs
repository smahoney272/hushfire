//! Whether people came to the listed games they had a seat in
//! ([ADR 0127](../../../../docs/adr/0127-reliability-record.md)).
//!
//! Visibility: someone sees their own record, game by game. Whoever runs a game sees only the totals of those who took a
//! seat in it, asked for one or wait for one. They don't see them for someone they invited, who hasn't asked for anything.

use std::collections::BTreeMap;

use axum::Json;
use axum::extract::State;
use uuid::Uuid;

use super::protocol::{OwnRecord, Practice, Record, RecordedGame, Turnout};
use crate::AppState;
use crate::db::TenantTx;
use crate::moderation::store::Tx;
use crate::spaces::routes::{No, SignedIn, begin};
use crate::tenant::TenantId;

/// How many games someone has come to before they're not new to it, and before they're experienced.
const EXPERIENCE: [i64; 2] = [3, 15];

/// Whether someone in this seat of listing `l` said they'd come to it at the time it starts. They haven't if it has
/// moved since, or if they were given the seat in the last day, or once it was late to give it up, and may not know.
macro_rules! said_so {
    ($seat:literal) => {
        concat!(
            "(",
            $seat,
            ".coming_at IS NOT NULL AND (",
            $seat,
            ".given_at IS NULL OR ",
            $seat,
            ".given_at < l.starts_at - greatest(24, l.late_hours) * interval '1 hour' OR ",
            $seat,
            ".coming_at > ",
            $seat,
            ".given_at))"
        )
    };
}
pub(super) use said_so;

/// `GET /api/record`: someone's own record.
pub(super) async fn own(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
) -> Result<Json<OwnRecord>, No> {
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    let record = of(&mut tx, tenant, &[me]).await?;
    let games = games_of(&mut tx, tenant, me).await?;
    Ok(Json(OwnRecord {
        record: record.get(&me).copied().unwrap_or_default(),
        games,
    }))
}

/// Notes whether it counts that someone didn't come. Returns whether it could be: only for someone who has a seat, once
/// the game has started.
pub(super) async fn say(
    tx: &mut TenantTx,
    tenant: &TenantId,
    seat: Uuid,
    counts: bool,
) -> Result<bool, sqlx::Error> {
    let said = sqlx::query(
        "UPDATE listing_seats AS t
         SET absence = CASE WHEN l.says->>'area' IS NULL THEN CASE WHEN NOT $3 THEN 'excused' END
                            WHEN $3 THEN 'noted' END
         FROM listings AS l
         WHERE t.tenant = $1 AND t.id = $2 AND t.state = 'playing'
           AND l.tenant = $1 AND l.id = t.listing AND l.starts_at <= now()",
    )
    .bind(tenant.as_str())
    .bind(seat)
    .bind(counts)
    .execute(&mut **tx)
    .await?;
    Ok(said.rows_affected() == 1)
}

/// The records of these people. Someone who isn't there has none.
pub(super) async fn of(
    tx: &mut TenantTx,
    tenant: &TenantId,
    accounts: &[Uuid],
) -> Result<BTreeMap<Uuid, Record>, sqlx::Error> {
    let rows: Vec<(Uuid, i64, i64, i64)> = sqlx::query_as(
        "SELECT account, count(*) FILTER (WHERE became = 'came'), count(*) FILTER (WHERE became = 'gave-up'),
                count(*) FILTER (WHERE became = 'absent')
         FROM game_records
         WHERE tenant = $1 AND account = ANY($2) AND starts_at > now() - interval '6 months'
         GROUP BY account",
    )
    .bind(tenant.as_str())
    .bind(accounts)
    .fetch_all(&mut **tx)
    .await?;
    let many = |count: i64| u32::try_from(count).unwrap_or(u32::MAX);
    let record = |(account, came, gave_up, absent)| {
        let record = Record {
            experience: experience(came),
            gave_up: many(gave_up),
            absent: many(absent),
        };
        (account, record)
    };
    Ok(rows.into_iter().map(record).collect())
}

/// One person's record, or `None` if there's nothing to go by.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn of_one(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Option<Record>, sqlx::Error> {
    Ok(of(tx, tenant, &[account]).await?.remove(&account))
}

/// Whether someone is new to listed games.
pub(super) async fn is_new(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
) -> Result<bool, sqlx::Error> {
    let record = of(tx, tenant, &[account]).await?.remove(&account);
    Ok(record.unwrap_or_default().experience == Practice::New)
}

const fn experience(came: i64) -> Practice {
    let [some, experienced] = EXPERIENCE;
    if came < some {
        Practice::New
    } else if came < experienced {
        Practice::Some
    } else {
        Practice::Experienced
    }
}

/// Each game on someone's record, the latest first.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn games_of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<RecordedGame>, sqlx::Error> {
    sqlx::query_as(
        "SELECT game, extract(epoch FROM starts_at)::bigint AS starts_at, became FROM game_records
         WHERE tenant = $1 AND account = $2 AND starts_at > now() - interval '6 months'
         ORDER BY game_records.starts_at DESC, listing",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

/// Notes that someone who has a seat came to the game's room. Whether anyone there keeps them out makes no difference:
/// they came.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn came(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (listing, account): (Uuid, Uuid),
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE listing_seats SET came_at = now()
         WHERE tenant = $1 AND listing = $2 AND account = $3 AND came_at IS NULL",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .bind(account)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Notes that someone gives up a seat late, if they do: closer to the start than the space's cut-off when the game was
/// listed, or after it without having come to a room that was open.
pub(super) async fn gives_up(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (listing, account): (Uuid, Uuid),
) -> Result<(), sqlx::Error> {
    sqlx::query(concat!(
        "INSERT INTO game_records (tenant, account, listing, game, starts_at, became)
         SELECT $1, t.account, l.id, l.says->>'game', l.starts_at,
                CASE WHEN t.absence = 'noted' THEN 'absent' ELSE 'gave-up' END
         FROM listing_seats AS t JOIN listings AS l ON l.tenant = $1 AND l.id = t.listing
         WHERE t.tenant = $1 AND t.listing = $2 AND t.account = $3 AND t.state = 'playing'
           AND l.starts_at < now() + l.late_hours * interval '1 hour' AND t.absence IS DISTINCT FROM 'excused'
           AND (l.starts_at > now() OR t.absence = 'noted' OR (t.came_at IS NULL
                AND EXISTS (SELECT 1 FROM rooms AS r WHERE r.tenant = $1 AND r.listing = l.id)))
           AND ",
        said_so!("t"),
        " ON CONFLICT (tenant, account, listing)
          DO UPDATE SET became = excluded.became, starts_at = excluded.starts_at WHERE game_records.tenant = $1",
    ))
    .bind(tenant.as_str())
    .bind(listing)
    .bind(account)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Forgets that someone gave up a seat in a game, now that they want one in it again.
pub(super) async fn comes_back(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (listing, account): (Uuid, Uuid),
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM game_records WHERE tenant = $1 AND listing = $2 AND account = $3")
        .bind(tenant.as_str())
        .bind(listing)
        .bind(account)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Writes down who came to the games that started over a day ago, just before their listings go, and forgets what's
/// older than six months. A game nobody played in its room counts for nobody.
pub(super) async fn write(tx: &mut TenantTx, tenant: &TenantId) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO game_records (tenant, account, listing, game, starts_at, became)
         SELECT $1, here.account, l.id, l.says->>'game', l.starts_at, 'came'
         FROM listings AS l JOIN LATERAL (
             SELECT p.account FROM rooms AS r JOIN room_people AS p ON p.tenant = $1 AND p.room = r.id
             WHERE r.tenant = $1 AND r.listing = l.id AND p.account IS NOT NULL AND NOT p.watches AND NOT p.stands_by
               AND EXISTS (SELECT 1 FROM room_games AS g WHERE g.tenant = $1 AND g.room = r.id)
             UNION
             SELECT t.account FROM listing_seats AS t
             WHERE t.tenant = $1 AND t.listing = l.id AND t.state = 'playing' AND t.absence IS NULL
               AND (l.says->>'area' IS NOT NULL OR (t.came_at IS NOT NULL AND EXISTS (
                   SELECT 1 FROM rooms AS r JOIN room_games AS g ON g.tenant = $1 AND g.room = r.id
                   WHERE r.tenant = $1 AND r.listing = l.id)))
             UNION
             -- Whoever ran one in person, if anyone came. Online, they were in its room.
             SELECT l.made_by WHERE l.says->>'area' IS NOT NULL AND EXISTS (
                 SELECT 1 FROM listing_seats AS t
                 WHERE t.tenant = $1 AND t.listing = l.id AND t.state = 'playing' AND t.absence IS NULL)
         ) AS here ON true
         WHERE l.tenant = $1 AND l.starts_at < now() - interval '1 day'
         ON CONFLICT (tenant, account, listing)
         DO UPDATE SET became = excluded.became, starts_at = excluded.starts_at WHERE game_records.tenant = $1",
    )
    .bind(tenant.as_str())
    .execute(&mut **tx)
    .await?;
    sqlx::query(concat!(
        "INSERT INTO game_records (tenant, account, listing, game, starts_at, became)
         SELECT $1, t.account, l.id, l.says->>'game', l.starts_at, 'absent'
         FROM listing_seats AS t JOIN listings AS l ON l.tenant = $1 AND l.id = t.listing
         WHERE t.tenant = $1 AND l.starts_at < now() - interval '1 day' AND t.state = 'playing'
           AND (t.absence = 'noted' OR (t.absence IS NULL AND t.came_at IS NULL AND EXISTS (
               SELECT 1 FROM rooms AS r JOIN room_games AS g ON g.tenant = $1 AND g.room = r.id
               WHERE r.tenant = $1 AND r.listing = l.id)))
           AND ",
        said_so!("t"),
        " ON CONFLICT (tenant, account, listing) DO NOTHING",
    ))
    .bind(tenant.as_str())
    .execute(&mut **tx)
    .await?;
    count_them(tx, tenant).await?;
    sqlx::query(
        "DELETE FROM game_records WHERE tenant = $1 AND starts_at < now() - interval '6 months'",
    )
    .bind(tenant.as_str())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Counts what became of the seats in those games for the space each was in, without saying whose they were
/// ([ADR 0154](../../../../docs/adr/0154-space-stats.md)). The counts go when the records do.
async fn count_them(tx: &mut TenantTx, tenant: &TenantId) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO turnouts (tenant, listing, scope, starts_at, came, gave_up, absent)
         SELECT $1, l.id, coalesce(s.parent, s.id), l.starts_at, count(*) FILTER (WHERE r.became = 'came'),
                count(*) FILTER (WHERE r.became = 'gave-up'), count(*) FILTER (WHERE r.became = 'absent')
         FROM listings AS l JOIN scopes AS s ON s.tenant = $1 AND s.id = l.scope
         JOIN game_records AS r ON r.tenant = $1 AND r.listing = l.id AND r.account <> l.made_by
         WHERE l.tenant = $1 AND l.starts_at < now() - interval '1 day'
         GROUP BY l.id, s.id, s.parent, l.starts_at
         ON CONFLICT (tenant, listing) DO NOTHING",
    )
    .bind(tenant.as_str())
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "DELETE FROM turnouts WHERE tenant = $1 AND starts_at < now() - interval '6 months'",
    )
    .bind(tenant.as_str())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

impl Turnout {
    /// What whoever runs a game is told about someone who has a seat in it, once it has started.
    pub(super) fn of(started: bool, came: bool, absence: Option<&str>) -> Option<Self> {
        started.then_some(match absence {
            Some("excused") => Self::Excused,
            None if came => Self::Here,
            Some(_) | None => Self::Absent,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn someone_is_new_until_theyve_come_to_a_few_games() {
        let bands = [0, 2, 3, 14, 15, 400].map(experience);
        let [new, some, experienced] = [Practice::New, Practice::Some, Practice::Experienced];
        assert_eq!(bands, [new, new, some, some, experienced, experienced]);
    }
}
