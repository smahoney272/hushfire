//! Changing phase timers during a game ([ADR 0073](../../../../docs/adr/0073-changing-timers.md)).

use std::borrow::Cow;
use std::collections::BTreeSet;

use super::{Fault, Game, Rejection, Run};
use crate::deadline::DeadlineChange;
use crate::event::Event;
use crate::id::{DeadlineId, ModuleId, PhaseId, SeatId};
use crate::input::{Actor, Edit};
use crate::module::Refusal;
use crate::name;
use crate::plan::ModuleUse;
use crate::state::GameState;
use crate::timing::{
    Adjustables, Layer, MOST_EXTRA, PhaseTiming, SECONDS, TimeUp, Timing, Timings, with_limit,
};
use crate::value::Value;

/// What a game lets a Narrator change about its timers.
#[derive(Debug, Default)]
pub(super) struct Adjusting {
    phases: Adjustables,
    /// The phases whose timing the setup set, for screens to say so.
    by_setup: BTreeSet<PhaseId>,
}

impl Game {
    /// The game with timers that can be changed while it's played. `by_setup` are those the setup
    /// set.
    #[must_use]
    pub fn with_timers(mut self, phases: Adjustables, by_setup: BTreeSet<PhaseId>) -> Self {
        self.adjusting = Adjusting { phases, by_setup };
        self
    }

    /// A module's settings in a phase, with any change made to its timer in this game.
    pub(crate) fn settings<'a>(
        &self,
        changed: &Timings,
        phase: &PhaseId,
        used: &'a ModuleUse,
    ) -> Cow<'a, Value> {
        let timed = self.adjusting.phases.get(phase);
        match changed.get(phase) {
            Some(timing) if timed.is_some_and(|t| t.module == used.module) => {
                Cow::Owned(with_limit(&used.settings, timing.seconds))
            }
            _ => Cow::Borrowed(&used.settings),
        }
    }

    /// A module's settings as it runs now: with any change made to its timer, and with longer for
    /// answers if a player needs it. The limit is the same for everyone, because a wait that's only
    /// longer for one player would show when it's them the game is waiting for.
    pub(crate) fn settings_now<'a>(
        &self,
        state: &GameState,
        phase: &PhaseId,
        used: &'a ModuleUse,
    ) -> Cow<'a, Value> {
        let settings = self.settings(&state.timings, phase, used);
        let answers = self
            .modules
            .get(&used.module)
            .is_some_and(|m| m.waits_for_answers());
        if !answers || state.extra_time.is_empty() {
            return settings;
        }
        let limit = settings.get(&SECONDS).and_then(Value::as_int);
        match limit.and_then(|s| u32::try_from(s).ok()) {
            Some(limit) => {
                let seconds = Some(state.time_to_answer(limit));
                Cow::Owned(with_limit(&settings, seconds))
            }
            None => settings,
        }
    }

    /// How each phase whose timer can change is timed now, in the plan's order.
    pub(crate) fn timings(&self, changed: &Timings) -> Vec<PhaseTiming> {
        let phases = self.plan().phases.iter();
        phases
            .filter_map(|phase| {
                let timed = self.adjusting.phases.get(&phase.id)?;
                let used = phase.modules.iter().find(|u| u.module == timed.module)?;
                let (timing, from) = if let Some(timing) = changed.get(&phase.id) {
                    (*timing, Layer::Game)
                } else {
                    let seconds = used.settings.get(&SECONDS).and_then(Value::as_int);
                    let timing = Timing {
                        seconds: seconds.and_then(|s| u32::try_from(s).ok()),
                        then: TimeUp::GoOn,
                    };
                    let by_setup = self.adjusting.by_setup.contains(&phase.id);
                    let from = if by_setup { Layer::Setup } else { Layer::Pack };
                    (timing, from)
                };
                Some(PhaseTiming {
                    phase: phase.id.clone(),
                    timing,
                    from,
                    least: timed.least,
                    most: timed.most,
                    usual: timed.usual,
                })
            })
            .collect()
    }
}

impl Run<'_> {
    /// Makes an edit to how the game is run: its timing, and who decides what abilities tell
    /// players. Any other edit isn't one of these.
    pub(super) fn edit_settings(&mut self, by: &Actor, edit: &Edit) -> Result<(), Rejection> {
        match edit {
            Edit::Timers(timers) => self.set_timers(by, timers),
            Edit::ExtraTime { seat, percent } => self.give_extra_time(by, *seat, *percent),
            Edit::Deciders(deciders) => self.set_deciders(by, deciders),
            _ => Err(Rejection::NotAllowed),
        }
    }

    /// Changes how phases are timed from now on. Only a Narrator can: in a game the rules run,
    /// nobody could go on by hand from a phase without a limit.
    fn set_timers(&mut self, by: &Actor, timers: &Timings) -> Result<(), Rejection> {
        if *by != Actor::Facilitator {
            return Err(Rejection::NotAllowed);
        }
        for (phase, timing) in timers {
            let refused = || Rejection::Refused(Refusal(name!("bad-timer")));
            let timed = self.game.adjusting.phases.get(phase).ok_or_else(refused)?;
            if timing.seconds.is_some_and(|s| !timed.allows(s)) {
                return Err(refused());
            }
        }
        let now = self.game.timings(&self.state.timings);
        for (phase, timing) in timers {
            // Setting what's so already says nothing.
            if now.iter().any(|t| t.phase == *phase && t.timing == *timing) {
                continue;
            }
            self.emit(Event::TimingSet {
                phase: phase.clone(),
                timing: *timing,
            })?;
        }
        Ok(())
    }

    /// Gives a player longer to answer from the next timer on.
    fn give_extra_time(&mut self, by: &Actor, seat: SeatId, percent: u16) -> Result<(), Rejection> {
        if !matches!(by, Actor::Facilitator | Actor::Host) {
            return Err(Rejection::NotAllowed);
        }
        if !self.state.has_seat(seat) {
            return Err(Rejection::Refused(Refusal(name!("bad-seat"))));
        }
        if percent > MOST_EXTRA {
            return Err(Rejection::Refused(Refusal(name!("bad-timer"))));
        }
        let has = self.state.extra_time.get(&seat).copied().unwrap_or(0);
        if has != percent {
            self.emit(Event::ExtraTimeSet { seat, percent })?;
        }
        Ok(())
    }

    /// If the Narrator asked to go on by hand from here, ends the deadline and says that time is
    /// up.
    pub(super) fn waits(&mut self, phase: &PhaseId, deadline: &DeadlineId) -> Result<bool, Fault> {
        let waits = self.state.timings.get(phase);
        if waits.is_none_or(|t| t.then != TimeUp::Wait) {
            return Ok(false);
        }
        let timed = self.game.adjusting.phases.get(phase);
        let owner: Option<ModuleId> = match self.state.deadlines.get(deadline) {
            Some(set) if !set.paused => Some(set.module.clone()),
            _ => None,
        };
        // Only the phase's own timer waits, not another one running beside it.
        let Some(module) = owner.filter(|m| timed.is_some_and(|t| t.module == *m)) else {
            return Ok(false);
        };
        self.emit(Event::Deadline {
            module,
            deadline: deadline.clone(),
            change: DeadlineChange::RanOut,
        })?;
        Ok(true)
    }
}
