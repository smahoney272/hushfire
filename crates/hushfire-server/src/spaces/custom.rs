//! Roles a space makes for itself, and its own names for the built-in ones
//! ([ADR 0061](../../../../docs/adr/0061-custom-roles.md)). Its groups use them too.
//!
//! Everything that changes one locks the space first, so nobody is given a role while what it allows changes.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use super::discord_roles::protocol::FollowingRole;
use super::discord_roles::store::{by_hand, follows};
use super::protocol::{CustomRoleView, NamedRole, PlaceRoles};
use super::store::{
    Refused, SpaceError, Tx, adult, check_vetted, held, locked_access, log_change, space_of,
};
use super::{Permission, Place, SpaceId, SpaceRole};
use crate::moderation::audit::log;
use crate::moderation::{Audited, Role};
use crate::names::fold;
use crate::safety::{AgeBand, UnknownValue};
use crate::tenant::TenantId;

/// The most roles a space can make.
pub const MOST_ROLES: usize = 20;
/// The most characters in a role's name.
pub const MAX_ROLE_NAME: usize = 30;

/// Something a custom role can let people do. Deleting a place, and choosing who has which role, always take
/// a built-in one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Can {
    /// Open games there and run them.
    RunGames,
    /// Open games there, and run them beside someone who may run them alone.
    RunBeside,
    /// Deal with its reports, and act on people's behaviour.
    Moderate,
    /// Let people in, and take out those with no role.
    ManageMembers,
    /// Change its settings and its name.
    ChangeSettings,
    /// Add groups to a space.
    AddGroups,
    /// Add game packs to a space.
    AddPacks,
    /// Read its part of the audit log.
    ReadLog,
}

impl Can {
    /// Everything one can.
    pub const ALL: [Self; 8] = [
        Self::RunGames,
        Self::RunBeside,
        Self::Moderate,
        Self::ManageMembers,
        Self::ChangeSettings,
        Self::AddGroups,
        Self::AddPacks,
        Self::ReadLog,
    ];

    /// The permission it gives.
    #[must_use]
    pub const fn permission(self) -> Permission {
        match self {
            Self::RunGames => Permission::RunGames,
            Self::RunBeside => Permission::RunBeside,
            Self::Moderate => Permission::Moderate,
            Self::ManageMembers => Permission::ManageMembers,
            Self::ChangeSettings => Permission::ChangeSettings,
            Self::AddGroups => Permission::AddGroups,
            Self::AddPacks => Permission::AddPacks,
            Self::ReadLog => Permission::ReadLog,
        }
    }

    /// As it's stored.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RunGames => "run-games",
            Self::RunBeside => "run-beside",
            Self::Moderate => "moderate",
            Self::ManageMembers => "manage-members",
            Self::ChangeSettings => "change-settings",
            Self::AddGroups => "add-groups",
            Self::AddPacks => "add-packs",
            Self::ReadLog => "read-log",
        }
    }

    /// Reads a stored one.
    ///
    /// # Errors
    ///
    /// Returns [`UnknownValue`] if it isn't one.
    pub fn parse(stored: &str) -> Result<Self, UnknownValue> {
        Self::ALL
            .into_iter()
            .find(|can| can.as_str() == stored)
            .ok_or_else(|| UnknownValue(stored.to_owned()))
    }
}

/// A role a space made, by what it does.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CustomRole {
    /// Its id.
    pub id: Uuid,
    /// What it lets someone do where it was given, and everywhere below. With nothing, it's only a label.
    pub can: BTreeSet<Can>,
}

impl CustomRole {
    /// Whether it takes an adult. A Narrator can be younger, so running games doesn't. The rest reads reports or
    /// what's been done about people, or decides who's among them.
    #[must_use]
    pub fn for_adults(&self) -> bool {
        self.can
            .iter()
            .any(|can| !matches!(can, Can::RunGames | Can::RunBeside))
    }

    pub(super) fn allows(&self, permission: Permission) -> bool {
        // A label doesn't open the groups that only their members know about.
        (permission == Permission::TakePart && !self.can.is_empty())
            // Whoever may run games alone may run them beside someone.
            || (permission == Permission::RunBeside && self.can.contains(&Can::RunGames))
            || self.can.iter().any(|can| can.permission() == permission)
    }
}

/// A role as someone asks for it to be. Its name is checked by whoever calls this.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted<'a> {
    /// What to call it.
    pub name: &'a str,
    /// What it lets people do.
    pub can: BTreeSet<Can>,
}

fn decode(error: UnknownValue) -> sqlx::Error {
    sqlx::Error::Decode(Box::new(error))
}

fn parse(can: &[String]) -> Result<BTreeSet<Can>, sqlx::Error> {
    can.iter()
        .map(|can| Can::parse(can).map_err(decode))
        .collect()
}

fn stored(can: &BTreeSet<Can>) -> Vec<&'static str> {
    can.iter().map(|can| can.as_str()).collect()
}

/// The custom roles someone has at one place, not counting any above it.
pub(super) async fn held_at(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    place: Uuid,
) -> Result<BTreeSet<CustomRole>, sqlx::Error> {
    let rows: Vec<(Uuid, Vec<String>)> = sqlx::query_as(
        "SELECT c.id, c.can FROM custom_role_holders AS h
         JOIN custom_roles AS c ON c.tenant = $1 AND c.id = h.role
         WHERE h.tenant = $1 AND h.scope = $2 AND h.account = $3",
    )
    .bind(tenant.as_str())
    .bind(place)
    .bind(account)
    .fetch_all(&mut **tx)
    .await?;
    let role = |(id, can): (Uuid, Vec<String>)| {
        Ok(CustomRole {
            id,
            can: parse(&can)?,
        })
    };
    rows.into_iter().map(role).collect()
}

/// A space's roles: its names for the built-in ones, and the ones it made, the first made first.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn roles_of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
) -> Result<PlaceRoles, sqlx::Error> {
    let named: Vec<(String, String)> = sqlx::query_as(
        "SELECT role, name FROM role_names WHERE tenant = $1 AND scope = $2 ORDER BY role",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .fetch_all(&mut **tx)
    .await?;
    let made: Vec<(Uuid, String, Vec<String>)> = sqlx::query_as(
        "SELECT id, name, can FROM custom_roles WHERE tenant = $1 AND scope = $2
         ORDER BY made_at, id",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .fetch_all(&mut **tx)
    .await?;
    let named = named.into_iter().map(|(role, name)| {
        let role = SpaceRole::parse(&role).map_err(decode)?;
        Ok(NamedRole { role, name })
    });
    let made = made.into_iter().map(|(id, name, can)| {
        let can = parse(&can)?;
        Ok(CustomRoleView { id, name, can })
    });
    Ok(PlaceRoles {
        named: named.collect::<Result<_, sqlx::Error>>()?,
        custom: made.collect::<Result<_, sqlx::Error>>()?,
    })
}

/// Refuses a name that another of the space's roles has, or that a built-in one goes by.
async fn is_free(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
    name: &str,
    but: (Option<Uuid>, Option<SpaceRole>),
) -> Result<(), SpaceError> {
    let key = fold::key(name);
    let (custom, built_in) = but;
    let others = SpaceRole::ALL.into_iter().filter(|r| Some(*r) != built_in);
    let is_built_in = others.map(SpaceRole::as_str).any(|r| fold::key(r) == key);
    let taken: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM custom_roles
                 WHERE tenant = $1 AND scope = $2 AND name_key = $3 AND id IS DISTINCT FROM $4)
             OR EXISTS (SELECT 1 FROM role_names
                 WHERE tenant = $1 AND scope = $2 AND name_key = $3 AND role IS DISTINCT FROM $5)",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(&key)
    .bind(custom)
    .bind(built_in.map(SpaceRole::as_str))
    .fetch_one(&mut **tx)
    .await?;
    if is_built_in || taken {
        return Err(Refused::RoleNameTaken.into());
    }
    Ok(())
}

/// Locks a space for someone who may change its roles.
async fn lock(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    by: Uuid,
    space: SpaceId,
) -> Result<Role, SpaceError> {
    let access = locked_access(tx, tenant, by, Place::Space(space)).await?;
    if !access.may(Permission::ChangeRoles) {
        return Err(Refused::NotAllowed.into());
    }
    Ok(access.acted_as(Permission::ChangeRoles))
}

/// One of a space's own roles, with its name.
async fn find(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
    role: Uuid,
) -> Result<(String, CustomRole), SpaceError> {
    let found: Option<(String, Vec<String>)> = sqlx::query_as(
        "SELECT name, can FROM custom_roles WHERE tenant = $1 AND scope = $2 AND id = $3",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(role)
    .fetch_optional(&mut **tx)
    .await?;
    let (name, can) = found.ok_or(Refused::NoSuchRole)?;
    let can = parse(&can)?;
    Ok((name, CustomRole { id: role, can }))
}

fn logged(name: &str, can: &BTreeSet<Can>) -> serde_json::Value {
    json!({ "name": name, "can": stored(can) })
}

/// Makes a role in a space, for one of its owners, and logs it.
///
/// # Errors
///
/// Returns why it can't be done, or an error if the database fails.
pub async fn make(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    by: Uuid,
    space: SpaceId,
    wanted: &Wanted<'_>,
) -> Result<Uuid, SpaceError> {
    let role = lock(tx, tenant, by, space).await?;
    if roles_of(tx, tenant, space).await?.custom.len() >= MOST_ROLES {
        return Err(Refused::TooManyRoles.into());
    }
    is_free(tx, tenant, space, wanted.name, (None, None)).await?;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO custom_roles (tenant, id, scope, name, name_key, can)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(space.0)
    .bind(wanted.name)
    .bind(fold::key(wanted.name))
    .bind(stored(&wanted.can))
    .execute(&mut **tx)
    .await?;
    let change = (None, Some(logged(wanted.name, &wanted.can)));
    let place = Place::Space(space);
    log_change(tx, tenant, (by, role), place, Audited::RoleMade, change).await?;
    Ok(id)
}

/// Changes what one of a space's roles is called and lets people do, for one of its owners, and logs it.
/// Everyone who has it can do what it says from then on.
///
/// # Errors
///
/// Returns why it can't be done, or an error if the database fails.
pub async fn edit(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    by: Uuid,
    space: SpaceId,
    id: Uuid,
    wanted: &Wanted<'_>,
) -> Result<(), SpaceError> {
    let role = lock(tx, tenant, by, space).await?;
    let (name, before) = find(tx, tenant, space, id).await?;
    if name == wanted.name && before.can == wanted.can {
        return Ok(());
    }
    is_free(tx, tenant, space, wanted.name, (Some(id), None)).await?;
    let after = CustomRole {
        id,
        can: wanted.can.clone(),
    };
    if after.for_adults() && has_a_minor(tx, tenant, id).await? {
        return Err(Refused::HeldByMinor.into());
    }
    if after.for_adults() && follows(tx, tenant, id).await? {
        return Err(Refused::FollowsDiscord.into());
    }
    sqlx::query(
        "UPDATE custom_roles SET name = $3, name_key = $4, can = $5 WHERE tenant = $1 AND id = $2",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(wanted.name)
    .bind(fold::key(wanted.name))
    .bind(stored(&after.can))
    .execute(&mut **tx)
    .await?;
    let change = (
        Some(logged(&name, &before.can)),
        Some(logged(wanted.name, &after.can)),
    );
    let place = Place::Space(space);
    log_change(tx, tenant, (by, role), place, Audited::RoleEdited, change).await?;
    Ok(())
}

async fn has_a_minor(tx: &mut Tx<'_>, tenant: &TenantId, role: Uuid) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM custom_role_holders AS h
             JOIN accounts AS a ON a.tenant = $1 AND a.id = h.account AND a.age_band <> $3
             WHERE h.tenant = $1 AND h.role = $2)",
    )
    .bind(tenant.as_str())
    .bind(role)
    .bind(AgeBand::Adult.as_str())
    .fetch_one(&mut **tx)
    .await
}

/// Deletes one of a space's roles, for one of its owners, and logs it. Whoever had it has it no longer.
///
/// # Errors
///
/// Returns why it can't be done, or an error if the database fails.
pub async fn delete(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    by: Uuid,
    space: SpaceId,
    id: Uuid,
) -> Result<(), SpaceError> {
    let role = lock(tx, tenant, by, space).await?;
    let (name, was) = find(tx, tenant, space, id).await?;
    sqlx::query("DELETE FROM custom_roles WHERE tenant = $1 AND id = $2")
        .bind(tenant.as_str())
        .bind(id)
        .execute(&mut **tx)
        .await?;
    let change = (Some(logged(&name, &was.can)), None);
    let place = Place::Space(space);
    log_change(tx, tenant, (by, role), place, Audited::RoleDeleted, change).await?;
    Ok(())
}

/// Changes what a space calls a built-in role, for one of its owners, and logs it. With no name, it's what the
/// app calls it again.
///
/// # Errors
///
/// Returns why it can't be done, or an error if the database fails.
pub async fn name_built_in(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    by: Uuid,
    space: SpaceId,
    which: SpaceRole,
    name: Option<&str>,
) -> Result<(), SpaceError> {
    let role = lock(tx, tenant, by, space).await?;
    let before: Option<String> = sqlx::query_scalar(
        "DELETE FROM role_names WHERE tenant = $1 AND scope = $2 AND role = $3 RETURNING name",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(which.as_str())
    .fetch_optional(&mut **tx)
    .await?;
    if let Some(name) = name {
        is_free(tx, tenant, space, name, (None, Some(which))).await?;
        sqlx::query(
            "INSERT INTO role_names (tenant, scope, role, name, name_key)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(tenant.as_str())
        .bind(space.0)
        .bind(which.as_str())
        .bind(name)
        .bind(fold::key(name))
        .execute(&mut **tx)
        .await?;
    }
    if before.as_deref() == name {
        return Ok(());
    }
    let said = |name: Option<&str>| Some(json!({ "roles": [which.as_str()], "name": name }));
    let change = (said(before.as_deref()), said(name));
    let place = Place::Space(space);
    log_change(tx, tenant, (by, role), place, Audited::RoleRenamed, change).await?;
    Ok(())
}

/// Gives someone in a place one of its space's roles, or takes it away, and logs it. Anyone can give up their
/// own.
///
/// # Errors
///
/// Returns why it can't be done, or an error if the database fails.
pub async fn give(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    by: Uuid,
    place: Place,
    whom: Uuid,
    (id, has): (Uuid, bool),
) -> Result<(), SpaceError> {
    let access = locked_access(tx, tenant, by, place).await?;
    let space = space_of(tx, tenant, place)
        .await?
        .ok_or(Refused::NoSuchPlace)?;
    let (_, role) = find(tx, tenant, space, id).await?;
    if !(access.may_give_custom(&role) || (by == whom && !has)) {
        return Err(Refused::NotAllowed.into());
    }
    let theirs = held(tx, tenant, whom, place.id()).await?;
    if !theirs.member {
        return Err(Refused::NotAMember.into());
    }
    if theirs.custom.contains(&role) == has {
        return Ok(());
    }
    if has && role.for_adults() && !adult(tx, tenant, whom).await? {
        return Err(Refused::Under18.into());
    }
    if has {
        check_vetted(tx, tenant, whom, place).await?;
        by_hand(tx, tenant, place, whom, FollowingRole::Custom(id)).await?;
    }
    let before = names_at(tx, tenant, whom, place).await?;
    let change = if has {
        "INSERT INTO custom_role_holders (tenant, scope, account, role) VALUES ($1, $2, $3, $4)"
    } else {
        "DELETE FROM custom_role_holders
         WHERE tenant = $1 AND scope = $2 AND account = $3 AND role = $4"
    };
    sqlx::query(change)
        .bind(tenant.as_str())
        .bind(place.id())
        .bind(whom)
        .bind(id)
        .execute(&mut **tx)
        .await?;
    let after = names_at(tx, tenant, whom, place).await?;
    let mut entry = super::store::entry(place, by, Role::Admin, Audited::RoleChanged, Some(whom));
    entry.before = Some(json!({ "custom": before }));
    entry.after = Some(json!({ "custom": after }));
    log(tx, tenant, &entry).await?;
    Ok(())
}

/// What the custom roles someone has at a place are called.
pub(super) async fn names_at(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    place: Place,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT c.name FROM custom_role_holders AS h
         JOIN custom_roles AS c ON c.tenant = $1 AND c.id = h.role
         WHERE h.tenant = $1 AND h.scope = $2 AND h.account = $3 ORDER BY c.made_at, c.id",
    )
    .bind(tenant.as_str())
    .bind(place.id())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}
