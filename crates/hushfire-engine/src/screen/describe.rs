//! What modules say about themselves for screens.
//!
//! See the screen methods on [`Module`](crate::module::Module). What a method can read decides
//! what it can say: the methods for the table and for players are given projections, never state.

use super::ALIVE;
use super::prompt::Offer;
use super::text::{Detail, Text};
use super::view::{Checklist, Deadline, Leading, Night, Readiness, Track, Vote, Waiting};
use crate::deadline::{self, Deadlines};
use crate::event::{PhaseEntry, PlayerEvent};
use crate::id::{ModuleId, Name, SeatId};
use crate::layers::Subject;
use crate::projection::{PublicView, SeatView};
use crate::state::PhaseStatus;
use crate::timing::Timings;
use crate::value::Value;

/// What a module adds to the public table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableParts {
    /// The day number.
    pub day: Option<u32>,
    /// Where the night is.
    pub night: Option<Night>,
    /// The published role list.
    pub roles: Vec<Name>,
    /// The vote in progress.
    pub vote: Option<Vote>,
    /// Who the day's execution would fall on.
    pub leading: Option<Leading>,
    /// How many are ready to move on.
    pub ready: Option<Readiness>,
    /// Where public counts stand.
    pub tracks: Vec<Track>,
    /// The winning team.
    pub winner: Option<Name>,
    /// Short notes on seats.
    pub badges: Vec<(SeatId, Text)>,
}

/// What a module adds to the Narrator's section.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NarratorParts {
    /// The night checklist.
    pub night: Option<Checklist>,
    /// Results waiting to be released.
    pub waiting: Vec<Waiting>,
    /// Things to check.
    pub warnings: Vec<Text>,
    /// What the Narrator can do.
    pub offers: Vec<Offer>,
}

/// The default wording of a module's event: its name, with its data as details.
#[must_use]
pub fn story(name: &Name, data: &Value) -> Text {
    let mut text = Text::new(name.as_str());
    if let Value::Map(entries) = data {
        for (key, value) in entries {
            text.details.insert(key.clone(), Detail::from(value));
        }
    }
    text
}

/// A module's own events among `events`, in order, as names and data.
pub fn of_module<'e>(
    events: &'e [PlayerEvent],
    id: &ModuleId,
) -> impl DoubleEndedIterator<Item = (&'e Name, &'e Value)> {
    events.iter().filter_map(move |e| match e {
        PlayerEvent::Module { module, name, data } if module == id => Some((name, data)),
        _ => None,
    })
}

/// The events since the current phase last began. Being resumed isn't beginning.
fn this_phase<'e>(phase: &PhaseStatus, events: &'e [PlayerEvent]) -> &'e [PlayerEvent] {
    let Some(current) = phase.current() else {
        return &[];
    };
    events
        .iter()
        .rposition(|e| {
            matches!(e, PlayerEvent::PhaseEntered { phase, entry }
                if phase == current && *entry != PhaseEntry::Resume)
        })
        .and_then(|at| events.get(at..))
        .unwrap_or_default()
}

/// How phases are timed where that has changed, as `events` show it. It's public, so every viewer's
/// events give the same answer.
fn timings(events: &[PlayerEvent]) -> Timings {
    let changed = events.iter().filter_map(|event| match event {
        PlayerEvent::TimingSet { phase, timing } => Some((phase.clone(), *timing)),
        _ => None,
    });
    changed.collect()
}

/// The deadlines set since the last phase entry, as `events` show them changing. Deadlines are
/// public, so every viewer's events give the same answer.
fn deadlines(events: &[PlayerEvent]) -> Vec<Deadline> {
    let mut set = Deadlines::new();
    let mut held = false;
    for event in events {
        match event {
            PlayerEvent::Paused { .. } => held = true,
            PlayerEvent::Resumed => held = false,
            PlayerEvent::PhaseEntered { .. } => set.clear(),
            PlayerEvent::Deadline {
                module,
                deadline,
                change,
            } => {
                // The log only holds changes that were allowed.
                let _ = deadline::change(&mut set, module, deadline, *change);
            }
            _ => {}
        }
    }
    set.into_iter()
        .map(|(id, set)| Deadline {
            id,
            seconds: set.seconds,
            paused: held || set.paused,
        })
        .collect()
}

/// How many times a phase has begun or resumed.
fn phases_entered(events: &[PlayerEvent]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, PlayerEvent::PhaseEntered { .. }))
        .count()
}

/// The seats everyone knows are alive, in table order.
fn publicly_alive(seats: &[SeatId], events: &[PlayerEvent]) -> Vec<SeatId> {
    let dead = |seat: SeatId| {
        events.iter().rev().find_map(|e| match e {
            PlayerEvent::Announced { about, fact, value }
                if *about == Subject::Seat(seat) && *fact == ALIVE =>
            {
                Some(*value == Value::Bool(false))
            }
            _ => None,
        }) == Some(true)
    };
    seats.iter().copied().filter(|s| !dead(*s)).collect()
}

impl PublicView {
    /// The public events since the current phase last began.
    #[must_use]
    pub fn this_phase(&self) -> &[PlayerEvent] {
        this_phase(&self.phase, &self.events)
    }

    /// The seats everyone knows are alive, in table order.
    #[must_use]
    pub fn alive(&self) -> Vec<SeatId> {
        publicly_alive(&self.seats, &self.events)
    }

    /// How many times a phase has begun or resumed, which tells one phase's prompts from the next
    /// one's. Phases are public, so it says nothing hidden.
    #[must_use]
    pub fn phases_entered(&self) -> usize {
        phases_entered(&self.events)
    }

    /// Why the game is paused, while it's being played and is.
    #[must_use]
    pub fn paused(&self) -> Option<Name> {
        self.phase.current()?;
        let last = self.events.iter().rev().find_map(|event| match event {
            PlayerEvent::Paused { why } => Some(Some(why.clone())),
            PlayerEvent::Resumed => Some(None),
            _ => None,
        });
        last.flatten()
    }

    /// The deadlines that are set, as everyone has seen them change.
    #[must_use]
    pub fn deadlines(&self) -> Vec<Deadline> {
        deadlines(&self.events)
    }

    /// How phases are timed, where that has changed during the game.
    pub(crate) fn timings(&self) -> Timings {
        timings(&self.events)
    }
}

impl SeatView {
    /// The events this seat saw since the current phase last began.
    #[must_use]
    pub fn this_phase(&self) -> &[PlayerEvent] {
        this_phase(&self.phase, &self.events)
    }

    /// The seats everyone knows are alive, in table order.
    #[must_use]
    pub fn alive(&self) -> Vec<SeatId> {
        publicly_alive(&self.seats, &self.events)
    }

    /// How many times a phase has begun or resumed, which tells one phase's prompts from the next
    /// one's. Phases are public, so it says nothing hidden.
    #[must_use]
    pub fn phases_entered(&self) -> usize {
        phases_entered(&self.events)
    }

    /// How phases are timed, where that has changed during the game.
    pub(crate) fn timings(&self) -> Timings {
        timings(&self.events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn someone_is_alive_until_everyone_is_told_otherwise_and_again_once_theyre_back() {
        let said = |seat, fact: Name, alive| PlayerEvent::Announced {
            about: Subject::Seat(SeatId(seat)),
            fact: crate::id::Fact(fact),
            value: Value::Bool(alive),
        };
        let seats = [SeatId(2), SeatId(0), SeatId(1)];
        let alive = |events: &[PlayerEvent]| {
            let alive = publicly_alive(&seats, events);
            alive.iter().map(|seat| seat.0).collect::<Vec<_>>()
        };
        let died = |seat| said(seat, ALIVE.0, false);
        assert_eq!(alive(&[]), [2, 0, 1]);
        assert_eq!(alive(&[died(0)]), [2, 1]);
        assert_eq!(alive(&[died(0), died(1), said(0, ALIVE.0, true)]), [2, 0]);
        // Something else about them that isn't so is no death.
        assert_eq!(alive(&[said(0, crate::name!("mayor"), false)]), [2, 0, 1]);
    }
}
