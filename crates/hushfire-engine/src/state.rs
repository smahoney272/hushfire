//! Game state, rebuilt by applying events.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::deadline::{self, DeadlineError, Deadlines};
use crate::deciding::Deciders;
use crate::event::{Event, PhaseEntry};
use crate::id::{BatchIndex, Name, PhaseId, SeatId};
use crate::layers::{Appearance, Knowledge, Known, Subject, Truth};
use crate::timing::{ExtraTime, Timings, longer};
use crate::visibility::Visibility;

/// Where the game is in its phase plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PhaseStatus {
    /// Not started yet.
    NotStarted,
    /// In a phase.
    In {
        /// The current phase.
        phase: PhaseId,
        /// Phases interrupted on the way here, innermost last. Each resumes when the phase that
        /// interrupted it ends.
        interrupted: Vec<PhaseId>,
    },
    /// Over.
    Ended,
}

impl PhaseStatus {
    /// The current phase, if the game is in one.
    #[must_use]
    pub fn current(&self) -> Option<&PhaseId> {
        match self {
            Self::In { phase, .. } => Some(phase),
            Self::NotStarted | Self::Ended => None,
        }
    }
}

/// Why an event couldn't be applied. Seeing one means the event is malformed or out of place,
/// which the engine reports rather than panicking.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ApplyError {
    /// The event names a seat that isn't in the game.
    #[error("{0} isn't in this game")]
    UnknownSeat(SeatId),
    /// A joining seat must take the next number no seat has had.
    #[error("{0} isn't the next seat number")]
    SeatNumber(SeatId),
    /// The event needs the game to be in a phase, and it isn't.
    #[error("the game isn't in a phase")]
    NotInPhase,
    /// A phase was resumed that isn't the one most recently interrupted.
    #[error("{0} isn't the interrupted phase")]
    NotInterrupted(PhaseId),
    /// The game has already ended.
    #[error("the game has ended")]
    Ended,
    /// Only a finished game can be opened up.
    #[error("the game hasn't ended")]
    NotEnded,
    /// A deadline can't change that way.
    #[error(transparent)]
    Deadline(#[from] DeadlineError),
}

/// The whole state of a game: the phase and the three layers.
///
/// It's derived from the log and never stored as the record. Truth viewers can see all of it;
/// players see only a [`Projection`](crate::projection::Projection).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameState {
    /// The seats in the game, in table order, going clockwise. Seats that join mid-game sit where
    /// they're put, so the order isn't the order of their numbers.
    pub seats: Vec<SeatId>,
    /// Seats that left the game, in the order they left. Their numbers are never used again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gone: Vec<SeatId>,
    /// Where the game is in its phase plan.
    pub phase: PhaseStatus,
    /// What is really so.
    pub truth: Truth,
    /// How seats appear to abilities.
    pub appearance: Appearance,
    /// What everyone has been told.
    pub knowledge: Knowledge,
    /// The deadlines that are set, which the authority times.
    #[serde(default, skip_serializing_if = "Deadlines::is_empty")]
    pub deadlines: Deadlines,
    /// Why the game is paused, while it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused: Option<Name>,
    /// How phases are timed, where that has changed during the game.
    #[serde(default, skip_serializing_if = "Timings::is_empty")]
    pub timings: Timings,
    /// Who has longer to answer.
    #[serde(default, skip_serializing_if = "ExtraTime::is_empty")]
    pub extra_time: ExtraTime,
    /// Who decides what abilities tell players, where that has changed during the game.
    #[serde(default, skip_serializing_if = "Deciders::is_empty")]
    pub deciders: Deciders,
    /// Whether everyone has been shown how the finished game went.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub revealed: bool,
}

impl GameState {
    /// A game that hasn't started, with `seat_count` seats numbered from 0.
    #[must_use]
    pub fn new(seat_count: u16) -> Self {
        Self {
            seats: (0..seat_count).map(SeatId).collect(),
            gone: Vec::new(),
            phase: PhaseStatus::NotStarted,
            truth: Truth::default(),
            appearance: Appearance::default(),
            knowledge: Knowledge::default(),
            deadlines: Deadlines::new(),
            paused: None,
            timings: Timings::new(),
            extra_time: ExtraTime::new(),
            deciders: Deciders::new(),
            revealed: false,
        }
    }

    /// How long to give players to answer in, when they'd have `seconds` if nobody needed longer
    /// ([ADR 0076](../../../docs/adr/0076-extra-time-for-a-player.md)).
    #[must_use]
    pub fn time_to_answer(&self, seconds: u32) -> u32 {
        let most = self.extra_time.values().max();
        most.map_or(seconds, |percent| longer(seconds, *percent))
    }

    /// Whether `seat` is in this game, at the table now.
    #[must_use]
    pub fn has_seat(&self, seat: SeatId) -> bool {
        self.seats.contains(&seat)
    }

    /// Every seat the game has had, at the table or gone, in number order. Each is a viewer.
    #[must_use]
    pub fn every_seat(&self) -> Vec<SeatId> {
        let mut all: Vec<SeatId> = self.seats.iter().chain(&self.gone).copied().collect();
        all.sort_unstable();
        all
    }

    /// The number the next seat to join takes: one past every seat the game has had.
    #[must_use]
    pub fn next_seat(&self) -> SeatId {
        let last = self.seats.iter().chain(&self.gone).map(|s| s.0).max();
        SeatId(last.map_or(0, |n| n.saturating_add(1)))
    }

    /// Applies a seat joining, leaving or moving
    /// ([ADR 0033](../../../docs/adr/0033-seats-join-leave-and-move.md)). Every check comes
    /// before any change, so a refused event leaves the table as it was.
    fn reseat(&mut self, event: &Event) -> Result<(), ApplyError> {
        match event {
            Event::SeatJoined { seat, after } => {
                if let Some(after) = after {
                    self.check_at_table(*after)?;
                }
                if *seat != self.next_seat() {
                    return Err(ApplyError::SeatNumber(*seat));
                }
                self.sit(*seat, *after)?;
            }
            Event::SeatLeft { seat } => {
                self.check_at_table(*seat)?;
                self.seats.retain(|s| s != seat);
                self.gone.push(*seat);
            }
            Event::SeatMoved { seat, after } => {
                self.check_at_table(*seat)?;
                if let Some(after) = after {
                    // A seat can't sit after itself.
                    if after == seat {
                        return Err(ApplyError::UnknownSeat(*after));
                    }
                    self.check_at_table(*after)?;
                }
                self.seats.retain(|s| s != seat);
                self.sit(*seat, *after)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Puts `seat` after `after` going clockwise, or first.
    fn sit(&mut self, seat: SeatId, after: Option<SeatId>) -> Result<(), ApplyError> {
        let at = match after {
            Some(after) => {
                self.seats
                    .iter()
                    .position(|s| *s == after)
                    .ok_or(ApplyError::UnknownSeat(after))?
                    + 1
            }
            None => 0,
        };
        self.seats.insert(at, seat);
        Ok(())
    }

    fn check_subject(&self, subject: Subject) -> Result<(), ApplyError> {
        match subject {
            Subject::Seat(seat) => self.check_seat(seat),
            Subject::Game => Ok(()),
        }
    }

    /// Whether `seat` has ever been in this game, at the table now or gone.
    #[must_use]
    pub fn had_seat(&self, seat: SeatId) -> bool {
        self.has_seat(seat) || self.gone.contains(&seat)
    }

    /// Checks a seat an event is about. A module may still finish what it was doing with a seat
    /// that left, so any seat the game has had will do.
    fn check_seat(&self, seat: SeatId) -> Result<(), ApplyError> {
        if self.had_seat(seat) {
            Ok(())
        } else {
            Err(ApplyError::UnknownSeat(seat))
        }
    }

    /// Checks that a seat is at the table now.
    fn check_at_table(&self, seat: SeatId) -> Result<(), ApplyError> {
        if self.has_seat(seat) {
            Ok(())
        } else {
            Err(ApplyError::UnknownSeat(seat))
        }
    }

    /// Moves into `phase`, keeping the stack of interrupted phases.
    fn enter(&mut self, phase: &PhaseId, entry: PhaseEntry) -> Result<(), ApplyError> {
        let (current, mut stack) = match &self.phase {
            PhaseStatus::In {
                phase: current,
                interrupted,
            } => (Some(current), interrupted.clone()),
            PhaseStatus::NotStarted | PhaseStatus::Ended => (None, Vec::new()),
        };
        match entry {
            PhaseEntry::Next => {}
            PhaseEntry::Interrupt => {
                stack.push(current.ok_or(ApplyError::NotInPhase)?.clone());
            }
            PhaseEntry::Resume => {
                if stack.pop().as_ref() != Some(phase) {
                    return Err(ApplyError::NotInterrupted(phase.clone()));
                }
            }
        }
        self.phase = PhaseStatus::In {
            phase: phase.clone(),
            interrupted: stack,
        };
        // A deadline belongs to its phase.
        self.deadlines.clear();
        Ok(())
    }

    fn set_extra_time(&mut self, seat: SeatId, percent: u16) {
        if percent == 0 {
            self.extra_time.remove(&seat);
        } else {
            self.extra_time.insert(seat, percent);
        }
    }

    fn reveal(&mut self) -> Result<(), ApplyError> {
        if self.phase != PhaseStatus::Ended {
            return Err(ApplyError::NotEnded);
        }
        self.revealed = true;
        Ok(())
    }

    /// Applies one event, produced in the batch at `at`.
    ///
    /// # Errors
    ///
    /// Returns an [`ApplyError`] if the event doesn't fit the state. The state is unchanged.
    pub fn apply(&mut self, event: &Event, at: BatchIndex) -> Result<(), ApplyError> {
        let after = matches!(event, Event::Rewound { .. } | Event::Revealed);
        if self.phase == PhaseStatus::Ended && !after {
            return Err(ApplyError::Ended);
        }
        match event {
            Event::PhaseEntered { phase, entry } => self.enter(phase, *entry)?,
            Event::GameEnded => self.phase = PhaseStatus::Ended,
            Event::Revealed => self.reveal()?,
            Event::TruthSet {
                subject,
                fact,
                value,
            } => {
                self.check_subject(*subject)?;
                let facts = match subject {
                    Subject::Game => &mut self.truth.game,
                    Subject::Seat(seat) => self.truth.seats.entry(*seat).or_default(),
                };
                facts.insert(fact.clone(), value.clone());
            }
            Event::AppearanceSet {
                seat,
                fact,
                appears_as,
            } => {
                self.check_seat(*seat)?;
                let facts = self.appearance.seats.entry(*seat).or_default();
                match appears_as {
                    Some(value) => {
                        facts.insert(fact.clone(), value.clone());
                    }
                    None => {
                        facts.remove(fact);
                    }
                }
            }
            Event::Told {
                seat,
                about,
                fact,
                look,
            } => {
                self.check_seat(*seat)?;
                self.check_subject(*about)?;
                self.knowledge.seats.entry(*seat).or_default().push(Known {
                    about: *about,
                    fact: fact.clone(),
                    value: look.shown.clone(),
                    learned_at: at,
                });
            }
            Event::Announced { about, fact, value } => {
                self.check_subject(*about)?;
                self.knowledge.public.push(Known {
                    about: *about,
                    fact: fact.clone(),
                    value: value.clone(),
                    learned_at: at,
                });
            }
            Event::Module { visibility, .. } => {
                if let Visibility::Seats(seats) = visibility {
                    for seat in seats {
                        self.check_seat(*seat)?;
                    }
                }
            }
            Event::Deadline {
                module,
                deadline,
                change,
            } => {
                if self.phase.current().is_none() {
                    return Err(ApplyError::NotInPhase);
                }
                deadline::change(&mut self.deadlines, module, deadline, *change)?;
            }
            Event::SeatJoined { .. } | Event::SeatLeft { .. } | Event::SeatMoved { .. } => {
                self.reseat(event)?;
            }
            Event::Paused { why } => {
                if self.phase.current().is_none() {
                    return Err(ApplyError::NotInPhase);
                }
                self.paused = Some(why.clone());
            }
            Event::Resumed => self.paused = None,
            Event::TimingSet { phase, timing } => {
                self.timings.insert(phase.clone(), *timing);
            }
            Event::ExtraTimeSet { seat, percent } => self.set_extra_time(*seat, *percent),
            Event::DeciderSet { ability, by } => {
                self.deciders.insert(ability.clone(), *by);
            }
            Event::Rewound { .. } | Event::ChainStopped => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::Fact;
    use crate::name;
    use crate::value::Value;

    fn enter(phase: &str, entry: PhaseEntry) -> Event {
        Event::PhaseEntered {
            phase: PhaseId::new(phase).unwrap(),
            entry,
        }
    }

    #[test]
    fn only_a_finished_game_is_opened_up() {
        let mut s = GameState::new(2);
        s.apply(&enter("day", PhaseEntry::Next), BatchIndex(0))
            .unwrap();
        let early = s.apply(&Event::Revealed, BatchIndex(1));
        assert_eq!(early, Err(ApplyError::NotEnded));
        assert!(!s.revealed);
        s.apply(&Event::GameEnded, BatchIndex(1)).unwrap();
        s.apply(&Event::Revealed, BatchIndex(2)).unwrap();
        assert!(s.revealed);
    }

    #[test]
    fn interrupting_phases_stack_and_resume() {
        let mut s = GameState::new(2);
        s.apply(&enter("day", PhaseEntry::Next), BatchIndex(0))
            .unwrap();
        s.apply(&enter("pause", PhaseEntry::Interrupt), BatchIndex(1))
            .unwrap();
        assert_eq!(
            s.phase,
            PhaseStatus::In {
                phase: PhaseId(name!("pause")),
                interrupted: vec![PhaseId(name!("day"))],
            }
        );
        assert_eq!(
            s.apply(&enter("night", PhaseEntry::Resume), BatchIndex(2)),
            Err(ApplyError::NotInterrupted(PhaseId(name!("night"))))
        );
        s.apply(&enter("day", PhaseEntry::Resume), BatchIndex(2))
            .unwrap();
        assert_eq!(
            s.phase,
            PhaseStatus::In {
                phase: PhaseId(name!("day")),
                interrupted: vec![],
            }
        );
    }

    #[test]
    fn events_naming_unknown_seats_are_refused_without_changing_state() {
        let mut s = GameState::new(2);
        let before = s.clone();
        let event = Event::TruthSet {
            subject: Subject::Seat(SeatId(5)),
            fact: Fact(name!("role")),
            value: Value::Unit,
        };
        assert_eq!(
            s.apply(&event, BatchIndex(0)),
            Err(ApplyError::UnknownSeat(SeatId(5)))
        );
        assert_eq!(s, before);
    }

    fn joined(seat: u16, after: Option<u16>) -> Event {
        Event::SeatJoined {
            seat: SeatId(seat),
            after: after.map(SeatId),
        }
    }

    fn order(s: &GameState) -> Vec<u16> {
        s.seats.iter().map(|seat| seat.0).collect()
    }

    #[test]
    fn a_seat_joins_where_it_sits_with_the_next_unused_number() {
        let mut s = GameState::new(3);
        s.apply(&joined(3, Some(0)), BatchIndex(0)).unwrap();
        assert_eq!(order(&s), [0, 3, 1, 2]);
        assert!(s.has_seat(SeatId(3)));
        s.apply(&joined(4, None), BatchIndex(1)).unwrap();
        assert_eq!(order(&s), [4, 0, 3, 1, 2]);
    }

    #[test]
    fn a_seat_that_leaves_keeps_its_number_and_nobody_reuses_it() {
        let mut s = GameState::new(3);
        s.apply(&Event::SeatLeft { seat: SeatId(2) }, BatchIndex(0))
            .unwrap();
        assert_eq!(order(&s), [0, 1]);
        assert!(!s.has_seat(SeatId(2)));
        assert_eq!(s.gone, [SeatId(2)]);
        assert_eq!(s.next_seat(), SeatId(3));
        let before = s.clone();
        assert_eq!(
            s.apply(&joined(2, Some(1)), BatchIndex(1)),
            Err(ApplyError::SeatNumber(SeatId(2)))
        );
        assert_eq!(s, before);
        s.apply(&joined(3, Some(1)), BatchIndex(1)).unwrap();
        assert_eq!(order(&s), [0, 1, 3]);
    }

    #[test]
    fn a_module_can_finish_what_it_was_doing_with_a_seat_that_left() {
        let mut s = GameState::new(3);
        s.apply(&Event::SeatLeft { seat: SeatId(2) }, BatchIndex(0))
            .unwrap();
        let fact = Event::TruthSet {
            subject: Subject::Seat(SeatId(2)),
            fact: Fact(name!("marked")),
            value: Value::Bool(true),
        };
        s.apply(&fact, BatchIndex(1)).unwrap();
        // It's still gone: nothing a module does seats it again.
        assert_eq!(order(&s), [0, 1]);
        // But it can't be moved, or leave twice.
        for event in [
            Event::SeatLeft { seat: SeatId(2) },
            Event::SeatMoved {
                seat: SeatId(2),
                after: None,
            },
            joined(3, Some(2)),
        ] {
            assert_eq!(
                s.apply(&event, BatchIndex(2)),
                Err(ApplyError::UnknownSeat(SeatId(2)))
            );
        }
    }

    #[test]
    fn a_seat_moves_to_sit_after_another() {
        let mut s = GameState::new(4);
        let moved = |seat, after: Option<u16>| Event::SeatMoved {
            seat: SeatId(seat),
            after: after.map(SeatId),
        };
        s.apply(&moved(0, Some(2)), BatchIndex(0)).unwrap();
        assert_eq!(order(&s), [1, 2, 0, 3]);
        s.apply(&moved(3, None), BatchIndex(1)).unwrap();
        assert_eq!(order(&s), [3, 1, 2, 0]);
        let before = s.clone();
        assert_eq!(
            s.apply(&moved(1, Some(1)), BatchIndex(2)),
            Err(ApplyError::UnknownSeat(SeatId(1)))
        );
        assert_eq!(s, before);
    }

    #[test]
    fn seat_changes_naming_seats_not_at_the_table_are_refused() {
        let mut s = GameState::new(2);
        let before = s.clone();
        for event in [
            joined(2, Some(7)),
            Event::SeatLeft { seat: SeatId(7) },
            Event::SeatMoved {
                seat: SeatId(7),
                after: None,
            },
        ] {
            assert_eq!(
                s.apply(&event, BatchIndex(0)),
                Err(ApplyError::UnknownSeat(SeatId(7)))
            );
        }
        assert_eq!(s, before);
    }

    #[test]
    fn nothing_but_a_rewind_applies_after_the_end() {
        let mut s = GameState::new(1);
        s.apply(&Event::GameEnded, BatchIndex(0)).unwrap();
        assert_eq!(
            s.apply(&enter("day", PhaseEntry::Next), BatchIndex(1)),
            Err(ApplyError::Ended)
        );
        assert!(
            s.apply(&Event::Rewound { to: BatchIndex(0) }, BatchIndex(1))
                .is_ok()
        );
    }
}
