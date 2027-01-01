//! Text chat in a room ([ADR 0064](../../../../../docs/adr/0064-chat-in-rooms.md)).

use hushfire_engine::id::{Name, SeatId};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{PersonId, Words};
use crate::safety::UnknownValue;

/// A text channel in a room.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Channel {
    /// Its name in the game's pack, whose word for it is `channel-<id>`. The room's own channel, for the
    /// lobby and once a game is over, has none, and nor has a private talk.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(type = "string", optional))]
    pub id: Option<Name>,
    /// Whose private line with the Narrator it is, in a channel that has them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub line: Option<SeatId>,
    /// The players the Narrator is talking to together, in order, if it's a private talk
    /// ([ADR 0094](../../../../../docs/adr/0094-private-talks.md)).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<SeatId>>", optional))]
    pub among: Vec<SeatId>,
}

impl Channel {
    /// Whether it belongs to a game, and not to the room.
    #[must_use]
    pub fn is_of_game(&self) -> bool {
        self.id.is_some() || !self.among.is_empty()
    }
}

/// A channel someone can read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each says something of its own about the channel"
)]
pub struct OpenChannel {
    /// Which.
    pub channel: Channel,
    /// Who reads what's written in it.
    pub read_by: ReadBy,
    /// Whether they can write in it now.
    pub write: bool,
    /// Whether the others in it aren't told their name when they write. The Narrator is.
    pub unnamed: bool,
    /// For whispers, who they can whisper to now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub neighbours: Option<Neighbours>,
    /// For side rooms and whispers, whether the Narrator reads them. They usually can't.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub overheard: bool,
    /// Whether they can't hear or read anything in it for now, because of something in the game.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub deaf: bool,
    /// Whether it's turned on, where this person can turn it on or off. Only the Narrator is told of one
    /// that's off ([ADR 0090](../../../../../docs/adr/0090-turning-channels-off.md)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub on: Option<bool>,
}

/// The players next to someone, who they can whisper to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Neighbours {
    /// Where they sit.
    pub seats: Vec<SeatId>,
    /// Who among them this person has turned down for the rest of the game. They aren't told.
    pub refusing: Vec<SeatId>,
}

/// Something a player writes to be read once someone's dead
/// ([ADR 0186](../../../../../docs/adr/0186-wills-and-deafening.md)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum WillPage {
    /// Their own will.
    Will,
    /// A note left on whoever they kill.
    Note,
    /// A will to be found in place of another's.
    Forgery,
}

impl WillPage {
    /// How it's stored.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Will => "will",
            Self::Note => "note",
            Self::Forgery => "forgery",
        }
    }

    /// The page stored as `s`.
    pub(crate) fn parse(s: &str) -> Result<Self, UnknownValue> {
        let all = [Self::Will, Self::Note, Self::Forgery];
        let found = all.into_iter().find(|page| page.as_str() == s);
        found.ok_or_else(|| UnknownValue(s.to_owned()))
    }
}

/// A page someone can write, as only they see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct OwnPage {
    /// Which.
    pub page: WillPage,
    /// What it says so far.
    pub words: Words,
}

/// Whose death a message was found with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct FoundWith {
    /// Who died.
    pub seat: SeatId,
    /// What it is. Only the Narrator is told that a will is a forgery.
    pub page: WillPage,
}

/// Who reads what's written in a channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum ReadBy {
    /// Everyone in the room, seated or not.
    Everyone,
    /// Whoever is in it, and the Narrator.
    Members,
    /// Only those in the same side room, and not the Narrator
    /// ([ADR 0091](../../../../../docs/adr/0091-side-rooms.md)).
    SideRoom,
    /// Only whoever it's whispered to, and not the Narrator
    /// ([ADR 0093](../../../../../docs/adr/0093-whispers.md)).
    Whisper,
    /// Those in a private talk, and the Narrator.
    Talk,
}

/// What whoever runs the room has chosen for its chat. Everyone in it is told
/// ([ADR 0086](../../../../../docs/adr/0086-chat-rules.md)).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ChatRules {
    /// Slow mode: how many seconds each person waits between messages other players can read, or
    /// nothing for no wait.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub slow: Option<u16>,
    /// Whether messages are checked with the word list for names.
    pub filter: bool,
}

/// The most seconds slow mode can have someone wait: an hour.
pub const SLOWEST: u16 = 3600;

/// How many seconds a message can be changed for once it's sent
/// ([ADR 0087](../../../../../docs/adr/0087-editing-messages.md)).
pub const EDITABLE: u16 = 60;

/// The chat as someone sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Chat {
    /// The channels they can read.
    pub channels: Vec<OpenChannel>,
    /// Who the Narrator has stopped writing where other players read. Only the Narrator is told of anyone
    /// but themself.
    pub muted: Vec<PersonId>,
    /// Whether a moderator has stopped them writing anywhere. Nobody else is told.
    pub silenced: bool,
    /// The rules chosen for it.
    pub rules: ChatRules,
    /// Whether messages are always checked here, because minors can join.
    pub always_filtered: bool,
    /// The roles they can claim: every one the game could have, while they've a seat in it.
    #[cfg_attr(feature = "ts", ts(type = "Array<string>"))]
    pub claims: Vec<Name>,
    /// What they can write to be read once someone's dead.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<OwnPage>>", optional))]
    pub pages: Vec<OwnPage>,
    /// The latest messages they can read in each channel, the oldest first.
    pub messages: Vec<ChatMessage>,
    /// The channels with [earlier](super::RoomRequest::Earlier) ones.
    pub more: Vec<Channel>,
}

/// A message, as someone sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ChatMessage {
    /// Its id, which is random and says nothing about any other.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// Where it was written.
    pub channel: Channel,
    /// Who wrote it, or nothing if its readers aren't told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub from: Option<Writer>,
    /// Whether it's whoever this is for.
    pub yours: bool,
    /// In a side room, what everyone else who was there is called, but for any who have left the room
    /// this is in. For a whisper, whoever it was with.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<String>>", optional))]
    pub with: Vec<String>,
    /// Whose death it was found with, if it's a will or a note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub found: Option<FoundWith>,
    /// When it was sent, in seconds since 1970.
    pub at: u32,
    /// Whether whoever wrote it has changed it since.
    #[serde(default, skip_serializing_if = "super::is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub edited: bool,
    /// How many more seconds whoever this is for can change it, if it's theirs and they can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub editable: Option<u16>,
    /// What it says.
    pub says: Says,
    /// The reactions to it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Reacted>>", optional))]
    pub reactions: Vec<Reacted>,
}

/// What someone can mark a message with ([ADR 0088](../../../../../docs/adr/0088-reactions.md)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Reaction {
    /// They agree.
    Agree,
    /// They don't.
    Disagree,
    /// It's funny.
    Laugh,
    /// It's a surprise.
    Surprise,
    /// They have their doubts.
    Suspect,
    /// They like it.
    Love,
}

impl Reaction {
    /// Every one, in the order they're shown.
    pub const ALL: [Self; 6] = [
        Self::Agree,
        Self::Disagree,
        Self::Laugh,
        Self::Surprise,
        Self::Suspect,
        Self::Love,
    ];

    /// As it's stored.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Agree => "agree",
            Self::Disagree => "disagree",
            Self::Laugh => "laugh",
            Self::Surprise => "surprise",
            Self::Suspect => "suspect",
            Self::Love => "love",
        }
    }

    /// Reads it back.
    ///
    /// # Errors
    ///
    /// Returns an error if there's no such reaction.
    pub fn parse(stored: &str) -> Result<Self, UnknownValue> {
        let mut all = Self::ALL.into_iter();
        all.find(|r| r.as_str() == stored)
            .ok_or_else(|| UnknownValue(stored.to_owned()))
    }
}

/// One of the reactions to a message, as someone sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Reacted {
    /// Which.
    pub reaction: Reaction,
    /// How many people marked it so.
    pub count: u16,
    /// Whether whoever this is for did.
    pub yours: bool,
    /// What the others are called, but for any who have left or whose names they aren't told.
    pub names: Vec<String>,
}

/// Who wrote a message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Writer {
    /// Their number.
    pub person: PersonId,
    /// What they're called now, or nothing if they've left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub name: Option<String>,
    /// The seat they had when they wrote it, if they had one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub seat: Option<SeatId>,
    /// Whether they ran the game when they wrote it.
    #[serde(default, skip_serializing_if = "super::is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub narrator: bool,
}

/// What a message says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Says {
    /// Its words.
    Words {
        /// As they were written, but for spaces.
        words: Words,
        /// The links in them that work here, each as it's written in them. Any other stays plain text.
        links: Vec<String>,
        /// The role it claims, if it claims one ([ADR 0089](../../../../../docs/adr/0089-claiming-a-role.md)).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(type = "string", optional))]
        claim: Option<Name>,
    },
    /// It was taken down.
    Removed(RemovedBy),
}

/// Who took a message down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum RemovedBy {
    /// Whoever wrote it.
    Writer,
    /// The Narrator.
    Narrator,
    /// A moderator.
    Moderator,
}

impl RemovedBy {
    /// As it's stored.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Writer => "writer",
            Self::Narrator => "narrator",
            Self::Moderator => "moderator",
        }
    }

    /// Reads a stored value.
    ///
    /// # Errors
    ///
    /// Returns [`UnknownValue`] if it isn't one.
    pub fn parse(stored: &str) -> Result<Self, UnknownValue> {
        match stored {
            "writer" => Ok(Self::Writer),
            "narrator" => Ok(Self::Narrator),
            "moderator" => Ok(Self::Moderator),
            _ => Err(UnknownValue(stored.to_owned())),
        }
    }
}

/// Why a message wasn't sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum SayRefused {
    /// It has no words, or a character that can't be shown.
    NoWords,
    /// It's over [`MOST_WORDS`] characters.
    TooLong,
    /// It has a word that isn't allowed here.
    BlockedWord,
    /// They can't write there now. It's the same if there's no such channel, so it says nothing of ones
    /// they aren't in.
    Closed,
    /// The Narrator has stopped them writing where other players read.
    Muted,
    /// A moderator has stopped them writing.
    Silenced,
    /// They've sent too many in the last few seconds.
    TooFast,
    /// It's an old message, and can't be changed any more.
    TooLate,
    /// Slow mode is on, and they wrote less than its wait ago.
    SlowMode,
    /// The server can't keep it now.
    Unavailable,
}

/// The most characters a message can have.
pub const MOST_WORDS: usize = 500;
