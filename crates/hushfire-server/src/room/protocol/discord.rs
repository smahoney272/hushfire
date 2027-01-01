//! What a room says about talking on Discord
//! ([ADR 0111](../../../../../docs/adr/0111-discord-voice-bot.md)).

use serde::{Deserialize, Serialize};

use super::voice::{VoiceLimit, VoicePerson};
use crate::discord::Snowflake;
use crate::discord::api::DiscordServer;

/// What someone asks about talking on Discord.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum DiscordAsk {
    /// Whoever leads the room asks which servers it could use.
    Servers,
    /// Whoever leads the room has it talk on one of them.
    Use {
        /// The server's id.
        server: Snowflake,
        /// Whether only those the bot moves can see the channels there.
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
        players_only: bool,
    },
    /// Whoever leads the room stops that, and the bot deletes the channels it made.
    Stop,
    /// To be moved by the bot, by the Discord account they sign in with.
    Join,
    /// To be left alone by it.
    Leave,
}

/// Why someone can't talk on Discord here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum DiscordRefused {
    /// Their account here has no Discord account to sign in with, or they have no account here.
    NoDiscord,
    /// The safety settings don't let them use voice here.
    NotAllowed,
    /// Their account is too new to use voice with strangers.
    NewAccount,
    /// The Narrator or a moderator has taken their voice away.
    TakenAway,
}

/// Where a room talks on Discord.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DiscordPlace {
    /// What the server is called.
    pub server: String,
    /// Opens the channel that everyone should be in now.
    pub link: String,
    /// Whether that's the one where nobody can speak.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub night: bool,
}

/// A room's talk on Discord. Everyone in the room is told the same, but for `limits`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DiscordTalk {
    /// Where it is, if it's on Discord.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub place: Option<DiscordPlace>,
    /// Those the bot moves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<VoicePerson>>", optional))]
    pub people: Vec<VoicePerson>,
    /// Whether the bot couldn't do the last thing it tried, so people may have to move by themselves.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub failing: bool,
    /// Whom the Narrator lets do less. Only whoever runs the game is told, though everyone on Discord can see who's kept from
    /// speaking there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<VoiceLimit>>", optional))]
    pub limits: Vec<VoiceLimit>,
}

/// The Discord servers a room could use, for whoever [asked](DiscordAsk::Servers).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DiscordServers {
    /// Those they manage that the bot is in, or nothing if Discord doesn't say.
    pub servers: Option<Vec<DiscordServer>>,
    /// Where they add the bot to another.
    pub invite: String,
}
