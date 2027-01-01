//! Which roles follow which on Discord, whose do, and what they were given, in the database.

use std::collections::BTreeSet;

use serde_json::json;
use uuid::Uuid;

use super::protocol::{FollowingRole, RolePairView};
use crate::discord::Snowflake;
use crate::discord::api::DiscordServer;
use crate::discord::roles::DiscordRole;
use crate::moderation::audit::{NewEntry, log};
use crate::moderation::{Actor, Audited, Role};
use crate::spaces::custom::{self, CustomRole};
use crate::spaces::store::{Tx, entry, held};
use crate::spaces::{Held, Place, SpaceId, SpaceRole};
use crate::tenant::TenantId;

/// The Discord server a space's roles follow.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub(super) struct Source {
    pub(super) guild: String,
    pub(super) guild_name: String,
    pub(super) shut_out: bool,
}

/// Someone to ask Discord about.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub(super) struct Due {
    pub(super) scope: Uuid,
    pub(super) account: Uuid,
    pub(super) guild: String,
    /// Who they are there, if they still sign in with it.
    pub(super) subject: Option<String>,
}

/// A role as the tables have it: a built-in one's name, or the id of one the space made.
type Columns = (Option<String>, Option<Uuid>);

impl FollowingRole {
    fn columns(self) -> (Option<&'static str>, Option<Uuid>) {
        match self {
            Self::Narrator => (Some(SpaceRole::Narrator.as_str()), None),
            Self::Custom(id) => (None, Some(id)),
        }
    }

    fn stored((_, custom): Columns) -> Self {
        custom.map_or(Self::Narrator, Self::Custom)
    }

    /// Whether someone has it, however they got it.
    fn is_in(self, held: &Held) -> bool {
        match self {
            Self::Narrator => held.roles.contains(&SpaceRole::Narrator),
            Self::Custom(id) => held.custom.iter().any(|role| role.id == id),
        }
    }
}

pub(super) async fn source(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
) -> Result<Option<Source>, sqlx::Error> {
    sqlx::query_as(
        "SELECT guild, guild_name, shut_out FROM discord_role_sources
         WHERE tenant = $1 AND scope = $2",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .fetch_optional(&mut **tx)
    .await
}

/// The roles of a space that could follow one on Discord: those that at most run games.
pub(super) async fn can_follow(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
) -> Result<Vec<FollowingRole>, sqlx::Error> {
    let made = custom::roles_of(tx, tenant, space).await?.custom;
    let harmless = made.into_iter().filter(|role| {
        let (id, can) = (role.id, role.can.clone());
        !CustomRole { id, can }.for_adults()
    });
    let harmless = harmless.map(|role| FollowingRole::Custom(role.id));
    Ok([FollowingRole::Narrator]
        .into_iter()
        .chain(harmless)
        .collect())
}

/// Which role on Discord gives which here. One that has come to do more than run games never does.
pub(super) async fn pairs(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
) -> Result<Vec<RolePairView>, sqlx::Error> {
    let rows: Vec<(Option<String>, Option<Uuid>, String, String)> = sqlx::query_as(
        "SELECT role, custom, discord_role, discord_name FROM discord_role_pairs
         WHERE tenant = $1 AND scope = $2 ORDER BY role NULLS LAST, custom",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .fetch_all(&mut **tx)
    .await?;
    let can = can_follow(tx, tenant, space).await?;
    let mut pairs = Vec::new();
    for (role, custom, id, name) in rows {
        let role = FollowingRole::stored((role, custom));
        if can.contains(&role) {
            let id = Snowflake::try_from(id).map_err(|e| sqlx::Error::Decode(Box::new(e)))?;
            let from = DiscordRole { id, name };
            pairs.push(RolePairView { role, from });
        }
    }
    Ok(pairs)
}

/// Whether one that the space made follows.
pub(in crate::spaces) async fn follows(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    custom: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM discord_role_pairs WHERE tenant = $1 AND custom = $2)",
    )
    .bind(tenant.as_str())
    .bind(custom)
    .fetch_one(&mut **tx)
    .await
}

/// Has a space's roles follow a server's. Everyone who already has theirs follow it is asked about again at once. If it's
/// another server, they each have to choose it again.
pub(super) async fn choose(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
    server: &DiscordServer,
    pairs: &[RolePairView],
) -> Result<(), sqlx::Error> {
    let before = source(tx, tenant, space).await?;
    if before.is_some_and(|before| before.guild != server.id.as_str()) {
        stop(tx, tenant, space).await?;
    }
    sqlx::query(
        "INSERT INTO discord_role_sources (tenant, scope, guild, guild_name) VALUES ($1, $2, $3, $4)
         ON CONFLICT (tenant, scope) DO UPDATE SET guild_name = $4, shut_out = false
             WHERE discord_role_sources.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(server.id.as_str())
    .bind(&server.name)
    .execute(&mut **tx)
    .await?;
    sqlx::query("DELETE FROM discord_role_pairs WHERE tenant = $1 AND scope = $2")
        .bind(tenant.as_str())
        .bind(space.0)
        .execute(&mut **tx)
        .await?;
    for RolePairView { role, from } in pairs {
        let (role, custom) = role.columns();
        sqlx::query(
            "INSERT INTO discord_role_pairs (tenant, scope, role, custom, discord_role, discord_name)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(tenant.as_str())
        .bind(space.0)
        .bind(role)
        .bind(custom)
        .bind(from.id.as_str())
        .bind(&from.name)
        .execute(&mut **tx)
        .await?;
    }
    sqlx::query(
        "UPDATE discord_role_followers SET checked_at = NULL WHERE tenant = $1 AND scope = $2",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Has a space's roles follow nothing, and takes back what came from Discord. Returns whether they followed anything.
pub(super) async fn stop(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
) -> Result<bool, sqlx::Error> {
    let everyone: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT account FROM discord_roles_given WHERE tenant = $1 AND scope = $2",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .fetch_all(&mut **tx)
    .await?;
    for account in everyone {
        settle(tx, tenant, space, account, &BTreeSet::new()).await?;
    }
    let gone = sqlx::query("DELETE FROM discord_role_sources WHERE tenant = $1 AND scope = $2")
        .bind(tenant.as_str())
        .bind(space.0)
        .execute(&mut **tx)
        .await?;
    Ok(gone.rows_affected() > 0)
}

/// Whether someone's roles in a space follow.
pub(super) async fn is_following(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
    account: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM discord_role_followers
             WHERE tenant = $1 AND scope = $2 AND account = $3)",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(account)
    .fetch_one(&mut **tx)
    .await
}

/// Has someone's roles follow.
pub(super) async fn follow(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
    account: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO discord_role_followers (tenant, scope, account) VALUES ($1, $2, $3)
         ON CONFLICT (tenant, scope, account) DO NOTHING",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(account)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Stops someone's roles following, and takes back what came from Discord.
pub(super) async fn unfollow(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
    account: Uuid,
) -> Result<(), sqlx::Error> {
    settle(tx, tenant, space, account, &BTreeSet::new()).await?;
    sqlx::query(
        "DELETE FROM discord_role_followers WHERE tenant = $1 AND scope = $2 AND account = $3",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(account)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Whoever Discord hasn't been asked about for an hour, the longest ago first.
pub(super) async fn due(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    most: i64,
) -> Result<Vec<Due>, sqlx::Error> {
    sqlx::query_as(
        "SELECT f.scope, f.account, s.guild, (
             SELECT m.subject FROM account_methods AS m
             WHERE m.tenant = $1 AND m.account = f.account AND m.kind = 'discord'
             ORDER BY m.added_at LIMIT 1) AS subject
         FROM discord_role_followers AS f
         JOIN discord_role_sources AS s ON s.tenant = $1 AND s.scope = f.scope
         WHERE f.tenant = $1 AND (f.checked_at IS NULL OR f.checked_at < now() - interval '1 hour')
         ORDER BY f.checked_at NULLS FIRST, f.scope, f.account LIMIT $2",
    )
    .bind(tenant.as_str())
    .bind(most)
    .fetch_all(&mut **tx)
    .await
}

/// Locks a space, as anything that changes its roles does.
pub(super) async fn lock(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT 1 FROM scopes WHERE tenant = $1 AND id = $2 FOR UPDATE")
        .bind(tenant.as_str())
        .bind(space)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Gives someone what Discord says they have, and takes back what it no longer does. Nothing happens if they, or the
/// space, chose something else while Discord answered.
pub(super) async fn answered(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    due: &Due,
    theirs: &BTreeSet<Snowflake>,
) -> Result<(), sqlx::Error> {
    let space = SpaceId(due.scope);
    lock(tx, tenant, due.scope).await?;
    let checked = sqlx::query(
        "UPDATE discord_role_followers AS f SET checked_at = now()
         FROM discord_role_sources AS s
         WHERE f.tenant = $1 AND f.scope = $2 AND f.account = $3
           AND s.tenant = $1 AND s.scope = f.scope AND s.guild = $4 AND $5 IS NOT DISTINCT FROM (
             SELECT m.subject FROM account_methods AS m
             WHERE m.tenant = $1 AND m.account = f.account AND m.kind = 'discord'
             ORDER BY m.added_at LIMIT 1)",
    )
    .bind(tenant.as_str())
    .bind(due.scope)
    .bind(due.account)
    .bind(&due.guild)
    .bind(due.subject.as_deref())
    .execute(&mut **tx)
    .await?;
    if checked.rows_affected() == 0 {
        return Ok(());
    }
    let pairs = pairs(tx, tenant, space).await?;
    let theirs = pairs.into_iter().filter(|p| theirs.contains(&p.from.id));
    let wants = theirs.map(|pair| pair.role).collect();
    settle(tx, tenant, space, due.account, &wants).await?;
    shut_out(tx, tenant, due.scope, false).await
}

/// Writes down whether Discord didn't tell the bot. If it didn't, nobody there is asked about for an hour.
pub(super) async fn shut_out(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: Uuid,
    on: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE discord_role_sources SET shut_out = $3
         WHERE tenant = $1 AND scope = $2 AND shut_out <> $3",
    )
    .bind(tenant.as_str())
    .bind(space)
    .bind(on)
    .execute(&mut **tx)
    .await?;
    if on {
        sqlx::query(
            "UPDATE discord_role_followers SET checked_at = now() WHERE tenant = $1 AND scope = $2",
        )
        .bind(tenant.as_str())
        .bind(space)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

/// Forgets that a role came from Discord, as somebody gives it by hand.
pub(in crate::spaces) async fn by_hand(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    place: Place,
    account: Uuid,
    role: FollowingRole,
) -> Result<(), sqlx::Error> {
    let (role, custom) = role.columns();
    sqlx::query(
        "DELETE FROM discord_roles_given WHERE tenant = $1 AND scope = $2 AND account = $3
           AND role IS NOT DISTINCT FROM $4 AND custom IS NOT DISTINCT FROM $5",
    )
    .bind(tenant.as_str())
    .bind(place.id())
    .bind(account)
    .bind(role)
    .bind(custom)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Makes what came from Discord be `wants`, and logs what that changed. A role someone has by hand is left alone, and so
/// is one that was taken away by hand.
async fn settle(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
    account: Uuid,
    wants: &BTreeSet<FollowingRole>,
) -> Result<(), sqlx::Error> {
    let place = Place::Space(space);
    let before = held(tx, tenant, account, space.0).await?;
    let called = custom::names_at(tx, tenant, account, place).await?;
    let given: Vec<Columns> = sqlx::query_as(
        "SELECT role, custom FROM discord_roles_given
         WHERE tenant = $1 AND scope = $2 AND account = $3",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(account)
    .fetch_all(&mut **tx)
    .await?;
    let given: BTreeSet<_> = given.into_iter().map(FollowingRole::stored).collect();
    for role in wants.difference(&given).filter(|r| !r.is_in(&before)) {
        give(tx, tenant, space, account, *role).await?;
    }
    for role in given.difference(wants) {
        if role.is_in(&before) {
            take(tx, tenant, space, account, *role).await?;
        }
        by_hand(tx, tenant, place, account, *role).await?;
    }
    let after = held(tx, tenant, account, space.0).await?;
    let by_server = |before, after| NewEntry {
        by: Actor::System,
        before: Some(before),
        after: Some(after),
        ..entry(
            place,
            account,
            Role::Admin,
            Audited::RoleChanged,
            Some(account),
        )
    };
    if before.roles != after.roles {
        let names = |held: &Held| {
            let names: Vec<_> = held.roles.iter().map(|role| role.as_str()).collect();
            json!({ "roles": names })
        };
        log(tx, tenant, &by_server(names(&before), names(&after))).await?;
    }
    if before.custom != after.custom {
        let now = custom::names_at(tx, tenant, account, place).await?;
        let change = by_server(json!({ "custom": called }), json!({ "custom": now }));
        log(tx, tenant, &change).await?;
    }
    Ok(())
}

async fn give(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
    account: Uuid,
    role: FollowingRole,
) -> Result<(), sqlx::Error> {
    let (built_in, custom) = role.columns();
    let held = match role {
        FollowingRole::Narrator => sqlx::query(
            "INSERT INTO scope_roles (tenant, scope, account, role) VALUES ($1, $2, $3, $4)",
        ),
        FollowingRole::Custom(_) => sqlx::query(
            "INSERT INTO custom_role_holders (tenant, scope, account, role) VALUES ($1, $2, $3, $4)",
        ),
    };
    let held = held.bind(tenant.as_str()).bind(space.0).bind(account);
    let held = match role {
        FollowingRole::Narrator => held.bind(built_in),
        FollowingRole::Custom(id) => held.bind(id),
    };
    held.execute(&mut **tx).await?;
    sqlx::query(
        "INSERT INTO discord_roles_given (tenant, scope, account, role, custom)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(account)
    .bind(built_in)
    .bind(custom)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn take(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
    account: Uuid,
    role: FollowingRole,
) -> Result<(), sqlx::Error> {
    let (built_in, custom) = role.columns();
    sqlx::query(
        "DELETE FROM scope_roles WHERE tenant = $1 AND scope = $2 AND account = $3 AND role = $4",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(account)
    .bind(built_in)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "DELETE FROM custom_role_holders
         WHERE tenant = $1 AND scope = $2 AND account = $3 AND role = $4",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(account)
    .bind(custom)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
