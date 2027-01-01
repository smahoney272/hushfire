//! What the app sends and is told about kept setups.

use std::collections::BTreeSet;

use hushfire_board::SetupChanges;
use hushfire_engine::id::Name;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A setup kept to play again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct KeptSetup {
    /// What it's called.
    pub name: String,
    /// The game, by its id.
    pub game: String,
    /// The rule changes it's played with.
    #[cfg_attr(feature = "ts", ts(as = "Vec<Name>"))]
    pub modifiers: BTreeSet<Name>,
    /// What's changed of the game's setup.
    #[cfg_attr(
        feature = "ts",
        ts(type = "import(\"@hushfire/engine/board\").SetupChanges")
    )]
    pub changes: SetupChanges,
}

/// One shared in a space, as someone who runs its games sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SharedSetup {
    /// It.
    pub setup: KeptSetup,
    /// What whoever shared it is called there, if they're still in the space.
    pub by: Option<String>,
    /// Whether they can take it out.
    pub removes: bool,
}

/// Deleting one, or taking it out of a space.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RemovingSetup {
    /// What it's called.
    pub name: String,
}

/// `GET /api/setups`: what someone can start from here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PublishedSetups {
    /// Whether people can publish theirs here.
    pub publishes: bool,
    /// Those the games come with, then what people have published, the last first.
    pub setups: Vec<PublishedSetup>,
}

/// One anyone here can start from. Who published it isn't said.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each says something of its own"
)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PublishedSetup {
    /// Its id, or nothing if a game comes with it.
    #[cfg_attr(feature = "ts", ts(type = "string | null"))]
    pub id: Option<Uuid>,
    /// What's played, however it's named, for liking it.
    pub key: String,
    /// It. One a game comes with has no name of its own.
    pub setup: KeptSetup,
    /// How many can play, or nothing if the game has changed and it can't be played now. Only whoever published it is
    /// shown that.
    pub players: Option<Players>,
    /// How many roles it draws from.
    pub roles: u16,
    /// How many of those ask more of whoever plays them, as their pack says.
    pub complex: u16,
    /// Whether whoever asks published it.
    pub mine: bool,
    /// Whether a moderator hid it from everyone else.
    pub hidden: bool,
    /// When it was published, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at: i64,
    /// How many online games have been played with it.
    pub plays: u32,
    /// How many people like it.
    pub likes: u32,
    /// Whether whoever asks has played or run it, and so can like it.
    pub played: bool,
    /// Whether they like it.
    pub liked: bool,
}

/// `POST /api/setups/like`: liking a setup, or not any more.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Liking {
    /// Its [`PublishedSetup::key`].
    pub key: String,
    /// Whether they like it.
    pub likes: bool,
}

/// How many can play.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Players {
    /// The fewest.
    pub least: u16,
    /// The most.
    pub most: u16,
}

/// Why a setup wasn't published or taken out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum PublishRefused {
    /// They aren't signed in.
    SignedOut,
    /// There's no such setup of theirs.
    NotFound,
    /// Setups aren't published here.
    NotHere,
    /// It can't be played, or its name can't be shown.
    BadSetup,
    /// Its name isn't allowed.
    NameBlocked,
    /// The same setup is there already, or comes with the game.
    ThereAlready,
    /// They've published as many as they can.
    TooMany,
    /// They've published as many as they can in a day.
    TooManyToday,
    /// It can't be done now.
    Unavailable,
}

/// The answer when one wasn't.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PublishRefusal {
    /// Why.
    pub reason: PublishRefused,
}
