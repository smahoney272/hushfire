//! Deadlines: what modules time ([ADR 0030](../../../docs/adr/0030-module-timers.md)).
//!
//! The engine never reads a clock ([engine section 5](../../../docs/design/engine.md#5-time)). A
//! module sets a deadline with an [`Event::Deadline`](crate::event::Event::Deadline) saying how
//! long it runs. The authority holds the real timer and sends
//! [`Input::TimerFired`](crate::input::Input::TimerFired) when the time is up. That takes the
//! phase's exit on the deadline if it has one, and otherwise ends the deadline and tells the
//! module that set it, through [`Module::on_deadline`](crate::module::Module::on_deadline).
//!
//! Deadlines are public, and a deadline belongs to its phase: entering a phase, an interruption or
//! a resumption included, ends them all.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::{DeadlineId, ModuleId};

/// A change to a deadline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DeadlineChange {
    /// Set, or set again, to run for `seconds` from now.
    Set {
        /// How long it runs.
        seconds: u32,
    },
    /// Stopped, keeping the time it has left.
    Paused,
    /// Running again with the time it had left.
    Resumed,
    /// Moved `seconds` later.
    Extended {
        /// How much later.
        seconds: u32,
    },
    /// Over: its timer fired, or its module no longer needs it.
    Ended,
    /// Over: its timer fired, and the game waits for the Narrator
    /// ([ADR 0073](../../../docs/adr/0073-changing-timers.md)).
    RanOut,
}

/// A deadline that's set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetDeadline {
    /// The module that set it, and hears its timer.
    pub module: ModuleId,
    /// Its whole length in seconds, extensions included.
    pub seconds: u32,
    /// Whether it's paused.
    pub paused: bool,
}

/// The deadlines that are set.
pub type Deadlines = BTreeMap<DeadlineId, SetDeadline>;

/// Why a deadline can't change.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DeadlineError {
    /// Another module set it.
    #[error("deadline {0:?} belongs to another module")]
    NotYours(DeadlineId),
    /// It isn't set, so only setting it can change it.
    #[error("deadline {0:?} isn't set")]
    NotSet(DeadlineId),
}

/// Applies one change to the deadlines that are set.
///
/// # Errors
///
/// Returns a [`DeadlineError`] if `module` may not make the change. Nothing changes.
pub fn change(
    deadlines: &mut Deadlines,
    module: &ModuleId,
    deadline: &DeadlineId,
    change: DeadlineChange,
) -> Result<(), DeadlineError> {
    match deadlines.get_mut(deadline) {
        Some(set) if set.module != *module => Err(DeadlineError::NotYours(deadline.clone())),
        current => {
            match (current, change) {
                (_, DeadlineChange::Set { seconds }) => {
                    deadlines.insert(
                        deadline.clone(),
                        SetDeadline {
                            module: module.clone(),
                            seconds,
                            paused: false,
                        },
                    );
                }
                (None, _) => return Err(DeadlineError::NotSet(deadline.clone())),
                (Some(set), DeadlineChange::Paused) => set.paused = true,
                (Some(set), DeadlineChange::Resumed) => set.paused = false,
                (Some(set), DeadlineChange::Extended { seconds }) => {
                    set.seconds = set.seconds.saturating_add(seconds);
                }
                (Some(_), DeadlineChange::Ended | DeadlineChange::RanOut) => {
                    deadlines.remove(deadline);
                }
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::name;

    const M: ModuleId = ModuleId(name!("m"));
    const D: DeadlineId = DeadlineId(name!("d"));

    #[test]
    fn a_deadline_is_set_paused_extended_and_ended() {
        let mut all = Deadlines::new();
        change(&mut all, &M, &D, DeadlineChange::Set { seconds: 30 }).unwrap();
        change(&mut all, &M, &D, DeadlineChange::Paused).unwrap();
        change(&mut all, &M, &D, DeadlineChange::Extended { seconds: 15 }).unwrap();
        let set = SetDeadline {
            module: M,
            seconds: 45,
            paused: true,
        };
        assert_eq!(all.get(&D), Some(&set));
        change(&mut all, &M, &D, DeadlineChange::Set { seconds: 10 }).unwrap();
        assert_eq!(
            all.get(&D).map(|d| (d.seconds, d.paused)),
            Some((10, false))
        );
        change(&mut all, &M, &D, DeadlineChange::Ended).unwrap();
        assert!(all.is_empty());
    }

    #[test]
    fn only_its_module_changes_a_deadline_and_only_once_set() {
        let mut all = Deadlines::new();
        let other = ModuleId(name!("other"));
        assert_eq!(
            change(&mut all, &M, &D, DeadlineChange::Ended),
            Err(DeadlineError::NotSet(D))
        );
        change(&mut all, &M, &D, DeadlineChange::Set { seconds: 30 }).unwrap();
        let before = all.clone();
        for c in [DeadlineChange::Set { seconds: 1 }, DeadlineChange::Ended] {
            assert_eq!(
                change(&mut all, &other, &D, c),
                Err(DeadlineError::NotYours(D))
            );
        }
        assert_eq!(all, before);
    }
}
