//! What the app sends and is told about direct messages.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// One of someone's conversations, as only they see it.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is something of its own the app shows"
)]
#[expect(
    missing_debug_implementations,
    reason = "what someone wrote must not reach the server's logs"
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Conversation {
    /// Its id, which only the two of them have.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What the other was called where they met, or the space whose moderators wrote.
    pub name: String,
    /// Whether it's with a space's moderators.
    pub team: bool,
    /// Whether it waits for them to choose to answer.
    pub waiting: bool,
    /// Whether there's something in it they haven't read.
    pub unread: bool,
    /// The last message, unless it was taken back.
    pub last: Option<String>,
    /// Whether the last message is theirs.
    pub mine: bool,
    /// When it was sent, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at: i64,
}

/// `GET /api/messages/{conversation}`: a conversation and its messages.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[expect(
    missing_debug_implementations,
    reason = "what someone wrote must not reach the server's logs"
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ConversationView {
    /// What the other was called where they met.
    pub name: String,
    /// Whether it waits for them to choose to answer.
    pub waiting: bool,
    /// The messages, the first sent first.
    pub messages: Vec<DirectMessage>,
    /// Whether there are earlier ones.
    pub earlier: bool,
}

/// A direct message.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[expect(
    missing_debug_implementations,
    reason = "what someone wrote must not reach the server's logs"
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DirectMessage {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// Whether whoever asks wrote it.
    pub mine: bool,
    /// What it says, or nothing if its writer took it back.
    pub words: Option<String>,
    /// The links in it that work, as they're written.
    pub links: Vec<String>,
    /// When it was sent, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at: i64,
}

/// `POST /api/messages`: whom to write to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Addressing {
    /// One of their friends.
    Friend(#[cfg_attr(feature = "ts", ts(type = "string"))] Uuid),
    /// Someone they played with lately.
    Played(#[cfg_attr(feature = "ts", ts(type = "string"))] Uuid),
    /// A member of a space they're in.
    Member {
        /// The space.
        #[cfg_attr(feature = "ts", ts(type = "string"))]
        space: Uuid,
        /// Which member.
        #[cfg_attr(feature = "ts", ts(type = "string"))]
        member: Uuid,
    },
}

/// The conversation that was opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Opened {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
}

/// `POST /api/messages/{conversation}/send`.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[expect(
    missing_debug_implementations,
    reason = "what someone wrote must not reach the server's logs"
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Sending {
    /// What it says.
    pub words: String,
}

/// `POST /api/messages/{conversation}/read`: the last message they've seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Reading {
    /// Which.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub to: Uuid,
}

/// `POST /api/spaces/{space}/team-messages`: whom its moderators write to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct WritingTo {
    /// Which member.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub member: Uuid,
}

/// What a space's moderators and a member have written to each other, as the moderators list it.
#[derive(Clone, PartialEq, Eq, Serialize, sqlx::FromRow)]
#[expect(
    missing_debug_implementations,
    reason = "what someone wrote must not reach the server's logs"
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TeamThread {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What the member is called there, or nothing if they've left.
    pub member: Option<String>,
    /// Whether the member has written something that none of the moderators has read.
    pub unread: bool,
    /// The last message, unless it was taken back.
    pub last: Option<String>,
    /// Whether the last message is the moderators'.
    pub from_team: bool,
    /// When it was sent, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at: i64,
}

/// `GET /api/team-messages/{thread}`: what a space's moderators and a member have written to each other.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[expect(
    missing_debug_implementations,
    reason = "what someone wrote must not reach the server's logs"
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TeamThreadView {
    /// Whether whoever asks is one of the moderators, and not the member.
    pub team: bool,
    /// The space's id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub scope: Uuid,
    /// What the space is called.
    pub space: String,
    /// What the member is called there, or nothing if they've left.
    pub member: Option<String>,
    /// The messages, the first sent first.
    pub messages: Vec<TeamMessage>,
    /// Whether there are earlier ones.
    pub earlier: bool,
}

/// A message between a space's moderators and a member.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[expect(
    missing_debug_implementations,
    reason = "what someone wrote must not reach the server's logs"
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TeamMessage {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// Whether it's from the moderators.
    pub from_team: bool,
    /// Whether whoever asks wrote it.
    pub mine: bool,
    /// Which moderator wrote it. Only the other moderators are told, while the writer is in the space.
    pub by: Option<String>,
    /// What it says, or nothing if its writer took it back.
    pub words: Option<String>,
    /// When it was sent, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at: i64,
}

/// Why something about messages wasn't done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum MessageRefused {
    /// They aren't signed in.
    SignedOut,
    /// There's no such person, conversation or message for them.
    NotFound,
    /// They can't write to this person. It could be an age, a block or what the person chose, and it isn't said which.
    CantMessage,
    /// They chose not to be written to by people they know like this, so they can't write to them.
    YouChose,
    /// The settings here don't let people write to each other unless they're friends, or share a space, or at all.
    NotHere,
    /// They're under 18, and can't send links.
    NoLinks,
    /// It says nothing, or has something in it that can't be shown.
    NoWords,
    /// It's too long.
    TooLong,
    /// It has a word that isn't allowed.
    BlockedWord,
    /// A moderator has stopped them writing for a while.
    Muted,
    /// They're in a game that isn't over.
    InGame,
    /// They've written to someone they don't know, who hasn't answered yet.
    NoAnswerYet,
    /// They've begun as many conversations as they can in a day.
    TooMany,
    /// They've sent as many messages as they can in a minute.
    TooFast,
    /// It can't be done now.
    Unavailable,
}

/// The answer when something wasn't done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MessageRefusal {
    /// Why.
    pub reason: MessageRefused,
}
