//! Roles in a space that follow a Discord server's ([ADR 0187](../../../../../docs/adr/0187-roles-from-discord.md)).
//!
//! Only roles that at most run games can follow. Each person chooses whether theirs do, since a role that turns up here
//! just after they got one there says which Discord account is theirs.
//!
//! Visibility: everyone in the space is told which server it is and which roles someone there can get. Which role on
//! Discord gives each one is told only to whoever changes the space's roles. Whose roles follow is told to nobody else.

pub mod protocol;
pub(super) mod store;

use std::collections::BTreeSet;
use std::time::Duration;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::json;
use uuid::Uuid;

use self::protocol::{
    ChoosingRoles, DiscordRolesView, FollowingDiscord, RolePairView, RolesFrom, RolesSetUp,
};
use self::store::Due;
use super::protocol::SpaceRefused;
use super::routes::{No, SignedIn, allowed, begin, unavailable};
use super::store::{is_teens_only, log_change};
use super::{Access, Permission, Place, SpaceId};
use crate::AppState;
use crate::db::TenantTx;
use crate::discord::api::{Bot, DiscordServer};
use crate::discord::roles::DiscordRole;
use crate::discord::store::account_of;
use crate::discord::{BotError, Snowflake};
use crate::moderation::Audited;

/// How often there's a look at whom to ask Discord about, and how many are asked about each time.
const EVERY: Duration = Duration::from_mins(1);
const AT_A_TIME: i64 = 50;

/// The routes, for an instance with a bot.
pub(super) fn routes(state: &AppState) -> Router<AppState> {
    if state.bot.is_none() {
        return Router::new();
    }
    Router::new()
        .route("/api/spaces/{space}/discord-roles", get(view).post(choose))
        .route("/api/spaces/{space}/discord-roles/stop", post(stop))
        .route("/api/spaces/{space}/discord-roles/mine", post(mine))
        .route("/api/spaces/{space}/discord-roles/servers", get(theirs))
        .route(
            "/api/spaces/{space}/discord-roles/servers/{server}",
            get(roles),
        )
}

/// Whether a space's roles follow a Discord server's, or nothing if they can't.
pub(super) async fn on_now(
    state: &AppState,
    tx: &mut TenantTx,
    space: SpaceId,
) -> Result<Option<bool>, sqlx::Error> {
    let tenant = &state.tenant.id;
    if state.bot.is_none() || is_teens_only(tx, tenant, Place::Space(space)).await? {
        return Ok(None);
    }
    Ok(Some(store::source(tx, tenant, space).await?.is_some()))
}

/// The bot, and what someone may do in a space whose roles can follow, if it's this.
async fn may(
    state: &AppState,
    tx: &mut TenantTx,
    me: Uuid,
    space: Uuid,
    permission: Permission,
) -> Result<(Bot, Access), No> {
    let place = Place::Space(SpaceId(space));
    let access = allowed(state, tx, me, place, permission).await?;
    if is_teens_only(tx, &state.tenant.id, place).await? {
        return Err(No(SpaceRefused::BadAudience));
    }
    let bot = state.bot.clone().ok_or(No(SpaceRefused::NotFound))?;
    Ok((bot, access))
}

/// `GET /api/spaces/{space}/discord-roles`.
async fn view(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
) -> Result<Json<DiscordRolesView>, No> {
    let (tenant, id) = (&state.tenant.id, SpaceId(space));
    let mut tx = begin(&state).await?;
    let (bot, access) = may(&state, &mut tx, me, space, Permission::TakePart).await?;
    let source = store::source(&mut tx, tenant, id).await?;
    let pairs = store::pairs(&mut tx, tenant, id).await?;
    let mine = store::is_following(&mut tx, tenant, id, me).await?;
    let signs_in = account_of(&mut tx, tenant, me).await?.is_some();
    let can = store::can_follow(&mut tx, tenant, id).await?;
    tx.commit().await?;
    let shut_out = source.as_ref().is_some_and(|source| source.shut_out);
    Ok(Json(DiscordRolesView {
        on: source.map(|source| RolesFrom {
            server: source.guild_name,
            roles: pairs.iter().map(|pair| pair.role).collect(),
        }),
        mine,
        signs_in,
        set_up: access.may(Permission::ChangeRoles).then(|| RolesSetUp {
            pairs,
            can,
            shut_out,
            invite: bot.invite(),
        }),
    }))
}

/// The Discord servers where someone manages roles and the bot is, or nothing if they haven't said who they are there.
async fn servers(state: &AppState, bot: &Bot, me: Uuid) -> Result<Option<Vec<DiscordServer>>, No> {
    let mut tx = begin(state).await?;
    let member = account_of(&mut tx, &state.tenant.id, me).await?;
    tx.commit().await?;
    let Some(member) = member else {
        return Ok(None);
    };
    let servers = bot.servers_by_roles_of(&member).await;
    Ok(Some(servers.map_err(unavailable)?))
}

/// `GET /api/spaces/{space}/discord-roles/servers`.
async fn theirs(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
) -> Result<Json<Option<Vec<DiscordServer>>>, No> {
    let mut tx = begin(&state).await?;
    let (bot, _) = may(&state, &mut tx, me, space, Permission::ChangeRoles).await?;
    tx.commit().await?;
    Ok(Json(servers(&state, &bot, me).await?))
}

/// One of their servers and its roles.
async fn roles_of(
    state: &AppState,
    bot: &Bot,
    me: Uuid,
    server: &Snowflake,
) -> Result<(DiscordServer, Vec<DiscordRole>), No> {
    let all = servers(state, bot, me).await?.unwrap_or_default();
    let server = all.into_iter().find(|s| s.id == *server);
    let server = server.ok_or(No(SpaceRefused::NotFound))?;
    let roles = bot.roles_on(&server.id).await.map_err(unavailable)?;
    Ok((server, roles))
}

/// `GET /api/spaces/{space}/discord-roles/servers/{server}`: the roles of one of their servers.
async fn roles(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((space, server)): Path<(Uuid, Snowflake)>,
) -> Result<Json<Vec<DiscordRole>>, No> {
    let mut tx = begin(&state).await?;
    let (bot, _) = may(&state, &mut tx, me, space, Permission::ChangeRoles).await?;
    tx.commit().await?;
    Ok(Json(roles_of(&state, &bot, me, &server).await?.1))
}

/// `POST /api/spaces/{space}/discord-roles`.
async fn choose(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(asked): Json<ChoosingRoles>,
) -> Result<StatusCode, No> {
    let (tenant, id) = (&state.tenant.id, SpaceId(space));
    let mut tx = begin(&state).await?;
    let (bot, _) = may(&state, &mut tx, me, space, Permission::ChangeRoles).await?;
    tx.commit().await?;
    let (server, roles) = roles_of(&state, &bot, me, &asked.server).await?;

    // What they may do, and what the roles do, can have changed while Discord answered.
    let mut tx = begin(&state).await?;
    store::lock(&mut tx, tenant, space).await?;
    let (_, access) = may(&state, &mut tx, me, space, Permission::ChangeRoles).await?;
    let mut can: BTreeSet<_> = store::can_follow(&mut tx, tenant, id)
        .await?
        .into_iter()
        .collect();
    let mut pairs = Vec::new();
    for pair in asked.pairs {
        let from = roles.iter().find(|role| role.id == pair.from);
        // One that's asked for twice isn't there the second time.
        match from.filter(|_| can.remove(&pair.role)) {
            Some(from) => pairs.push(RolePairView {
                role: pair.role,
                from: from.clone(),
            }),
            None => return Err(No(SpaceRefused::NoSuchRole)),
        }
    }
    if pairs.is_empty() {
        return Err(No(SpaceRefused::NoSuchRole));
    }
    store::choose(&mut tx, tenant, id, &server, &pairs).await?;
    write_down(&state, &mut tx, (id, me), &access, Some(&server.name)).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/spaces/{space}/discord-roles/stop`: takes back every role that came from Discord.
async fn stop(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
) -> Result<StatusCode, No> {
    let (tenant, id) = (&state.tenant.id, SpaceId(space));
    let mut tx = begin(&state).await?;
    store::lock(&mut tx, tenant, space).await?;
    let (_, access) = may(&state, &mut tx, me, space, Permission::ChangeRoles).await?;
    if store::stop(&mut tx, tenant, id).await? {
        write_down(&state, &mut tx, (id, me), &access, None).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn write_down(
    state: &AppState,
    tx: &mut TenantTx,
    (space, me): (SpaceId, Uuid),
    access: &Access,
    server: Option<&str>,
) -> Result<(), sqlx::Error> {
    let by = (me, access.acted_as(Permission::ChangeRoles));
    let change = (None, Some(json!({ "roles_from": server })));
    let (tenant, place) = (&state.tenant.id, Place::Space(space));
    log_change(tx, tenant, by, place, Audited::DiscordRolesChanged, change).await
}

/// `POST /api/spaces/{space}/discord-roles/mine`.
async fn mine(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(asked): Json<FollowingDiscord>,
) -> Result<StatusCode, No> {
    let (tenant, id) = (&state.tenant.id, SpaceId(space));
    let mut tx = begin(&state).await?;
    store::lock(&mut tx, tenant, space).await?;
    may(&state, &mut tx, me, space, Permission::TakePart).await?;
    if asked.on {
        let is_on = store::source(&mut tx, tenant, id).await?.is_some();
        if !is_on || account_of(&mut tx, tenant, me).await?.is_none() {
            return Err(No(SpaceRefused::NotFound));
        }
        store::follow(&mut tx, tenant, id, me).await?;
    } else {
        store::unfollow(&mut tx, tenant, id, me).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Keeps the roles as Discord has them, for as long as the server runs.
pub(crate) async fn keep_following(state: AppState) {
    if state.bot.is_none() || !state.tenant.settings.accounts.on() {
        return;
    }
    let mut every = tokio::time::interval(EVERY);
    loop {
        every.tick().await;
        if state.rooms.leads() {
            follow_all(&state).await;
        }
    }
}

/// Asks Discord about whoever is due, and gives and takes what it says.
pub async fn follow_all(state: &AppState) {
    let Some(bot) = &state.bot else { return };
    if let Err(error) = ask_about_all(state, bot).await {
        tracing::warn!(%error, "roles can't follow those on Discord");
    }
}

async fn ask_about_all(state: &AppState, bot: &Bot) -> Result<(), sqlx::Error> {
    let tenant = &state.tenant.id;
    let mut tx = crate::db::begin(&state.db, tenant).await?;
    let due = store::due(&mut tx, tenant, AT_A_TIME).await?;
    tx.commit().await?;
    let mut shut = BTreeSet::new();
    for one in due {
        if shut.contains(&one.scope) {
            continue;
        }
        let theirs = match ask_about(bot, &one).await {
            Ok(theirs) => Some(theirs),
            Err(error) if error.is_forbidden() || error.is_gone() => None,
            Err(error) => {
                tracing::warn!(%error, "Discord didn't say which roles someone has");
                return Ok(());
            }
        };
        let mut tx = crate::db::begin(&state.db, tenant).await?;
        if let Some(theirs) = theirs {
            store::answered(&mut tx, tenant, &one, &theirs).await?;
        } else {
            store::shut_out(&mut tx, tenant, one.scope, true).await?;
            shut.insert(one.scope);
        }
        tx.commit().await?;
    }
    Ok(())
}

/// The roles someone has on the server: none, if they don't sign in with Discord any more.
async fn ask_about(bot: &Bot, due: &Due) -> Result<BTreeSet<Snowflake>, BotError> {
    let guild = Snowflake::try_from(due.guild.clone());
    let who = due.subject.clone().map(Snowflake::try_from);
    match (guild, who) {
        (Ok(guild), Some(Ok(who))) => bot.roles_held(&guild, &who).await,
        _ => Ok(BTreeSet::new()),
    }
}
