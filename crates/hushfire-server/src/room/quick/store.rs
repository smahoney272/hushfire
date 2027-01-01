//! Who's waiting to play, in the database.

use uuid::Uuid;

use super::gather::{Apart, Waits};
use crate::db::TenantTx;
use crate::tenant::TenantId;

/// How long someone's app can say nothing before they've stopped waiting, in seconds. It asks every few.
const AWAY: i32 = 30;
/// How long after people are put together their game can still be gone to, in minutes.
const READY: i32 = 15;
/// The most people looked through at once.
const MOST: i64 = 200;

/// What someone wants to play.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub(super) struct Wants {
    pub(super) game: String,
    pub(super) audience: String,
    pub(super) language: String,
}

/// Someone who's waiting or has been put with others.
#[derive(Debug, sqlx::FromRow)]
pub(super) struct Row {
    #[sqlx(flatten)]
    pub(super) wants: Wants,
    pub(super) party: Option<Uuid>,
    /// The room of those they were put with, once one of them has opened it.
    pub(super) room: Option<String>,
}

/// Has someone wait, from now, in place of anything they waited for before.
pub(super) async fn wait(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
    wants: &Wants,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO quick_play (tenant, account, game, audience, language) VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (tenant, account) DO UPDATE
         SET game = excluded.game, audience = excluded.audience, language = excluded.language,
             since = now(), seen_at = now(), party = NULL, matched_at = NULL
         WHERE quick_play.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(&wants.game)
    .bind(&wants.audience)
    .bind(&wants.language)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub(super) async fn leave(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM quick_play WHERE tenant = $1 AND account = $2")
        .bind(tenant.as_str())
        .bind(account)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// What someone waits for or was put together for, unless they've been away too long.
pub(super) async fn find(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Option<Row>, sqlx::Error> {
    sqlx::query_as(
        "SELECT q.game, q.audience, q.language, q.party, r.id AS room
         FROM quick_play AS q LEFT JOIN rooms AS r ON r.tenant = $1 AND r.party = q.party
         WHERE q.tenant = $1 AND q.account = $2
           AND CASE WHEN q.party IS NULL THEN q.seen_at > now() - make_interval(secs => $3)
                    ELSE q.matched_at > now() - make_interval(mins => $4) END",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(AWAY)
    .bind(READY)
    .fetch_optional(&mut **tx)
    .await
}

/// Notes that someone's app has asked, so they're still waiting.
pub(super) async fn seen(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE quick_play SET seen_at = now() WHERE tenant = $1 AND account = $2 AND party IS NULL",
    )
    .bind(tenant.as_str())
    .bind(account)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Everyone waiting for the same thing, whoever has waited longest first. Nobody else can put them together until this
/// transaction ends.
pub(super) async fn waiting(
    tx: &mut TenantTx,
    tenant: &TenantId,
    wants: &Wants,
) -> Result<Vec<Waits>, sqlx::Error> {
    // Always locked in the same order, so that two at once don't each hold what the other needs.
    let mut waiting: Vec<Waits> = sqlx::query_as(
        "SELECT account, extract(epoch FROM now() - since)::bigint AS waited FROM quick_play
         WHERE tenant = $1 AND game = $2 AND audience = $3 AND language = $4 AND party IS NULL
           AND seen_at > now() - make_interval(secs => $5)
         ORDER BY account LIMIT $6 FOR UPDATE",
    )
    .bind(tenant.as_str())
    .bind(&wants.game)
    .bind(&wants.audience)
    .bind(&wants.language)
    .bind(AWAY)
    .bind(MOST)
    .fetch_all(&mut **tx)
    .await?;
    waiting.sort_by_key(|one| -one.waited);
    Ok(waiting)
}

/// Which of these people have a block between them, whoever made it.
pub(super) async fn apart(
    tx: &mut TenantTx,
    tenant: &TenantId,
    waiting: &[Waits],
) -> Result<Apart, sqlx::Error> {
    let accounts: Vec<Uuid> = waiting.iter().map(|one| one.account).collect();
    let pairs: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT blocker, blocked FROM blocks
         WHERE tenant = $1 AND blocker = ANY($2) AND blocked = ANY($2)",
    )
    .bind(tenant.as_str())
    .bind(accounts)
    .fetch_all(&mut **tx)
    .await?;
    let both_ways = pairs.into_iter().flat_map(|(a, b)| [(a, b), (b, a)]);
    Ok(both_ways.collect())
}

/// Puts these people together.
pub(super) async fn put_together(
    tx: &mut TenantTx,
    tenant: &TenantId,
    chosen: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        // Without `MATERIALIZED`, each of them would be given an id of their own.
        "WITH made AS MATERIALIZED (SELECT gen_random_uuid() AS id)
         UPDATE quick_play SET party = made.id, matched_at = now() FROM made
         WHERE tenant = $1 AND account = ANY($2)",
    )
    .bind(tenant.as_str())
    .bind(chosen)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Whether an account is one of those a room is for, or is in it already.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(in crate::room) async fn is_in(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (party, room): (Uuid, &str),
    account: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM quick_play WHERE tenant = $1 AND party = $2 AND account = $4)
             OR EXISTS (SELECT 1 FROM room_people WHERE tenant = $1 AND room = $3 AND account = $4)",
    )
    .bind(tenant.as_str())
    .bind(party)
    .bind(room)
    .bind(account)
    .fetch_one(&mut **tx)
    .await
}

/// Deletes what's left of those who haven't waited for a day.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn sweep(tx: &mut TenantTx, tenant: &TenantId) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM quick_play WHERE tenant = $1 AND seen_at < now() - interval '1 day'")
        .bind(tenant.as_str())
        .execute(&mut **tx)
        .await?;
    Ok(())
}
