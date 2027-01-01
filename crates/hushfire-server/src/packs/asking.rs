//! Spaces asking for a pack of theirs to be offered to everyone, and what operators say
//! ([ADR 0100](../../../../docs/adr/0100-installing-packs.md)).

use std::collections::BTreeMap;

use uuid::Uuid;

use super::protocol::PackAsked;
use crate::db::TenantTx;
use crate::spaces::SpaceId;
use crate::tenant::TenantId;

/// The most that are shown at once, the longest waiting first.
const MOST_SHOWN: i64 = 20;

/// A pack waiting for an operator.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Waiting {
    /// The space that has it.
    pub space: Uuid,
    /// What that's called.
    pub space_name: String,
    /// Its fingerprint.
    pub fingerprint: String,
    /// The pack.
    pub document: String,
    /// Since when, in seconds since 1970.
    pub asked: i64,
}

/// Asks for a space's pack to be offered to everyone, or stops asking. Says whether that changed anything.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn ask(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
    pack: &str,
    asking: bool,
) -> Result<bool, sqlx::Error> {
    let changed = sqlx::query(
        "UPDATE space_packs
         SET asked_at = CASE WHEN $4 THEN now() END, refused_because = NULL
         WHERE tenant = $1 AND scope = $2 AND pack = $3 AND (asked_at IS NULL) = $4",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(pack)
    .bind(asking)
    .execute(&mut **tx)
    .await?;
    Ok(changed.rows_affected() > 0)
}

/// Where a space's packs are with it, by their ids. One it hasn't asked about isn't there.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn asked(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
) -> Result<BTreeMap<String, PackAsked>, sqlx::Error> {
    let rows: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT pack, refused_because FROM space_packs
         WHERE tenant = $1 AND scope = $2 AND (asked_at IS NOT NULL OR refused_because IS NOT NULL)",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .fetch_all(&mut **tx)
    .await?;
    let said = |because: Option<String>| match because {
        Some(because) => PackAsked::Refused { because },
        None => PackAsked::Waiting,
    };
    Ok(rows.into_iter().map(|(p, why)| (p, said(why))).collect())
}

/// The packs waiting for an operator, the longest waiting first.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn waiting(tx: &mut TenantTx, tenant: &TenantId) -> Result<Vec<Waiting>, sqlx::Error> {
    sqlx::query_as(
        "SELECT a.scope AS space, s.name AS space_name, a.fingerprint, p.document,
             extract(epoch FROM a.asked_at)::bigint AS asked
         FROM space_packs AS a
         JOIN scopes AS s ON s.tenant = $1 AND s.id = a.scope
         JOIN packs AS p ON p.tenant = $1 AND p.fingerprint = a.fingerprint
         WHERE a.tenant = $1 AND a.asked_at IS NOT NULL
         ORDER BY a.asked_at, a.scope, a.pack LIMIT $2",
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
        "SELECT count(*) FROM space_packs WHERE tenant = $1 AND asked_at IS NOT NULL",
    )
    .bind(tenant.as_str())
    .fetch_one(&mut **tx)
    .await
}

/// The document of a space's pack, if this version of it is still waiting. It stays as it is until the
/// transaction ends.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn still_waiting(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
    fingerprint: &str,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT p.document FROM space_packs AS a
         JOIN packs AS p ON p.tenant = $1 AND p.fingerprint = a.fingerprint
         WHERE a.tenant = $1 AND a.scope = $2 AND a.fingerprint = $3 AND a.asked_at IS NOT NULL
         FOR UPDATE OF a",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(fingerprint)
    .fetch_optional(&mut **tx)
    .await
}

/// The version of a pack a space has, and its document.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn version_in(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
    pack: &str,
) -> Result<Option<(String, String)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT a.fingerprint, p.document FROM space_packs AS a
         JOIN packs AS p ON p.tenant = $1 AND p.fingerprint = a.fingerprint
         WHERE a.tenant = $1 AND a.scope = $2 AND a.pack = $3 FOR UPDATE OF a",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(pack)
    .fetch_optional(&mut **tx)
    .await
}

/// Says why a space's pack won't be offered to everyone. The space keeps it.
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
        "UPDATE space_packs SET asked_at = NULL, refused_because = $4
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
