//! What browsers and rooms say to each other.
//!
//! The game itself uses the screen format's own messages, [`FromScreen`] and [`ToScreen`]
//! ([screen format section 3](../../../../docs/design/screen-format.md#3-updates)). These add what
//! comes before and around a game: proving who you are, the lobby, and the Narrator's tools.

use std::collections::BTreeSet;

use hushfire_board::{Action, SetupChanges, Wish};
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::screen::message::{
    Aid, DeadlineEnd, FromScreen, Outcome, PromptAnswer, ToScreen, ViewUpdate,
};
use hushfire_engine::screen::reveal::When;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::account::protocol::Kudo;
use crate::played::protocol::Recaps;

mod chat;
pub mod discord;
mod side;
pub mod voice;
mod watching;

pub use chat::{
    Channel, Chat, ChatMessage, ChatRules, EDITABLE, FoundWith, MOST_WORDS, Neighbours,
    OpenChannel, OwnPage, Reacted, Reaction, ReadBy, RemovedBy, SLOWEST, SayRefused, Says,
    WillPage, Writer,
};

pub use side::{
    Door, Knock, KnockAnswer, PrivateTalk, SideAsk, SideRoom, SideRooms, Standing, Talked,
};

use discord::{DiscordAsk, DiscordRefused, DiscordServers, DiscordTalk};
use voice::{Caption, Voice, VoiceAsk, VoicePass, VoiceRefused};
pub use watching::{
    Arrow, Marks, Truth, WatchAsk, WatchDesk, WatchRules, Watcher, Watches, Watching,
};

use crate::moderation::Category;
use crate::moderation::protocol::Statement;
use crate::safety::{Audience, Born, UnknownValue};

/// Someone in a room. The number says only the order people joined in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PersonId(pub u16);

/// The most characters a moderator's reason for putting a game right can have.
pub const MOST_WHY: usize = 200;

/// Something a moderator can put right in a game the rules run. None of it needs anything hidden.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Correction {
    /// Going back to when a day, a night or another phase began.
    BackTo(When),
    /// Marking a player dead or alive.
    SetAlive {
        /// Who.
        seat: SeatId,
        /// Whether they're alive.
        alive: bool,
    },
}

/// What a moderator put right, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Corrected {
    /// What.
    pub what: Correction,
    /// Why, in their words.
    pub why: String,
}

/// One of the two Narrators in a game where players choose which to ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum WhichNarrator {
    /// Narrator 1.
    #[serde(rename = "narrator-1")]
    One,
    /// Narrator 2.
    #[serde(rename = "narrator-2")]
    Two,
}

impl WhichNarrator {
    /// Both, in order.
    pub const BOTH: [Self; 2] = [Self::One, Self::Two];

    /// The other one.
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::One => Self::Two,
            Self::Two => Self::One,
        }
    }
}

/// What a browser asks of the room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum RoomRequest {
    /// The first message on a connection: who this is. `hello` follows it.
    Enter {
        /// The key given to this device when it joined.
        key: String,
    },
    /// The first message on a connection from a signed-in browser with no key for this room: it's
    /// whoever the account is in the room. `hello` follows it.
    EnterSignedIn {
        /// From `POST /api/auth/ticket`. It works once.
        ticket: String,
    },
    /// The Narrator starts a game with everyone in the lobby.
    Start,
    /// The Narrator has the room play the new version of its game's pack that they were told of
    /// ([`Lobby::newer`]).
    PlayVersion {
        /// Its fingerprint. If there's one after it by now, they're told of that instead.
        pack: String,
    },
    /// The Narrator fills empty seats with simulated players, to try a game alone. Only a
    /// development build does it ([`Lobby::fill`]); anywhere else it's ignored.
    Fill {
        /// How many to add, as far as the room has seats.
        players: u16,
    },
    /// The Narrator moves a player to another place round the table. A player moves themself, where
    /// [they may](Lobby::choose_seats).
    Move {
        /// Who.
        person: PersonId,
        /// Their new place, counting from 0.
        to: u16,
    },
    /// The Narrator puts the players in a random order round the table.
    Shuffle,
    /// The Narrator lets players choose where they sit, or not any more.
    ChooseSeats {
        /// Whether they can.
        on: bool,
    },
    /// The Narrator has someone who's standing by play from the next game on.
    StandIn {
        /// Who.
        person: PersonId,
    },
    /// The Narrator takes a player out of the lobby.
    Remove {
        /// Who.
        person: PersonId,
    },
    /// A Narrator sends someone out of the room during a game. A player's seat waits for someone else.
    SendOut {
        /// Who.
        who: Reported,
    },
    /// A player leaves the lobby.
    Leave,
    /// The Narrator uses one of their tools.
    Act {
        /// The screen's own reference, repeated in the reply.
        reference: u32,
        /// What to do.
        #[cfg_attr(feature = "ts", ts(type = "import(\"@hushfire/engine/board\").Action"))]
        action: Action,
    },
    /// The Narrator seats someone who's waiting, in a seat that joins the game being played
    /// ([ADR 0035](../../../../docs/adr/0035-room-seats.md)).
    Seat {
        /// The screen's own reference, repeated in the reply.
        reference: u32,
        /// Who.
        person: PersonId,
        /// The seat theirs sits after, going clockwise, or `None` to sit first.
        after: Option<SeatId>,
    },
    /// The Narrator gives someone who's waiting the seat of a player who's gone, with everything that seat
    /// has been told ([ADR 0067](../../../../docs/adr/0067-replacing-a-player.md)).
    Replace {
        /// The screen's own reference, repeated in the reply.
        reference: u32,
        /// Who.
        person: PersonId,
        /// The seat.
        seat: SeatId,
    },
    /// The lead makes someone a co-Narrator, or a co-Narrator stops being one, as the lead or they themself
    /// choose ([ADR 0068](../../../../docs/adr/0068-co-narrators-and-handover.md)).
    Help {
        /// The screen's own reference, repeated in the answer.
        reference: u32,
        /// Who.
        person: PersonId,
        /// Whether they help from now on.
        helps: bool,
    },
    /// The lead gives the lead to someone else, or a co-Narrator takes it once the lead has been gone a while.
    /// Whoever led is a co-Narrator then, and a player who takes over leaves their seat.
    HandOver {
        /// The screen's own reference, repeated in the answer.
        reference: u32,
        /// Who leads from now on.
        to: Reported,
    },
    /// The lead says which of those who run the game is Narrator 1 or Narrator 2, in a game with two.
    /// [`Handed`](RoomMessage::Handed) answers it.
    PlayNarrator {
        /// The screen's own reference, repeated in the answer.
        reference: u32,
        /// Who.
        person: PersonId,
        /// Which.
        narrator: WhichNarrator,
    },
    /// A player asks for a game the rules run to be paused, or to carry on, or takes that back. It happens once more than
    /// half of those here have asked ([ADR 0071](../../../../docs/adr/0071-rooms-without-a-narrator.md)).
    AskPause {
        /// The screen's own reference, repeated in the reply.
        reference: u32,
        /// Whether they'd have it paused.
        paused: bool,
        /// Whether they ask, or take it back.
        asks: bool,
    },
    /// Someone who waits takes a seat they've been [offered](RoomMessage::Offered)
    /// ([ADR 0179](../../../../docs/adr/0179-when-a-game-without-a-narrator-goes-wrong.md)).
    TakeSeat {
        /// The screen's own reference, repeated in the reply.
        reference: u32,
        /// The seat.
        seat: SeatId,
    },
    /// A moderator of the space or group the room is in puts right a game the rules run. Everyone is told what and why.
    PutRight {
        /// The screen's own reference, repeated in the reply.
        reference: u32,
        /// What.
        what: Correction,
        /// Why, for everyone to read.
        why: String,
    },
    /// The Narrator goes back to the lobby, once a game has ended. A host can end one early this way.
    Lobby,
    /// The Narrator closes the room, which deletes it.
    Close,
    /// The board of an in-person game sends what each phone should show, after a step or when
    /// asked to [catch a phone up](RoomMessage::CatchUp)
    /// ([ADR 0037](../../../../docs/adr/0037-in-person-relay-and-backup.md)).
    Relay(Box<Relaying>),
    /// The board says what became of an answer it was [passed](RoomMessage::Answer).
    Replied {
        /// The number the answer was passed with.
        to: u32,
        /// What became of it.
        #[cfg_attr(feature = "ts", ts(type = "import(\"@hushfire/engine\").Outcome"))]
        outcome: Outcome,
    },
    /// The board gives someone who's waiting a seat of its game, or takes theirs away with
    /// `None`. Whoever held that seat waits again.
    Give {
        /// The screen's own reference, repeated in the reply.
        reference: u32,
        /// Who.
        person: PersonId,
        /// The seat.
        seat: Option<SeatId>,
    },
    /// Anyone in the room reports someone else in it
    /// ([safety.md section 4](../../../../docs/design/safety.md#4-reports)).
    /// [`Reported`](RoomMessage::Reported) answers it.
    Report {
        /// The screen's own reference, repeated in the answer.
        reference: u32,
        /// Whom.
        about: Reported,
        /// What's wrong.
        category: Category,
        /// What happened, in the reporter's words, if they want to say. At most
        /// [`Words::MOST_IN_A_ROOM`] characters.
        words: Words,
        /// Whom they heard talking lately, in a room with voice.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "ts", ts(as = "Option<Vec<voice::Spoke>>", optional))]
        heard: Vec<voice::Spoke>,
        /// The captions they were sent that they chose to show whoever reads this.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "ts", ts(as = "Option<Vec<voice::Caption>>", optional))]
        captions: Vec<voice::Caption>,
    },
    /// Someone reports a message they can read, to whoever moderates the instance. It's about whoever wrote
    /// it, whether or not the reporter is told who that is. [`Reported`](RoomMessage::Reported) answers it.
    ReportMessage {
        /// The screen's own reference, repeated in the answer.
        reference: u32,
        /// Which.
        #[cfg_attr(feature = "ts", ts(type = "string"))]
        message: Uuid,
        /// What's wrong.
        category: Category,
        /// As in [`Report`](Self::Report).
        words: Words,
    },
    /// Someone with an account blocks someone else's, both in the room. It moves neither of them.
    /// [`Blocked`](RoomMessage::Blocked) answers it
    /// ([ADR 0047](../../../../docs/adr/0047-blocks-between-accounts.md)).
    Block {
        /// The screen's own reference, repeated in the answer.
        reference: u32,
        /// Whom.
        about: Reported,
    },
    /// Thanks someone for how they played or ran the game that's just been played. Only whoever asked is told what became of it, and the person
    /// thanked isn't told who it was.
    Thank {
        /// The client's reference for it.
        reference: u32,
        /// Whom they thank.
        about: Reported,
        /// What for.
        kudos: BTreeSet<Kudo>,
    },
    /// Someone has read a warning they were [told](RoomMessage::Told) of.
    Seen {
        /// The warning's id.
        #[cfg_attr(feature = "ts", ts(type = "string"))]
        action: Uuid,
    },
    /// Someone a moderator [told](RoomMessage::Told) to choose another name has chosen it.
    /// [`Renamed`](RoomMessage::Renamed) answers it. Nobody else can change theirs in a room.
    Rename {
        /// The screen's own reference, repeated in the answer.
        reference: u32,
        /// What to call them now.
        who: Introduction,
    },
    /// The Narrator locks the room, so nobody else can join it, or unlocks it. They can't undo a
    /// moderator's lock.
    Lock {
        /// Whether to lock it.
        locked: bool,
    },
    /// A player says what they'd rather be dealt, from the next game on. A new [`Lobby`] answers it, for them alone
    /// ([ADR 0082](../../../../docs/adr/0082-preferences-in-the-deal.md)).
    Wish(#[cfg_attr(feature = "ts", ts(type = "import(\"@hushfire/engine/board\").Wish"))] Wish),
    /// Someone writes in a channel. [`Sent`](RoomMessage::Sent) answers it.
    Say {
        /// The screen's own reference, repeated in the answer.
        reference: u32,
        /// Where.
        channel: Channel,
        /// What they say. At most [`MOST_WORDS`] characters.
        words: Words,
        /// The role they claim, if they claim one. It needs no words.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(type = "string", optional))]
        claim: Option<Name>,
        /// Who it's to, for a whisper.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        to: Option<SeatId>,
    },
    /// A player keeps what they'd leave to be read once someone's dead, in place of what they'd kept. Nothing written
    /// leaves nothing. [`Sent`](RoomMessage::Sent) answers it.
    Keep {
        /// The screen's own reference, repeated in the answer.
        reference: u32,
        /// Which page.
        page: WillPage,
        /// What it says. At most [`MOST_WORDS`] characters.
        words: Words,
    },
    /// Whoever wrote a message changes what it says, soon after sending it.
    /// [`Sent`](RoomMessage::Sent) answers it.
    Edit {
        /// The screen's own reference, repeated in the answer.
        reference: u32,
        /// The message's id.
        #[cfg_attr(feature = "ts", ts(type = "string"))]
        message: Uuid,
        /// What it says now. At most [`MOST_WORDS`] characters.
        words: Words,
    },
    /// Someone marks a message with a reaction, or takes theirs back.
    React {
        /// The message's id.
        #[cfg_attr(feature = "ts", ts(type = "string"))]
        message: Uuid,
        /// Which.
        reaction: Reaction,
        /// Whether to mark it.
        on: bool,
    },
    /// The Narrator starts or ends a private talk with several players.
    Talk {
        /// Who with.
        seats: Vec<SeatId>,
        /// Whether it's to go on.
        on: bool,
    },
    /// Someone does something about side rooms.
    Side(SideAsk),
    /// Whoever leads the room does something about people watching it.
    Watching(WatchAsk),
    /// Someone does something about the room's voice.
    Voice(VoiceAsk),
    /// Someone does something about talking on Discord.
    Discord(DiscordAsk),
    /// Whoever wrote a message takes it down, or the Narrator does.
    Unsay {
        /// The message's id.
        #[cfg_attr(feature = "ts", ts(type = "string"))]
        message: Uuid,
    },
    /// Someone wants the messages before one, in the same channel.
    /// [`Earlier`](RoomMessage::Earlier) answers it.
    Earlier {
        /// The channel.
        channel: Channel,
        /// The id of the oldest message they have.
        #[cfg_attr(feature = "ts", ts(type = "string"))]
        before: Uuid,
    },
    /// The Narrator stops someone writing where other players read, or lets them again. They can
    /// still write to the Narrator.
    Mute {
        /// Whom.
        about: Reported,
        /// Whether to stop them.
        muted: bool,
    },
    /// Whoever runs the room chooses the rules for its chat.
    SetChatRules(ChatRules),
}

/// Who locked a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Lock {
    /// Its Narrator, who can unlock it.
    Narrator,
    /// A moderator.
    Moderator,
}

impl Lock {
    /// As it's stored.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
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
            "narrator" => Ok(Self::Narrator),
            "moderator" => Ok(Self::Moderator),
            _ => Err(UnknownValue(stored.to_owned())),
        }
    }
}

/// Whom someone in a room reports, blocks or mutes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Reported {
    /// Someone in the lobby, waiting for a seat, or running the game.
    Person(PersonId),
    /// Whoever holds a seat in the game being played.
    Seat(SeatId),
}

/// What someone wrote. Its `Debug` hides it, so it can't reach the server's logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Words(pub String);

impl Words {
    /// The most characters a report can have.
    pub const MOST: usize = 4000;
    /// The most characters a report made in a room can have, which have to fit in one message.
    pub const MOST_IN_A_ROOM: usize = 1000;
}

impl std::fmt::Debug for Words {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Words(…)")
    }
}

/// Why a report wasn't kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum ReportRefused {
    /// It doesn't say what happened. Only the web form needs that.
    NoWords,
    /// It's too long.
    TooLong,
    /// The person isn't in the room, or it's the reporter.
    NotHere,
    /// Too many were sent in the past hour.
    TooMany,
    /// What they ask to be allowed isn't refused here.
    NotRefused,
    /// The server can't keep it now.
    Unavailable,
}

/// Why someone wasn't blocked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum BlockRefused {
    /// Whoever asked is here as a guest, so there's no account to block from.
    Guest,
    /// The other person is here as a guest, so there's no account to block.
    NoAccount,
    /// The person isn't in the room, or it's whoever asked.
    NotHere,
    /// The server can't do it now.
    Unavailable,
}

/// Why someone's thanks weren't kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum ThankRefused {
    /// Whoever asked is here as a guest, so they could be anyone.
    Guest,
    /// The other person is here as a guest, so there's no account to keep them.
    NoAccount,
    /// The game isn't over, or one of them had no part in it.
    NotNow,
    /// The server can't do it now.
    Unavailable,
}

/// What a board sends phones, and where its game is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Relaying {
    /// Updates for one viewer each.
    pub updates: Vec<RelayedUpdate>,
    /// The seats in the game now, in table order.
    pub seats: Vec<SeatId>,
    /// Whether it's night, when who connects and drops isn't shown.
    pub night: bool,
    /// When each running deadline ends.
    #[cfg_attr(
        feature = "ts",
        ts(type = "import(\"@hushfire/engine\").DeadlineEnd[]")
    )]
    pub deadlines: Vec<DeadlineEnd>,
}

/// An update for whoever holds a seat, or for everyone waiting when `seat` is left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RelayedUpdate {
    /// The seat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub seat: Option<SeatId>,
    /// The update, built on the board.
    #[cfg_attr(feature = "ts", ts(type = "import(\"@hushfire/engine\").ViewUpdate"))]
    pub update: ViewUpdate,
}

/// What a room tells a browser, besides the game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum RoomMessage {
    /// The lobby as it stands. It replaces any game on the screen.
    Lobby(Box<Lobby>),
    /// Who's in the room without a seat in the game being played, waiting for the Narrator to
    /// seat them. They watch the public table meanwhile.
    Waiting {
        /// Them, in the order they came.
        people: Vec<LobbyPerson>,
    },
    /// Who runs the game, to everyone, whenever that changes.
    Narrators {
        /// Who this device is.
        you: PersonId,
        /// The lead, then any co-Narrators. Where the rules run the game, its host.
        people: Vec<LobbyPerson>,
        /// Whether the rules run the game, so that whoever is named only hosts it.
        #[serde(default, skip_serializing_if = "is_false")]
        #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
        rules: bool,
        /// Who's Narrator 1, then who's Narrator 2, in a game with two while two people or more run it
        /// ([ADR 0184](../../../../docs/adr/0184-two-people-as-the-two-narrators.md)).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "ts", ts(as = "Option<Vec<PersonId>>", optional))]
        two: Vec<PersonId>,
    },
    /// Who has [asked](RoomRequest::AskPause) to pause a game the rules run, or to carry on if it's paused. To everyone,
    /// whenever that changes.
    Asks {
        /// Their seats.
        seats: Vec<SeatId>,
        /// How many have to ask.
        needed: u16,
        /// How many more times this person can ask to pause in this game.
        left: u8,
    },
    /// The seats of players who have gone that someone who waits can take now. To each of them, whenever that changes.
    Offered {
        /// The seats.
        seats: Vec<SeatId>,
    },
    /// What someone who moderates the space or group can do to a game the rules run, whenever that changes.
    PutsRight {
        /// The days and nights they can go back to, or nothing if they can't put anything right.
        begun: Option<Vec<When>>,
    },
    /// The last thing a moderator put right in this game. To everyone.
    Corrected(Corrected),
    /// What became of a [`Help`](RoomRequest::Help) or [`HandOver`](RoomRequest::HandOver).
    Handed {
        /// The request's reference.
        reference: u32,
        /// Why it was refused, if it was.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        refused: Option<HandRefused>,
    },
    /// To the others who run the game: who did what's just been done in it.
    Decided {
        /// Who.
        by: PersonId,
    },
    /// This device is no longer in the room, and the connection ends.
    Closed {
        /// Why.
        reason: Closed,
        /// What a moderator did, if that's why.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        statement: Option<Box<Statement>>,
    },
    /// To someone who's been warned, and nobody else, until they've [seen](RoomRequest::Seen) it.
    /// Or to someone who has to choose another name, until they [have](RoomRequest::Rename).
    Told {
        /// What a moderator did.
        statement: Statement,
    },
    /// The room was locked or unlocked. Someone who connects is told only if it's locked.
    Locked {
        /// Who locked it, or nobody if it's open.
        by: Option<Lock>,
    },
    /// Whether the board of an in-person game is connected. While it isn't, answers can't be
    /// given on phones: players ask the Narrator.
    Narrator {
        /// Whether it is.
        connected: bool,
    },
    /// To the board: an answer given on a player's phone, for their seat.
    Answer {
        /// The number to reply with.
        to: u32,
        /// The seat it was given for.
        seat: SeatId,
        /// The answer.
        #[cfg_attr(feature = "ts", ts(type = "import(\"@hushfire/engine\").PromptAnswer"))]
        answer: PromptAnswer,
    },
    /// To whoever made a report, and nobody else: what became of it.
    Reported {
        /// The reference the report was made with.
        reference: u32,
        /// Why it wasn't kept, or nothing if it was.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        refused: Option<ReportRefused>,
        /// The report's id, if it was kept. Whoever has it can see what was decided.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(type = "string", optional))]
        report: Option<Uuid>,
    },
    /// To whoever blocked someone, and nobody else: what became of it.
    Blocked {
        /// The reference it was asked with.
        reference: u32,
        /// Why it wasn't done, or nothing if it was.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        refused: Option<BlockRefused>,
    },
    /// To whoever thanked someone, and nobody else: what became of it.
    Thanked {
        /// The reference it was asked with.
        reference: u32,
        /// Why it wasn't kept, or nothing if it was.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        refused: Option<ThankRefused>,
    },
    /// To someone who chose another name, on every screen of theirs, and nobody else: what became of
    /// it. Everyone sees the name itself where they see everyone's.
    Renamed {
        /// The reference it was asked with.
        reference: u32,
        /// Why it can't be used, or nothing if it's theirs now.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        refused: Option<JoinError>,
    },
    /// The chat, in full: when someone connects, and when a game starts or the lobby opens. It replaces
    /// whatever the screen has.
    Chat(Chat),
    /// The side rooms, whenever they change, or nothing if the game has none now.
    SideRooms(Option<SideRooms>),
    /// That people can watch the room, and how many are, whenever it changes. Nothing if they can't any more.
    Watching(Option<Watching>),
    /// The room's voice, whenever it changes for whoever is told. Nothing says it's there if it has none.
    Voice(Voice),
    /// What someone they can hear said.
    Caption(Caption),
    /// What lets them into the room's voice, for whoever [asked](VoiceAsk::Join).
    VoicePass(VoicePass),
    /// They can't come into it.
    VoiceRefused {
        /// Why.
        reason: VoiceRefused,
    },
    /// The room's talk on Discord, whenever it changes. Nothing says so where the instance has no bot.
    Discord(DiscordTalk),
    /// The Discord servers the room could use, for whoever asked.
    DiscordServers(DiscordServers),
    /// They can't talk on Discord here, or choose where.
    DiscordRefused {
        /// Why.
        reason: DiscordRefused,
    },
    /// One player is whispering to another, in a game that tells the table. Now and then while they do.
    Whispering {
        /// Who is.
        from: SeatId,
        /// Who to.
        to: SeatId,
    },
    /// Where someone can read or write has changed, or who's muted has.
    Channels {
        /// The channels they can read.
        channels: Vec<OpenChannel>,
        /// As in [`Chat::muted`].
        muted: Vec<PersonId>,
        /// As in [`Chat::silenced`].
        silenced: bool,
        /// As in [`Chat::rules`].
        rules: ChatRules,
        /// As in [`Chat::claims`].
        #[cfg_attr(feature = "ts", ts(type = "Array<string>"))]
        claims: Vec<Name>,
        /// As in [`Chat::pages`].
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "ts", ts(as = "Option<Vec<OwnPage>>", optional))]
        pages: Vec<OwnPage>,
    },
    /// To everyone who can read it: a new message.
    Message(ChatMessage),
    /// To everyone who could read it: a message says something else now.
    Edited(ChatMessage),
    /// To everyone who could read it: the reactions to a message have changed.
    Reacted {
        /// Its id.
        #[cfg_attr(feature = "ts", ts(type = "string"))]
        message: Uuid,
        /// All of them now.
        reactions: Vec<Reacted>,
    },
    /// To everyone who could read it: a message was taken down.
    Unsaid {
        /// Its id.
        #[cfg_attr(feature = "ts", ts(type = "string"))]
        message: Uuid,
        /// Who took it down.
        by: RemovedBy,
    },
    /// To whoever asked: the messages before one.
    Earlier {
        /// The channel.
        channel: Channel,
        /// Them, the oldest first.
        messages: Vec<ChatMessage>,
        /// Whether there are more before these.
        more: bool,
    },
    /// To whoever sent a message, and nobody else: what became of it.
    Sent {
        /// The reference it was sent with.
        reference: u32,
        /// Why it wasn't sent, or nothing if it was.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        refused: Option<SayRefused>,
    },
    /// To the board: the server needs a viewer's whole story.
    CatchUp {
        /// The seat, or `None` for the public view.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        seat: Option<SeatId>,
    },
}

impl RoomMessage {
    /// The end of a connection, for a reason that needs no more said.
    #[must_use]
    pub const fn closed(reason: Closed) -> Self {
        Self::Closed {
            reason,
            statement: None,
        }
    }
}

/// Why a device isn't in a room any more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Closed {
    /// There's no such room, or the key isn't one of its keys.
    NotFound,
    /// The Narrator took this player out, or they left.
    Removed,
    /// The Narrator closed the room.
    Ended,
    /// They were watching, and nobody can any more.
    NotWatched,
    /// This person has the room open in too many places, and this was the oldest. They're still in
    /// the room.
    Elsewhere,
    /// The instance's rules don't let this person into the room now. It doesn't say which rule, so
    /// it says nothing about their age.
    Refused,
    /// The in-person game was restored on another device, which relays it now. This one can
    /// carry on offline.
    Replaced,
    /// A moderator took this person out. The statement with it says why.
    Moderated,
}

/// A space or a group to open a room in, by its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum RoomPlace {
    /// A space.
    Space(#[cfg_attr(feature = "ts", ts(type = "string"))] Uuid),
    /// A group.
    Group(#[cfg_attr(feature = "ts", ts(type = "string"))] Uuid),
}

/// The space or group a room is in, as the people in it are told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LobbyPlace {
    /// What it's called.
    pub name: String,
    /// Whether it's a group.
    pub group: bool,
    /// Whether it's the room of a listed game, which takes only those who have a seat in that or stand by for it.
    pub listed: bool,
}

/// Who can come into a room.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Entry {
    /// Whoever has its link, as far as where it is allows.
    #[default]
    Link,
    /// Only the people who were put together to play in it.
    Matched,
}

impl Entry {
    /// Whether it's the usual one, which a lobby doesn't mention.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde calls it with a reference"
    )]
    const fn is_usual(&self) -> bool {
        matches!(self, Self::Link)
    }
}

/// Who is in the lobby.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each says something of its own"
)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Lobby {
    /// Who this device is.
    pub you: PersonId,
    /// Who runs the game.
    pub narrator: LobbyPerson,
    /// Everyone else, in the order they'll sit.
    pub players: Vec<LobbyPerson>,
    /// Who's standing by, in case someone who should play doesn't come. Only a listed game has any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<LobbyPerson>>", optional))]
    pub standby: Vec<LobbyPerson>,
    /// The fewest players a game takes.
    pub least: u16,
    /// The most players a game takes. None can play one whose pack has gone from here.
    pub most: u16,
    /// The game the room plays, by its id in the games' catalog, such as `werewolf`.
    pub game: String,
    /// The fingerprint its pack is fetched by, unless it comes with the app
    /// ([ADR 0099](../../../../docs/adr/0099-storing-packs.md)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub pack: Option<String>,
    /// A version of its pack that plays differently, which only whoever runs the games is told of, to choose. The room
    /// plays the one it has until they do ([ADR 0011](../../../../docs/adr/0011-pack-versioning.md)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub newer: Option<Box<NewerPack>>,
    /// Who the room is for.
    pub audience: Audience,
    /// The space or group it's in, whose members are the only people who can join.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub place: Option<LobbyPlace>,
    /// What the league its games count in is called ([ADR 0145](../../../../docs/adr/0145-leagues.md)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub league: Option<String>,
    /// Who can see how its games went once they're over, if it's in a space
    /// ([ADR 0152](../../../../docs/adr/0152-recaps.md)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub recaps: Option<Recaps>,
    /// Who can come into a room that's in no space or group.
    #[serde(default, skip_serializing_if = "Entry::is_usual")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Entry>", optional))]
    pub entry: Entry,
    /// Whether this device can fill empty seats with simulated players: only the Narrator's, and
    /// only in a development build.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub fill: bool,
    /// Whether the rules run its games. `narrator` is their host then, who's among the players too.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub rules: bool,
    /// Whether whoever leads is learning to run games, and can't start one until someone who may run them there runs it
    /// with them. Only they're told ([ADR 0181](../../../../docs/adr/0181-looking-after-a-space.md)).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub needs_another: bool,
    /// The rule changes its games are played with, by their identifiers in the game's pack
    /// ([ADR 0080](../../../../docs/adr/0080-game-modifiers.md)).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Name>>", optional))]
    pub modifiers: Vec<Name>,
    /// What's changed of its game's setup ([ADR 0102](../../../../docs/adr/0102-setups-of-your-own.md)). Everyone is told,
    /// as they are of the roles there can be.
    #[serde(default, skip_serializing_if = "SetupChanges::is_empty")]
    #[cfg_attr(
        feature = "ts",
        ts(type = "import(\"@hushfire/engine/board\").SetupChanges", optional)
    )]
    pub changes: SetupChanges,
    /// Whether players are a little less likely to be on the team they were last on here, or in another
    /// room of the same space or group ([ADR 0084](../../../../docs/adr/0084-spreading-teams-around.md)).
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub spread_teams: bool,
    /// Whether players choose where they sit ([ADR 0183](../../../../docs/adr/0183-at-the-online-table.md)).
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub choose_seats: bool,
    /// The aids its players do without ([ADR 0098](../../../../docs/adr/0098-rooms-without-aids.md)).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Aid>>", optional))]
    pub without: Vec<Aid>,
    /// What limits how its players talk in private, or lets the Narrator read it, if anything does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub private_talk: Option<PrivateTalk>,
    /// What whoever this is for would rather be dealt, if they play. Nobody is told anyone else's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "ts",
        ts(type = "import(\"@hushfire/engine/board\").Wish", optional)
    )]
    pub wish: Option<Wish>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes fields by reference"
)]
const fn is_false(value: &bool) -> bool {
    !*value
}

/// A version of a game's pack that plays differently from the one a room has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct NewerPack {
    /// Its fingerprint.
    pub pack: String,
    /// The version the room has.
    pub from: String,
    /// The version this is.
    pub to: String,
    /// What plays differently.
    pub changes: Vec<PackChange>,
}

/// Something that plays differently in a version of a pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PackChange {
    /// What kind of thing.
    pub what: PackChanged,
    /// The message in the pack's text that names it, if it's one role's or modifier's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub named: Option<String>,
}

/// What kind of thing plays differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum PackChanged {
    /// A role or modifier does something else.
    Changed,
    /// A role or modifier is gone.
    Removed,
    /// The rules of the whole game.
    Rules,
}

/// Why who runs the game wasn't changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum HandRefused {
    /// It isn't theirs to change.
    NotAllowed,
    /// The person isn't in the room, or isn't connected.
    NotHere,
    /// The lead hasn't been gone long enough for a co-Narrator to take over.
    StillHere,
    /// A player has a seat in the game, and would see everything.
    Playing,
    /// They may not run games in this space or group.
    CantHost,
    /// As many people run the game as can.
    TooMany,
    /// Whoever leads is learning to run games, and needs them beside them until the game is over.
    Teaching,
}

/// Someone in the lobby.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LobbyPerson {
    /// Their number in this room.
    pub id: PersonId,
    /// Their name.
    pub name: String,
    /// Their pronouns, if they gave any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub pronouns: Option<String>,
    /// The picture they came in with, or nothing for the one made from their name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub picture: Option<String>,
    /// The id of the photo they came in with, if whoever this is for may see it (ADR 0060). The picture is
    /// what to show without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub photo: Option<String>,
    /// Whether they're connected now.
    pub connected: bool,
}

/// What to call someone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Introduction {
    /// What to call them.
    pub name: String,
    /// Their pronouns, if they want to give them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub pronouns: Option<String>,
}

/// The body of a request to wait for enough people to play a game the rules run.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct QuickPlay {
    /// The game, by its id.
    pub game: String,
    /// Whom to play among.
    pub audience: Audience,
    /// The language to play in, as a tag such as `en` or `pt-BR`. Where it's spoken doesn't count.
    pub language: String,
}

/// How waiting to play is going.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WaitingToPlay {
    /// The game, by its id.
    pub game: String,
    /// Whom it's among.
    pub audience: Audience,
    /// The language, without where it's spoken.
    pub language: String,
    /// How many there are so far, them included.
    pub people: usize,
    /// The fewest the game takes.
    pub least: usize,
    /// Whether they've been put together, so they can go to the room.
    pub ready: bool,
    /// The room, once one of them has gone to it.
    pub room: Option<String>,
}

/// The body of a request to join a room. It has no `Debug`, because it holds a month and year of
/// birth.
#[expect(
    missing_debug_implementations,
    reason = "someone's month and year of birth must not reach the server's logs"
)]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Joining {
    /// What to call them.
    pub who: Introduction,
    /// When they were born, from the age screen. Only their age band is kept. Signed-in accounts
    /// may leave it out, and their account's age band is used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub born: Option<Born>,
}

/// The body of a request to open a room. It has no `Debug`, because it holds a month and year of
/// birth.
#[expect(
    missing_debug_implementations,
    reason = "someone's month and year of birth must not reach the server's logs"
)]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Opening {
    /// What to call them.
    pub who: Introduction,
    /// When they were born, from the age screen. Only their age band is kept. Signed-in accounts
    /// may leave it out, and their account's age band is used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub born: Option<Born>,
    /// Who the room is for. Left out, it's the instance's default for guest rooms. It can't be
    /// changed once the room is open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub audience: Option<Audience>,
    /// The space or group to open it in, whose audience it has. Left out, it's a private room, for
    /// anyone who has its link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub place: Option<RoomPlace>,
    /// The league its games count in, one of the space's. It can't be changed once the room is open
    /// ([ADR 0145](../../../../docs/adr/0145-leagues.md)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(type = "string", optional))]
    pub league: Option<Uuid>,
    /// The game the room plays: one the instance offers. Left out, it's the first the instance
    /// offers. It can't be changed once the room is open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub game: Option<String>,
    /// Whether the rules run its games, with whoever opens the room as a host who plays. Only a game that can be played
    /// without a Narrator ([ADR 0071](../../../../docs/adr/0071-rooms-without-a-narrator.md)).
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub rules: bool,
    /// The rule changes its games are played with: ones the game offers, that go together. They can't be
    /// changed once the room is open ([ADR 0080](../../../../docs/adr/0080-game-modifiers.md)).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Name>>", optional))]
    pub modifiers: BTreeSet<Name>,
    /// What's changed of its game's setup. It can't be changed once the room is open. An in-person game's
    /// phones are told of its ([ADR 0102](../../../../docs/adr/0102-setups-of-your-own.md)).
    #[serde(default, skip_serializing_if = "SetupChanges::is_empty")]
    #[cfg_attr(
        feature = "ts",
        ts(type = "import(\"@hushfire/engine/board\").SetupChanges", optional)
    )]
    pub changes: SetupChanges,
    /// Whether players are a little less likely to be on the team they were last on. An in-person game
    /// ignores it ([ADR 0084](../../../../docs/adr/0084-spreading-teams-around.md)).
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub spread_teams: bool,
    /// The aids its players do without. They can't be changed once the room is open
    /// ([ADR 0098](../../../../docs/adr/0098-rooms-without-aids.md)).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Aid>>", optional))]
    pub without: BTreeSet<Aid>,
    /// Set to relay an in-person game run on the Narrator's device, instead of the server running
    /// one ([ADR 0037](../../../../docs/adr/0037-in-person-relay-and-backup.md)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub relay: Option<Restoring>,
}

/// The proof that comes from an in-person game's backup code. It has no `Debug`, because whoever
/// has it can restore the game.
#[expect(
    missing_debug_implementations,
    reason = "whoever has the proof can restore the game, so it must not reach the server's logs"
)]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Restoring {
    /// 32 bytes in hexadecimal. The server keeps only its SHA-256.
    pub proof: String,
}

/// The answer to restoring an in-person game. It has no `Debug`, so a key can't be logged.
#[expect(
    missing_debug_implementations,
    reason = "it holds a key, which must not reach the server's logs"
)]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Restored {
    /// The Narrator's new key. The old one no longer works. The backup is fetched with it.
    pub key: String,
}

/// The answer to opening or joining a room. It has no `Debug`, so a key can't be logged.
#[expect(
    missing_debug_implementations,
    reason = "it holds a key, which must not reach the server's logs"
)]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Admission {
    /// The room, as in its invite link.
    pub room: String,
    /// This device's key. Whoever has it is this person, so it's shown to nobody.
    pub key: String,
}

/// Why someone can't open or join a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum JoinError {
    /// The name is empty, too long, or has characters that can't be shown.
    #[error("that name can't be used")]
    BadName,
    /// The name has a word that isn't allowed here. They can ask for a review.
    #[error("that name has a word that isn't allowed here")]
    NameBlocked,
    /// The pronouns do. They can ask for a review.
    #[error("those pronouns have a word that isn't allowed here")]
    PronounsBlocked,
    /// The name says they're a moderator or the Narrator, and they aren't. They can ask for a
    /// review.
    #[error("that name says they're someone they aren't")]
    Impersonates,
    /// A moderator had them change this name. They can appeal against that.
    #[error("a moderator had them change that name")]
    NameChanged,
    /// Someone in the room already has the name, or one that looks like it.
    #[error("someone in the room already has that name")]
    NameTaken,
    /// Someone else in the space the room is in is called that, or something that looks like it.
    #[error("someone else in the space has that name")]
    NameInSpace,
    /// Every seat is taken.
    #[error("the room is full")]
    Full,
    /// There's no such room.
    #[error("there is no such room")]
    NotFound,
    /// The month and year of birth can't be right.
    #[error("that isn't a month and year of birth")]
    BadDate,
    /// The instance doesn't offer that audience for rooms.
    #[error("rooms here can't be for that audience")]
    BadAudience,
    /// The instance doesn't offer that game.
    #[error("rooms here can't play that game")]
    BadGame,
    /// That game is for adults, and the room isn't for them alone.
    #[error("that game is only for rooms for adults")]
    GameForAdults,
    /// The instance's rules don't let this person play here. It doesn't say why.
    #[error("not allowed to play here")]
    Refused,
    /// The instance isn't set up yet, so nobody can open a room.
    #[error("this instance isn't open yet")]
    NotOpen,
    /// The account they're signed in to is banned here.
    #[error("that account is banned")]
    Banned,
    /// The room is locked, so nobody else can join.
    #[error("the room is locked")]
    Locked,
    /// The account they're signed in to is already in the room.
    #[error("that account is already in the room")]
    AlreadyHere,
    /// This person can't be in this room: its audience doesn't include them, or there's a block
    /// between them and someone in it. It never says which, or how old they are.
    #[error("not allowed in this room")]
    Audience,
    /// The room is in a space or a group, and they aren't signed in as someone in it.
    #[error("the room is for the members of its space or group")]
    MembersOnly,
    /// It's a listed game's room, and they have no seat in the game.
    #[error("the room is for those who have a seat in its game")]
    NoSeat,
    /// A listed game's room can't be opened this early, or whoever runs the game hasn't opened it.
    #[error("the room isn't open yet")]
    NotYet,
    /// They can't open rooms in that space or group, or there isn't one. Which isn't said.
    #[error("they can't open a room there")]
    CantHost,
    /// The room isn't in a space that has that league.
    #[error("there is no such league there")]
    NoLeague,
    /// The server can't do it now.
    #[error("the server can't do that now")]
    Unavailable,
    /// The connection has opened or joined too many rooms lately.
    #[error("too many rooms opened or joined from here lately")]
    TooMany,
    /// What was given as a backup code's proof isn't one.
    #[error("that isn't a backup code's proof")]
    BadProof,
    /// The backup code is wrong, or the room doesn't relay a game.
    #[error("that backup code doesn't restore this room")]
    WrongCode,
}

/// A refusal to open or join a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Refusal {
    /// Why.
    pub reason: JoinError,
}

/// Any message from a browser.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Incoming {
    /// To the game.
    Screen(FromScreen),
    /// To the room.
    Room(RoomRequest),
}

/// Any message to a browser.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Outgoing {
    /// From the game.
    Screen(ToScreen),
    /// From the room.
    Room(RoomMessage),
}
