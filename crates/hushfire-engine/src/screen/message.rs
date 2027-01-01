//! The messages between a screen and the authority.
//!
//! In person the board gets them from the engine on the same device. Online they travel over the
//! room's connection.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::SCREEN_FORMAT;
use super::prompt::{Answer, PromptId};
use super::view::{Line, View};
use super::written::mentioned;
use crate::id::{DeadlineId, FreeTextRef, Name, SeatId};

/// A message from a screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum FromScreen {
    /// The first message on a connection.
    Hello {
        /// The screen's format version.
        format: u32,
        /// The last update it has, if it's reconnecting.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        have: Option<Place>,
    },
    /// An answer to a prompt.
    Answer {
        /// The screen's own reference, repeated in the reply.
        reference: u32,
        /// The answer.
        answer: PromptAnswer,
    },
}

/// A message to a screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum ToScreen {
    /// What to draw.
    View(Box<ViewUpdate>),
    /// Who is at the table, and when deadlines end.
    Room(Room),
    /// What became of an answer.
    Reply {
        /// The screen's reference.
        reference: u32,
        /// What became of it.
        outcome: Outcome,
    },
    /// The two sides have different format versions.
    Update {
        /// Which side must update.
        who: Side,
    },
}

/// A point on one viewer's own timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Place {
    /// Which telling of the story. It changes when a correction changes lines the viewer had. It's
    /// a random value, so it doesn't say how many corrections there were.
    pub edition: u32,
    /// How many updates this viewer has had in this edition. It counts only what they could see
    /// change.
    pub step: u32,
}

/// An update to one viewer's screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ViewUpdate {
    /// The format version.
    pub format: u32,
    /// Where this puts the viewer.
    pub place: Place,
    /// The whole view.
    pub view: View,
    /// How many story lines come before the ones sent. 0 replaces the whole story.
    pub lines_before: u32,
    /// The story lines from there on.
    pub lines: Vec<Line>,
    /// The words of the free text this view and these lines mention, by identifier in decimal.
    /// The authority adds them with [`ViewUpdate::add_texts`]. A text that's no longer kept is
    /// left out, and the screen says so where it's mentioned.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<BTreeMap<String, String>>", optional))]
    pub texts: BTreeMap<String, String>,
}

impl ViewUpdate {
    /// Adds the words of every text this update mentions, and of nothing else, so a viewer is
    /// never given words their own screen doesn't show
    /// ([ADR 0025](../../../../docs/adr/0025-free-text-in-prompts.md)). `find` gives a text's
    /// words, or `None` if they're no longer kept.
    pub fn add_texts(&mut self, find: impl Fn(FreeTextRef) -> Option<String>) {
        for id in mentioned(&self.view, &self.lines) {
            if let Some(words) = find(id) {
                self.texts.insert(id.0.to_string(), words);
            }
        }
    }
}

/// An answer to a prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PromptAnswer {
    /// Which prompt.
    pub prompt: PromptId,
    /// The seat the Narrator answers for, to answer a prompt in that seat's section.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub for_seat: Option<SeatId>,
    /// The answer.
    pub answer: Answer,
}

/// What became of an answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    /// It counted.
    Accepted,
    /// It didn't.
    Refused {
        /// Why, worded by the message `refused-<reason>`. It says nothing the sender couldn't
        /// already know.
        reason: Name,
    },
}

/// One side of a connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Side {
    /// The screen.
    Screen,
    /// The authority: the server, or the Narrator's device.
    Authority,
}

/// What the room knows and the engine doesn't. The engine knows only seats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Room {
    /// Who sits where.
    pub people: Vec<Person>,
    /// When each running deadline ends.
    pub deadlines: Vec<DeadlineEnd>,
    /// The authority's time now, in whole seconds since 1970, so the screen can correct its clock.
    pub now: u32,
    /// The game being played, by its id, such as `werewolf`, so the screen can word it. Left out,
    /// it's Folk Werewolf.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub game: Option<String>,
    /// The fingerprint its pack is fetched by, unless it comes with the app
    /// ([ADR 0099](../../../../docs/adr/0099-storing-packs.md)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub pack: Option<String>,
    /// Which of the room's games it is, so what a screen keeps for one isn't shown in the next. Left out
    /// where the room's games aren't told apart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub number: Option<i32>,
    /// The rule changes it's played with, by their identifiers in the game's pack.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Name>>", optional))]
    pub modifiers: Vec<Name>,
    /// The roles its setup would have that nobody can be dealt, so its role sheet leaves them out
    /// ([ADR 0102](../../../../docs/adr/0102-setups-of-your-own.md)).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Name>>", optional))]
    pub left_out: Vec<Name>,
    /// The aids its players do without, so their screens leave them out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Aid>>", optional))]
    pub without: Vec<Aid>,
}

/// Something that helps a player keep track of a game, which a room can be opened without
/// ([ADR 0098](../../../../docs/adr/0098-rooms-without-aids.md)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Aid {
    /// Their own notes, and marks on seats.
    Notes,
    /// The list of who has claimed which role.
    Claims,
}

impl Aid {
    /// Every aid.
    pub const ALL: [Self; 2] = [Self::Notes, Self::Claims];

    /// Its name, as it's written in messages.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Notes => "notes",
            Self::Claims => "claims",
        }
    }
}

/// Someone at the table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Person {
    /// Their seat.
    pub seat: SeatId,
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
    /// Whether they're shown as connected.
    pub connected: bool,
}

/// When a deadline ends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DeadlineEnd {
    /// Which deadline.
    pub id: DeadlineId,
    /// When it ends, in whole seconds since 1970.
    pub ends_at: u32,
}

/// Compares a screen's format version with this one. `None` means they match. Otherwise the
/// older side must update.
#[must_use]
pub fn check_format(screen: u32) -> Option<Side> {
    match screen.cmp(&SCREEN_FORMAT) {
        Ordering::Less => Some(Side::Screen),
        Ordering::Equal => None,
        Ordering::Greater => Some(Side::Authority),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_older_side_updates() {
        assert_eq!(check_format(SCREEN_FORMAT), None);
        assert_eq!(check_format(SCREEN_FORMAT - 1), Some(Side::Screen));
        assert_eq!(check_format(SCREEN_FORMAT + 1), Some(Side::Authority));
    }

    #[test]
    fn a_screen_from_before_free_text_updates() {
        // Version 2 added the `write` prompt kind (ADR 0025).
        assert_eq!(SCREEN_FORMAT, 2);
        assert_eq!(check_format(1), Some(Side::Screen));
    }
}
