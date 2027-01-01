//! What a room says about people watching it ([ADR 0096](../../../../../docs/adr/0096-watching-a-room.md)), and
//! about those who are shown more than the table ([ADR 0166](../../../../../docs/adr/0166-seeing-more-than-the-table.md)).

use std::collections::BTreeSet;

use hushfire_engine::id::SeatId;
use serde::{Deserialize, Serialize};

use super::{LobbyPerson, PersonId};

/// What someone asks about watching a room. Whoever leads it asks all but the last three.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum WatchAsk {
    /// To make a link that people can watch from.
    Open,
    /// To end that link, and send everyone watching away. Another one is made the next time.
    Close,
    /// To send one of them away.
    Remove {
        /// Whom.
        person: PersonId,
    },
    /// To change how they can see more than the table.
    SetRules(WatchRules),
    /// To show one of them the whole truth, or to stop.
    Show {
        /// Whom.
        person: PersonId,
        /// How, or nothing to stop.
        truth: Option<Truth>,
    },
    /// From someone watching: to see what a player sees, if that player lets them, or to go back to the table.
    Follow {
        /// The player's seat, or nothing to go back.
        seat: Option<SeatId>,
    },
    /// From a player: to let someone watching see what they see, or to refuse or stop them.
    Let {
        /// Whom.
        person: PersonId,
        /// Whether they may.
        may: bool,
    },
    /// From someone watching: to point things out on their own overlays, in place of what they last did.
    Mark(Marks),
}

/// What someone watching points out on their own overlays, for the people watching their stream
/// ([ADR 0167](../../../../../docs/adr/0167-more-for-a-show.md)).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Marks {
    /// The seats that stand out.
    pub seats: BTreeSet<SeatId>,
    /// Arrows from one seat to another.
    pub arrows: BTreeSet<Arrow>,
}

/// An arrow from one seat to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Arrow {
    /// Where it starts.
    pub from: SeatId,
    /// Where it points.
    pub to: SeatId,
}

/// How people watching can see more than the table. A game starts with none of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WatchRules {
    /// Whether they can ask a player to let them see what that player sees.
    pub follow: bool,
    /// Whether they see it as it happens, instead of after the delay.
    pub live: bool,
    /// How long the delay is, in minutes.
    pub minutes: u8,
}

impl Default for WatchRules {
    fn default() -> Self {
        Self {
            follow: false,
            live: false,
            minutes: 5,
        }
    }
}

/// How someone watching is shown the whole truth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Truth {
    /// After the delay, such as for a stream.
    Delayed,
    /// As it happens, such as for someone learning to run games.
    Live,
}

/// What someone watching is shown besides the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Watches {
    /// What the player in a seat sees.
    Follows(SeatId),
    /// The whole truth.
    Truth(Truth),
}

/// Someone watching who's shown more than the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Watcher {
    /// Who.
    pub person: PersonId,
    /// What they're shown.
    pub watches: Watches,
}

/// A room that people can watch, as someone in it is told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Watching {
    /// How many are watching now.
    pub count: u16,
    /// Whether they're one of them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub you: bool,
    /// Whether they may put the game on a stream through the overlays. It's said only to someone watching, as `you` is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub streams: bool,
    /// How those watching can see more than the table, or nothing where they never can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub rules: Option<WatchRules>,
    /// Whether anyone watching is shown the whole truth. Everyone is told, but not who.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub truth: bool,
    /// What they're shown besides the table, if they're watching.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub shown: Option<Watches>,
    /// What they point out, if they're watching. Nobody else is told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub marks: Option<Marks>,
    /// Whose answer they're waiting for, if they've asked to follow someone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub asked: Option<SeatId>,
    /// Who has asked to see what they see.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<LobbyPerson>>", optional))]
    pub asks: Vec<LobbyPerson>,
    /// Who sees what they see.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<LobbyPerson>>", optional))]
    pub followers: Vec<LobbyPerson>,
    /// What only whoever runs the room is told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub desk: Option<WatchDesk>,
}

/// Who watches a room, and from where, for whoever runs it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WatchDesk {
    /// The end of the link to watch from.
    pub link: String,
    /// Everyone who's come to watch and not left, connected or not.
    pub people: Vec<LobbyPerson>,
    /// Those of them who are shown more than the table.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Watcher>>", optional))]
    pub shown: Vec<Watcher>,
    /// Whom the truth couldn't be shown to on a delay when that was last asked, because the game can't be broadcast.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub refused: Option<PersonId>,
}
