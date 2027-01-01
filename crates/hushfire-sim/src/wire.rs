//! What simulated players and the server say to each other, besides the game.
//!
//! The game uses the screen format's own messages, from the engine. The messages around it, for
//! joining and the lobby, are the server's, which this crate can't link because the server is
//! under another licence. So they're written out again here, as the server sends them. The
//! server's own tests play games with these players, so the two can't drift apart unnoticed.

use std::fmt;

use hushfire_engine::screen::message::{FromScreen, ToScreen};
use serde::{Deserialize, Serialize};

/// Someone in a room. The number says only the order people joined in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PersonId(pub u16);

/// What a simulated player asks of the room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RoomRequest {
    /// The first message on a connection: who this is.
    Enter {
        /// The key given to this device when it joined.
        key: String,
    },
    /// The Narrator starts a game with everyone in the lobby.
    Start,
    /// The Narrator fills empty seats with simulated players, in a development build.
    Fill {
        /// How many to add, as far as the room has seats.
        players: u16,
    },
    /// The Narrator takes a player out of the lobby.
    Remove {
        /// Who.
        person: PersonId,
    },
    /// A player leaves the lobby.
    Leave,
    /// The Narrator goes back to the lobby, once a game has ended.
    Lobby,
    /// The Narrator closes the room, which deletes it.
    Close,
}

/// Anything a simulated player sends on a room's connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Sent {
    /// To the game.
    Screen(FromScreen),
    /// To the room.
    Room(RoomRequest),
}

/// What a room tells a screen, besides the game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RoomMessage {
    /// The lobby as it stands. It replaces any game on the screen.
    Lobby(Lobby),
    /// Who's in the room without a seat in the game being played, waiting to be seated.
    Waiting {
        /// Them, in the order they came.
        people: Vec<LobbyPerson>,
    },
    /// This device is no longer in the room, and the connection ends.
    Closed {
        /// Why.
        reason: Closed,
    },
    /// Where they can read and write, with the latest messages. Simulated players say nothing and
    /// take no notice, so what's in this and the messages after it isn't spelled out.
    Chat(serde_json::Value),
    /// Where they can read and write now.
    Channels(serde_json::Value),
    /// Something someone wrote.
    Message(serde_json::Value),
    /// A message was taken down.
    Unsaid(serde_json::Value),
    /// Who runs the game. The lobby says so too, and simulated players never change it.
    Narrators(serde_json::Value),
    /// The room's voice. Simulated players never join it.
    Voice(serde_json::Value),
    /// Who has asked to pause a game the rules run. Simulated players never do.
    Asks(serde_json::Value),
}

/// Why a device isn't in a room any more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Closed {
    /// There's no such room, or the key isn't one of its keys.
    NotFound,
    /// The Narrator took this player out, or they left.
    Removed,
    /// The Narrator closed the room.
    Ended,
    /// This person has the room open in too many places, and this was the oldest.
    Elsewhere,
    /// The instance's rules don't let this person into the room now.
    Refused,
}

/// Who is in the lobby.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lobby {
    /// Who this device is.
    pub you: PersonId,
    /// Who runs the game.
    pub narrator: LobbyPerson,
    /// Everyone else, in the order they'll sit.
    pub players: Vec<LobbyPerson>,
    /// The fewest players a game takes.
    pub least: u16,
    /// The most players a game takes.
    pub most: u16,
    /// The game the room plays, by its id, such as `werewolf`.
    pub game: String,
    /// Who the room is for, as the server names it.
    pub audience: String,
    /// Whether this device can fill empty seats with simulated players.
    #[serde(default, skip_serializing_if = "is_false")]
    pub fill: bool,
    /// Whether the rules run its games, so whoever runs it is a host who plays.
    #[serde(default, skip_serializing_if = "is_false")]
    pub rules: bool,
    /// The rule changes its games are played with.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<String>,
    /// Whether players are a little less likely to be on the team they were last on.
    #[serde(default, skip_serializing_if = "is_false")]
    pub spread_teams: bool,
    /// What this device's player would rather be dealt, if they play.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wish: Option<serde_json::Value>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes fields by reference"
)]
const fn is_false(value: &bool) -> bool {
    !*value
}

/// Someone in the lobby.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbyPerson {
    /// Their number in this room.
    pub id: PersonId,
    /// Their name.
    pub name: String,
    /// Their pronouns, if they gave any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pronouns: Option<String>,
    /// The picture they came in with, or nothing for the one made from their name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
    /// Whether they're connected now.
    pub connected: bool,
}

/// Anything a room sends a screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Received {
    /// From the game.
    Screen(ToScreen),
    /// From the room.
    Room(RoomMessage),
}

/// What to call someone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Introduction {
    /// What to call them.
    pub name: String,
}

/// A month and year of birth, as the age screen gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Born {
    /// The year.
    pub year: u16,
    /// The month, from 1.
    pub month: u8,
}

/// The body of a request to open or join a room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Joining {
    /// What to call them.
    pub who: Introduction,
    /// When they were born.
    pub born: Born,
    /// The game a room opened with it plays, or the instance's first if `None`. Only for opening.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game: Option<String>,
}

/// The answer to opening or joining a room. Its `Debug` leaves out the room and the key, which
/// together let anyone in.
#[derive(Clone, PartialEq, Eq, Deserialize)]
pub struct Admission {
    /// The room, as in its invite link.
    pub room: String,
    /// This device's key. Whoever has it is this person.
    pub key: String,
}

impl fmt::Debug for Admission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Admission").finish_non_exhaustive()
    }
}

/// A refusal to open or join a room.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Refusal {
    /// Why, as the server names it, such as `full`.
    pub reason: String,
}
