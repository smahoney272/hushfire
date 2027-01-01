//! What people let others see, in the database.

use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::protocol::{GamePlayed, Shows};
use crate::tenant::TenantId;

type Tx<'a> = Transaction<'a, Postgres>;

/// What someone chose, or what it is until they do.
pub(crate) async fn chosen(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Shows, sqlx::Error> {
    let found = sqlx::query_as(
        "SELECT shows_games AS games, hidden_games AS hidden, shows_kudos AS kudos, experience AS describes,
                shows_record AS record
         FROM profiles WHERE tenant = $1 AND account = $2",
    );
    let found = found.bind(tenant.as_str()).bind(account);
    Ok(found.fetch_optional(&mut **tx).await?.unwrap_or_default())
}

/// Keeps what someone chose.
pub(super) async fn choose(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    shows: &Shows,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO profiles (tenant, account, shows_games, hidden_games, shows_kudos, experience, shows_record)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (tenant, account) DO UPDATE
         SET shows_games = $3, hidden_games = $4, shows_kudos = $5, experience = $6, shows_record = $7
         WHERE profiles.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(shows.games)
    .bind(&shows.hidden)
    .bind(shows.kudos)
    .bind(shows.describes)
    .bind(shows.record)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Which of the `among` games someone has played or run, each with its latest pack.
pub(super) async fn games(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    among: &[String],
) -> Result<Vec<GamePlayed>, sqlx::Error> {
    sqlx::query_as(
        "SELECT DISTINCT ON (g.game) g.game, g.pack FROM past_seats AS s
         JOIN past_games AS g ON g.tenant = $1 AND g.id = s.past
         WHERE s.tenant = $1 AND s.account = $2 AND g.game = ANY($3) ORDER BY g.game, g.started_at DESC",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(among)
    .fetch_all(&mut **tx)
    .await
}
