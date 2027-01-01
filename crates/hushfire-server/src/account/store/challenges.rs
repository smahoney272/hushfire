//! Codes: the one sent to an address, and an account's recovery codes.

use uuid::Uuid;

use crate::tenant::TenantId;

use super::{Challenge, EMAIL_CODE_MINUTES, EMAIL_CODE_TRIES, Tx};

/// Stores an email code. `account` is set when the code adds an address to that account.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn create_challenge(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    id: Uuid,
    secret_hash: &[u8],
    address: &str,
    account: Option<Uuid>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO email_challenges (tenant, id, secret_hash, address, account, expires_at,
                                       tries_left)
         VALUES ($1, $2, $3, $4, $5, now() + make_interval(mins => $6), $7)",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(secret_hash)
    .bind(address)
    .bind(account)
    .bind(EMAIL_CODE_MINUTES)
    .bind(EMAIL_CODE_TRIES)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// A stored email code, locked until the transaction ends so two tries can't race.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn challenge(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    id: Uuid,
) -> Result<Option<Challenge>, sqlx::Error> {
    sqlx::query_as(
        "SELECT secret_hash, address, account, expires_at > now() AS live, tries_left
         FROM email_challenges WHERE tenant = $1 AND id = $2
         FOR UPDATE",
    )
    .bind(tenant.as_str())
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
}

/// Counts a wrong try. Returns the tries left, and deletes the code when there are none.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn wrong_try(tx: &mut Tx<'_>, tenant: &TenantId, id: Uuid) -> Result<i16, sqlx::Error> {
    let left: i16 = sqlx::query_scalar(
        "UPDATE email_challenges SET tries_left = tries_left - 1
         WHERE tenant = $1 AND id = $2 AND tries_left > 0
         RETURNING tries_left",
    )
    .bind(tenant.as_str())
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .unwrap_or(0);
    if left == 0 {
        delete_challenge(tx, tenant, id).await?;
    }
    Ok(left)
}

/// Deletes an email code, once it's used or used up.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn delete_challenge(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM email_challenges WHERE tenant = $1 AND id = $2")
        .bind(tenant.as_str())
        .bind(id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Replaces an account's recovery codes with these hashes.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn replace_recovery_codes(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    hashes: &[Vec<u8>],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM recovery_codes WHERE tenant = $1 AND account = $2")
        .bind(tenant.as_str())
        .bind(account)
        .execute(&mut **tx)
        .await?;
    for hash in hashes {
        sqlx::query("INSERT INTO recovery_codes (tenant, account, code_hash) VALUES ($1, $2, $3)")
            .bind(tenant.as_str())
            .bind(account)
            .bind(hash)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

/// Uses a recovery code: the account it belongs to, if it hasn't been used.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn use_recovery_code(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    hash: &[u8],
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "UPDATE recovery_codes SET used_at = now()
         WHERE tenant = $1 AND code_hash = $2 AND used_at IS NULL
         RETURNING account",
    )
    .bind(tenant.as_str())
    .bind(hash)
    .fetch_optional(&mut **tx)
    .await
}

/// How many of an account's recovery codes are still unused.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn recovery_codes_left(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM recovery_codes
         WHERE tenant = $1 AND account = $2 AND used_at IS NULL",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_one(&mut **tx)
    .await
}
