//! Spaces asking for packs with scripts for themselves, which an operator reads first
//! ([ADR 0105](../../../../docs/adr/0105-scripts-calculate.md)).

use hushfire_board::catalog::Entry;
use uuid::Uuid;

use super::asking::Waiting;
use super::{lock, mark_unused, store};
use crate::db::TenantTx;
use crate::spaces::SpaceId;
use crate::tenant::TenantId;

/// The most that are shown at once, the longest waiting first.
const MOST_SHOWN: i64 = 20;

/// A pack a space has asked for.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Request {
    /// Its id.
    pub pack: String,
    /// The version's fingerprint.
    pub fingerprint: String,
    /// The pack.
    pub document: String,
    /// Why an operator wouldn't, if they've said so.
    pub refused_because: Option<String>,
}

/// Asks for a pack with scripts, in place of any other version of it that was asked for. Whoever calls this has
/// made sure it could be added but for that.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn ask(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (space, by): (SpaceId, Uuid),
    game: &Entry,
) -> Result<(), sqlx::Error> {
    lock(tx, tenant).await?;
    store(tx, tenant, game).await?;
    let compiled = game.compiled();
    sqlx::query(
        "INSERT INTO space_pack_requests (tenant, scope, pack, fingerprint, asked_by)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (tenant, scope, pack) DO UPDATE
             SET fingerprint = excluded.fingerprint, asked_by = excluded.asked_by, asked_at = now(),
                 refused_because = NULL
             WHERE space_pack_requests.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(compiled.pack.id.as_str())
    .bind(compiled.fingerprint.as_str())
    .bind(by)
    .execute(&mut **tx)
    .await?;
    mark_unused(tx, tenant).await
}

/// Forgets that a space asked for a pack: it has it now, or it doesn't want it.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn forget(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
    pack: &str,
) -> Result<(), sqlx::Error> {
    lock(tx, tenant).await?;
    sqlx::query("DELETE FROM space_pack_requests WHERE tenant = $1 AND scope = $2 AND pack = $3")
        .bind(tenant.as_str())
        .bind(space.0)
        .bind(pack)
        .execute(&mut **tx)
        .await?;
    mark_unused(tx, tenant).await
}

/// The packs a space has asked for, by id.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn of(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
) -> Result<Vec<Request>, sqlx::Error> {
    sqlx::query_as(
        "SELECT r.pack, r.fingerprint, p.document, r.refused_because FROM space_pack_requests AS r
         JOIN packs AS p ON p.tenant = $1 AND p.fingerprint = r.fingerprint
         WHERE r.tenant = $1 AND r.scope = $2 ORDER BY r.pack",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .fetch_all(&mut **tx)
    .await
}

/// Those waiting for an operator, the longest waiting first.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn waiting(tx: &mut TenantTx, tenant: &TenantId) -> Result<Vec<Waiting>, sqlx::Error> {
    sqlx::query_as(
        "SELECT r.scope AS space, s.name AS space_name, r.fingerprint, p.document,
             extract(epoch FROM r.asked_at)::bigint AS asked
         FROM space_pack_requests AS r
         JOIN scopes AS s ON s.tenant = $1 AND s.id = r.scope
         JOIN packs AS p ON p.tenant = $1 AND p.fingerprint = r.fingerprint
         WHERE r.tenant = $1 AND r.refused_because IS NULL
         ORDER BY r.asked_at, r.scope, r.pack LIMIT $2",
    )
    .bind(tenant.as_str())
    .bind(MOST_SHOWN)
    .fetch_all(&mut **tx)
    .await
}

/// How many are waiting.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn count(tx: &mut TenantTx, tenant: &TenantId) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM space_pack_requests WHERE tenant = $1 AND refused_because IS NULL",
    )
    .bind(tenant.as_str())
    .fetch_one(&mut **tx)
    .await
}

/// The document of a pack a space asked for and who asked, if this version of it is still waiting. It stays as
/// it is until the transaction ends.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn still_waiting(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
    fingerprint: &str,
) -> Result<Option<(String, Option<Uuid>)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT p.document, r.asked_by FROM space_pack_requests AS r
         JOIN packs AS p ON p.tenant = $1 AND p.fingerprint = r.fingerprint
         WHERE r.tenant = $1 AND r.scope = $2 AND r.fingerprint = $3 AND r.refused_because IS NULL
         FOR UPDATE OF r",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(fingerprint)
    .fetch_optional(&mut **tx)
    .await
}

/// Says why a space can't have a pack it asked for.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn refuse(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
    fingerprint: &str,
    because: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE space_pack_requests SET refused_because = $4
         WHERE tenant = $1 AND scope = $2 AND fingerprint = $3",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(fingerprint)
    .bind(because)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
