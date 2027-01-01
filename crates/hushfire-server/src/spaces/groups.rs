//! The groups in a space: who can see each, how people get in, and who's in it.

use std::collections::BTreeMap;

use uuid::Uuid;

use super::protocol::GroupInSpace;
use super::store::Tx;
use super::{Access, GroupId, Joining, Permission, Place, SpaceId, store};
use crate::moderation::Audited;
use crate::tenant::TenantId;

/// What each of a space's groups is called.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn names(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
) -> Result<BTreeMap<Uuid, String>, sqlx::Error> {
    let rows: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT id, name FROM scopes WHERE tenant = $1 AND parent = $2")
            .bind(tenant.as_str())
            .bind(space.0)
            .fetch_all(&mut **tx)
            .await?;
    Ok(rows.into_iter().collect())
}

/// The most groups a space can have. They're all listed on its page.
pub const MOST_GROUPS: i64 = 100;

/// A group, apart from who's in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About {
    /// The space it's in.
    pub space: SpaceId,
    /// What that's called.
    pub space_name: String,
    /// What the group is called.
    pub name: String,
    /// How people get in.
    pub joining: Joining,
    /// The secret in its link, if there is one.
    pub invite: Option<String>,
}

fn joining(stored: &str) -> Result<Joining, sqlx::Error> {
    Joining::parse(stored).map_err(|error| sqlx::Error::Decode(Box::new(error)))
}

/// A group's names, how people get in, and its link.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn about(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    group: GroupId,
) -> Result<Option<About>, sqlx::Error> {
    let row: Option<(Uuid, String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT s.id, s.name, g.name, g.joining, g.invite FROM scopes AS g
         JOIN scopes AS s ON s.tenant = $1 AND s.id = g.parent
         WHERE g.tenant = $1 AND g.id = $2",
    )
    .bind(tenant.as_str())
    .bind(group.0)
    .fetch_optional(&mut **tx)
    .await?;
    row.map(|(space, space_name, name, stored, invite)| {
        Ok(About {
            space: SpaceId(space),
            space_name,
            name,
            joining: joining(&stored)?,
            invite,
        })
    })
    .transpose()
}

/// The groups in a space that an account can see, the first made first: those anyone there can join, and
/// those it's in. With `all`, every one, for someone whose role in the space [reaches
/// them](Access::reaches_groups).
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn seen_by(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
    account: Uuid,
    all: bool,
) -> Result<Vec<GroupInSpace>, sqlx::Error> {
    let rows: Vec<(Uuid, String, String, i64, bool)> = sqlx::query_as(
        "SELECT id, name, joining, members, joined FROM (
             SELECT g.id, g.name, g.joining, g.created_at,
                 (SELECT count(*) FROM scope_members AS m
                     WHERE m.tenant = $1 AND m.scope = g.id) AS members,
                 EXISTS (SELECT 1 FROM scope_members AS m
                     WHERE m.tenant = $1 AND m.scope = g.id AND m.account = $3) AS joined
             FROM scopes AS g WHERE g.tenant = $1 AND g.parent = $2
         ) AS found
         WHERE joined OR joining = 'open' OR $4 ORDER BY created_at, id",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(account)
    .bind(all)
    .fetch_all(&mut **tx)
    .await?;
    rows.into_iter()
        .map(|(id, name, stored, members, joined)| {
            Ok(GroupInSpace {
                id,
                name,
                joining: joining(&stored)?,
                members,
                joined,
            })
        })
        .collect()
}

/// Whether a space has as many groups as it can. It has to be locked, or two could both be the last.
pub(super) async fn is_full(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
) -> Result<bool, sqlx::Error> {
    let there: i64 =
        sqlx::query_scalar("SELECT count(*) FROM scopes WHERE tenant = $1 AND parent = $2")
            .bind(tenant.as_str())
            .bind(space.0)
            .fetch_one(&mut **tx)
            .await?;
    Ok(there >= MOST_GROUPS)
}

/// Changes how people get into a group, and logs it. Its link stops when it no longer needs one.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(super) async fn set_joining(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    by: Uuid,
    access: &Access,
    group: GroupId,
    change: (Joining, Joining),
) -> Result<(), sqlx::Error> {
    let (before, after) = change;
    if before == after {
        return Ok(());
    }
    sqlx::query(
        "UPDATE scopes SET joining = $3, invite = NULL
         WHERE tenant = $1 AND id = $2 AND kind = 'group'",
    )
    .bind(tenant.as_str())
    .bind(group.0)
    .bind(after.as_str())
    .execute(&mut **tx)
    .await?;
    let role = access.acted_as(Permission::ChangeSettings);
    let said = |joining: Joining| Some(serde_json::json!({ "joining": joining.as_str() }));
    let place = Place::Group(group);
    store::log_change(
        tx,
        tenant,
        (by, role),
        place,
        Audited::JoiningChanged,
        (said(before), said(after)),
    )
    .await
}
