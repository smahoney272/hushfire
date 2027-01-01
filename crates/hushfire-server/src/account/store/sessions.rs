//! Sessions: starting, checking, listing and ending them.

use uuid::Uuid;

use crate::tenant::TenantId;

use super::{SESSION_IDLE_DAYS, SESSION_MAX_DAYS, SessionRow, Tx};

/// Starts a session for an account, and cancels the account's deletion if it was waiting for one, unless it's too young
/// to have an account.
/// Returns the session's id, and whether a deletion was cancelled.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn start_session(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    token_hash: &[u8],
    device: &str,
    place: Option<&str>,
) -> Result<(Uuid, bool), sqlx::Error> {
    let cancelled = sqlx::query(
        "UPDATE accounts SET deletion_due = NULL
         WHERE tenant = $1 AND id = $2 AND deletion_due IS NOT NULL
           AND NOT EXISTS (
               SELECT 1 FROM moderation_actions AS b
               WHERE b.tenant = $1 AND b.subject = $2 AND b.kind = 'ban' AND b.rule = 'underage'
                 AND b.level = 'instance' AND b.given_by_kind = 'system' AND b.lifted_at IS NULL)",
    )
    .bind(tenant.as_str())
    .bind(account)
    .execute(&mut **tx)
    .await?
    .rows_affected()
        == 1;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO sessions (tenant, token_hash, id, account, expires_at, device, place)
         VALUES ($1, $2, $3, $4, now() + make_interval(days => $5), $6, $7)",
    )
    .bind(tenant.as_str())
    .bind(token_hash)
    .bind(id)
    .bind(account)
    .bind(SESSION_MAX_DAYS)
    .bind(device)
    .bind(place)
    .execute(&mut **tx)
    .await?;
    Ok((id, cancelled))
}

/// The account and session a session token signs in, if it's still good, and marks it used, from
/// `place` if that's known.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn check_session(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    token_hash: &[u8],
    place: Option<&str>,
) -> Result<Option<(Uuid, Uuid)>, sqlx::Error> {
    sqlx::query_as(
        "UPDATE sessions SET last_used_at = now(), place = coalesce($4, place)
         WHERE tenant = $1 AND token_hash = $2
           AND expires_at > now()
           AND last_used_at > now() - make_interval(days => $3)
         RETURNING account, id",
    )
    .bind(tenant.as_str())
    .bind(token_hash)
    .bind(SESSION_IDLE_DAYS)
    .bind(place)
    .fetch_optional(&mut **tx)
    .await
}

/// Ends the session a token signs in.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn end_session_by_token(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    token_hash: &[u8],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE tenant = $1 AND token_hash = $2")
        .bind(tenant.as_str())
        .bind(token_hash)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Ends one of an account's sessions. Returns whether it had one by that id.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn end_session(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    session: Uuid,
) -> Result<bool, sqlx::Error> {
    let ended = sqlx::query("DELETE FROM sessions WHERE tenant = $1 AND account = $2 AND id = $3")
        .bind(tenant.as_str())
        .bind(account)
        .bind(session)
        .execute(&mut **tx)
        .await?
        .rows_affected();
    Ok(ended == 1)
}

/// Ends every one of an account's sessions but `keep`, if given.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn end_sessions(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    keep: Option<Uuid>,
) -> Result<u64, sqlx::Error> {
    Ok(sqlx::query(
        "DELETE FROM sessions
         WHERE tenant = $1 AND account = $2 AND id IS DISTINCT FROM $3",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(keep)
    .execute(&mut **tx)
    .await?
    .rows_affected())
}

/// An account's sessions that still work, most recently used first.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn sessions(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<SessionRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, device, place, extract(epoch FROM created_at)::bigint AS created,
                extract(epoch FROM last_used_at)::bigint AS last_used
         FROM sessions
         WHERE tenant = $1 AND account = $2
           AND expires_at > now()
           AND last_used_at > now() - make_interval(days => $3)
         ORDER BY last_used_at DESC, id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(SESSION_IDLE_DAYS)
    .fetch_all(&mut **tx)
    .await
}
