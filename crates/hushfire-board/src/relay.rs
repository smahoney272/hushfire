//! What the board sends players' phones through the server, when there's a connection
//! ([ADR 0037](../../../docs/adr/0037-in-person-relay-and-backup.md)).
//!
//! The board is the authority, so it builds every seat's screen itself, as a server's room does
//! for an online game. The server only passes each seat's updates on to whoever holds the seat, and
//! keeps a copy so a phone can catch up while the board is away.
//!
//! Visibility: each update is built for one viewer, by the same [`Feeds`] a room uses, so a seat is
//! never sent anything its own screen wouldn't show. The Narrator's truth is never relayed.

use std::collections::BTreeSet;

use hushfire_engine::id::{BatchIndex, SeatId};
use hushfire_engine::rng::{DetRng, Seed};
use hushfire_engine::screen::feed::Feeds;
use hushfire_engine::screen::message::{Place, ViewUpdate};
use hushfire_engine::screen::phone::{self, PhoneUse};
use hushfire_engine::visibility::Viewer;

use crate::board::{Board, BoardError};

/// Every player's feed, kept beside the board while it's connected. It isn't saved: after a
/// restart every phone gets a new edition, as after a server's restart.
#[derive(Debug)]
pub struct Relay {
    feeds: Feeds,
    joined: Vec<Viewer>,
    editions: DetRng,
    uses: BTreeSet<PhoneUse>,
}

impl Relay {
    /// Starts relaying. `seed` is 32 bytes of real randomness, for the editions, which mustn't
    /// say how many corrections there have been. `uses` is what phones are for: the Narrator does the
    /// rest by hand. To change it, start another relay, which sends every phone its whole screen again.
    #[must_use]
    pub fn new(seed: [u8; 32], uses: BTreeSet<PhoneUse>) -> Self {
        Self {
            feeds: Feeds::new(),
            joined: Vec::new(),
            editions: DetRng::for_batch(&Seed::from_bytes(seed), BatchIndex(0)),
            uses,
        }
    }

    fn edition(&mut self) -> u32 {
        edition(&mut self.editions)
    }

    /// Which of the things a seat has been told its phone shows, as positions in that list.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if the log doesn't replay.
    pub fn told(&self, board: &Board, seat: SeatId) -> Result<Vec<usize>, BoardError> {
        Ok(phone::told(&board.authority()?, seat, &self.uses))
    }

    /// What to send to whom now: every seat at the table, and the public view for anyone waiting
    /// to be seated. A viewer seen for the first time gets their whole story. Viewers for whom
    /// nothing changed aren't in the list.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if the log doesn't replay, which only a fault in the engine causes.
    pub fn update(&mut self, board: &Board) -> Result<Vec<(Viewer, ViewUpdate)>, BoardError> {
        let authority = board.authority()?;
        let viewers = std::iter::once(Viewer::Public)
            .chain(authority.state().every_seat().into_iter().map(Viewer::Seat));
        let mut sent = Vec::new();
        for viewer in viewers {
            if !self.joined.contains(&viewer) {
                let edition = self.edition();
                let sees = |viewer| phone::on_phone(&authority, viewer, &self.uses);
                sent.push((viewer, self.feeds.join_as(viewer, None, edition, sees)));
                self.joined.push(viewer);
            }
        }
        let editions = &mut self.editions;
        let changed = self.feeds.update_as(
            || edition(editions),
            |viewer| phone::on_phone(&authority, viewer, &self.uses),
        );
        sent.extend(changed);
        for (_, update) in &mut sent {
            update.add_texts(|id| board.text(id).map(str::to_owned));
        }
        Ok(sent)
    }

    /// What a viewer that has `have` needs to catch up, such as when the server lost its copy.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if the log doesn't replay.
    pub fn catch_up(
        &mut self,
        board: &Board,
        viewer: Viewer,
        have: Option<Place>,
    ) -> Result<Option<ViewUpdate>, BoardError> {
        if viewer == Viewer::Truth {
            return Ok(None);
        }
        let authority = board.authority()?;
        let edition = self.edition();
        let mut update = self.feeds.join_as(viewer, have, edition, |viewer| {
            phone::on_phone(&authority, viewer, &self.uses)
        });
        if !self.joined.contains(&viewer) {
            self.joined.push(viewer);
        }
        update.add_texts(|id| board.text(id).map(str::to_owned));
        Ok(Some(update))
    }
}

/// A random edition: the high half of the next number, which is the better half of xoshiro's.
fn edition(editions: &mut DetRng) -> u32 {
    u32::try_from(editions.next_u64() >> 32).unwrap_or_default()
}
