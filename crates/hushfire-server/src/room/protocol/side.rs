//! Side rooms ([ADR 0091](../../../../../docs/adr/0091-side-rooms.md)).

use hushfire_engine::id::SeatId;
use serde::{Deserialize, Serialize};

/// How players talk in private in a game, in side rooms and whispers
/// ([ADR 0095](../../../../../docs/adr/0095-limits-on-private-talk.md)). Everyone is told before it starts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PrivateTalk {
    /// The most talks in side rooms each player can have in a day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub a_day: Option<u16>,
    /// The most seconds a talk in a side room lasts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub seconds: Option<u16>,
    /// Whether there's none while a vote is open.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub not_while_voting: bool,
    /// Whether the Narrator reads it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub narrator_reads: bool,
}

/// The side rooms, as someone sees them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SideRooms {
    /// Who else they could ask into one now. It's empty if they can't be in one themself.
    pub others: Vec<SeatId>,
    /// Every one there is, in the order they were started.
    pub rooms: Vec<SideRoom>,
    /// Which players could go into one now, for the Narrator while there is one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<SeatId>>", optional))]
    pub free: Vec<SeatId>,
    /// Whether everyone has been called back, and goes in a moment.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub closing: bool,
    /// What limits them, if anything does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub limits: Option<PrivateTalk>,
    /// How many more talks they can go into today, if that's limited and they play.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub left: Option<u16>,
    /// Who has talked with whom, latest last, as everyone could see at the time.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Talked>>", optional))]
    pub talked: Vec<Talked>,
    /// Who they've turned down for the rest of the game. Nobody else is told.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<SeatId>>", optional))]
    pub refusing: Vec<SeatId>,
}

/// A side room that people talked in, once it's over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Talked {
    /// The day, if the game counts them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub day: Option<u32>,
    /// Everyone who was in it with someone else, whoever came first first.
    pub seats: Vec<SeatId>,
    /// How long there were at least two of them.
    pub seconds: u32,
}

/// A side room, as someone sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SideRoom {
    /// Its number. No two in a game have the same one.
    pub number: u16,
    /// Who's in it, whoever has been there longest first. They can change the door.
    pub seats: Vec<SeatId>,
    /// How others get in.
    pub door: Door,
    /// Whether its time is nearly up. Only those in it are told.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub ending: bool,
    /// How they stand with it, if they've anything to do with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub you: Option<Standing>,
    /// Who's been asked in and hasn't answered. Only those in it are told.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<SeatId>>", optional))]
    pub asked: Vec<SeatId>,
    /// Who's knocking, whoever knocked first first. Only those in it are told.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Knock>>", optional))]
    pub knocks: Vec<Knock>,
}

/// How people get into a side room.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Door {
    /// Anyone can walk in.
    Open,
    /// They knock, and someone inside lets them in.
    #[default]
    Knock,
    /// Only those asked in.
    Closed,
}

/// How someone stands with a side room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Standing {
    /// They're in it.
    Inside,
    /// They've been asked in.
    Asked,
    /// They've knocked.
    Knocked,
    /// They've knocked, and were told "just a moment".
    Waiting,
    /// They knocked, and were told "not now". They can't knock there again.
    TurnedAway,
}

/// Someone knocking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Knock {
    /// Who.
    pub seat: SeatId,
    /// Whether they've been told "just a moment".
    pub waiting: bool,
}

/// What someone does about side rooms. One that can't be done now does nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum SideAsk {
    /// Starts one, and asks these players in.
    Start {
        /// Who.
        with: Vec<SeatId>,
    },
    /// Asks another player into the one they're in.
    Ask {
        /// Who.
        seat: SeatId,
    },
    /// Goes into one if they've been asked in or its door is open. Otherwise knocks.
    Enter {
        /// Its number.
        room: u16,
    },
    /// Says no to being asked in, or stops knocking.
    Decline {
        /// Its number.
        room: u16,
    },
    /// Goes back to the others.
    Leave,
    /// Changes the door, for whoever has been in it longest.
    SetDoor {
        /// What to.
        door: Door,
    },
    /// Answers someone who's knocking.
    Answer {
        /// Who.
        seat: SeatId,
        /// What.
        answer: KnockAnswer,
    },
    /// Turns someone down for the rest of the game, or lets them ask again. They're told nothing.
    Refuse {
        /// Who.
        seat: SeatId,
        /// Whether they're turned down from now on.
        on: bool,
    },
    /// The Narrator calls everyone back. They have a moment to finish.
    CallBack,
    /// The Narrator sends one player back to the others.
    SendBack {
        /// Who.
        seat: SeatId,
    },
    /// The Narrator has a player asked into one. They choose whether to go.
    AskInto {
        /// Its number.
        room: u16,
        /// Who.
        seat: SeatId,
    },
    /// The Narrator sends those in one back to the others.
    Close {
        /// Its number, or nothing for all of them.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        room: Option<u16>,
    },
}

/// An answer to someone who's knocking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum KnockAnswer {
    /// Come in.
    LetIn,
    /// Just a moment: they go on waiting.
    Wait,
    /// Not now.
    TurnAway,
}
