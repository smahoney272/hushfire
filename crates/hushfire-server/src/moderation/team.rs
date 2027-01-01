//! The instance's team: who may see reports and act on them.
//!
//! The server can only read who is in it, and ask a database function to add or remove a moderator or an
//! auditor for an operator
//! ([ADR 0054](../../../../docs/adr/0054-the-team-in-the-console.md)). Making or removing an operator
//! takes `hushfire-server team`, which connects as the tables' owner.

use sqlx::PgPool;
use uuid::Uuid;

use super::audit::{NewEntry, log};
use super::store::{Tx, decode};
use super::{Actor, Audited, Role, Scope, Someone, UnknownValue, actions};
use crate::db;
use crate::safety::AgeBand;
use crate::tenant::TenantId;

/// An account's role in the team, if it has one. Someone who's banned has none.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a role it doesn't know.
pub async fn role_of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Option<Role>, sqlx::Error> {
    let role: Option<String> =
        sqlx::query_scalar("SELECT role FROM instance_team WHERE tenant = $1 AND account = $2")
            .bind(tenant.as_str())
            .bind(account)
            .fetch_optional(&mut **tx)
            .await?;
    let Some(role) = role else { return Ok(None) };
    if actions::ban(tx, tenant, account).await?.is_some() {
        return Ok(None);
    }
    Role::parse(&role).map(Some).map_err(decode)
}

/// An account's role in the team, as [`role_of`] finds it.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a role it doesn't know.
pub async fn role(
    db: &PgPool,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Option<Role>, sqlx::Error> {
    let mut tx = db::begin(db, tenant).await?;
    let role = role_of(&mut tx, tenant, account).await?;
    tx.commit().await?;
    Ok(role)
}

/// Whether an account is an operator who isn't banned.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a role it doesn't know.
pub async fn is_operator(
    db: &PgPool,
    tenant: &TenantId,
    account: Uuid,
) -> Result<bool, sqlx::Error> {
    Ok(role(db, tenant, account).await? == Some(Role::Operator))
}

/// Whether an account is in the team, banned or not.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn has(tx: &mut Tx<'_>, tenant: &TenantId, account: Uuid) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM instance_team WHERE tenant = $1 AND account = $2)",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_one(&mut **tx)
    .await
}

/// Everyone in the team, with an email address to know them by if they have one.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn members(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
) -> Result<Vec<(Uuid, String, Option<String>)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT t.account, t.role, min(m.subject) FROM instance_team AS t
         LEFT JOIN account_methods AS m
             ON m.tenant = $1 AND m.account = t.account AND m.kind = 'email'
         WHERE t.tenant = $1 GROUP BY t.account, t.role, t.added_at ORDER BY t.added_at, t.account",
    )
    .bind(tenant.as_str())
    .fetch_all(&mut **tx)
    .await
}

/// The account with this id or email address.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn find(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    who: &str,
) -> Result<Option<Uuid>, sqlx::Error> {
    if let Ok(id) = who.parse::<Uuid>() {
        return sqlx::query_scalar("SELECT id FROM accounts WHERE tenant = $1 AND id = $2")
            .bind(tenant.as_str())
            .bind(id)
            .fetch_optional(&mut **tx)
            .await;
    }
    let address = crate::account::secret::normalise_address(who);
    sqlx::query_scalar(
        "SELECT account FROM account_methods
         WHERE tenant = $1 AND kind = 'email' AND subject = $2",
    )
    .bind(tenant.as_str())
    .bind(address)
    .fetch_optional(&mut **tx)
    .await
}

/// What became of an operator's change to the team.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Appointed {
    /// It's as they asked, and in the audit log if that changed anything.
    Done,
    /// There's no such account.
    NoAccount,
    /// It would change an operator, which takes the `team` command.
    Operator,
    /// They'd be a moderator, and their account isn't an adult's.
    Under18,
    /// Whoever asked isn't an operator.
    NotAllowed,
}

/// Whether an account's age lets it have this role: a moderator reads reports of abuse, so is 18 or
/// over.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn old_enough(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    role: Option<Role>,
) -> Result<bool, sqlx::Error> {
    if role != Some(Role::Moderator) {
        return Ok(true);
    }
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM accounts WHERE tenant = $1 AND id = $2 AND age_band = $3)",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(AgeBand::Adult.as_str())
    .fetch_one(&mut **tx)
    .await
}

/// Makes `who` a moderator or an auditor for the operator `by`, or takes them out of the team with
/// `None`. The database checks it and writes the audit log.
///
/// # Errors
///
/// Returns an error if the database fails, or the role is any other.
pub async fn appoint(
    tx: &mut Tx<'_>,
    by: Uuid,
    who: Uuid,
    role: Option<Role>,
) -> Result<Appointed, sqlx::Error> {
    let said: String = sqlx::query_scalar("SELECT change_team($1, $2, $3)")
        .bind(by)
        .bind(who)
        .bind(role.map(Role::as_str))
        .fetch_one(&mut **tx)
        .await?;
    match said.as_str() {
        "done" => Ok(Appointed::Done),
        "no-account" => Ok(Appointed::NoAccount),
        "operator" => Ok(Appointed::Operator),
        "under-18" => Ok(Appointed::Under18),
        "not-allowed" => Ok(Appointed::NotAllowed),
        _ => Err(decode(UnknownValue(said))),
    }
}

/// Gives an account a role in the team, or takes it out with `None`, and writes that in the audit
/// log. Only the tables' owner can. It doesn't ask [`old_enough`].
///
/// # Errors
///
/// Returns an error if the database fails, or the role isn't one the team has.
pub async fn set_role(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    role: Option<Role>,
) -> Result<(), sqlx::Error> {
    let before: Option<String> =
        sqlx::query_scalar("SELECT role FROM instance_team WHERE tenant = $1 AND account = $2")
            .bind(tenant.as_str())
            .bind(account)
            .fetch_optional(&mut **tx)
            .await?;
    let after = role.map(Role::as_str);
    if before.as_deref() == after {
        return Ok(());
    }
    if let Some(role) = after {
        sqlx::query(
            "INSERT INTO instance_team (tenant, account, role) VALUES ($1, $2, $3)
             ON CONFLICT (tenant, account) DO UPDATE SET role = EXCLUDED.role
             WHERE instance_team.tenant = $1",
        )
        .bind(tenant.as_str())
        .bind(account)
        .bind(role)
        .execute(&mut **tx)
        .await?;
    } else {
        sqlx::query("DELETE FROM instance_team WHERE tenant = $1 AND account = $2")
            .bind(tenant.as_str())
            .bind(account)
            .execute(&mut **tx)
            .await?;
    }
    let entry = NewEntry {
        scope: Scope::Instance,
        by: Actor::System,
        action: Audited::TeamChanged,
        target: Some(Someone::Account(account)),
        thing: None,
        before: before.map(|role| serde_json::json!({ "role": role })),
        after: after.map(|role| serde_json::json!({ "role": role })),
        reason: None,
        report: None,
    };
    log(tx, tenant, &entry).await
}
