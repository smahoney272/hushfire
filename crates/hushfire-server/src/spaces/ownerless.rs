//! Spaces with nobody to run them, because every owner deleted their account, is banned or isn't
//! vetted for a teens-only space, and who could
//! ([ADR 0058](../../../../docs/adr/0058-overseeing-spaces.md)). Giving one an owner is
//! [`change_role`](super::store::change_role)'s.

use uuid::Uuid;

use super::{SpaceId, SpaceRole};
use crate::moderation::store::{Tx, decode};
use crate::safety::AgeBand;
use crate::tenant::TenantId;

/// Narrows accounts `$who` in tenant `$1` to those banned now from the instance or the space `$space`.
macro_rules! banned {
    ($who:literal, $space:literal) => {
        concat!(
            "EXISTS (
                 SELECT 1 FROM moderation_actions AS b
                 WHERE b.tenant = $1 AND b.kind = 'ban' AND b.subject = ",
            $who,
            " AND (b.level = 'instance' OR b.scope = ",
            $space,
            "::text) AND b.lifted_at IS NULL AND (b.ends_at IS NULL OR b.ends_at > now()))"
        )
    };
}

/// Spaces `s` in tenant `$1` with no owner who may run it.
macro_rules! ownerless {
    ($columns:expr, $after:literal) => {
        concat!(
            "SELECT ",
            $columns,
            " FROM scopes AS s WHERE s.tenant = $1 AND s.kind = 'space' AND NOT EXISTS (
                 SELECT 1 FROM scope_roles AS r
                 WHERE r.tenant = $1 AND r.scope = s.id AND r.role = 'owner' AND NOT ",
            banned!("r.account", "s.id"),
            " AND (NOT s.teens_only OR runs_teens_spaces($1, r.account, s.id)))",
            $after
        )
    };
}

/// A space without an owner.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Ownerless {
    /// Its id.
    pub id: Uuid,
    /// What it's called.
    pub name: String,
    /// How many people are in it.
    pub members: i64,
    /// Whether it has an owner, who's banned.
    pub owner_banned: bool,
    /// Whether it's a teens-only space, with an owner who isn't banned but may no longer run one.
    pub owner_not_vetted: bool,
}

/// How many spaces have no owner.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn count(tx: &mut Tx<'_>, tenant: &TenantId) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(ownerless!("count(*)", ""))
        .bind(tenant.as_str())
        .fetch_one(&mut **tx)
        .await
}

/// The spaces with no owner, the first made first.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn list(tx: &mut Tx<'_>, tenant: &TenantId) -> Result<Vec<Ownerless>, sqlx::Error> {
    sqlx::query_as(ownerless!(
        concat!(
        "s.id, s.name,
         (SELECT count(*) FROM scope_members AS m WHERE m.tenant = $1 AND m.scope = s.id) AS members,
         EXISTS (SELECT 1 FROM scope_roles AS o
                 WHERE o.tenant = $1 AND o.scope = s.id AND o.role = 'owner' AND ",
        banned!("o.account", "s.id"),
        ") AS owner_banned,
         EXISTS (SELECT 1 FROM scope_roles AS o
                 WHERE o.tenant = $1 AND o.scope = s.id AND o.role = 'owner' AND NOT ",
        banned!("o.account", "s.id"),
        ") AS owner_not_vetted"),
        " ORDER BY s.created_at, s.id"
    ))
    .bind(tenant.as_str())
    .fetch_all(&mut **tx)
    .await
}

/// Someone who could own a space.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// Their account.
    pub account: Uuid,
    /// Which member they are.
    pub member: Uuid,
    /// What they're called there.
    pub name: String,
    /// The most they can do there now, if they have a role.
    pub role: Option<SpaceRole>,
}

#[derive(sqlx::FromRow)]
struct CandidateColumns {
    account: Uuid,
    member: Uuid,
    name: String,
    roles: Vec<String>,
}

/// The adults in a space who aren't banned, and may run it, those who can do the most there first, and then the first joined.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a role it doesn't know.
pub async fn candidates(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
) -> Result<Vec<Candidate>, sqlx::Error> {
    let rows: Vec<CandidateColumns> = sqlx::query_as(concat!(
        "SELECT m.account, m.id AS member, m.name, ARRAY(
             SELECT r.role FROM scope_roles AS r
             WHERE r.tenant = $1 AND r.scope = $2 AND r.account = m.account) AS roles
         FROM scope_members AS m
         JOIN accounts AS a ON a.tenant = $1 AND a.id = m.account AND a.age_band = $3
         JOIN scopes AS s ON s.tenant = $1 AND s.id = $2
             AND (NOT s.teens_only OR runs_teens_spaces($1, m.account, s.id))
         WHERE m.tenant = $1 AND m.scope = $2 AND NOT ",
        banned!("m.account", "m.scope"),
        " ORDER BY m.joined_at, m.id"
    ))
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(AgeBand::Adult.as_str())
    .fetch_all(&mut **tx)
    .await?;
    let mut found = rows
        .into_iter()
        .map(|row| {
            let roles = row.roles.iter().map(|role| SpaceRole::parse(role));
            let roles = roles.collect::<Result<Vec<_>, _>>().map_err(decode)?;
            Ok(Candidate {
                account: row.account,
                member: row.member,
                name: row.name,
                role: roles.into_iter().min(),
            })
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()?;
    // A role's order is from the most it can do, and having none comes last.
    found.sort_by_key(|one| (one.role.is_none(), one.role));
    Ok(found)
}
