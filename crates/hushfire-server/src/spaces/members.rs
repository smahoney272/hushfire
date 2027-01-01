//! Making a space, getting into one by its link, and what people are called there.

use std::collections::{BTreeMap, BTreeSet};

use uuid::Uuid;

use super::protocol::{MemberView, MySpace};
use super::store::{Refused, SpaceError, Tx, adult, found, held};
use super::{GroupId, Place, SpaceId, SpaceRole, settings};
use crate::account::profile;
use crate::account::secret::Token;
use crate::moderation::{Role, team};
use crate::names::fold;
use crate::safety::{AgeBand, Audience};
use crate::tenant::TenantId;

/// The most people a space can have. Everyone in it is listed on one page.
pub const MOST_MEMBERS: i64 = 1000;

/// A space being made. Its names are checked by whoever calls this.
#[derive(Debug, Clone, Copy)]
pub struct NewSpace<'a> {
    /// What it's called.
    pub name: &'a str,
    /// Who it's for. Its settings hold this, so the instance can still say no later.
    pub audience: Audience,
    /// Whose it is.
    pub owner: Uuid,
    /// What they're called there.
    pub called: &'a str,
}

/// Whether an account can make a space, when each can own `most`. An operator can whatever the number,
/// and makes them for other people. Their account is locked, so two at once can't both be the last.
///
/// # Errors
///
/// Returns why it can't, or an error if the database fails.
pub async fn may_make(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    most: u32,
) -> Result<(), SpaceError> {
    sqlx::query("SELECT 1 FROM accounts WHERE tenant = $1 AND id = $2 FOR UPDATE")
        .bind(tenant.as_str())
        .bind(account)
        .execute(&mut **tx)
        .await?;
    if !adult(tx, tenant, account).await? {
        return Err(Refused::Under18.into());
    }
    if team::role_of(tx, tenant, account).await? == Some(Role::Operator) {
        return Ok(());
    }
    if most == 0 {
        return Err(Refused::OperatorsOnly.into());
    }
    let owned: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM scope_roles AS r
         JOIN scopes AS s ON s.tenant = $1 AND s.id = r.scope AND s.kind = 'space'
         WHERE r.tenant = $1 AND r.account = $2 AND r.role = 'owner'",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_one(&mut **tx)
    .await?;
    if owned >= i64::from(most) {
        return Err(Refused::TooManySpaces.into());
    }
    Ok(())
}

/// Makes a space with its owner in it, and logs it. Whether they [`may_make`] one is for whoever calls
/// this to check.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn make_space(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    new: NewSpace<'_>,
) -> Result<SpaceId, sqlx::Error> {
    let space = SpaceId(Uuid::new_v4());
    sqlx::query(
        "INSERT INTO scopes (tenant, id, kind, name, teens_only) VALUES ($1, $2, 'space', $3, $4)",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(new.name)
    .bind(new.audience == Audience::TeensOnly)
    .execute(&mut **tx)
    .await?;
    settings::start(tx, tenant, space, new.audience).await?;
    enter(tx, tenant, space, new.owner, new.called).await?;
    found(tx, tenant, new.owner, Place::Space(space), Role::Admin).await?;
    Ok(space)
}

/// Puts someone in a space under a name. Whether they may join, by its rules and any ban, and whether
/// the name is allowed, are for whoever calls this to check. Someone there already stays as they are.
///
/// # Errors
///
/// Returns why they can't, or an error if the database fails.
pub async fn join_space(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
    account: Uuid,
    called: &str,
) -> Result<(), SpaceError> {
    // Locked, so the last place can't be taken twice.
    let kind: Option<String> =
        sqlx::query_scalar("SELECT kind FROM scopes WHERE tenant = $1 AND id = $2 FOR UPDATE")
            .bind(tenant.as_str())
            .bind(space.0)
            .fetch_optional(&mut **tx)
            .await?;
    if kind.as_deref() != Some("space") {
        return Err(Refused::NoSuchPlace.into());
    }
    if held(tx, tenant, account, space.0).await?.member {
        return Ok(());
    }
    let there: i64 =
        sqlx::query_scalar("SELECT count(*) FROM scope_members WHERE tenant = $1 AND scope = $2")
            .bind(tenant.as_str())
            .bind(space.0)
            .fetch_one(&mut **tx)
            .await?;
    if there >= MOST_MEMBERS {
        return Err(Refused::Full.into());
    }
    if !enter(tx, tenant, space, account, called).await? {
        return Err(Refused::NameTaken.into());
    }
    Ok(())
}

/// Adds the member, or returns `false` if someone there has the name.
async fn enter(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
    account: Uuid,
    called: &str,
) -> Result<bool, sqlx::Error> {
    let done = sqlx::query(
        "INSERT INTO scope_members (tenant, scope, account, kind, name, name_key)
         VALUES ($1, $2, $3, 'space', $4, $5)
         ON CONFLICT (tenant, scope, name_key) DO NOTHING",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(account)
    .bind(called)
    .bind(fold::key(called))
    .execute(&mut **tx)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Whether someone in a space other than this account has a name, or one that looks like it. People have
/// the same name in a group as in its space.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn is_anothers_name(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    place: Place,
    called: &str,
    account: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM scope_members AS m
             JOIN scopes AS s ON s.tenant = $1 AND s.id = $2 AND m.scope = coalesce(s.parent, s.id)
             WHERE m.tenant = $1 AND m.name_key = $3 AND m.account <> $4)",
    )
    .bind(tenant.as_str())
    .bind(place.id())
    .bind(fold::key(called))
    .bind(account)
    .fetch_one(&mut **tx)
    .await
}

/// Changes what a member is called in a space.
///
/// # Errors
///
/// Returns why it can't be done, or an error if the database fails.
pub async fn rename_member(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
    account: Uuid,
    called: &str,
) -> Result<(), SpaceError> {
    if is_anothers_name(tx, tenant, Place::Space(space), called, account).await? {
        return Err(Refused::NameTaken.into());
    }
    profile::keep_name_in(tx, tenant, space.0, account, Some(called)).await?;
    let done = sqlx::query(
        "UPDATE scope_members SET name = $4, name_key = $5
         WHERE tenant = $1 AND scope = $2 AND account = $3",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(account)
    .bind(called)
    .bind(fold::key(called))
    .execute(&mut **tx)
    .await?;
    if done.rows_affected() == 0 {
        return Err(Refused::NotAMember.into());
    }
    Ok(())
}

/// Replaces the link into a space or a group with a new one, or with none.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn set_invite(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    place: Place,
    invite: Option<&Token>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE scopes SET invite = $3 WHERE tenant = $1 AND id = $2")
        .bind(tenant.as_str())
        .bind(place.id())
        .bind(invite.map(Token::expose))
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Where a link leads.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn invited(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    invite: &Token,
) -> Result<Option<Place>, sqlx::Error> {
    let found: Option<(Uuid, String)> =
        sqlx::query_as("SELECT id, kind FROM scopes WHERE tenant = $1 AND invite = $2")
            .bind(tenant.as_str())
            .bind(invite.expose())
            .fetch_optional(&mut **tx)
            .await?;
    Ok(found.map(|(id, kind)| match kind.as_str() {
        "group" => Place::Group(GroupId(id)),
        _ => Place::Space(SpaceId(id)),
    }))
}

/// A space's name and link.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn about(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
) -> Result<Option<(String, Option<String>)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT name, invite FROM scopes WHERE tenant = $1 AND id = $2 AND kind = 'space'",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .fetch_optional(&mut **tx)
    .await
}

/// The spaces an account is in, the first joined first.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn spaces_of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<MySpace>, sqlx::Error> {
    sqlx::query_as(
        "SELECT s.id, s.name, (
             SELECT count(*) FROM scope_members AS all_of
             WHERE all_of.tenant = $1 AND all_of.scope = s.id) AS members
         FROM scope_members AS m
         JOIN scopes AS s ON s.tenant = $1 AND s.id = m.scope
         WHERE m.tenant = $1 AND m.account = $2 AND m.kind = 'space' ORDER BY m.joined_at, s.id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

/// What these accounts are called in a space, those who are in it.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn names(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
    accounts: &BTreeSet<Uuid>,
) -> Result<BTreeMap<Uuid, String>, sqlx::Error> {
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT account, name FROM scope_members
         WHERE tenant = $1 AND scope = $2 AND account = ANY($3)",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(accounts.iter().copied().collect::<Vec<_>>())
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows.into_iter().collect())
}

/// Everyone in a space or a group but those banned from it, the first joined first. In a group they
/// have the name and the id they have in its space. `photos` is whether it's for someone who's shown them.
/// Adults kept out of a teens-only space are only shown to whoever `manages` it.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a role it doesn't know.
pub async fn members(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    place: Place,
    photos: bool,
    manages: bool,
) -> Result<Vec<MemberView>, sqlx::Error> {
    type Row = (
        Uuid,
        String,
        Option<String>,
        Option<String>,
        Option<Uuid>,
        Vec<String>,
        Vec<Uuid>,
        bool,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT called.id, called.name,
             CASE WHEN p.pronouns_for <> 'nobody' THEN p.pronouns END, p.picture,
             CASE WHEN $3 THEN p.photo END, ARRAY(
             SELECT r.role FROM scope_roles AS r
             WHERE r.tenant = $1 AND r.scope = $2 AND r.account = m.account), ARRAY(
             SELECT h.role FROM custom_role_holders AS h
             JOIN custom_roles AS c ON c.tenant = $1 AND c.id = h.role
             WHERE h.tenant = $1 AND h.scope = $2 AND h.account = m.account
             ORDER BY c.made_at, c.id),
             s.teens_only AND a.age_band = $4 AND NOT (runs_teens_spaces($1, m.account, s.id) AND (
                 EXISTS (
                     SELECT 1 FROM scope_roles AS r
                     WHERE r.tenant = $1 AND r.scope = coalesce(s.parent, s.id)
                       AND r.account = m.account)
                 OR EXISTS (
                     SELECT 1 FROM custom_role_holders AS h
                     JOIN custom_roles AS c ON c.tenant = $1 AND c.id = h.role AND c.can <> '{}'
                     WHERE h.tenant = $1 AND h.scope = coalesce(s.parent, s.id)
                       AND h.account = m.account)))
         FROM scope_members AS m
         JOIN scopes AS s ON s.tenant = $1 AND s.id = m.scope
         JOIN accounts AS a ON a.tenant = $1 AND a.id = m.account
         JOIN scope_members AS called
             ON called.tenant = $1 AND called.scope = coalesce(m.parent, m.scope)
                 AND called.account = m.account
         LEFT JOIN profiles AS p ON p.tenant = $1 AND p.account = m.account
         WHERE m.tenant = $1 AND m.scope = $2 AND NOT EXISTS (
             SELECT 1 FROM moderation_actions AS b
             WHERE b.tenant = $1 AND b.subject = m.account AND b.kind = 'ban'
               AND b.scope IN (m.scope::text, m.parent::text)
               AND b.lifted_at IS NULL AND (b.ends_at IS NULL OR b.ends_at > now()))
         ORDER BY m.joined_at, called.id",
    )
    .bind(tenant.as_str())
    .bind(place.id())
    .bind(photos)
    .bind(AgeBand::Adult.as_str())
    .fetch_all(&mut **tx)
    .await?;
    let member = |(id, name, pronouns, picture, photo, roles, custom, kept_out): Row| {
        let roles = roles.iter().map(|role| SpaceRole::parse(role));
        let mut roles = roles
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
        roles.sort_unstable();
        Ok(MemberView {
            id,
            name,
            pronouns,
            picture,
            photo,
            roles,
            custom,
            kept_out,
        })
    };
    let shown = rows.into_iter().filter(|row| manages || !row.7);
    shown.map(member).collect()
}

/// The account of one of a space's members.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn account_of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
    member: Uuid,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT account FROM scope_members WHERE tenant = $1 AND scope = $2 AND id = $3",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(member)
    .fetch_optional(&mut **tx)
    .await
}

/// Which member of a space an account is.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn member_of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
    account: Uuid,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT id FROM scope_members WHERE tenant = $1 AND scope = $2 AND account = $3",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(account)
    .fetch_optional(&mut **tx)
    .await
}
