//! The steps of a game a Narrator can go back over, and those a correction can put back
//! ([ADR 0178](../../../docs/adr/0178-going-back-to-an-earlier-step.md)).
//!
//! A step is one thing someone did. The log can hold several inputs for one, such as a death and telling the table of it, and
//! going back over only some of them would leave a player dead with the table seeing them alive.

use std::collections::BTreeMap;

use crate::id::{BatchIndex, Fact};
use crate::input::{Edit, Input};
use crate::language::store::TEAM;
use crate::log::{Batch, GameLog};
use crate::name;

/// The announced fact that a newcomer has a drop-in role ([ADR 0034](../../../docs/adr/0034-drop-in-roles.md)).
pub const DROP_IN_ROLE: Fact = Fact(name!("drop-in-role"));

/// Whether an input is a step that can be gone back over. Starting the game isn't. A pause and its end aren't either, as
/// they change nothing that happened.
#[must_use]
pub fn is_step(input: &Input) -> bool {
    !matches!(
        input,
        Input::Start
            | Input::Rewind { .. }
            | Input::Pause { .. }
            | Input::Resume { .. }
            | Input::Reveal { .. }
    )
}

/// Where the step that `at` belongs to begins, if it's one that stands and can be gone back over.
#[must_use]
pub fn beginning(log: &GameLog, at: BatchIndex) -> Option<BatchIndex> {
    let standing = log.effective();
    let place = standing.iter().position(|batch| batch.index == at)?;
    is_step(&standing.get(place)?.input).then_some(())?;
    let first = first_of(&standing, place)?;
    standing.get(first).map(|batch| batch.index)
}

/// Where each step that stands begins, by every batch it has.
#[must_use]
pub fn beginnings(log: &GameLog) -> BTreeMap<BatchIndex, BatchIndex> {
    let standing = log.effective();
    let of = |(place, batch): (usize, &&Batch)| {
        let first = standing.get(first_of(&standing, place)?)?;
        is_step(&batch.input).then_some((batch.index, first.index))
    };
    standing.iter().enumerate().filter_map(of).collect()
}

/// Where the last step begins, if there's one to go back over.
#[must_use]
pub fn last(log: &GameLog) -> Option<BatchIndex> {
    let standing = log.effective();
    let last = standing.iter().rfind(|batch| is_step(&batch.input))?;
    beginning(log, last.index)
}

/// What the last correction undid that could still be put back, oldest first. Going back can be to put one step right, so once
/// one has been done in its place, the first isn't among them. Nothing is once more has been done.
#[must_use]
pub fn to_put_back(log: &GameLog) -> Vec<&Batch> {
    let Some((undone, since)) = undone(log) else {
        return Vec::new();
    };
    match since.len().checked_sub(1) {
        None => undone,
        Some(last) if first_of(&since, last) == Some(0) => {
            let mut places = 0..undone.len();
            let next = places.rfind(|place| first_of(&undone, *place) == Some(0));
            undone.into_iter().skip(next.map_or(0, |p| p + 1)).collect()
        }
        Some(_) => Vec::new(),
    }
}

/// Where the first step after a batch begins, if there's been one since.
#[must_use]
pub fn first_after(log: &GameLog, at: BatchIndex) -> Option<BatchIndex> {
    let standing = log.effective().into_iter();
    let mut later = standing.filter(|batch| batch.index > at && is_step(&batch.input));
    later.next().and_then(|batch| beginning(log, batch.index))
}

/// How many steps these batches are.
#[must_use]
pub fn count(batches: &[&Batch]) -> usize {
    let begins = |place: &usize| first_of(batches, *place) == Some(*place);
    (0..batches.len()).filter(begins).count()
}

/// The steps the last correction undid, and those done since, both oldest first.
fn undone(log: &GameLog) -> Option<(Vec<&Batch>, Vec<&Batch>)> {
    let is_rewind = |batch: &Batch| matches!(batch.input, Input::Rewind { .. });
    let at = log.batches().iter().rposition(is_rewind)?;
    let (before, after) = log.batches().split_at_checked(at)?;
    let Input::Rewind { to, .. } = after.first()?.input else {
        return None;
    };
    let gone = GameLog::standing(before).into_iter();
    let gone = gone.filter(|batch| batch.index >= to && is_step(&batch.input));
    let since = after.iter().filter(|batch| is_step(&batch.input));
    Some((gone.collect(), since.collect()))
}

/// The place in `standing` where the step that has the batch at `place` begins.
fn first_of(standing: &[&Batch], place: usize) -> Option<usize> {
    // The longest step has five inputs, and the last of them says how many came before.
    (place..place.saturating_add(5).min(standing.len()))
        .rev()
        .map(|last| last.saturating_sub(inputs_before(standing, last)))
        .find(|first| *first <= place)
}

/// How many inputs of the same step came before the one at `last`.
fn inputs_before(standing: &[&Batch], last: usize) -> usize {
    let Some(Input::Edit { edit, .. }) = standing.get(last).map(|batch| &batch.input) else {
        return 0;
    };
    match edit {
        // A drop-in role: the role's inputs, then this.
        Edit::Announce { fact, .. } if *fact == DROP_IN_ROLE => last
            .checked_sub(1)
            .map_or(0, |earlier| 1 + inputs_before(standing, earlier)),
        // Whether a seat is alive, or in a state: the truth, then this.
        Edit::Announce { .. } => 1,
        // A role: the role, then this.
        Edit::Truth { fact, .. } if fact.0 == TEAM => 1,
        // A role the player is told: the role, the team, being told the role, then this.
        Edit::Tell { fact, .. } if fact.0 == TEAM => 3,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::{AuthorityEpoch, EngineVersion, SeatId};
    use crate::input::Actor;
    use crate::language::store::ROLE;
    use crate::layers::Subject;
    use crate::screen::ALIVE;
    use crate::value::Value;

    const ANA: Subject = Subject::Seat(SeatId(0));

    fn edit(edit: Edit) -> Input {
        Input::Edit {
            by: Actor::Facilitator,
            edit,
            reason: None,
        }
    }

    fn died() -> [Input; 2] {
        let value = Value::Bool(false);
        [
            edit(Edit::Truth {
                subject: ANA,
                fact: ALIVE,
                value: value.clone(),
            }),
            edit(Edit::Announce {
                about: ANA,
                fact: ALIVE,
                value,
            }),
        ]
    }

    /// A role given with its team, told to the player and the table.
    fn joined_in() -> [Input; 5] {
        let truth = |fact| Edit::Truth {
            subject: ANA,
            fact: Fact(fact),
            value: Value::Unit,
        };
        let tell = |fact| Edit::Tell {
            seat: SeatId(0),
            about: ANA,
            fact: Fact(fact),
            value: Value::Unit,
        };
        [
            truth(ROLE),
            truth(TEAM),
            tell(ROLE),
            tell(TEAM),
            Edit::Announce {
                about: ANA,
                fact: DROP_IN_ROLE,
                value: Value::Unit,
            },
        ]
        .map(edit)
    }

    fn advance() -> Input {
        Input::Advance {
            by: Actor::Facilitator,
        }
    }

    fn back(to: u64) -> Input {
        Input::Rewind {
            by: Actor::Facilitator,
            to: BatchIndex(to),
        }
    }

    fn log(inputs: impl IntoIterator<Item = Input>) -> GameLog {
        let mut log = GameLog::new(1, None);
        for input in inputs {
            log.push(Batch {
                index: log.next_index(),
                authority: AuthorityEpoch(0),
                engine: EngineVersion::current(),
                input,
                outcomes: vec![],
            })
            .unwrap();
        }
        log
    }

    fn places(batches: Vec<&Batch>) -> Vec<u64> {
        batches.into_iter().map(|batch| batch.index.0).collect()
    }

    #[test]
    fn a_step_begins_at_its_first_input() {
        let log = log([Input::Start, advance()]
            .into_iter()
            .chain(died())
            .chain(joined_in())
            .chain([advance()]));
        let begins: Vec<_> = (0..10).map(|at| beginning(&log, BatchIndex(at))).collect();
        let at = |place| Some(BatchIndex(place));
        assert_eq!(begins[..4], [None, at(1), at(2), at(2)]);
        assert_eq!(begins[4..9], [at(4); 5]);
        assert_eq!(begins[9], at(9));
        assert_eq!(beginning(&log, BatchIndex(10)), None);
        assert_eq!(last(&log), at(9));
        let all = beginnings(&log).into_values().map(Some);
        assert_eq!(all.collect::<Vec<_>>(), begins[1..]);
    }

    #[test]
    fn a_step_that_was_undone_cant_be_gone_back_to() {
        let log = log([Input::Start, advance(), advance(), back(1)]);
        assert!(beginnings(&log).is_empty());
        for at in 0..4 {
            assert_eq!(beginning(&log, BatchIndex(at)), None);
        }
        assert_eq!(last(&log), None);
    }

    #[test]
    fn what_came_after_can_be_put_back_until_more_is_done() {
        let start = [Input::Start, advance()];
        let start = start.into_iter().chain(died()).chain([advance()]);
        let undone: Vec<Input> = start.chain([back(1)]).collect();
        let log_then = log(undone.clone());
        assert_eq!(places(to_put_back(&log_then)), [1, 2, 3, 4]);
        assert_eq!(count(&to_put_back(&log_then)), 3);
        // What's done in place of the first, however many inputs that takes.
        let once = undone.iter().cloned().chain(died());
        assert_eq!(places(to_put_back(&log(once))), [2, 3, 4]);
        let twice = undone.into_iter().chain([advance(), advance()]);
        assert_eq!(places(to_put_back(&log(twice))), [0; 0]);
        assert_eq!(places(to_put_back(&log([Input::Start, advance()]))), [0; 0]);
    }

    #[test]
    fn only_the_last_correction_can_be_put_back() {
        let log = log([
            Input::Start,
            advance(),
            advance(),
            back(2),
            advance(),
            back(1),
        ]);
        assert_eq!(places(to_put_back(&log)), [1, 4]);
    }
}
