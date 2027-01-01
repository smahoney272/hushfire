//! What the app is told of news. Every time is in seconds since 1970, in UTC.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::listings::protocol::ListingView;

/// What happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
#[sqlx(type_name = "text", rename_all = "kebab-case")]
pub enum NewsKind {
    /// A seat came free, and it's kept for them for a while.
    Offered,
    /// They were invited to a game.
    Invited,
    /// They asked for a seat, and have one.
    Accepted,
    /// They asked for a seat, and are on the waitlist for one.
    Waitlisted,
    /// They asked for a seat and were told no, or theirs was taken back.
    Refused,
    /// They didn't take the seat they were offered in time, or say in time that they're still coming.
    Missed,
    /// Someone asked for a seat in a game they run.
    Asked,
    /// Their game is within a day, and they're asked if they're still coming.
    Check,
    /// Their game starts within the hour.
    Soon,
    /// Their game starts at another time than it did.
    Moved,
    /// Their game was taken down.
    Removed,
    /// A game was listed in a space they follow, or by someone they follow there.
    Listed,
    /// A game was listed that a search they saved finds.
    Found,
    /// Someone asked to be friends.
    Befriend,
    /// Someone they asked to be friends said yes.
    Befriended,
    /// Someone wrote to them, and they haven't read it.
    Messaged,
    /// The moderators of a space they're in wrote to them, and they haven't read it.
    TeamWrote,
    /// A member answered a space's moderators, of whom they're one, and none of them has read it.
    TeamAnswered,
}

/// One thing that happened. It's gone once it's no longer true.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct NewsItem {
    /// Another one if the same happens again.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What happened.
    pub kind: NewsKind,
    /// When.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at: i64,
    /// Whether they've seen it.
    pub seen: bool,
    /// The game, unless it was taken down.
    pub game: Option<ListingView>,
    /// What a space's moderators and a member wrote to each other, if it's news of that.
    #[cfg_attr(feature = "ts", ts(type = "string | null"))]
    pub thread: Option<Uuid>,
    /// What a game that was taken down was called, whom news of a friend is about, or the space or member who wrote.
    pub title: Option<String>,
    /// When a game that was taken down was to start.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub starts_at: Option<i64>,
    /// How many people are asking for a seat in a game they run.
    pub asking: u32,
}

/// `POST /api/news/seen`: someone has seen these.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct SeenNews {
    /// Which.
    #[cfg_attr(feature = "ts", ts(type = "string[]"))]
    pub ids: Vec<Uuid>,
}

/// How soon someone hears of something by email.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Pace {
    /// Within a few minutes.
    AtOnce,
    /// With the rest, once a day in the morning.
    Daily,
    /// Not by email.
    #[default]
    Never,
}

/// How soon someone hears of each kind of thing by email.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Paces {
    /// A seat came free for them, or they ran out of time to take or keep one.
    pub seats: Pace,
    /// What became of a seat they asked for.
    pub answers: Pace,
    /// Someone invited them.
    pub invitations: Pace,
    /// Someone asked for a seat in a game they run.
    pub asking: Pace,
    /// Their game is within a day, or within the hour.
    pub reminders: Pace,
    /// Their game moved or was taken down.
    pub changes: Pace,
    /// A new game from someone or somewhere they follow, or that a saved search finds.
    #[serde(default)]
    pub games: Pace,
    /// Someone asks to be friends, or says yes.
    #[serde(default)]
    pub friends: Pace,
    /// Someone wrote to them.
    #[serde(default)]
    pub messages: Pace,
}

/// The hours in which nothing is sent, by their own clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct QuietHours {
    /// The hour they start at, from 0 to 23.
    pub from: u8,
    /// The hour they end at. It can be the next day.
    pub until: u8,
}

/// Where someone's news goes when they aren't in the app.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
#[sqlx(type_name = "text", rename_all = "kebab-case")]
pub enum NewsWay {
    /// To the first address they sign in with.
    #[default]
    Email,
    /// In a private message from the instance's bot, to the Discord account they sign in with.
    Discord,
}

/// `POST /api/news/choices`: what someone wants to hear of when they aren't here, and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct NewsChoices {
    /// How soon for each kind of thing.
    pub paces: Paces,
    /// When to send nothing, if ever.
    pub quiet: Option<QuietHours>,
    /// Their time zone, such as `Europe/London`. One the server doesn't know becomes `UTC`.
    pub zone: String,
    /// Where to send it.
    #[serde(default)]
    pub way: NewsWay,
}

/// `GET /api/news/choices`: what they chose, and where it goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct NewsByEmail {
    /// Whether the instance can send email at all.
    pub sends: bool,
    /// Their address, if they have one.
    pub address: Option<String>,
    /// Whether they sign in with Discord, so its bot could write to them. Nothing, if the instance has no bot.
    pub discord: Option<bool>,
    /// Whether Discord has stopped the bot writing to them since they chose that.
    pub refused: bool,
    /// What they chose.
    pub choices: NewsChoices,
}
