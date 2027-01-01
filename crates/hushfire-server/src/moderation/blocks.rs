//! Blocks between accounts ([ADR 0047](../../../../docs/adr/0047-blocks-between-accounts.md)).
//!
//! Visibility: only whoever made a block can list or undo it. Nobody is ever told they were
//! blocked, so what's asked about two people never says which of them did it.

use uuid::Uuid;

use super::protocol::Block;
use super::store::Tx;
use crate::tenant::TenantId;

/// One account blocks another, known to it as `name`. Blocking someone twice changes nothing.
///
/// # Errors
///
/// Returns an error if the database fails, either account doesn't exist, or they're the same.
pub async fn block(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    by: Uuid,
    whom: Uuid,
    name: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO blocks (tenant, blocker, blocked, known_as) VALUES ($1, $2, $3, $4)
         ON CONFLICT (tenant, blocker, blocked) DO NOTHING",
    )
    .bind(tenant.as_str())
    .bind(by)
    .bind(whom)
    .bind(name)
    .execute(&mut **tx)
    .await?;
    crate::account::kudos::part(tx, tenant, (by, whom)).await?;
    crate::friends::part(tx, tenant, (by, whom)).await?;
    crate::listings::unfollow(tx, tenant, (by, whom)).await?;
    // Neither plays in a game the other listed.
    crate::listings::part(tx, tenant, (by, whom)).await
}

/// Undoes one of an account's own blocks. Returns whether there was one. A block the other way
/// stays.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn unblock(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    by: Uuid,
    block: Uuid,
) -> Result<bool, sqlx::Error> {
    let undone = sqlx::query("DELETE FROM blocks WHERE tenant = $1 AND blocker = $2 AND id = $3")
        .bind(tenant.as_str())
        .bind(by)
        .bind(block)
        .execute(&mut **tx)
        .await?
        .rows_affected();
    Ok(undone == 1)
}

/// The blocks an account made, latest first.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn made_by(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    by: Uuid,
) -> Result<Vec<Block>, sqlx::Error> {
    let rows: Vec<(Uuid, String, i64)> = sqlx::query_as(
        "SELECT id, known_as, extract(epoch FROM created_at)::bigint
         FROM blocks WHERE tenant = $1 AND blocker = $2 ORDER BY created_at DESC, id",
    )
    .bind(tenant.as_str())
    .bind(by)
    .fetch_all(&mut **tx)
    .await?;
    let blocks = rows.into_iter();
    Ok(blocks
        .map(|(id, name, made)| Block { id, name, made })
        .collect())
}

/// Which of `others` have a block between them and an account, whoever made it.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn between(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    one: Uuid,
    others: &[Uuid],
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT blocked FROM blocks WHERE tenant = $1 AND blocker = $2 AND blocked = ANY($3)
         UNION
         SELECT blocker FROM blocks WHERE tenant = $1 AND blocked = $2 AND blocker = ANY($3)",
    )
    .bind(tenant.as_str())
    .bind(one)
    .bind(others)
    .fetch_all(&mut **tx)
    .await
}
