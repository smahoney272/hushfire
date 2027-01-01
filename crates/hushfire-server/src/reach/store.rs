//! Who can reach people, in the database.

use std::collections::BTreeMap;

use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::protocol::{Reach, Seers};
use crate::tenant::TenantId;

type Tx<'a> = Transaction<'a, Postgres>;

/// What someone chose.
#[derive(sqlx::FromRow)]
struct Chosen {
    account: Uuid,
    #[sqlx(flatten)]
    reach: Reach,
}

/// What each of these accounts chose. One that hasn't isn't there.
pub(super) async fn of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    accounts: &[Uuid],
) -> Result<BTreeMap<Uuid, Reach>, sqlx::Error> {
    let rows: Vec<Chosen> = sqlx::query_as(
        "SELECT account, messages, requests, status, friends FROM reach
         WHERE tenant = $1 AND account = ANY($2)",
    )
    .bind(tenant.as_str())
    .bind(accounts)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows
        .into_iter()
        .map(|one| (one.account, one.reach))
        .collect())
}

/// Keeps what an account chose.
pub(super) async fn choose(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    reach: Reach,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO reach (tenant, account, messages, requests, status, friends) VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (tenant, account) DO UPDATE
         SET messages = $3, requests = $4, status = $5, friends = $6 WHERE reach.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(reach.messages)
    .bind(reach.requests)
    .bind(reach.status)
    .bind(reach.friends)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Which of these accounts are playing or running a game online. One that's stood still for two hours doesn't count.
pub(super) async fn in_game(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    accounts: &[Uuid],
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT DISTINCT p.account FROM room_people AS p
         JOIN rooms AS r ON r.tenant = $1 AND r.id = p.room
         JOIN room_games AS g ON g.tenant = $1 AND g.room = r.id AND g.game = r.game
         WHERE p.tenant = $1 AND p.account = ANY($2) AND (p.seat IS NOT NULL OR p.narrator)
           AND NOT g.ended AND r.active_at > now() - interval '2 hours'",
    )
    .bind(tenant.as_str())
    .bind(accounts)
    .fetch_all(&mut **tx)
    .await
}

/// The friends an account has in common with each of these, by the names it knows them by. A friend who shows theirs to
/// nobody is left out: being someone's friend is theirs to show too.
pub(super) async fn in_common(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    others: &[Uuid],
) -> Result<Vec<(Uuid, String)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT theirs.account, mine.known_as FROM friends AS mine
         JOIN friends AS theirs ON theirs.tenant = $1 AND theirs.friend = mine.friend AND theirs.state = 'friends'
         JOIN reach AS shown ON shown.tenant = $1 AND shown.account = mine.friend AND shown.friends <> $4
         WHERE mine.tenant = $1 AND mine.account = $2 AND mine.state = 'friends' AND theirs.account = ANY($3)
         ORDER BY lower(mine.known_as), mine.id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(others)
    .bind(Seers::Nobody)
    .fetch_all(&mut **tx)
    .await
}
