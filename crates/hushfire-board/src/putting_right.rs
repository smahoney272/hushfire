//! Putting right a game the rules run ([ADR 0179](../../../docs/adr/0179-when-a-game-without-a-narrator-goes-wrong.md)).
//!
//! Visibility: whoever does it is told nothing the table isn't. The phases are those everyone saw begin, and a refusal says only
//! that something can't be done now.

use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::name;
use hushfire_engine::screen::ALIVE;
use hushfire_engine::screen::message::Outcome;
use hushfire_engine::screen::moments::{Begun, begun};
use hushfire_engine::screen::reveal::When;
use hushfire_engine::screen::view::Status;
use hushfire_engine::steps;
use hushfire_engine::visibility::Viewer;
use hushfire_schema::narrator::RunBy;

use crate::board::{Board, BoardError, announced};

fn refused(reason: Name) -> Outcome {
    Outcome::Refused { reason }
}

impl Board {
    /// The phases that have begun and can be gone back to, oldest first.
    #[must_use]
    pub fn begun(&self) -> Vec<When> {
        let all = begun(&self.saved().log).into_iter();
        all.filter_map(|Begun { when, .. }| when).collect()
    }

    /// Goes back to when a phase began, in a game the rules run that isn't over.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if the game can't be replayed.
    pub fn back_to(&mut self, when: &When, now: u32) -> Result<Outcome, BoardError> {
        if let Some(refusal) = self.cant_be_put_right()? {
            return Ok(refusal);
        }
        let log = &self.saved().log;
        let mut all = begun(log).into_iter();
        let began = all.find(|begun| begun.when.as_ref() == Some(when));
        let Some(to) = began.and_then(|began| steps::first_after(log, began.batch)) else {
            return Ok(refused(name!("not-now")));
        };
        let inputs = self.inputs_back(to);
        Ok(self.attempt(self.saved().clone(), Ok(inputs), now))
    }

    /// Marks a player dead or alive and tells everyone, in a game the rules run that isn't over. Who the table sees as dead already
    /// can't be marked so again.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if the game can't be replayed.
    pub fn mark_alive(
        &mut self,
        seat: SeatId,
        alive: bool,
        now: u32,
    ) -> Result<Outcome, BoardError> {
        if let Some(refusal) = self.cant_be_put_right()? {
            return Ok(refusal);
        }
        let table = self.authority()?.view(Viewer::Public).table;
        if !table
            .seats
            .iter()
            .any(|s| s.seat == seat && s.alive != alive)
        {
            return Ok(refused(name!("not-now")));
        }
        let inputs = announced(seat, ALIVE, alive).into();
        Ok(self.attempt(self.saved().clone(), Ok(inputs), now))
    }

    fn cant_be_put_right(&self) -> Result<Option<Outcome>, BoardError> {
        if self.run_by() == RunBy::Narrator {
            return Ok(Some(refused(name!("not-allowed"))));
        }
        let status = self.authority()?.view(Viewer::Public).table.status;
        Ok((status != Status::Playing).then(|| refused(name!("not-now"))))
    }
}
