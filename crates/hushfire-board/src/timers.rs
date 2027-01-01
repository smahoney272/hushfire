//! When deadlines end.
//!
//! The engine knows how long a deadline is, not when it ends
//! ([engine section 5](../../../docs/design/engine.md#5-time)). The board notes when it accepted
//! each input, so the time left always follows from the log, after a restart too. Every module's
//! deadlines are timed ([ADR 0030](../../../docs/adr/0030-module-timers.md)).

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::deadline::DeadlineChange;
use hushfire_engine::event::Event;
use hushfire_engine::id::DeadlineId;
use hushfire_engine::input::Input;
use hushfire_engine::log::Batch;
use serde::Serialize;

/// What a timer that had run out gets when the Narrator goes back to before it did. Without it,
/// it would run out again at once.
pub const SECOND_CHANCE: u32 = 60;

/// A deadline's timer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Timer {
    /// Which deadline.
    pub id: DeadlineId,
    /// Seconds left when it last started or stopped.
    pub left: u32,
    /// When it ends, in whole seconds since 1970. `None` while it's paused.
    pub ends_at: Option<u32>,
}

impl Timer {
    fn left_at(&self, now: u32) -> u32 {
        self.ends_at
            .map_or(self.left, |end| end.saturating_sub(now))
    }

    fn set(&mut self, left: u32, now: u32, running: bool) {
        self.left = left;
        self.ends_at = running.then(|| now.saturating_add(left));
    }
}

/// Every deadline's timer as it stands after these batches, each accepted at the time beside it,
/// in the order of the deadlines' names.
#[must_use]
pub fn timers<'b>(batches: impl IntoIterator<Item = (&'b Batch, u32)>) -> Vec<Timer> {
    let mut current = Running::default();
    // The timers before each batch, and when that batch came, for going back.
    let mut before: Vec<(Running, u32)> = Vec::new();
    for (batch, now) in batches {
        before.push((current.clone(), now));
        if let Input::Rewind { to, .. } = &batch.input {
            let then = usize::try_from(to.0).ok().and_then(|i| before.get(i));
            // Going back over something that didn't touch the timers leaves them alone. Moving
            // their ends would show every player that something hidden had been corrected.
            if let Some((timers, _)) = then
                && timers.untouched() == current.untouched()
            {
                match (timers.stopped, current.stopped) {
                    (Some(_), None) => current.pause(now),
                    (None, Some(_)) => current.resume(now),
                    _ => {}
                }
                continue;
            }
            current = then.map_or_else(Running::default, |(timers, at)| Running {
                set: timers
                    .set
                    .iter()
                    .map(|(id, timer)| {
                        let mut timer = timer.clone();
                        let left = match timer.left_at(*at) {
                            0 => SECOND_CHANCE,
                            left => left,
                        };
                        let running = timer.ends_at.is_some();
                        timer.set(left, now, running);
                        (id.clone(), timer)
                    })
                    .collect(),
                held: timers.held.clone(),
                stopped: timers.stopped.map(|_| now),
                lost: timers.lost,
            });
            continue;
        }
        for event in &batch.outcomes {
            follow(&mut current, event, now);
        }
    }
    current.set.into_values().collect()
}

/// The timer that ends first, or a paused one if none is running.
#[must_use]
pub fn next(timers: &[Timer]) -> Option<&Timer> {
    timers
        .iter()
        .filter(|t| t.ends_at.is_some())
        .min_by_key(|t| t.ends_at)
        .or_else(|| timers.first())
}

/// The timers that are set.
#[derive(Debug, Clone, Default)]
struct Running {
    /// Each one, by deadline.
    set: BTreeMap<DeadlineId, Timer>,
    /// Those that run again once the game does, while it's paused.
    held: BTreeSet<DeadlineId>,
    /// When the game was paused, while it is.
    stopped: Option<u32>,
    /// How many seconds it's been paused for in all, before now.
    lost: u32,
}

impl Running {
    /// Stops every running timer, until [`Self::resume`].
    fn pause(&mut self, now: u32) {
        self.stopped.get_or_insert(now);
        for (id, timer) in &mut self.set {
            if timer.ends_at.is_some() {
                timer.set(timer.left_at(now), now, false);
                self.held.insert(id.clone());
            }
        }
    }

    /// Starts those [`Self::pause`] stopped, each with the time it had left.
    fn resume(&mut self, now: u32) {
        let stopped = self.stopped.take().unwrap_or(now);
        self.lost = self.lost.saturating_add(now.saturating_sub(stopped));
        for id in std::mem::take(&mut self.held) {
            if let Some(timer) = self.set.get_mut(&id) {
                timer.set(timer.left, now, true);
            }
        }
    }

    /// When each timer would have ended if the game had never been paused, or the time left on one that was
    /// paused by itself. It's the same until something else changes a timer.
    fn untouched(&self) -> BTreeMap<DeadlineId, (bool, u32)> {
        let mut run = self.clone();
        if let Some(stopped) = run.stopped {
            run.resume(stopped);
        }
        let lost = run.lost;
        let end = |timer: Timer| match timer.ends_at {
            Some(end) => (true, end.saturating_sub(lost)),
            None => (false, timer.left),
        };
        run.set.into_iter().map(|(id, t)| (id, end(t))).collect()
    }

    /// Runs a timer from now, or once the game does.
    fn run(&mut self, id: &DeadlineId, left: u32, now: u32) {
        let running = self.stopped.is_none();
        if !running {
            self.held.insert(id.clone());
        }
        if let Some(timer) = self.set.get_mut(id) {
            timer.set(left, now, running);
        }
    }
}

/// Changes the timers as one event says.
fn follow(current: &mut Running, event: &Event, now: u32) {
    let (deadline, change) = match event {
        // A deadline belongs to its phase.
        Event::PhaseEntered { .. } => {
            current.set.clear();
            current.held.clear();
            return;
        }
        Event::Paused { .. } => return current.pause(now),
        Event::Resumed => return current.resume(now),
        Event::Deadline {
            deadline, change, ..
        } => (deadline, *change),
        _ => return,
    };
    if let DeadlineChange::Set { seconds } = change {
        let timer = Timer {
            id: deadline.clone(),
            left: seconds,
            ends_at: None,
        };
        current.set.insert(deadline.clone(), timer);
        return current.run(deadline, seconds, now);
    }
    let Some(timer) = current.set.get_mut(deadline) else {
        return;
    };
    let left = timer.left_at(now);
    let running = timer.ends_at.is_some();
    match change {
        DeadlineChange::Paused => {
            timer.set(left, now, false);
            current.held.remove(deadline);
        }
        DeadlineChange::Resumed => current.run(deadline, left, now),
        DeadlineChange::Extended { seconds } => {
            timer.set(left.saturating_add(seconds), now, running);
        }
        DeadlineChange::Ended | DeadlineChange::RanOut => {
            current.set.remove(deadline);
            current.held.remove(deadline);
        }
        DeadlineChange::Set { .. } => {}
    }
}

#[cfg(test)]
mod tests {
    use hushfire_engine::event::PhaseEntry;
    use hushfire_engine::id::{AuthorityEpoch, BatchIndex, EngineVersion, ModuleId, PhaseId};
    use hushfire_engine::input::Actor;
    use hushfire_engine::name;

    use super::*;

    const DAY: DeadlineId = DeadlineId(name!("day-timer"));
    const COUNT: DeadlineId = DeadlineId(name!("count"));

    fn deadline(module: &str, deadline: DeadlineId, change: DeadlineChange) -> Event {
        Event::Deadline {
            module: ModuleId::new(module).unwrap(),
            deadline,
            change,
        }
    }

    /// Batches, numbered in order, each from its input and outcomes.
    fn log(steps: Vec<(Input, Vec<Event>)>) -> Vec<Batch> {
        (0..)
            .zip(steps)
            .map(|(index, (input, outcomes))| Batch {
                index: BatchIndex(index),
                authority: AuthorityEpoch(0),
                engine: EngineVersion::current(),
                input,
                outcomes,
            })
            .collect()
    }

    fn at<'b>(batches: &'b [Batch], times: &[u32]) -> Vec<(&'b Batch, u32)> {
        batches.iter().zip(times.iter().copied()).collect()
    }

    fn timer(id: DeadlineId, left: u32, ends_at: Option<u32>) -> Timer {
        Timer { id, left, ends_at }
    }

    #[test]
    fn every_modules_deadline_is_timed_and_the_first_to_end_is_shown() {
        let batches = log(vec![
            (
                Input::Start,
                vec![deadline(
                    "day-clock",
                    DAY,
                    DeadlineChange::Set { seconds: 300 },
                )],
            ),
            (
                Input::Start,
                vec![deadline(
                    "choices",
                    COUNT,
                    DeadlineChange::Set { seconds: 30 },
                )],
            ),
            (
                Input::Start,
                vec![deadline("choices", COUNT, DeadlineChange::Paused)],
            ),
            (
                Input::Start,
                vec![deadline("choices", COUNT, DeadlineChange::Ended)],
            ),
        ]);
        let both = timers(at(&batches[..2], &[100, 150]));
        assert_eq!(
            both,
            vec![timer(COUNT, 30, Some(180)), timer(DAY, 300, Some(400)),]
        );
        assert_eq!(next(&both), Some(&timer(COUNT, 30, Some(180))));

        let paused = timers(at(&batches[..3], &[100, 150, 160]));
        assert_eq!(paused[0], timer(COUNT, 20, None));
        assert_eq!(
            next(&paused).map(|t| &t.id),
            Some(&DAY),
            "a paused timer waits behind a running one"
        );

        let ended = timers(at(&batches, &[100, 150, 160, 170]));
        assert_eq!(ended, vec![timer(DAY, 300, Some(400))]);
        assert_eq!(next(&[timer(COUNT, 20, None)]).map(|t| t.left), Some(20));
    }

    #[test]
    fn entering_a_phase_ends_every_timer() {
        let batches = log(vec![
            (
                Input::Start,
                vec![
                    deadline("day-clock", DAY, DeadlineChange::Set { seconds: 300 }),
                    deadline("choices", COUNT, DeadlineChange::Set { seconds: 30 }),
                ],
            ),
            (
                Input::Advance {
                    by: Actor::Facilitator,
                },
                vec![Event::PhaseEntered {
                    phase: PhaseId(name!("voting")),
                    entry: PhaseEntry::Next,
                }],
            ),
        ]);
        assert_eq!(timers(at(&batches, &[100, 110])), Vec::new());
    }

    #[test]
    fn going_back_gives_every_timer_its_time_and_one_that_ran_out_a_minute() {
        let batches = log(vec![
            (
                Input::Start,
                vec![
                    deadline("day-clock", DAY, DeadlineChange::Set { seconds: 300 }),
                    deadline("choices", COUNT, DeadlineChange::Set { seconds: 30 }),
                ],
            ),
            (
                Input::TimerFired { deadline: COUNT },
                vec![deadline("choices", COUNT, DeadlineChange::Ended)],
            ),
            (
                Input::Rewind {
                    by: Actor::Facilitator,
                    to: BatchIndex(1),
                },
                Vec::new(),
            ),
        ]);
        // The countdown fired at 130 and the Narrator went back to before it at 200.
        assert_eq!(
            timers(at(&batches, &[100, 130, 200])),
            vec![
                timer(COUNT, SECOND_CHANCE, Some(200 + SECOND_CHANCE)),
                timer(DAY, 270, Some(470)),
            ]
        );
    }
}
