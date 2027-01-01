//! The Narrator's private talks with several players at once
//! ([ADR 0094](../../../../../docs/adr/0094-private-talks.md)).
//!
//! Visibility: a talk is a channel that only its players and the Narrator are told of. Nobody else is sent
//! anything when one starts, is written in or ends, so nothing on their screens changes.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::id::SeatId;

use super::{Table, TableError};
use crate::room::protocol::{Channel, OpenChannel, PersonId, ReadBy};

/// The most different talks a game can have, which is more than a Narrator needs.
const MOST: usize = 50;

/// The talks of one of the room's games.
#[derive(Debug, Default)]
pub(super) struct Talks {
    game: Option<i32>,
    /// Who's in each, and whether it's going on. One that's over can still be read.
    now: BTreeMap<BTreeSet<SeatId>, bool>,
}

impl Talks {
    /// Those that are going on.
    pub(super) fn going(&self) -> Vec<BTreeSet<SeatId>> {
        let going = self.now.iter().filter(|(_, going)| **going);
        going.map(|(seats, _)| seats.clone()).collect()
    }
}

impl Table {
    /// Takes in a game's talks when it's another game, or the room has just been opened again. They're over
    /// until the Narrator goes on with them.
    pub(super) async fn read_talks(&mut self) -> Result<(), TableError> {
        let game = self.game_now();
        if self.talk.private.game == game {
            return Ok(());
        }
        let known = match game {
            Some(game) => self.store.talks(game).await?,
            None => BTreeSet::new(),
        };
        let now = known.into_iter().map(|seats| (seats, false)).collect();
        self.talk.private = Talks { game, now };
        Ok(())
    }

    /// Starts a talk with these players or goes on with it, or ends it, for the Narrator.
    pub(super) async fn talk(
        &mut self,
        from: PersonId,
        seats: Vec<SeatId>,
        on: bool,
    ) -> Result<(), TableError> {
        let playing = self.playing.as_ref().is_some_and(|p| !p.ended);
        if !playing || !self.is_narrator(from) {
            return Ok(());
        }
        self.read_talks().await?;
        let seats: BTreeSet<SeatId> = seats.into_iter().collect();
        let talks = &self.talk.private.now;
        let known = talks.contains_key(&seats);
        // A player alone has a line of their own with the Narrator.
        let new = on
            && talks.len() < MOST
            && seats.len() > 1
            && seats.iter().all(|seat| self.sitting(*seat).is_some());
        if known || new {
            self.talk.private.now.insert(seats, on);
        }
        Ok(())
    }

    /// The talks someone is told of: those they're in, or all of them for the Narrator. `on` and `quiet` are
    /// whether they can write in the game now, and whether they've been muted.
    pub(super) fn talks_for(
        &self,
        seat: Option<SeatId>,
        narrator: bool,
        on: bool,
        quiet: bool,
    ) -> Vec<OpenChannel> {
        let inside = |seats: &BTreeSet<SeatId>| seat.is_some_and(|s| seats.contains(&s));
        let talks = self.talk.private.now.iter();
        let theirs = talks.filter(|(seats, _)| narrator || inside(seats));
        let shown = theirs.map(|(seats, going)| OpenChannel {
            channel: Channel {
                among: seats.iter().copied().collect(),
                ..Channel::default()
            },
            read_by: ReadBy::Talk,
            write: on && *going && !quiet,
            unnamed: false,
            neighbours: None,
            overheard: false,
            deaf: false,
            on: Some(*going),
        });
        shown.collect()
    }
}
