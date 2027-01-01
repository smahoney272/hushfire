//! Accounts an operator trusts to publish packs without waiting
//! ([ADR 0146](../../../../docs/adr/0146-trusted-pack-publishers.md)).

use uuid::Uuid;

use crate::db::TenantTx;
use crate::tenant::TenantId;

/// Someone who's trusted.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Publisher {
    /// Their account.
    pub account: Uuid,
    /// An email address to know them by, if they have one.
    pub address: Option<String>,
}

/// Everyone who's trusted, the longest first.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn all(tx: &mut TenantTx, tenant: &TenantId) -> Result<Vec<Publisher>, sqlx::Error> {
    sqlx::query_as(
        "SELECT p.account, min(m.subject) AS address FROM pack_publishers AS p
         LEFT JOIN account_methods AS m
             ON m.tenant = $1 AND m.account = p.account AND m.kind = 'email'
         WHERE p.tenant = $1 GROUP BY p.account, p.trusted_at ORDER BY p.trusted_at, p.account",
    )
    .bind(tenant.as_str())
    .fetch_all(&mut **tx)
    .await
}

/// Whether an account is trusted.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn is_trusted(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pack_publishers WHERE tenant = $1 AND account = $2)",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_one(&mut **tx)
    .await
}

/// Trusts an account, or stops. Says whether that changed anything.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn trust(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
    trusted: bool,
) -> Result<bool, sqlx::Error> {
    let query = if trusted {
        "INSERT INTO pack_publishers (tenant, account) VALUES ($1, $2)
         ON CONFLICT (tenant, account) DO NOTHING"
    } else {
        "DELETE FROM pack_publishers WHERE tenant = $1 AND account = $2"
    };
    let changed = sqlx::query(query)
        .bind(tenant.as_str())
        .bind(account)
        .execute(&mut **tx)
        .await?;
    Ok(changed.rows_affected() > 0)
}
