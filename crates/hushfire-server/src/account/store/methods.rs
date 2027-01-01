//! Ways in to an account: email addresses, passkeys and Discord accounts.

use uuid::Uuid;

use crate::tenant::TenantId;

use super::{LastMethod, Method, MethodKind, StoredPasskey, Tx};

/// Adds a sign-in method. Returns `None` if the subject already belongs to an account.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn add_method(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    kind: MethodKind,
    subject: &str,
) -> Result<Option<Uuid>, sqlx::Error> {
    let id = Uuid::new_v4();
    let added = sqlx::query(
        "INSERT INTO account_methods (tenant, id, account, kind, subject)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (tenant, kind, subject) DO NOTHING",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(account)
    .bind(kind.as_str())
    .bind(subject)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    Ok((added == 1).then_some(id))
}

/// The account a method's subject belongs to, if any, and marks the method used.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn use_method(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    kind: MethodKind,
    subject: &str,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "UPDATE account_methods SET last_used_at = now()
         WHERE tenant = $1 AND kind = $2 AND subject = $3
         RETURNING account",
    )
    .bind(tenant.as_str())
    .bind(kind.as_str())
    .bind(subject)
    .fetch_optional(&mut **tx)
    .await
}

/// Like [`use_method`], and updates what the method is shown as.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn use_method_showing(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    kind: MethodKind,
    subject: &str,
    display: &str,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "UPDATE account_methods SET last_used_at = now(), display = $4
         WHERE tenant = $1 AND kind = $2 AND subject = $3
         RETURNING account",
    )
    .bind(tenant.as_str())
    .bind(kind.as_str())
    .bind(subject)
    .bind(display)
    .fetch_optional(&mut **tx)
    .await
}

/// Sets what a method is shown as.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn set_display(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    method: Uuid,
    display: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE account_methods SET display = $3 WHERE tenant = $1 AND id = $2")
        .bind(tenant.as_str())
        .bind(method)
        .bind(display)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// An account's sign-in methods, oldest first.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn methods(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<Method>, sqlx::Error> {
    sqlx::query_as(
        "SELECT m.id, m.kind, m.subject, extract(epoch FROM m.added_at)::bigint AS added,
                extract(epoch FROM m.last_used_at)::bigint AS last_used,
                COALESCE(p.name, m.display) AS name
         FROM account_methods m
         LEFT JOIN passkeys p ON p.tenant = $1 AND p.method = m.id
         WHERE m.tenant = $1 AND m.account = $2
         ORDER BY m.added_at, m.id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

/// Removes one of an account's methods, unless it's the last. Returns the method removed, or
/// `Err(Last)` if it was the account's only one, or `Ok(None)` if the account has no such method.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn remove_method(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    method: Uuid,
) -> Result<Result<Option<Method>, LastMethod>, sqlx::Error> {
    // Locks the account's methods, so two removals at once can't leave it with none.
    let all: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM account_methods WHERE tenant = $1 AND account = $2 FOR UPDATE",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await?;
    if !all.contains(&method) {
        return Ok(Ok(None));
    }
    if all.len() == 1 {
        return Ok(Err(LastMethod));
    }
    let removed: Option<Method> = sqlx::query_as(
        "DELETE FROM account_methods WHERE tenant = $1 AND account = $2 AND id = $3
         RETURNING id, kind, subject, extract(epoch FROM added_at)::bigint AS added,
                   extract(epoch FROM last_used_at)::bigint AS last_used,
                   COALESCE((SELECT name FROM passkeys WHERE tenant = $1 AND method = $3), display)
                       AS name",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(method)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(Ok(removed))
}

/// Keeps a passkey for one of an account's methods.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn add_passkey(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    method: Uuid,
    credential: &serde_json::Value,
    name: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO passkeys (tenant, method, credential, name) VALUES ($1, $2, $3, $4)")
        .bind(tenant.as_str())
        .bind(method)
        .bind(sqlx::types::Json(credential))
        .bind(name)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// The passkey with this credential id (in hex), if any.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn passkey(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    subject: &str,
) -> Result<Option<StoredPasskey>, sqlx::Error> {
    let row: Option<(Uuid, Uuid, sqlx::types::Json<serde_json::Value>)> = sqlx::query_as(
        "SELECT m.id, m.account, p.credential
         FROM account_methods m
         JOIN passkeys p ON p.tenant = $1 AND p.method = m.id
         WHERE m.tenant = $1 AND m.kind = 'passkey' AND m.subject = $2",
    )
    .bind(tenant.as_str())
    .bind(subject)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(row.map(|(method, account, credential)| StoredPasskey {
        method,
        account,
        credential: credential.0,
    }))
}

/// Saves a passkey's credential after signing in changed it, and marks it used.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn passkey_used(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    method: Uuid,
    credential: Option<&serde_json::Value>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE account_methods SET last_used_at = now() WHERE tenant = $1 AND id = $2")
        .bind(tenant.as_str())
        .bind(method)
        .execute(&mut **tx)
        .await?;
    if let Some(credential) = credential {
        sqlx::query("UPDATE passkeys SET credential = $3 WHERE tenant = $1 AND method = $2")
            .bind(tenant.as_str())
            .bind(method)
            .bind(sqlx::types::Json(credential))
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}
