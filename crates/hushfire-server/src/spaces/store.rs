//! Spaces, groups, members and roles in the database.
//!
//! Anything that changes who's in charge locks the space first, so two changes at once can't leave it
//! with no owner, and what someone may do can't change while they do it.

use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::discord_roles::protocol::FollowingRole;
use super::discord_roles::store::by_hand;
use super::{
    Access, At, GroupId, Held, Joining, KeptOut, Permission, Place, SpaceId, SpaceRole, custom,
    groups,
};
use crate::account::profile;
use crate::moderation::audit::{NewEntry, log};
use crate::moderation::{Actor, Audited, Role, Scope, Someone, team};
use crate::news;
use crate::safety::{Level, safeguarding};
use crate::tenant::TenantId;

pub(super) type Tx<'a> = Transaction<'a, Postgres>;

/// Why something wasn't done in a space or a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    /// There's no such place.
    #[error("there's no such space or group")]
    NoSuchPlace,
    /// Their roles don't let them.
    #[error("they aren't allowed to do that here")]
    NotAllowed,
    /// The other person isn't a member of it, or of the space a group is in.
    #[error("they aren't a member")]
    NotAMember,
    /// It would leave the space with nobody to answer for it.
    #[error("a space has to keep an owner")]
    LastOwner,
    /// It takes an adult.
    #[error("they have to be 18 or over")]
    Under18,
    /// They own as many spaces as they can.
    #[error("they own as many spaces as they can")]
    TooManySpaces,
    /// Only the instance's operators make spaces.
    #[error("only operators make spaces here")]
    OperatorsOnly,
    /// Someone in the space is called that.
    #[error("someone there has that name")]
    NameTaken,
    /// It has as many people as it can.
    #[error("the space is full")]
    Full,
    /// It has as many groups as it can.
    #[error("the space has as many groups as it can")]
    TooManyGroups,
    /// The space has no such role.
    #[error("the space has no such role")]
    NoSuchRole,
    /// It has as many roles of its own as it can.
    #[error("the space has as many roles of its own as it can")]
    TooManyRoles,
    /// Another role there is called that.
    #[error("another role there has that name")]
    RoleNameTaken,
    /// It's a teens-only space, and this adult hasn't been vetted as its rules ask.
    #[error("adults have to be vetted to help run a teens-only space")]
    NotVetted,
    /// Someone under 18 has the role, and it would take an adult.
    #[error("someone under 18 has that role")]
    HeldByMinor,
    /// The role follows one on Discord, so it can only be for running games.
    #[error("the role follows one on Discord")]
    FollowsDiscord,
}

/// Why something in a space or a group failed.
#[derive(Debug, thiserror::Error)]
pub enum SpaceError {
    /// It isn't allowed.
    #[error(transparent)]
    Refused(#[from] Refused),
    /// The database failed, or holds a value this build doesn't know.
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
}

/// What to do with someone's role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoleChange {
    /// Give it to them.
    Give(SpaceRole),
    /// Take it away.
    Take(SpaceRole),
}

/// Whose a place is, as it's stored.
#[derive(Debug, sqlx::FromRow)]
struct Row {
    kind: String,
    parent: Option<Uuid>,
    account: Option<Uuid>,
    teens_only: bool,
}

async fn row(tx: &mut Tx<'_>, tenant: &TenantId, place: Place) -> Result<Option<Row>, sqlx::Error> {
    let found: Option<Row> = sqlx::query_as(
        "SELECT kind, parent, account, teens_only FROM scopes WHERE tenant = $1 AND id = $2",
    )
    .bind(tenant.as_str())
    .bind(place.id())
    .fetch_optional(&mut **tx)
    .await?;
    // An id of the other kind isn't this place.
    Ok(found.filter(|row| (row.kind == "group") == matches!(place, Place::Group(_))))
}

/// The space or group with an id, unless it's a personal space or there isn't one.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn find(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    id: Uuid,
) -> Result<Option<Place>, sqlx::Error> {
    let kind: Option<String> =
        sqlx::query_scalar("SELECT kind FROM scopes WHERE tenant = $1 AND id = $2")
            .bind(tenant.as_str())
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?;
    Ok(match kind.as_deref() {
        Some("space") => Some(Place::Space(SpaceId(id))),
        Some("group") => Some(Place::Group(GroupId(id))),
        _ => None,
    })
}

/// Whether an account is in a place.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn is_member(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    place: Place,
) -> Result<bool, sqlx::Error> {
    Ok(held(tx, tenant, account, place.id()).await?.member)
}

/// The space a place is in, or is.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn space_of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    place: Place,
) -> Result<Option<SpaceId>, sqlx::Error> {
    let found = row(tx, tenant, place).await?;
    Ok(found.map(|row| SpaceId(row.parent.unwrap_or(place.id()))))
}

/// An account's personal space, which every account has.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn personal_space(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Option<SpaceId>, sqlx::Error> {
    let id = sqlx::query_scalar("SELECT id FROM scopes WHERE tenant = $1 AND account = $2")
        .bind(tenant.as_str())
        .bind(account)
        .fetch_optional(&mut **tx)
        .await?;
    Ok(id.map(SpaceId))
}

pub(super) async fn held(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    place: Uuid,
) -> Result<Held, sqlx::Error> {
    let roles: Vec<Option<String>> = sqlx::query_scalar(
        "SELECT r.role FROM scope_members AS m
         LEFT JOIN scope_roles AS r
             ON r.tenant = m.tenant AND r.scope = m.scope AND r.account = m.account
         WHERE m.tenant = $1 AND m.scope = $2 AND m.account = $3",
    )
    .bind(tenant.as_str())
    .bind(place)
    .bind(account)
    .fetch_all(&mut **tx)
    .await?;
    let member = !roles.is_empty();
    let roles = roles.iter().flatten().map(|role| SpaceRole::parse(role));
    let roles = roles
        .collect::<Result<_, _>>()
        .map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
    let custom = custom::held_at(tx, tenant, account, place).await?;
    Ok(Held {
        member,
        roles,
        custom,
    })
}

/// The highest level of a place's chain an account is banned from.
async fn banned(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    space: SpaceId,
    place: Place,
) -> Result<Option<Level>, sqlx::Error> {
    let levels: Vec<String> = sqlx::query_scalar(
        "SELECT level FROM moderation_actions
         WHERE tenant = $1 AND subject = $2 AND kind = 'ban'
           AND lifted_at IS NULL AND (ends_at IS NULL OR ends_at > now())
           AND (level = 'instance' OR (level = 'space' AND scope = $3)
                OR (level = 'group' AND scope = $4))",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(space.0.to_string())
    .bind(place.id().to_string())
    .fetch_all(&mut **tx)
    .await?;
    let levels = levels.iter().map(|level| match level.as_str() {
        "instance" => Level::Instance,
        "space" => Level::Space,
        _ => Level::Group,
    });
    Ok(levels.min())
}

/// Whether a place is for teens only.
pub(super) async fn is_teens_only(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    place: Place,
) -> Result<bool, sqlx::Error> {
    Ok(row(tx, tenant, place)
        .await?
        .is_some_and(|row| row.teens_only))
}

/// Why an account with this in a teens-only space is kept out of it, if it is.
async fn kept_out(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    place: Place,
    at: &At,
) -> Result<Option<KeptOut>, sqlx::Error> {
    let (At::Space(space) | At::Group { space, .. }) = at else {
        return Ok(None);
    };
    if !adult(tx, tenant, account).await? {
        return Ok(None);
    }
    if !safeguarding::may_run(tx, tenant, account, Some(place.id())).await? {
        return Ok(Some(KeptOut::NotVetted));
    }
    let helps = space.allows(Permission::TakePart);
    Ok((!helps).then_some(KeptOut::NoRole))
}

/// Refuses to give an adult a role in a teens-only space unless they may help run it.
pub(super) async fn check_vetted(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    whom: Uuid,
    place: Place,
) -> Result<(), SpaceError> {
    if is_teens_only(tx, tenant, place).await?
        && adult(tx, tenant, whom).await?
        && !safeguarding::may_run(tx, tenant, whom, Some(place.id())).await?
    {
        return Err(Refused::NotVetted.into());
    }
    Ok(())
}

/// What decides what an account may do in a place, or `None` if there's no such place.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a role it doesn't know.
pub async fn access(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    place: Place,
) -> Result<Option<Access>, sqlx::Error> {
    let Some(row) = row(tx, tenant, place).await? else {
        return Ok(None);
    };
    let at = match (row.account, row.parent) {
        (Some(whose), _) => At::Personal {
            own: whose == account,
        },
        (None, None) => At::Space(held(tx, tenant, account, place.id()).await?),
        (None, Some(space)) => At::Group {
            space: held(tx, tenant, account, space).await?,
            group: held(tx, tenant, account, place.id()).await?,
        },
    };
    let space = SpaceId(row.parent.unwrap_or(place.id()));
    let team = team::role_of(tx, tenant, account).await?;
    let (mut out, mut not_their_reports) = (None, false);
    if row.teens_only {
        out = kept_out(tx, tenant, account, place, &at).await?;
        not_their_reports =
            team.is_some() && !safeguarding::may_moderate(tx, tenant, account, place.id()).await?;
    }
    Ok(Some(Access {
        at,
        team,
        banned: banned(tx, tenant, account, space, place).await?,
        kept_out: out,
        not_their_reports,
    }))
}

/// Locks the space a place is in until the transaction ends, and reads someone's access to the place.
pub(super) async fn locked_access(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    place: Place,
) -> Result<Access, SpaceError> {
    let space = space_of(tx, tenant, place)
        .await?
        .ok_or(Refused::NoSuchPlace)?;
    sqlx::query("SELECT 1 FROM scopes WHERE tenant = $1 AND id = $2 FOR UPDATE")
        .bind(tenant.as_str())
        .bind(space.0)
        .execute(&mut **tx)
        .await?;
    let access = access(tx, tenant, account, place).await?;
    access.ok_or_else(|| Refused::NoSuchPlace.into())
}

/// Makes a group in a space, for someone who may. They're its owner, if they're in the space.
///
/// # Errors
///
/// Returns why they can't, or an error if the database fails.
pub async fn make_group(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    by: Uuid,
    space: SpaceId,
    name: &str,
    joining: Joining,
) -> Result<GroupId, SpaceError> {
    let access = locked_access(tx, tenant, by, Place::Space(space)).await?;
    if !access.may(Permission::AddGroups) {
        return Err(Refused::NotAllowed.into());
    }
    if groups::is_full(tx, tenant, space).await? {
        return Err(Refused::TooManyGroups.into());
    }
    let group = GroupId(Uuid::new_v4());
    sqlx::query(
        "INSERT INTO scopes (tenant, id, kind, parent, name, joining, teens_only)
         SELECT $1, $2, 'group', s.id, $4, $5, s.teens_only FROM scopes AS s
         WHERE s.tenant = $1 AND s.id = $3",
    )
    .bind(tenant.as_str())
    .bind(group.0)
    .bind(space.0)
    .bind(name)
    .bind(joining.as_str())
    .execute(&mut **tx)
    .await?;
    join_group(tx, tenant, group, by).await?;
    let role = access.acted_as(Permission::AddGroups);
    found(tx, tenant, by, Place::Group(group), role).await?;
    Ok(group)
}

/// Makes someone the owner of a place that was just made, and logs it.
pub(super) async fn found(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    owner: Uuid,
    place: Place,
    role: Role,
) -> Result<(), sqlx::Error> {
    give(tx, tenant, place, owner, SpaceRole::Owner).await?;
    let entry = entry(place, owner, role, Audited::PlaceMade, None);
    log(tx, tenant, &entry).await
}

/// Puts someone in a group, and returns whether they are now. Only someone in its space can be. Whether
/// they may join is for whoever calls this to check.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn join_group(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    group: GroupId,
    account: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query(
        "INSERT INTO scope_members (tenant, scope, account, kind, parent)
         SELECT s.tenant, s.id, $3, s.kind, s.parent FROM scopes AS s
         JOIN scope_members AS m
             ON m.tenant = $1 AND m.scope = s.parent AND m.account = $3
         WHERE s.tenant = $1 AND s.id = $2 AND s.kind = 'group'
         ON CONFLICT (tenant, scope, account) DO NOTHING",
    )
    .bind(tenant.as_str())
    .bind(group.0)
    .bind(account)
    .execute(&mut **tx)
    .await?;
    Ok(held(tx, tenant, account, group.0).await?.member)
}

/// Whether an account is an adult's.
pub(super) async fn adult(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<bool, sqlx::Error> {
    team::old_enough(tx, tenant, account, Some(Role::Moderator)).await
}

/// Changes the name of a space or a group, and logs it.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(super) async fn rename(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    by: Uuid,
    access: &Access,
    place: Place,
    name: &str,
) -> Result<(), sqlx::Error> {
    let before: Option<String> =
        sqlx::query_scalar("SELECT name FROM scopes WHERE tenant = $1 AND id = $2")
            .bind(tenant.as_str())
            .bind(place.id())
            .fetch_one(&mut **tx)
            .await?;
    if before.as_deref() == Some(name) {
        return Ok(());
    }
    sqlx::query("UPDATE scopes SET name = $3 WHERE tenant = $1 AND id = $2")
        .bind(tenant.as_str())
        .bind(place.id())
        .bind(name)
        .execute(&mut **tx)
        .await?;
    let role = access.acted_as(Permission::ChangeSettings);
    let change = (
        Some(serde_json::json!({ "name": before })),
        Some(serde_json::json!({ "name": name })),
    );
    log_change(tx, tenant, (by, role), place, Audited::PlaceRenamed, change).await
}

/// Deletes a group, or a space with its groups, and logs it. The log keeps its name and its id.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(super) async fn delete(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    by: Uuid,
    access: &Access,
    place: Place,
) -> Result<(), sqlx::Error> {
    news::all_taken_down(tx, tenant, place, by).await?;
    let (name, space): (Option<String>, Option<Uuid>) =
        sqlx::query_as("DELETE FROM scopes WHERE tenant = $1 AND id = $2 RETURNING name, parent")
            .bind(tenant.as_str())
            .bind(place.id())
            .fetch_one(&mut **tx)
            .await?;
    let role = access.acted_as(Permission::Delete);
    let mut was = serde_json::json!({ "name": name });
    if let Some(space) = space {
        // How the space's admins still find the group's entries.
        was["space"] = serde_json::json!(space);
    }
    let change = (Some(was), None);
    log_change(tx, tenant, (by, role), place, Audited::PlaceDeleted, change).await
}

/// Logs a change to a place itself, with what it was before and after.
pub(super) async fn log_change(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    (by, role): (Uuid, Role),
    place: Place,
    action: Audited,
    (before, after): (Option<serde_json::Value>, Option<serde_json::Value>),
) -> Result<(), sqlx::Error> {
    let entry = NewEntry {
        before,
        after,
        ..entry(place, by, role, action, None)
    };
    log(tx, tenant, &entry).await
}

/// Takes someone out of a space or a group, with every role they have there and, from a space, in its
/// groups. Anyone can leave. To take someone else out, `by` needs to be able to take their roles too.
///
/// # Errors
///
/// Returns why it can't be done, or an error if the database fails.
pub async fn remove_member(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    by: Uuid,
    place: Place,
    whom: Uuid,
) -> Result<(), SpaceError> {
    let access = locked_access(tx, tenant, by, place).await?;
    let theirs = held(tx, tenant, whom, place.id()).await?;
    let may = by == whom || (access.may(Permission::ManageMembers) && access.may_take(&theirs));
    if !may {
        return Err(Refused::NotAllowed.into());
    }
    if !theirs.member {
        return Err(Refused::NotAMember.into());
    }
    if theirs.roles.contains(&SpaceRole::Owner) {
        keeps_an_owner(tx, tenant, place, whom).await?;
    }
    profile::keep_name_in(tx, tenant, place.id(), whom, None).await?;
    sqlx::query("DELETE FROM scope_members WHERE tenant = $1 AND scope = $2 AND account = $3")
        .bind(tenant.as_str())
        .bind(place.id())
        .bind(whom)
        .execute(&mut **tx)
        .await?;
    if by != whom {
        let role = access.acted_as(Permission::ManageMembers);
        let entry = entry(place, by, role, Audited::MemberRemoved, Some(whom));
        log(tx, tenant, &entry).await?;
    }
    Ok(())
}

/// Gives a member a role in a space or a group, or takes one away, and logs it. An owner can change any
/// role, and an admin those below theirs. Anyone can give up their own. If a space's last owner deleted
/// their account or is banned, the instance's operator can give it another.
///
/// # Errors
///
/// Returns why it can't be done, or an error if the database fails.
pub async fn change_role(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    by: Uuid,
    place: Place,
    whom: Uuid,
    change: RoleChange,
) -> Result<(), SpaceError> {
    let access = locked_access(tx, tenant, by, place).await?;
    let (RoleChange::Give(role) | RoleChange::Take(role)) = change;
    let rescue = matches!(place, Place::Space(_))
        && change == RoleChange::Give(SpaceRole::Owner)
        && access.team == Some(Role::Operator)
        && !has_owner(tx, tenant, place, None).await?;
    let own = by == whom && matches!(change, RoleChange::Take(_));
    // Others say it, or it would say nothing.
    if by == whom && change == RoleChange::Give(SpaceRole::TrustedNarrator) {
        return Err(Refused::NotAllowed.into());
    }
    if !(access.may_give(role) || own || rescue) {
        return Err(Refused::NotAllowed.into());
    }
    let before = held(tx, tenant, whom, place.id()).await?;
    if !before.member {
        return Err(Refused::NotAMember.into());
    }
    let mut after = before.roles.clone();
    let changed = match change {
        RoleChange::Give(_) => after.insert(role),
        RoleChange::Take(_) => after.remove(&role),
    };
    if !changed {
        return Ok(());
    }
    if let RoleChange::Give(_) = change
        && role.for_adults()
        && !adult(tx, tenant, whom).await?
    {
        return Err(Refused::Under18.into());
    }
    if let RoleChange::Give(_) = change {
        check_vetted(tx, tenant, whom, place).await?;
    }
    if change == RoleChange::Give(SpaceRole::Narrator) {
        by_hand(tx, tenant, place, whom, FollowingRole::Narrator).await?;
    }
    if let RoleChange::Take(_) = change {
        if role == SpaceRole::Owner {
            keeps_an_owner(tx, tenant, place, whom).await?;
        }
        sqlx::query(
            "DELETE FROM scope_roles
             WHERE tenant = $1 AND scope = $2 AND account = $3 AND role = $4",
        )
        .bind(tenant.as_str())
        .bind(place.id())
        .bind(whom)
        .bind(role.as_str())
        .execute(&mut **tx)
        .await?;
    } else {
        give(tx, tenant, place, whom, role).await?;
    }
    let names = |roles: &std::collections::BTreeSet<SpaceRole>| {
        let names: Vec<_> = roles.iter().map(|role| role.as_str()).collect();
        serde_json::json!({ "roles": names })
    };
    let acted = if rescue { Role::Operator } else { Role::Admin };
    let entry = NewEntry {
        before: Some(names(&before.roles)),
        after: Some(names(&after)),
        ..entry(place, by, acted, Audited::RoleChanged, Some(whom))
    };
    log(tx, tenant, &entry).await?;
    Ok(())
}

async fn give(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    place: Place,
    whom: Uuid,
    role: SpaceRole,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO scope_roles (tenant, scope, account, role) VALUES ($1, $2, $3, $4)
         ON CONFLICT (tenant, scope, account, role) DO NOTHING",
    )
    .bind(tenant.as_str())
    .bind(place.id())
    .bind(whom)
    .bind(role.as_str())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Whether a place has an owner who may run it, not counting `but`.
async fn has_owner(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    place: Place,
    but: Option<Uuid>,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM scope_roles AS r
             WHERE r.tenant = $1 AND r.scope = $2 AND r.role = 'owner'
               AND r.account IS DISTINCT FROM $3
               AND NOT EXISTS (
                   SELECT 1 FROM scopes AS s
                   WHERE s.tenant = $1 AND s.id = $2 AND s.teens_only
                     AND NOT runs_teens_spaces($1, r.account, $2))
               AND NOT EXISTS (
                   SELECT 1 FROM moderation_actions AS b
                   WHERE b.tenant = $1 AND b.subject = r.account AND b.kind = 'ban'
                     AND (b.level = 'instance' OR b.scope = $2::text)
                     AND b.lifted_at IS NULL AND (b.ends_at IS NULL OR b.ends_at > now())))",
    )
    .bind(tenant.as_str())
    .bind(place.id())
    .bind(but)
    .fetch_one(&mut **tx)
    .await
}

/// Refuses to lose a space's last owner. A group can do without: its space's owner looks after it.
async fn keeps_an_owner(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    place: Place,
    losing: Uuid,
) -> Result<(), SpaceError> {
    let kept =
        matches!(place, Place::Group(_)) || has_owner(tx, tenant, place, Some(losing)).await?;
    kept.then_some(()).ok_or_else(|| Refused::LastOwner.into())
}

pub(crate) fn entry(
    place: Place,
    by: Uuid,
    role: Role,
    action: Audited,
    target: Option<Uuid>,
) -> NewEntry {
    NewEntry {
        scope: Scope::from(place),
        by: Actor::Person(Someone::Account(by), role),
        action,
        target: target.map(Someone::Account),
        thing: None,
        before: None,
        after: None,
        reason: None,
        report: None,
    }
}
