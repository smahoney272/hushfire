//! Offering a gone player's seat to whoever waits, in a game the rules run
//! ([ADR 0179](../../../../../docs/adr/0179-when-a-game-without-a-narrator-goes-wrong.md)).
//!
//! Visibility: only those who wait are told which seats they can take. Who has gone is what everyone's shown already, and nothing
//! is offered at night, when that's hidden.

use hushfire_engine::id::SeatId;
use hushfire_engine::name;
use hushfire_engine::screen::message::Outcome;
use tokio::time::Instant;

use crate::room::protocol::{Outgoing, PersonId, RoomMessage};

use super::{Table, TableError, not_now};

impl Table {
    /// When each seat whose player has gone is offered. A player the table sees as dead keeps theirs, unless the host gives it away.
    fn offered_at(&self) -> Vec<(SeatId, Instant)> {
        let Some(playing) = &self.playing else {
            return Vec::new();
        };
        if !self.by_rules() || playing.ended || self.is_private() {
            return Vec::new();
        }
        let after = u32::from(playing.board.offers_seats_after());
        let after = self.timing.offer_minute.saturating_mul(after);
        let at = |seat: &SeatId| {
            let holder = self.presence.get(&playing.holder(*seat)?)?;
            let gone = holder.gone.filter(|_| !holder.shown)?;
            Some((*seat, gone + after))
        };
        let alive = playing.alive.iter();
        alive.filter_map(at).collect()
    }

    /// The seats anyone waiting can take now.
    fn offered(&self) -> Vec<SeatId> {
        let now = Instant::now();
        let offered = self.offered_at().into_iter();
        offered
            .filter(|(_, at)| *at <= now)
            .map(|(seat, _)| seat)
            .collect()
    }

    /// When the next seat is offered, if someone waits for one.
    pub(super) fn offers_next_at(&self) -> Option<Instant> {
        if self.waiting_now(false).is_empty() {
            return None;
        }
        let now = Instant::now();
        let all = self.offered_at().into_iter().map(|(_, at)| at);
        all.filter(|at| *at > now).min()
    }

    /// Someone who waits takes a seat that's offered, with everything it's been told. The first to ask has it.
    pub(super) async fn take_offered(
        &mut self,
        person: PersonId,
        seat: SeatId,
    ) -> Result<Outcome, TableError> {
        if !self.waiting_now(false).iter().any(|w| w.id == person) {
            return Ok(Outcome::Refused {
                reason: name!("not-waiting"),
            });
        }
        if !self.offered().contains(&seat) {
            return Ok(not_now());
        }
        self.give_seat(person, seat).await?;
        Ok(Outcome::Accepted)
    }

    /// Tells everyone who waits which seats they can take, if that's changed for them.
    pub(super) fn tell_offers(&mut self) -> Result<(), TableError> {
        let seats = self.offered();
        let waiting = self.waiting_now(false);
        for (connection, person) in self.everyone() {
            let waits = waiting.iter().any(|w| w.id == person);
            let theirs = if waits { seats.clone() } else { Vec::new() };
            let Some(open) = self.connections.get_mut(&connection) else {
                continue;
            };
            if open.offered == theirs {
                continue;
            }
            open.offered.clone_from(&theirs);
            let message = RoomMessage::Offered { seats: theirs };
            self.send(connection, &Outgoing::Room(message))?;
        }
        Ok(())
    }
}
