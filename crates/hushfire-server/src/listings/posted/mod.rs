//! Posting a space's listed games to a channel on Discord
//! ([ADR 0159](../../../../../docs/adr/0159-listings-on-discord.md)).
//!
//! Visibility: whoever can see the channel on Discord sees its posts, so a post says no more than the public feed would, and
//! names nobody. Which channel it is and the Discord servers someone manages are told only to those who change the
//! space's settings.

mod store;

use std::collections::BTreeMap;
use std::time::Duration;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use uuid::Uuid;

use super::protocol::{ChoosingChannel, FeedGame, OnDiscord, PostedTo};
use super::{audience_in, entry, feed, listed_here};
use crate::AppState;
use crate::db::TenantTx;
use crate::discord::api::{Bot, BotError, DiscordServer, Snowflake};
use crate::discord::plain;
use crate::discord::posts::DiscordChannel;
use crate::moderation::Audited;
use crate::moderation::audit::{NewEntry, log};
use crate::safety::Audience;
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, allowed, begin, unavailable};
use crate::spaces::{Access, Permission, Place, SpaceId};
use store::{Board, Post};

/// How often the posts are brought up to date.
const EVERY: Duration = Duration::from_mins(1);

/// The most posts a space has at once.
const MOST: usize = 20;

/// The routes, for an instance with a bot.
pub(super) fn routes(state: &AppState) -> Router<AppState> {
    if state.bot.is_none() {
        return Router::new();
    }
    Router::new()
        .route("/api/spaces/{space}/discord", get(view).post(choose))
        .route("/api/spaces/{space}/discord/stop", post(stop))
        .route("/api/spaces/{space}/discord/servers", get(theirs))
        .route(
            "/api/spaces/{space}/discord/servers/{server}",
            get(channels),
        )
}

/// Whether the games listed in a place are posted on Discord, or nothing if they can't be.
pub(crate) async fn on_discord_now(
    state: &AppState,
    tx: &mut TenantTx,
    place: Place,
    audience: Option<Audience>,
) -> Result<Option<bool>, sqlx::Error> {
    let can = audience.is_some_and(|audience| audience != Audience::TeensOnly);
    if state.bot.is_none() || !listed_here(state) || !can {
        return Ok(None);
    }
    let on = store::has_board(tx, &state.tenant.id, place.id()).await?;
    Ok(Some(on))
}

/// The bot, and what someone may do in the space, if they can change this.
async fn may(
    state: &AppState,
    tx: &mut TenantTx,
    me: Uuid,
    space: Uuid,
) -> Result<(Bot, Access), No> {
    let place = Place::Space(SpaceId(space));
    let access = allowed(state, tx, me, place, Permission::ChangeSettings).await?;
    let bot = state.bot.clone().ok_or(No(SpaceRefused::NotFound))?;
    Ok((bot, access))
}

/// The Discord servers they manage that the bot is on, or nothing if they haven't said who they are on Discord.
async fn servers(state: &AppState, bot: &Bot, me: Uuid) -> Result<Option<Vec<DiscordServer>>, No> {
    let mut tx = begin(state).await?;
    let member = crate::discord::store::account_of(&mut tx, &state.tenant.id, me).await?;
    tx.commit().await?;
    let Some(member) = member else {
        return Ok(None);
    };
    let servers = bot.servers_of(&member).await.map_err(unavailable)?;
    Ok(Some(servers))
}

/// `GET /api/spaces/{space}/discord`: where its games are posted.
async fn view(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
) -> Result<Json<OnDiscord>, No> {
    let mut tx = begin(&state).await?;
    let (bot, _) = may(&state, &mut tx, me, space).await?;
    let board = store::board(&mut tx, &state.tenant.id, SpaceId(space)).await?;
    tx.commit().await?;
    Ok(Json(OnDiscord {
        on: board.map(|board| PostedTo {
            server: board.guild_name,
            channel: board.channel_name,
            refused: board.refused,
        }),
        invite: bot.invite(),
    }))
}

/// `GET /api/spaces/{space}/discord/servers`: the Discord servers they manage that the bot is on.
async fn theirs(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
) -> Result<Json<Option<Vec<DiscordServer>>>, No> {
    let mut tx = begin(&state).await?;
    let (bot, _) = may(&state, &mut tx, me, space).await?;
    tx.commit().await?;
    Ok(Json(servers(&state, &bot, me).await?))
}

/// One of their servers and its channels.
async fn channels_of(
    state: &AppState,
    bot: &Bot,
    me: Uuid,
    server: &Snowflake,
) -> Result<(DiscordServer, Vec<DiscordChannel>), No> {
    let all = servers(state, bot, me).await?.unwrap_or_default();
    let server = all.into_iter().find(|s| s.id == *server);
    let server = server.ok_or(No(SpaceRefused::NotFound))?;
    let channels = bot.channels_of(&server.id).await.map_err(unavailable)?;
    Ok((server, channels))
}

/// `GET /api/spaces/{space}/discord/servers/{server}`: the channels of one of their servers that games could be posted to.
async fn channels(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((space, server)): Path<(Uuid, Snowflake)>,
) -> Result<Json<Vec<DiscordChannel>>, No> {
    let mut tx = begin(&state).await?;
    let (bot, _) = may(&state, &mut tx, me, space).await?;
    tx.commit().await?;
    let (_, channels) = channels_of(&state, &bot, me, &server).await?;
    Ok(Json(channels))
}

/// `POST /api/spaces/{space}/discord`: has its games posted to a channel.
async fn choose(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(asked): Json<ChoosingChannel>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let place = Place::Space(SpaceId(space));
    let mut tx = begin(&state).await?;
    let (bot, _) = may(&state, &mut tx, me, space).await?;
    if !super::store::lists_games(&mut tx, tenant, place).await? {
        return Err(No(SpaceRefused::ListsNoGames));
    }
    tx.commit().await?;
    let policy = state.rules.read_in(place).await?;
    if audience_in(&policy).is_none_or(|audience| audience == Audience::TeensOnly) {
        return Err(No(SpaceRefused::BadAudience));
    }

    let (server, channels) = channels_of(&state, &bot, me, &asked.server).await?;
    let channel = channels.into_iter().find(|c| c.id == asked.channel);
    let channel = channel.ok_or(No(SpaceRefused::NotFound))?;
    // Discord says whether the bot can write there only when it does.
    let name = plain(&state.tenant.settings.identity.name);
    let hello = format!(
        "Games listed on {name} will be posted here, and each post goes when its game starts."
    );
    if let Err(error) = bot.write(&channel.id, &hello).await {
        return Err(if error.is_forbidden() || error.is_gone() {
            No(SpaceRefused::DiscordRefused)
        } else {
            unavailable(error)
        });
    }

    // What they may do can have changed while Discord answered.
    let mut tx = begin(&state).await?;
    let (_, access) = may(&state, &mut tx, me, space).await?;
    store::choose(&mut tx, tenant, SpaceId(space), (&server, &channel)).await?;
    write_down(&state, &mut tx, (place, me), &access, true).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/spaces/{space}/discord/stop`: has its games posted nowhere. What was posted goes within a minute.
async fn stop(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
) -> Result<StatusCode, No> {
    let place = Place::Space(SpaceId(space));
    let mut tx = begin(&state).await?;
    let (_, access) = may(&state, &mut tx, me, space).await?;
    if store::stop(&mut tx, &state.tenant.id, SpaceId(space)).await? {
        write_down(&state, &mut tx, (place, me), &access, false).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn write_down(
    state: &AppState,
    tx: &mut TenantTx,
    (place, me): (Place, Uuid),
    access: &Access,
    on: bool,
) -> Result<(), No> {
    let role = access.acted_as(Permission::ChangeSettings);
    let entry = NewEntry {
        after: Some(serde_json::json!({ "on_discord": on })),
        ..entry(place, me, role, Audited::ListingGamesChanged, None)
    };
    log(tx, &state.tenant.id, &entry).await?;
    Ok(())
}

/// Keeps the posts as the games are, for as long as the server runs.
pub(crate) async fn keep_posted(state: AppState) {
    if state.bot.is_none() || !listed_here(&state) {
        return;
    }
    let mut every = tokio::time::interval(EVERY);
    loop {
        every.tick().await;
        if state.rooms.leads() {
            post_all(&state).await;
        }
    }
}

/// Brings every post up to date, as far as Discord lets it.
pub async fn post_all(state: &AppState) {
    let Some(bot) = &state.bot else { return };
    let posting = Posting { state, bot };
    if let Err(No(reason)) = posting.all().await {
        tracing::warn!(?reason, "listed games can't be posted on Discord");
    }
}

struct Posting<'a> {
    state: &'a AppState,
    bot: &'a Bot,
}

impl Posting<'_> {
    async fn all(&self) -> Result<(), No> {
        let mut tx = begin(self.state).await?;
        let boards = store::boards(&mut tx, &self.state.tenant.id).await?;
        let mut posts = store::posts(&mut tx, &self.state.tenant.id).await?;
        tx.commit().await?;
        for board in &boards {
            let (here, elsewhere) = posts.into_iter().partition(|p| p.channel == board.channel);
            posts = elsewhere;
            // Two spaces can post to one channel, so the others' go back.
            let mut wanted = self.wanted(board).await?;
            let mut theirs = Vec::new();
            for post in here {
                match wanted.remove(&post.listing) {
                    Some(says) => theirs.push((says, Some(post))),
                    None => posts.push(post),
                }
            }
            theirs.extend(wanted.into_values().map(|says| (says, None)));
            let refused = match self.put(board, theirs).await? {
                Ok(()) => false,
                Err(error) => {
                    tracing::warn!(%error, "Discord didn't take a listed game's post");
                    error.is_forbidden() || error.is_gone()
                }
            };
            let mut tx = begin(self.state).await?;
            store::refuse(&mut tx, &self.state.tenant.id, board, refused).await?;
            tx.commit().await?;
        }
        // Nobody wants these any more.
        for post in posts {
            self.take_down(&post).await?;
        }
        Ok(())
    }

    /// What a space's posts should be: each game, and what it says.
    async fn wanted(&self, board: &Board) -> Result<BTreeMap<Uuid, Says>, No> {
        let origin = self.state.accounts.origin.as_deref().unwrap_or_default();
        let mut tx = begin(self.state).await?;
        let mut games = feed::games_of(self.state, &mut tx, board.scope, MOST, origin).await?;
        tx.commit().await?;
        if games.iter().any(|g| g.audience == Audience::AdultsOnly)
            && !self.is_for_adults(board).await
        {
            games.retain(|g| g.audience != Audience::AdultsOnly);
        }
        let says = games.iter().map(|game| (game.id, Says::of(game)));
        Ok(says.collect())
    }

    /// Whether Discord shows the channel only to those who've said they're adults.
    async fn is_for_adults(&self, board: &Board) -> bool {
        let Ok(channel) = Snowflake::try_from(board.channel.clone()) else {
            return false;
        };
        self.bot.channel(&channel).await.is_ok_and(|c| c.adults)
    }

    /// Writes what's new in a channel, and changes what isn't the same any more. Stops at the first that Discord refuses.
    async fn put(
        &self,
        board: &Board,
        posts: Vec<(Says, Option<Post>)>,
    ) -> Result<Result<(), BotError>, No> {
        let channel = Snowflake::try_from(board.channel.clone()).map_err(unavailable)?;
        for (says, post) in posts {
            let Says { listing, words } = says;
            if post.as_ref().is_some_and(|post| post.said == words) {
                continue;
            }
            let done = match post.map(|post| Snowflake::try_from(post.message)) {
                Some(Ok(message)) => match self.bot.edit(&channel, &message, &words).await {
                    // Somebody took it down on Discord, and it stays down.
                    Err(error) if error.is_unknown_message() => Ok(message),
                    done => done.map(|()| message),
                },
                _ => self.bot.post(&channel, &words, listing).await,
            };
            let message = match done {
                Ok(message) => message,
                Err(error) => return Ok(Err(error)),
            };
            let mut tx = begin(self.state).await?;
            let at = (listing, board.channel.as_str());
            store::keep(&mut tx, &self.state.tenant.id, at, &message, &words).await?;
            tx.commit().await?;
        }
        Ok(Ok(()))
    }

    async fn take_down(&self, post: &Post) -> Result<(), No> {
        let ids = (
            Snowflake::try_from(post.channel.clone()),
            Snowflake::try_from(post.message.clone()),
        );
        if let (Ok(channel), Ok(message)) = ids {
            match self.bot.delete_message(&channel, &message).await {
                // The bot isn't let in there any more, and never will be able to.
                Err(error) if !error.is_forbidden() => {
                    tracing::warn!(%error, "a listed game's post can't be taken down from Discord yet");
                    return Ok(());
                }
                _ => {}
            }
        }
        let mut tx = begin(self.state).await?;
        store::forget(&mut tx, &self.state.tenant.id, post).await?;
        tx.commit().await?;
        Ok(())
    }
}

/// A post for a game.
struct Says {
    listing: Uuid,
    words: String,
}

impl Says {
    fn of(game: &FeedGame) -> Self {
        let free = match game.free {
            0 => "Every chair is taken".to_owned(),
            1 => format!("1 of {} chairs free", game.seats),
            free => format!("{free} of {} chairs free", game.seats),
        };
        let mut words = format!(
            "**{}**\n<t:{at}:F>, <t:{at}:R>\n{free}",
            plain(&game.title),
            at = game.starts_at
        );
        if game.audience == Audience::AdultsOnly {
            words.push_str("\nFor adults only");
        }
        if game.costs {
            words.push_str("\nIt costs something to play");
        }
        words.push_str("\nSee it and take a chair: <");
        words.push_str(&game.url);
        words.push('>');
        Self {
            listing: game.id,
            words,
        }
    }
}
