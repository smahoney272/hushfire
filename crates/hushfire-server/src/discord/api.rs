//! Discord's web address, as our bot uses it.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt as _;
use futures_util::stream;
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use url::Url;

use crate::account::secret::unhex;
use crate::config::Secret;

/// How long Discord has to do what it's asked.
const PATIENCE: Duration = Duration::from_secs(10);

/// The longest the bot waits when Discord says it has asked too much, and how many times.
const LONGEST_WAIT: Duration = Duration::from_secs(30);
const MOST_WAITS: usize = 3;

/// How many servers are asked about at a time.
const AT_ONCE: usize = 5;

const ADMINISTRATOR: u64 = 1 << 3;
const MANAGE_CHANNELS: u64 = 1 << 4;
const VIEW_CHANNEL: u64 = 1 << 10;
const SEND_MESSAGES: u64 = 1 << 11;
const CONNECT: u64 = 1 << 20;
const SPEAK: u64 = 1 << 21;
const MUTE_MEMBERS: u64 = 1 << 22;
const MOVE_MEMBERS: u64 = 1 << 24;
const MANAGE_ROLES: u64 = 1 << 28;

/// What the bot has to be allowed. It can only deny others what it's allowed itself, so it asks to speak too.
const NEEDS: u64 =
    MANAGE_CHANNELS | VIEW_CHANNEL | CONNECT | SPEAK | MUTE_MEMBERS | MOVE_MEMBERS | MANAGE_ROLES;

/// What it asks for as well, and can do without.
const WISHES: u64 = SEND_MESSAGES;

/// What Discord answers about a message that's gone.
const UNKNOWN_MESSAGE: u64 = 10_008;

/// What Discord answers about someone who isn't in voice.
const NOT_IN_VOICE: [u64; 2] = [10_065, 40_032];

/// The kinds of channel the bot makes.
const VOICE_CHANNEL: u8 = 2;
const CATEGORY: u8 = 4;

/// Whose permissions in a channel are changed.
const FOR_A_ROLE: u8 = 0;
const FOR_A_PERSON: u8 = 1;

/// What a voice channel is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Everyone can come in and speak.
    Square,
    /// Nobody can speak.
    Night,
    /// Only the bot brings people in.
    Room,
}

/// One of Discord's ids. It's only ever digits, so it can go in an address.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(try_from = "String", into = "String")]
#[cfg_attr(feature = "ts", ts(as = "String"))]
pub struct Snowflake(String);

/// A Discord id that isn't one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a Discord id is a number")]
pub struct NotAnId;

impl TryFrom<String> for Snowflake {
    type Error = NotAnId;

    fn try_from(id: String) -> Result<Self, NotAnId> {
        let digits = id.bytes().all(|b| b.is_ascii_digit());
        if digits && (1..=20).contains(&id.len()) {
            Ok(Self(id))
        } else {
            Err(NotAnId)
        }
    }
}

impl From<Snowflake> for String {
    fn from(id: Snowflake) -> Self {
        id.0
    }
}

impl fmt::Display for Snowflake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Snowflake {
    /// The id's digits.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Why Discord couldn't be asked something.
#[derive(Debug, thiserror::Error)]
pub enum BotError {
    /// It couldn't be reached, or took too long.
    #[error("Discord can't be reached: {0}")]
    Reach(#[from] reqwest::Error),
    /// It refused.
    #[error("Discord refused, with {status} and code {code}")]
    Refused {
        /// The HTTP status.
        status: reqwest::StatusCode,
        /// Discord's own code for why.
        code: u64,
    },
    /// It kept saying that it had been asked too much.
    #[error("Discord wants to be asked less")]
    Busy,
}

impl BotError {
    /// Whether it was about a message that isn't there.
    #[must_use]
    pub const fn is_unknown_message(&self) -> bool {
        matches!(self, Self::Refused { code, .. } if *code == UNKNOWN_MESSAGE)
    }

    /// Whether the bot isn't allowed to do it.
    #[must_use]
    pub fn is_forbidden(&self) -> bool {
        matches!(self, Self::Refused { status, .. } if *status == reqwest::StatusCode::FORBIDDEN)
    }

    /// Whether what it was asked about isn't there.
    #[must_use]
    pub fn is_gone(&self) -> bool {
        matches!(self, Self::Refused { status, .. } if *status == reqwest::StatusCode::NOT_FOUND)
    }

    /// Whether it's about someone who isn't in voice.
    #[must_use]
    pub fn is_out_of_voice(&self) -> bool {
        matches!(self, Self::Refused { code, .. } if NOT_IN_VOICE.contains(code))
    }
}

/// A Discord server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DiscordServer {
    /// Its id.
    pub id: Snowflake,
    /// What it's called there.
    pub name: String,
}

/// Where someone is in voice on a server.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct InVoice {
    /// The channel.
    #[serde(rename = "channel_id")]
    pub channel: Snowflake,
    /// Whether they're server-muted.
    #[serde(default)]
    pub mute: bool,
}

#[derive(Deserialize)]
struct Role {
    id: Snowflake,
    permissions: String,
}

#[derive(Deserialize)]
struct Guild {
    owner_id: Snowflake,
    roles: Vec<Role>,
}

#[derive(Deserialize)]
struct Member {
    roles: Vec<Snowflake>,
}

#[derive(Deserialize)]
struct BotGuild {
    id: Snowflake,
    name: String,
    permissions: String,
}

#[derive(Deserialize)]
struct Made {
    id: Snowflake,
}

/// The application, as far as commands need it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Application {
    /// The key Discord signs what it sends with.
    pub key: Vec<u8>,
    /// Where it sends commands, if it does.
    pub sends_to: Option<String>,
}

#[derive(Deserialize)]
struct SaidApplication {
    verify_key: String,
    interactions_endpoint_url: Option<String>,
}

#[derive(Deserialize)]
struct VoiceChannel {
    permission_overwrites: Vec<Overwrite>,
}

/// What a channel allows or denies a role or one person.
#[derive(Deserialize)]
struct Overwrite {
    id: Snowflake,
    #[serde(rename = "type")]
    kind: u8,
    deny: String,
}

/// Whether permissions hold all of `needs`.
fn hold(permissions: &str, needs: u64) -> bool {
    let has: u64 = permissions.parse().unwrap_or(0);
    has & ADMINISTRATOR != 0 || has & needs == needs
}

/// What someone may do across a server, or everything if they own it.
fn permissions(guild: &Guild, id: &Snowflake, who: &Snowflake, member: &Member) -> u64 {
    if guild.owner_id == *who {
        return u64::MAX;
    }
    // The role that everyone has goes by the server's own id.
    let has = |role: &&Role| role.id == *id || member.roles.contains(&role.id);
    let roles = guild.roles.iter().filter(has);
    roles.fold(0, |all, role| all | role.permissions.parse().unwrap_or(0))
}

/// Our bot on Discord. Every room has a copy.
#[derive(Clone)]
pub struct Bot(Arc<Inner>);

struct Inner {
    api: Url,
    site: Url,
    app: String,
    token: Secret,
    agent: String,
    http: reqwest::Client,
}

impl fmt::Debug for Bot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Bot")
            .field("app", &self.0.app)
            .finish_non_exhaustive()
    }
}

impl Bot {
    /// The bot of the application `app`, with Discord at `site`, for the instance at `ours`.
    ///
    /// # Errors
    ///
    /// Returns an error if there's no way to make HTTPS connections.
    pub fn new(app: String, token: Secret, site: &Url, ours: &Url) -> Result<Self, BotError> {
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(PATIENCE)
            .build()?;
        let mut api = site.clone();
        api.set_path("/api/v10");
        // Discord asks each bot to say where it's from, in this form.
        let agent = format!("DiscordBot ({ours}, {})", env!("CARGO_PKG_VERSION"));
        Ok(Self(Arc::new(Inner {
            api,
            site: site.clone(),
            app,
            token,
            agent,
            http,
        })))
    }

    /// Where someone who manages a Discord server adds the bot to it.
    #[must_use]
    pub fn invite(&self) -> String {
        let mut url = self.0.site.clone();
        url.set_path("/oauth2/authorize");
        url.query_pairs_mut()
            .append_pair("client_id", &self.0.app)
            .append_pair("scope", "bot")
            .append_pair("permissions", &(NEEDS | WISHES).to_string());
        url.into()
    }

    /// Where a channel opens in Discord.
    #[must_use]
    pub fn link(&self, guild: &Snowflake, channel: &Snowflake) -> String {
        let mut url = self.0.site.clone();
        url.set_path(&format!("/channels/{guild}/{channel}"));
        url.into()
    }

    pub(super) async fn ask(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, BotError> {
        for _ in 0..=MOST_WAITS {
            let mut url = self.0.api.clone();
            let (path, query) = path.split_once('?').unwrap_or((path, ""));
            url.set_path(&format!("/api/v10{path}"));
            url.set_query(Some(query).filter(|q| !q.is_empty()));
            let mut asked = self
                .0
                .http
                .request(method.clone(), url)
                .header("authorization", format!("Bot {}", self.0.token.expose()))
                .header("user-agent", &self.0.agent);
            if let Some(body) = body {
                asked = asked.json(body);
            }
            let answer = asked.send().await?;
            let status = answer.status();
            // Some answers have nothing in them.
            let said: Value = serde_json::from_slice(&answer.bytes().await?).unwrap_or(Value::Null);
            if status.is_success() {
                return Ok(said);
            }
            if status != reqwest::StatusCode::TOO_MANY_REQUESTS {
                let code = said["code"].as_u64().unwrap_or(0);
                return Err(BotError::Refused { status, code });
            }
            let wait = Duration::try_from_secs_f64(said["retry_after"].as_f64().unwrap_or(1.0));
            let wait = wait.unwrap_or(LONGEST_WAIT);
            if wait > LONGEST_WAIT {
                break;
            }
            tokio::time::sleep(wait).await;
        }
        Err(BotError::Busy)
    }

    pub(super) async fn read<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
    ) -> Result<T, BotError> {
        let said = self.ask(Method::GET, path, None).await?;
        serde_json::from_value(said).map_err(|error| {
            tracing::warn!(%error, "Discord answered with something else");
            BotError::Refused {
                status: reqwest::StatusCode::BAD_GATEWAY,
                code: 0,
            }
        })
    }

    /// Checks that Discord is there and knows the bot.
    ///
    /// # Errors
    ///
    /// Returns an error if it isn't, or doesn't.
    pub async fn answers(&self) -> Result<(), BotError> {
        self.ask(Method::GET, "/users/@me", None).await.map(|_| ())
    }

    /// What Discord knows of the application.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord doesn't say, or says it in another way than its documentation.
    pub async fn application(&self) -> Result<Application, BotError> {
        let said: SaidApplication = self.read("/applications/@me").await?;
        let key = unhex(&said.verify_key).ok_or(BotError::Refused {
            status: reqwest::StatusCode::BAD_GATEWAY,
            code: 0,
        })?;
        Ok(Application {
            key,
            sends_to: said.interactions_endpoint_url,
        })
    }

    /// Tells Discord the commands people can type, in place of any it had.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord refuses.
    pub async fn offer(&self, commands: &Value) -> Result<(), BotError> {
        let path = format!("/applications/{}/commands", self.0.app);
        self.ask(Method::PUT, &path, Some(commands))
            .await
            .map(|_| ())
    }

    /// Has Discord send commands to an address, which it tries first.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord refuses, or can't reach it.
    pub async fn send_to(&self, address: &str) -> Result<(), BotError> {
        let body = json!({ "interactions_endpoint_url": address });
        self.ask(Method::PATCH, "/applications/@me", Some(&body))
            .await
            .map(|_| ())
    }

    /// The Discord servers where someone may manage channels, and the bot may do what it needs to.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord doesn't say which servers the bot is in.
    pub async fn servers_of(&self, who: &Snowflake) -> Result<Vec<DiscordServer>, BotError> {
        self.servers_where(who, NEEDS, MANAGE_CHANNELS).await
    }

    /// The Discord servers where someone may manage roles, and the bot is. It needs to be allowed nothing there to see
    /// who has which.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord doesn't say which servers the bot is in.
    pub async fn servers_by_roles_of(
        &self,
        who: &Snowflake,
    ) -> Result<Vec<DiscordServer>, BotError> {
        self.servers_where(who, 0, MANAGE_ROLES).await
    }

    async fn servers_where(
        &self,
        who: &Snowflake,
        bots: u64,
        theirs: u64,
    ) -> Result<Vec<DiscordServer>, BotError> {
        let all: Vec<BotGuild> = self.read("/users/@me/guilds?limit=200").await?;
        let able = all.into_iter().filter(|g| hold(&g.permissions, bots));
        let found = able.map(|guild| async move {
            let may = self
                .manages(&guild.id, who, theirs)
                .await
                .unwrap_or_else(|error| {
                    if !error.is_gone() {
                        tracing::warn!(%error, "Discord didn't say what someone may do");
                    }
                    false
                });
            may.then_some(DiscordServer {
                id: guild.id,
                name: guild.name,
            })
        });
        let found: Vec<_> = stream::iter(found).buffered(AT_ONCE).collect().await;
        Ok(found.into_iter().flatten().collect())
    }

    async fn permissions_of(&self, guild: &Snowflake, who: &Snowflake) -> Result<u64, BotError> {
        // Asked first, since most people aren't in most servers.
        let member: Member = self.read(&format!("/guilds/{guild}/members/{who}")).await?;
        let about: Guild = self.read(&format!("/guilds/{guild}")).await?;
        Ok(permissions(&about, guild, who, &member))
    }

    async fn manages(
        &self,
        guild: &Snowflake,
        who: &Snowflake,
        what: u64,
    ) -> Result<bool, BotError> {
        let may = self.permissions_of(guild, who).await?;
        Ok(may & (what | ADMINISTRATOR) != 0)
    }

    /// Whether a channel's permissions don't hold someone: the server's owner, and its administrators.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord doesn't say, or they aren't in the server.
    pub async fn is_above(&self, guild: &Snowflake, who: &Snowflake) -> Result<bool, BotError> {
        let may = self.permissions_of(guild, who).await?;
        Ok(may & ADMINISTRATOR != 0)
    }

    pub(super) async fn make(&self, path: &str, body: &Value) -> Result<Snowflake, BotError> {
        let said = self.ask(Method::POST, path, Some(body)).await?;
        let made: Result<Made, _> = serde_json::from_value(said);
        made.map(|made| made.id).map_err(|_| BotError::Refused {
            status: reqwest::StatusCode::BAD_GATEWAY,
            code: 0,
        })
    }

    /// Makes a category for a game's channels.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord refuses.
    pub async fn make_category(
        &self,
        guild: &Snowflake,
        name: &str,
    ) -> Result<Snowflake, BotError> {
        let body = json!({ "name": name, "type": CATEGORY });
        self.make(&format!("/guilds/{guild}/channels"), &body).await
    }

    /// The bot's own id.
    async fn me(&self) -> Result<Snowflake, BotError> {
        let me: Made = self.read("/users/@me").await?;
        Ok(me.id)
    }

    /// Keeps someone from speaking in a channel, or lets them. Those who are in it have to be moved out and back before it does
    /// anything.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord refuses.
    pub async fn hush(
        &self,
        channel: &Snowflake,
        who: &Snowflake,
        on: bool,
    ) -> Result<(), BotError> {
        let path = format!("/channels/{channel}/permissions/{who}");
        if on {
            let body = json!({ "type": FOR_A_PERSON, "deny": SPEAK.to_string() });
            return self.ask(Method::PUT, &path, Some(&body)).await.map(|_| ());
        }
        self.delete(&path).await
    }

    /// Who's kept from speaking in a channel, one by one.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord doesn't say.
    pub async fn hushed(&self, channel: &Snowflake) -> Result<BTreeSet<Snowflake>, BotError> {
        let found: VoiceChannel = self.read(&format!("/channels/{channel}")).await?;
        let theirs = found.permission_overwrites.into_iter();
        let theirs = theirs.filter(|o| o.kind == FOR_A_PERSON && hold(&o.deny, SPEAK));
        Ok(theirs.map(|o| o.id).collect())
    }

    /// Makes a voice channel in a category, and says what it's for. Discord doesn't hold a server's owner and administrators to
    /// what it keeps others from.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord refuses.
    pub async fn make_channel(
        &self,
        guild: &Snowflake,
        category: &Snowflake,
        name: &str,
        kind: Kind,
        role: Option<&Snowflake>,
    ) -> Result<Snowflake, BotError> {
        let mut denied = match kind {
            Kind::Square => 0,
            Kind::Night => SPEAK,
            Kind::Room => CONNECT,
        };
        let mut overwrites = Vec::new();
        if let Some(role) = role {
            denied |= VIEW_CHANNEL;
            let allow = VIEW_CHANNEL.to_string();
            overwrites.push(json!({ "id": role, "type": FOR_A_ROLE, "allow": allow }));
        }
        if denied & (CONNECT | VIEW_CHANNEL) != 0 {
            // It can only move people where it could go itself.
            let (me, allow) = (self.me().await?, (VIEW_CHANNEL | CONNECT).to_string());
            overwrites.push(json!({ "id": me, "type": FOR_A_PERSON, "allow": allow }));
        }
        if denied != 0 {
            let denied = json!({ "id": guild, "type": FOR_A_ROLE, "deny": denied.to_string() });
            overwrites.insert(0, denied);
        }
        let body = json!({
            "name": name,
            "type": VOICE_CHANNEL,
            "parent_id": category,
            "permission_overwrites": overwrites,
        });
        self.make(&format!("/guilds/{guild}/channels"), &body).await
    }

    /// Makes a role that allows nothing by itself.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord refuses.
    pub async fn make_role(&self, guild: &Snowflake, name: &str) -> Result<Snowflake, BotError> {
        let body = json!({ "name": name, "permissions": "0" });
        self.make(&format!("/guilds/{guild}/roles"), &body).await
    }

    /// Deletes a role, if it's still there.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord refuses.
    pub async fn delete_role(&self, guild: &Snowflake, role: &Snowflake) -> Result<(), BotError> {
        self.delete(&format!("/guilds/{guild}/roles/{role}")).await
    }

    /// Gives someone a role, or takes it away.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord refuses.
    pub async fn give_role(
        &self,
        guild: &Snowflake,
        who: &Snowflake,
        role: &Snowflake,
        on: bool,
    ) -> Result<(), BotError> {
        let path = format!("/guilds/{guild}/members/{who}/roles/{role}");
        if on {
            return self.ask(Method::PUT, &path, None).await.map(|_| ());
        }
        self.delete(&path).await
    }

    pub(super) async fn delete(&self, path: &str) -> Result<(), BotError> {
        match self.ask(Method::DELETE, path, None).await {
            Err(error) if !error.is_gone() => Err(error),
            _ => Ok(()),
        }
    }

    /// Deletes a channel, if it's still there.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord refuses.
    pub async fn delete_channel(&self, channel: &Snowflake) -> Result<(), BotError> {
        self.delete(&format!("/channels/{channel}")).await
    }

    /// Where someone is in voice, if they are.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord doesn't say.
    pub async fn in_voice(
        &self,
        guild: &Snowflake,
        who: &Snowflake,
    ) -> Result<Option<InVoice>, BotError> {
        match self
            .read(&format!("/guilds/{guild}/voice-states/{who}"))
            .await
        {
            Ok(place) => Ok(Some(place)),
            Err(error) if error.is_out_of_voice() || error.is_gone() => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Moves someone who's in voice to a channel, and server-mutes them or lets them speak again in the same step.
    /// It says whether they were in voice.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord refuses.
    pub async fn put(
        &self,
        guild: &Snowflake,
        who: &Snowflake,
        channel: Option<&Snowflake>,
        mute: Option<bool>,
    ) -> Result<bool, BotError> {
        let mut body = json!({});
        if let Some(channel) = channel {
            body["channel_id"] = json!(channel);
        }
        if let Some(mute) = mute {
            body["mute"] = json!(mute);
        }
        let path = format!("/guilds/{guild}/members/{who}");
        match self.ask(Method::PATCH, &path, Some(&body)).await {
            Ok(_) => Ok(true),
            Err(error) if error.is_out_of_voice() => Ok(false),
            Err(error) => Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(digits: &str) -> Snowflake {
        digits.to_owned().try_into().unwrap()
    }

    #[test]
    fn an_id_is_only_digits_so_it_cant_change_an_address() {
        for wrong in ["", "1/../2", "12a", "-1", "123456789012345678901"] {
            assert_eq!(Snowflake::try_from(wrong.to_owned()), Err(NotAnId));
        }
        assert_eq!(id("1587250825552597241").as_str(), "1587250825552597241");
    }

    #[test]
    fn someone_may_do_what_their_roles_and_everyones_allow() {
        let role = |of: &str, may: u64| Role {
            id: id(of),
            permissions: may.to_string(),
        };
        let guild = Guild {
            owner_id: id("1"),
            roles: vec![
                role("9", CONNECT),
                role("5", MANAGE_CHANNELS),
                role("6", ADMINISTRATOR),
            ],
        };
        let member = |roles: &[&str]| Member {
            roles: roles.iter().map(|role| id(role)).collect(),
        };
        let may =
            |who: &str, roles: &[&str]| permissions(&guild, &id("9"), &id(who), &member(roles));
        assert_eq!(may("1", &[]), u64::MAX);
        assert_eq!(may("2", &[]), CONNECT);
        assert_eq!(may("2", &["5"]), CONNECT | MANAGE_CHANNELS);
        assert_eq!(may("2", &["6"]), CONNECT | ADMINISTRATOR);
        assert!(hold(&ADMINISTRATOR.to_string(), NEEDS));
        assert!(!hold(&MANAGE_CHANNELS.to_string(), NEEDS));
    }

    #[test]
    fn neither_the_token_nor_its_length_is_ever_written_out() {
        let site: Url = "https://discord.com".parse().unwrap();
        let ours: Url = "https://games.example.org".parse().unwrap();
        let bot = Bot::new("12".to_owned(), Secret::new("a-token"), &site, &ours).unwrap();
        assert_eq!(format!("{bot:?}"), "Bot { app: \"12\", .. }");
        assert_eq!(
            bot.invite(),
            "https://discord.com/oauth2/authorize?client_id=12&scope=bot&permissions=292555792"
        );
        assert_eq!(
            bot.link(&id("3"), &id("4")),
            "https://discord.com/channels/3/4"
        );
    }
}
