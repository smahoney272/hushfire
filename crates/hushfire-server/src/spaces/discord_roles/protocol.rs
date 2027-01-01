//! What the app asks and is told about a space's roles that follow a Discord server's.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::discord::Snowflake;
use crate::discord::roles::DiscordRole;

/// A role in a space that can follow one on Discord.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum FollowingRole {
    /// Running games.
    Narrator,
    /// One that the space made, by its id. It can at most run games.
    Custom(#[cfg_attr(feature = "ts", ts(type = "string"))] Uuid),
}

/// `GET /api/spaces/{space}/discord-roles`: for everyone in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DiscordRolesView {
    /// What they follow, if they do.
    pub on: Option<RolesFrom>,
    /// Whether this person's roles do.
    pub mine: bool,
    /// Whether this person signs in with Discord, which it takes.
    pub signs_in: bool,
    /// How it's set up. Only for whoever changes the space's roles.
    pub set_up: Option<RolesSetUp>,
}

/// The Discord server a space's roles follow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RolesFrom {
    /// What it's called.
    pub server: String,
    /// The space's roles that someone there can get.
    pub roles: Vec<FollowingRole>,
}

/// How a space's roles follow a Discord server's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RolesSetUp {
    /// Which role there gives which here.
    pub pairs: Vec<RolePairView>,
    /// The space's roles that can follow one.
    pub can: Vec<FollowingRole>,
    /// Whether Discord didn't tell the bot the last time.
    pub shut_out: bool,
    /// Where to add the bot to a server.
    pub invite: String,
}

/// A role on Discord and the one it gives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RolePairView {
    /// The space's.
    pub role: FollowingRole,
    /// Discord's.
    pub from: DiscordRole,
}

/// `POST /api/spaces/{space}/discord-roles`: has roles follow a server's, in place of any that did.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ChoosingRoles {
    /// The server.
    pub server: Snowflake,
    /// Which role there gives which here. Each of the space's can be here once.
    pub pairs: Vec<RolePair>,
}

/// A role on Discord and the one it's to give.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RolePair {
    /// The space's.
    pub role: FollowingRole,
    /// Discord's.
    pub from: Snowflake,
}

/// `POST /api/spaces/{space}/discord-roles/mine`: whether this person's roles follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct FollowingDiscord {
    /// Whether they do.
    pub on: bool,
}
