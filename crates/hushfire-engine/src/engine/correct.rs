//! Correcting a mistake: going back, and what each player was told that's now different
//! ([ADR 0006](../../../../docs/adr/0006-game-log.md)).

use std::collections::BTreeMap;

use crate::event::{Event, PlayerEvent};
use crate::id::{BatchIndex, SeatId};
use crate::input::{Actor, Input};
use crate::layers::Subject;
use crate::projection::Projection;
use crate::screen::ALIVE;
use crate::value::Value;
use crate::visibility::Viewer;

use super::{Authority, Corrected, Correction, HardToUndo, Rejection, Told};

impl Authority<'_> {
    /// What going back to `to` would undo that's hard to undo: deaths and the end of the game,
    /// each once, in the order they happened.
    #[must_use]
    pub fn hard_to_undo(&self, to: BatchIndex) -> Vec<HardToUndo> {
        let mut found = Vec::new();
        for batch in self.log.effective() {
            if batch.index < to {
                continue;
            }
            for event in &batch.outcomes {
                let hard = match event {
                    Event::TruthSet {
                        subject: Subject::Seat(seat),
                        fact,
                        value: Value::Bool(false),
                    } if *fact == ALIVE => Some(HardToUndo::Death(*seat)),
                    Event::GameEnded => Some(HardToUndo::End),
                    _ => None,
                };
                if let Some(hard) = hard
                    && !found.contains(&hard)
                {
                    found.push(hard);
                }
            }
        }
        found
    }

    /// Corrects the game: goes back to `correction.to`, enters its inputs there, then plays again
    /// every later input that still fits. All of it is logged, and nothing is deleted. Nothing
    /// changes if it's refused.
    ///
    /// # Errors
    ///
    /// Returns a [`Rejection`] if the rewind isn't allowed,
    /// [`NeedsConfirmation`](Rejection::NeedsConfirmation) if it would undo something hard to
    /// undo and isn't confirmed, or the rejection of a corrected input.
    pub fn correct(&mut self, correction: Correction) -> Result<Corrected, Rejection> {
        let Correction {
            by,
            to,
            inputs,
            confirmed,
        } = correction;
        if matches!(by, Actor::Seat(_) | Actor::Host) {
            return Err(Rejection::NotAllowed);
        }
        if !confirmed && !self.hard_to_undo(to).is_empty() {
            return Err(Rejection::NeedsConfirmation);
        }
        let later: Vec<Input> = self
            .log
            .effective()
            .into_iter()
            .filter(|batch| batch.index > to)
            .map(|batch| batch.input.clone())
            // An earlier correction after `to` is already part of what stands.
            .filter(|input| !matches!(input, Input::Rewind { .. }))
            .collect();
        let before = self.everyone_told();
        // Work on a copy, so a refused correction leaves the game as it was.
        let mut next = Authority {
            game: self.game,
            seed: self.seed.clone(),
            epoch: self.epoch,
            log: self.log.clone(),
            state: self.state.clone(),
        };
        next.submit(Input::Rewind { by, to })?;
        for input in inputs {
            next.submit(input)?;
        }
        let mut left_out = Vec::new();
        for input in later {
            if next.submit(input.clone()).is_err() {
                left_out.push(input);
            }
        }
        let told = differences(before, next.everyone_told());
        *self = next;
        Ok(Corrected { left_out, told })
    }

    /// What each player, and the public, has been told.
    fn everyone_told(&self) -> BTreeMap<Viewer, Vec<PlayerEvent>> {
        // Every seat the game has had, those that joined or left included.
        let mut seats = self.state.every_seat();
        seats.extend((0..self.game.seat_count).map(SeatId));
        seats.sort_unstable();
        seats.dedup();
        seats
            .into_iter()
            .map(Viewer::Seat)
            .chain([Viewer::Public])
            .map(|viewer| {
                let events = match self.project(viewer) {
                    Projection::Seat(view) => view.events,
                    Projection::Public(view) => view.events,
                    Projection::Truth(_) => Vec::new(),
                };
                (viewer, events)
            })
            .collect()
    }
}

/// For each viewer, the events only one side has, counting repeats.
fn differences(
    before: BTreeMap<Viewer, Vec<PlayerEvent>>,
    mut after: BTreeMap<Viewer, Vec<PlayerEvent>>,
) -> BTreeMap<Viewer, Told> {
    let mut told = BTreeMap::new();
    for (viewer, old) in before {
        let mut added = after.remove(&viewer).unwrap_or_default();
        let mut withdrawn = Vec::new();
        for event in old {
            match added.iter().position(|e| *e == event) {
                Some(i) => {
                    added.remove(i);
                }
                None => withdrawn.push(event),
            }
        }
        if !withdrawn.is_empty() || !added.is_empty() {
            told.insert(viewer, Told { withdrawn, added });
        }
    }
    told
}
