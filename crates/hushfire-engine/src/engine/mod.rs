//! Running a game: turning inputs into outcomes, replaying logs and checking them.
//!
//! - [`Game`] holds the phase plan and modules, and decides the outcome of one input. It's a pure
//!   function of the state, the input and the seed.
//! - [`Authority`] is what the server, or the Narrator's device, runs: it holds the seed, accepts
//!   inputs and appends batches to the log.
//! - [`replay`] rebuilds state by applying a log's outcomes, without running any rules.
//! - [`rerun`] re-runs a log's inputs and checks they give the recorded outcomes.

use std::collections::BTreeMap;
use std::fmt;

use thiserror::Error;

use crate::deadline::DeadlineChange;
use crate::deciding::Decision;
use crate::event::{Event, PhaseEntry, PlayerEvent};
use crate::id::{
    AuthorityEpoch, BatchIndex, DeadlineId, EngineVersion, ModuleId, Name, PackFingerprint,
    PhaseId, SeatId,
};
use crate::input::{Actor, Edit, Input};
use crate::language::events::{self, ABILITIES};
use crate::layers::{Chooser, Look, Subject};
use crate::log::{Batch, GameLog, LogError};
use crate::module::{EventDecl, Heard, Module, ModuleContext, Refusal};
use crate::name;
use crate::plan::{PhasePlan, PlanError, Transition, Trigger};
use crate::projection::{Projection, project};
use crate::rng::{DetRng, Seed};
use crate::screen::build::AnswerError;
use crate::screen::message::PromptAnswer;
use crate::screen::view::{Line, View};
use crate::state::{ApplyError, GameState, PhaseStatus};
use crate::value::Value;
use crate::visibility::Viewer;

mod correct;
mod deciding;
mod replay;
mod timing;

pub(crate) use replay::apply_outcomes;
pub use replay::{replay, rerun};

/// The most phase changes one input can cause. Past this, the chain is stopped and logged
/// ([ADR 0007](../../../../docs/adr/0007-ability-language.md)).
pub const MAX_TRANSITIONS_PER_INPUT: usize = 32;

/// Why a game couldn't be set up.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GameError {
    /// The phase plan has problems.
    #[error("the phase plan has {} problem(s)", .0.len())]
    Plan(Vec<PlanError>),
    /// Two modules share an identifier.
    #[error("module {0} is given more than once")]
    DuplicateModule(ModuleId),
}

/// A module broke the rules of the module interface. This is a bug in the module, not something
/// a player did, so clients show a generic error rather than these details.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Fault {
    /// A module published an event in another module's name.
    #[error("{module} published an event as {claimed}")]
    ForeignEvent {
        /// The module that published it.
        module: ModuleId,
        /// The module it claimed to be.
        claimed: ModuleId,
    },
    /// A module published an event it didn't declare.
    #[error("{module} published undeclared event {name}")]
    UndeclaredEvent {
        /// The module.
        module: ModuleId,
        /// The event.
        name: Name,
    },
    /// A module published an event with a visibility other than the one it declared.
    #[error("{module} published {name} with the wrong visibility")]
    WrongVisibility {
        /// The module.
        module: ModuleId,
        /// The event.
        name: Name,
    },
    /// A module published an event only the engine may produce, such as a phase change.
    #[error("{0} published an event only the engine may produce")]
    EngineOnlyEvent(ModuleId),
    /// An event didn't fit the state.
    #[error(transparent)]
    Apply(#[from] ApplyError),
    /// A resume exit was taken with nothing to resume.
    #[error("nothing to resume")]
    NothingToResume,
}

/// Why an input was rejected. Nothing is logged for a rejected input.
///
/// Every reason is one the sender could already know, so it's safe to show them.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Rejection {
    /// The game hasn't started.
    #[error("the game hasn't started")]
    NotStarted,
    /// The game has already started.
    #[error("the game has already started")]
    AlreadyStarted,
    /// The game has ended.
    #[error("the game has ended")]
    Ended,
    /// The module isn't running in the current phase.
    #[error("{0} isn't running now")]
    ModuleNotRunning(ModuleId),
    /// The sender isn't allowed to do this.
    #[error("not allowed")]
    NotAllowed,
    /// The current phase has no exit for this.
    #[error("the current phase can't end that way")]
    NoSuchExit,
    /// A timer fired for a deadline that isn't running: the phase has no exit on it, and no
    /// running module has it set and unpaused. Deadlines are public, so this says nothing hidden.
    #[error("no such deadline is running")]
    NoSuchDeadline,
    /// The module refused the command.
    #[error("refused: {}", .0.0)]
    Refused(Refusal),
    /// The log refused the batch.
    #[error(transparent)]
    Log(#[from] LogError),
    /// The game is paused.
    #[error("the game is paused")]
    Paused,
    /// The game isn't paused.
    #[error("the game isn't paused")]
    NotPaused,
    /// A correction would undo a death or the end of the game, and hasn't been confirmed.
    #[error("that undoes something hard to undo, and needs confirming")]
    NeedsConfirmation,
    /// A module broke the interface. See [`Fault`].
    #[error("internal error")]
    Fault(Fault),
}

impl Rejection {
    /// The reason as a name a screen words, with the message `refused-<reason>`.
    #[must_use]
    pub fn reason(&self) -> Name {
        match self {
            Self::NotStarted => name!("not-started"),
            Self::AlreadyStarted => name!("already-started"),
            Self::Ended => name!("game-over"),
            Self::ModuleNotRunning(_) | Self::NoSuchExit | Self::NoSuchDeadline => {
                name!("not-now")
            }
            Self::NotAllowed => name!("not-allowed"),
            Self::Paused => name!("paused"),
            Self::NotPaused => name!("not-now"),
            Self::NeedsConfirmation => name!("needs-confirmation"),
            Self::Refused(refusal) => refusal.0.clone(),
            Self::Log(_) | Self::Fault(_) => name!("internal-error"),
        }
    }
}

impl From<Fault> for Rejection {
    fn from(fault: Fault) -> Self {
        Self::Fault(fault)
    }
}

/// A game definition ready to run: a checked phase plan and its modules.
pub struct Game {
    plan: PhasePlan,
    modules: BTreeMap<ModuleId, Box<dyn Module>>,
    declared: BTreeMap<ModuleId, Vec<EventDecl>>,
    seat_count: u16,
    adjusting: timing::Adjusting,
    decisions: Vec<Decision>,
    hosted: bool,
}

impl fmt::Debug for Game {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Game")
            .field("plan", &self.plan)
            .field("modules", &self.modules.keys().collect::<Vec<_>>())
            .field("seat_count", &self.seat_count)
            .finish_non_exhaustive()
    }
}

impl Game {
    /// Sets up a game, checking the plan against the modules.
    ///
    /// # Errors
    ///
    /// Returns a [`GameError`] if modules share an identifier or the plan fails its checks.
    pub fn new(
        plan: PhasePlan,
        modules: Vec<Box<dyn Module>>,
        seat_count: u16,
    ) -> Result<Self, GameError> {
        let mut by_id = BTreeMap::new();
        let mut declared = BTreeMap::new();
        let mut spoken = None;
        for module in modules {
            let id = module.id();
            declared.insert(id.clone(), module.events());
            spoken = spoken.or_else(|| module.abilities().map(events::declared));
            if by_id.insert(id.clone(), module).is_some() {
                return Err(GameError::DuplicateModule(id));
            }
        }
        // Exits can wait on what the abilities raise, which modules running them publish.
        let mut heard = declared.clone();
        heard.extend(spoken.map(|events| (ABILITIES, events)));
        plan.check(&heard).map_err(GameError::Plan)?;
        Ok(Self {
            plan,
            modules: by_id,
            declared,
            seat_count,
            adjusting: timing::Adjusting::default(),
            decisions: Vec::new(),
            hosted: false,
        })
    }

    /// Says that a host looks after the game, with no Narrator, so that [views](Self::view) say what the host can do.
    #[must_use]
    pub fn with_host(mut self) -> Self {
        self.hosted = true;
        self
    }

    /// Whether a host looks after the game, with no Narrator.
    pub(crate) fn hosted(&self) -> bool {
        self.hosted
    }

    /// The number of seats.
    #[must_use]
    pub fn seat_count(&self) -> u16 {
        self.seat_count
    }

    /// The phase plan.
    #[must_use]
    pub fn plan(&self) -> &PhasePlan {
        &self.plan
    }

    /// The modules, by identifier.
    pub(crate) fn modules(&self) -> &BTreeMap<ModuleId, Box<dyn Module>> {
        &self.modules
    }

    /// Works out the outcome of `input`, as the batch at `at`, given the state before it and
    /// [everything that led there](GameLog::history).
    ///
    /// This is the engine's one rule-running function. It's pure: the same arguments always give
    /// the same events.
    ///
    /// # Errors
    ///
    /// Returns a [`Rejection`] if the input isn't allowed now.
    pub fn decide(
        &self,
        state: &GameState,
        history: &[Event],
        at: BatchIndex,
        input: &Input,
        seed: &Seed,
    ) -> Result<Vec<Event>, Rejection> {
        self.decide_with_state(state, history, at, input, seed)
            .map(|(events, _)| events)
    }

    /// [`Game::decide`], also returning the state after the outcome.
    fn decide_with_state(
        &self,
        state: &GameState,
        history: &[Event],
        at: BatchIndex,
        input: &Input,
        seed: &Seed,
    ) -> Result<(Vec<Event>, GameState), Rejection> {
        let mut run = Run {
            game: self,
            state: state.clone(),
            history: history.to_vec(),
            events: Vec::new(),
            at,
            rng: DetRng::for_batch(seed, at),
            transitions: 0,
        };
        run.input(input)?;
        Ok((run.events, run.state))
    }
}

/// The working state while one input's outcome is decided.
struct Run<'g> {
    game: &'g Game,
    state: GameState,
    /// The events before this input, then this input's.
    history: Vec<Event>,
    events: Vec<Event>,
    at: BatchIndex,
    rng: DetRng,
    transitions: usize,
}

impl Run<'_> {
    fn input(&mut self, input: &Input) -> Result<(), Rejection> {
        let phase = match (&self.state.phase, input) {
            (_, Input::Rewind { by, to }) => {
                if matches!(by, Actor::Seat(_) | Actor::Host) {
                    return Err(Rejection::NotAllowed);
                }
                return self.emit(Event::Rewound { to: *to }).map_err(Into::into);
            }
            (PhaseStatus::NotStarted, Input::Start) => {
                let game = self.game;
                return self.enter(&game.plan.start, PhaseEntry::Next);
            }
            (PhaseStatus::NotStarted, _) => return Err(Rejection::NotStarted),
            (_, Input::Reveal { by }) => return self.reveal(by),
            (PhaseStatus::Ended, _) => return Err(Rejection::Ended),
            (PhaseStatus::In { .. }, Input::Start) => return Err(Rejection::AlreadyStarted),
            (PhaseStatus::In { phase, .. }, _) => phase.clone(),
        };
        if self.paused_by(input)? {
            return Ok(());
        }
        let plan_phase = self.game.plan.phase(&phase).ok_or(Rejection::NoSuchExit)?;

        let transition = match input {
            Input::Command(command) => {
                if let Actor::Seat(seat) = command.actor
                    && !self.state.has_seat(seat)
                {
                    return Err(Rejection::NotAllowed);
                }
                let used = plan_phase
                    .modules
                    .iter()
                    .find(|m| m.module == command.module)
                    .ok_or_else(|| Rejection::ModuleNotRunning(command.module.clone()))?;
                let module = self
                    .game
                    .modules
                    .get(&command.module)
                    .ok_or_else(|| Rejection::ModuleNotRunning(command.module.clone()))?;
                let settings = self.game.settings_now(&self.state, &phase, used);
                let ctx = ModuleContext {
                    state: &self.state,
                    phase: &phase,
                    settings: &settings,
                    history: &self.history,
                    at: self.at,
                };
                let events = module
                    .handle(&ctx, command, &mut self.rng)
                    .map_err(Rejection::Refused)?;
                let heard = events.clone();
                match self.module_events(module.as_ref(), &phase, events)? {
                    Some(t) => Some(t),
                    None => self.hear(&phase, Some(&command.module), heard)?,
                }
            }
            Input::Advance { by } => {
                if !matches!(by, Actor::Facilitator | Actor::Host) {
                    return Err(Rejection::NotAllowed);
                }
                let exit = plan_phase.exits.iter().find(|e| e.when == Trigger::Advance);
                Some(exit.ok_or(Rejection::NoSuchExit)?.to.clone())
            }
            Input::TimerFired { deadline } if self.waits(&phase, deadline)? => None,
            Input::TimerFired { deadline } => {
                let exit = plan_phase
                    .exits
                    .iter()
                    .find(|e| matches!(&e.when, Trigger::Deadline(d) if d == deadline));
                match exit {
                    Some(exit) => Some(exit.to.clone()),
                    None => self.deadline_fired(&phase, deadline)?,
                }
            }
            Input::Edit {
                by,
                edit: edit @ (Edit::Timers(_) | Edit::ExtraTime { .. } | Edit::Deciders(_)),
                ..
            } => {
                self.edit_settings(by, edit)?;
                None
            }
            Input::Edit { by, edit, .. } => {
                let event = self.edit(by, edit)?;
                self.emit(event.clone())?;
                self.hear(&phase, None, vec![event])?
            }
            Input::Start
            | Input::Rewind { .. }
            | Input::Pause { .. }
            | Input::Resume { .. }
            | Input::Reveal { .. } => None,
        };
        match transition {
            Some(t) => self.take(t),
            None => Ok(()),
        }
    }

    /// Shows everyone how the finished game went, once.
    fn reveal(&mut self, by: &Actor) -> Result<(), Rejection> {
        // Nothing hidden is shown while there's still a game to play.
        if self.state.phase != PhaseStatus::Ended {
            return Err(Rejection::NoSuchExit);
        }
        if self.state.revealed {
            return Err(Rejection::Ended);
        }
        if matches!(by, Actor::Seat(_) | Actor::Host) {
            return Err(Rejection::NotAllowed);
        }
        Ok(self.emit(Event::Revealed)?)
    }

    /// Pauses or resumes the game if `input` asks for that, and says whether it did. While the game is paused,
    /// anything but a correction is refused.
    fn paused_by(&mut self, input: &Input) -> Result<bool, Rejection> {
        let paused = self.state.paused.is_some();
        let event = match input {
            Input::Pause { by } | Input::Resume { by } if matches!(by, Actor::Seat(_)) => {
                return Err(Rejection::NotAllowed);
            }
            Input::Pause { .. } if paused => return Err(Rejection::Paused),
            Input::Pause {
                by: Actor::Policy(why),
            } => Event::Paused { why: why.clone() },
            Input::Pause { .. } => Event::Paused {
                why: name!("asked"),
            },
            Input::Resume { .. } if !paused => return Err(Rejection::NotPaused),
            Input::Resume { .. } => Event::Resumed,
            Input::Command(_) | Input::Advance { .. } | Input::TimerFired { .. } if paused => {
                return Err(Rejection::Paused);
            }
            Input::Command(_)
            | Input::Advance { .. }
            | Input::TimerFired { .. }
            | Input::Edit { .. }
            | Input::Rewind { .. }
            | Input::Start
            | Input::Reveal { .. } => return Ok(false),
        };
        self.emit(event)?;
        Ok(true)
    }

    /// Ends a module's deadline whose timer fired, and tells the module.
    fn deadline_fired(
        &mut self,
        phase: &PhaseId,
        deadline: &DeadlineId,
    ) -> Result<Option<Transition>, Rejection> {
        let owner = match self.state.deadlines.get(deadline) {
            Some(set) if !set.paused => set.module.clone(),
            _ => return Err(Rejection::NoSuchDeadline),
        };
        let game = self.game;
        let used = game
            .plan
            .phase(phase)
            .and_then(|p| p.modules.iter().find(|m| m.module == owner));
        let (Some(used), Some(module)) = (used, game.modules.get(&owner)) else {
            return Err(Rejection::NoSuchDeadline);
        };
        self.emit(Event::Deadline {
            module: owner.clone(),
            deadline: deadline.clone(),
            change: DeadlineChange::Ended,
        })?;
        let settings = game.settings_now(&self.state, phase, used);
        let ctx = ModuleContext {
            state: &self.state,
            phase,
            settings: &settings,
            history: &self.history,
            at: self.at,
        };
        let events = module.on_deadline(&ctx, deadline, &mut self.rng);
        let heard = events.clone();
        match self.module_events(module.as_ref(), phase, events)? {
            Some(t) => Ok(Some(t)),
            None => Ok(self.hear(phase, Some(&owner), heard)?),
        }
    }

    /// Passes events that `from` (a module, or the Narrator if `None`) committed to the phase's
    /// other modules, and what they return to the rest in turn, for as many rounds as the phase
    /// has modules. Stops at the first transition one of them sets off
    /// ([ADR 0042](../../../../docs/adr/0042-modules-hear-each-other.md)).
    fn hear(
        &mut self,
        phase: &PhaseId,
        from: Option<&ModuleId>,
        events: Vec<Event>,
    ) -> Result<Option<Transition>, Fault> {
        let game = self.game;
        let uses = game
            .plan
            .phase(phase)
            .map_or(&[][..], |p| p.modules.as_slice());
        let answering = uses
            .iter()
            .find(|u| {
                game.modules
                    .get(&u.module)
                    .is_some_and(|m| m.abilities().is_some())
            })
            .map(|u| u.module.clone());
        let mut round = vec![(from.cloned(), events)];
        for _ in 0..uses.len() {
            let mut next = Vec::new();
            for (from, events) in &round {
                if events.is_empty() {
                    continue;
                }
                for used in uses {
                    if from.as_ref() == Some(&used.module) {
                        continue;
                    }
                    let Some(module) = game.modules.get(&used.module) else {
                        continue;
                    };
                    let heard = match from {
                        Some(module) => Heard::Module(module.clone()),
                        None => Heard::Narrator {
                            answers: answering.as_ref() == Some(&used.module),
                        },
                    };
                    let settings = game.settings_now(&self.state, phase, used);
                    let ctx = ModuleContext {
                        state: &self.state,
                        phase,
                        settings: &settings,
                        history: &self.history,
                        at: self.at,
                    };
                    let said = module.on_heard(&ctx, &heard, events, &mut self.rng);
                    if said.is_empty() {
                        continue;
                    }
                    let kept = said.clone();
                    if let Some(t) = self.module_events(module.as_ref(), phase, said)? {
                        return Ok(Some(t));
                    }
                    next.push((Some(used.module.clone()), kept));
                }
            }
            if next.is_empty() {
                break;
            }
            round = next;
        }
        Ok(None)
    }

    /// The event a Narrator's correction becomes. A host can only take out a seat, which needs no
    /// hidden information ([engine section 2](../../../../docs/design/engine.md#2-who-runs-the-game)).
    fn edit(&self, by: &Actor, edit: &Edit) -> Result<Event, Rejection> {
        let allowed = match by {
            Actor::Facilitator => true,
            Actor::Host => matches!(edit, Edit::Leave { .. }),
            Actor::Seat(_) | Actor::Policy(_) => false,
        };
        if !allowed {
            return Err(Rejection::NotAllowed);
        }
        let known = |subject: &Subject| match subject {
            Subject::Game => true,
            Subject::Seat(seat) => self.state.has_seat(*seat),
        };
        let at_table = |seat: &Option<SeatId>| seat.is_none_or(|s| self.state.has_seat(s));
        let seats_exist = match edit {
            Edit::Truth { subject, .. } => known(subject),
            Edit::Appearance { seat, .. } | Edit::Leave { seat } => self.state.has_seat(*seat),
            Edit::Tell { seat, about, .. } => self.state.has_seat(*seat) && known(about),
            Edit::Announce { about, .. } => known(about),
            Edit::Join { after } => at_table(after),
            Edit::Timers(_) | Edit::Deciders(_) | Edit::ExtraTime { .. } => {
                return Err(Rejection::NotAllowed);
            }
            Edit::Move { seat, after } => {
                self.state.has_seat(*seat) && at_table(after) && *after != Some(*seat)
            }
        };
        if !seats_exist {
            return Err(Rejection::Refused(Refusal(name!("bad-seat"))));
        }
        Ok(match edit.clone() {
            Edit::Truth {
                subject,
                fact,
                value,
            } => Event::TruthSet {
                subject,
                fact,
                value,
            },
            Edit::Appearance {
                seat,
                fact,
                appears_as,
            } => Event::AppearanceSet {
                seat,
                fact,
                appears_as,
            },
            Edit::Tell {
                seat,
                about,
                fact,
                value,
            } => Event::Told {
                look: Look {
                    truth: self
                        .state
                        .truth
                        .get(about, &fact)
                        .cloned()
                        .unwrap_or(Value::Unit),
                    shown: value,
                    chosen_by: Chooser::Facilitator,
                },
                seat,
                about,
                fact,
            },
            Edit::Announce { about, fact, value } => Event::Announced { about, fact, value },
            Edit::Join { after } => Event::SeatJoined {
                seat: self.state.next_seat(),
                after,
            },
            Edit::Leave { seat } => Event::SeatLeft { seat },
            // `edit_settings` takes these.
            Edit::Timers(_) | Edit::ExtraTime { .. } | Edit::Deciders(_) => {
                return Err(Rejection::NotAllowed);
            }
            Edit::Move { seat, after } => Event::SeatMoved { seat, after },
        })
    }

    fn emit(&mut self, event: Event) -> Result<(), Fault> {
        self.state.apply(&event, self.at)?;
        self.history.push(event.clone());
        self.events.push(event);
        Ok(())
    }

    /// Checks and applies a module's events, and returns the exit the first matching one takes.
    fn module_events(
        &mut self,
        module: &dyn Module,
        phase: &PhaseId,
        events: Vec<Event>,
    ) -> Result<Option<Transition>, Fault> {
        let id = module.id();
        let exits = self
            .game
            .plan
            .phase(phase)
            .map_or(&[][..], |p| p.exits.as_slice());
        let mut transition = None;
        for event in events {
            match &event {
                Event::Module {
                    module: claimed,
                    name,
                    visibility,
                    ..
                } => {
                    let language = module.abilities().filter(|_| *claimed == ABILITIES);
                    if claimed != &id && language.is_none() {
                        return Err(Fault::ForeignEvent {
                            module: id,
                            claimed: claimed.clone(),
                        });
                    }
                    let spoken = language.map(events::declared);
                    let decl = spoken
                        .as_ref()
                        .or_else(|| self.game.declared.get(&id))
                        .and_then(|d| d.iter().find(|d| &d.name == name))
                        .ok_or_else(|| Fault::UndeclaredEvent {
                            module: id.clone(),
                            name: name.clone(),
                        })?;
                    if decl.visibility != visibility.class() {
                        return Err(Fault::WrongVisibility {
                            module: id,
                            name: name.clone(),
                        });
                    }
                    if transition.is_none() {
                        transition = exits
                            .iter()
                            .find(|e| {
                                matches!(&e.when, Trigger::Event { module, name: n }
                                    if module == claimed && n == name)
                            })
                            .map(|e| e.to.clone());
                    }
                }
                Event::Deadline {
                    module: claimed, ..
                } => {
                    if claimed != &id {
                        return Err(Fault::ForeignEvent {
                            module: id,
                            claimed: claimed.clone(),
                        });
                    }
                }
                Event::TruthSet { .. }
                | Event::AppearanceSet { .. }
                | Event::Told { .. }
                | Event::Announced { .. } => {}
                // Who sits at the table is the Narrator's to change, by an edit, and pausing is an input.
                Event::PhaseEntered { .. }
                | Event::GameEnded
                | Event::Revealed
                | Event::Paused { .. }
                | Event::Resumed
                | Event::Rewound { .. }
                | Event::TimingSet { .. }
                | Event::ExtraTimeSet { .. }
                | Event::DeciderSet { .. }
                | Event::ChainStopped
                | Event::SeatJoined { .. }
                | Event::SeatLeft { .. }
                | Event::SeatMoved { .. } => return Err(Fault::EngineOnlyEvent(id)),
            }
            self.emit(event)?;
        }
        Ok(transition)
    }

    /// Takes a transition and any further transitions it sets off, up to the chain limit.
    fn take(&mut self, transition: Transition) -> Result<(), Rejection> {
        match transition {
            Transition::To(phase) => self.enter(&phase, PhaseEntry::Next),
            Transition::Interrupt(phase) => self.enter(&phase, PhaseEntry::Interrupt),
            Transition::Resume => {
                let resumed = match &self.state.phase {
                    PhaseStatus::In { interrupted, .. } => interrupted.last().cloned(),
                    PhaseStatus::NotStarted | PhaseStatus::Ended => None,
                };
                self.enter(&resumed.ok_or(Fault::NothingToResume)?, PhaseEntry::Resume)
            }
            Transition::End => self.emit(Event::GameEnded).map_err(Into::into),
        }
    }

    /// Enters a phase and runs its modules' entry steps.
    fn enter(&mut self, phase: &PhaseId, entry: PhaseEntry) -> Result<(), Rejection> {
        self.transitions += 1;
        if self.transitions > MAX_TRANSITIONS_PER_INPUT {
            // What already happened stands; the Narrator, if any, decides what comes next.
            return self.emit(Event::ChainStopped).map_err(Into::into);
        }
        self.emit(Event::PhaseEntered {
            phase: phase.clone(),
            entry,
        })?;
        // A resumed phase carries on where it was; its entry steps already ran.
        if entry == PhaseEntry::Resume {
            return Ok(());
        }
        let game = self.game;
        let uses = game
            .plan
            .phase(phase)
            .map_or(&[][..], |p| p.modules.as_slice());
        for used in uses {
            let Some(module) = game.modules.get(&used.module) else {
                continue;
            };
            let settings = game.settings_now(&self.state, phase, used);
            let ctx = ModuleContext {
                state: &self.state,
                phase,
                settings: &settings,
                history: &self.history,
                at: self.at,
            };
            let events = module.on_enter(&ctx, &mut self.rng);
            if let Some(next) = self.module_events(module.as_ref(), phase, events)? {
                return self.take(next);
            }
        }
        Ok(())
    }
}

/// Why a log couldn't be replayed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("batch {at:?} doesn't apply: {error}")]
pub struct ReplayError {
    /// The batch that failed.
    pub at: BatchIndex,
    /// Why.
    pub error: ApplyError,
}

/// How a re-run went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RerunReport {
    /// Batches re-run and found to match.
    pub checked: usize,
    /// Batches produced by another engine version, which this engine can't vouch for.
    pub skipped: usize,
}

/// How a re-run disagreed with the log.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Divergence {
    /// Re-running the input gave different outcomes.
    #[error("batch {at:?} re-ran to different outcomes")]
    Outcomes {
        /// The batch.
        at: BatchIndex,
        /// What the log recorded.
        recorded: Vec<Event>,
        /// What the re-run produced.
        rerun: Vec<Event>,
    },
    /// Re-running the input was rejected.
    #[error("batch {at:?} was rejected on re-run: {rejection}")]
    Rejected {
        /// The batch.
        at: BatchIndex,
        /// Why.
        rejection: Rejection,
    },
    /// The log's own outcomes don't apply.
    #[error(transparent)]
    Replay(#[from] ReplayError),
}

/// The authority for one game: the server online, or the Narrator's device in person
/// ([ADR 0012](../../../../docs/adr/0012-game-authority.md)).
///
/// It alone holds the seed, accepts inputs, and appends to the log.
#[derive(Debug)]
pub struct Authority<'g> {
    game: &'g Game,
    seed: Seed,
    epoch: AuthorityEpoch,
    log: GameLog,
    state: GameState,
}

impl<'g> Authority<'g> {
    /// An authority for a new game.
    #[must_use]
    pub fn new(
        game: &'g Game,
        seed: Seed,
        epoch: AuthorityEpoch,
        pack: Option<PackFingerprint>,
    ) -> Self {
        Self {
            game,
            seed,
            epoch,
            log: GameLog::new(game.seat_count, pack),
            state: GameState::new(game.seat_count),
        }
    }

    /// Takes over an existing game from its log, for example after a restart or a handover.
    ///
    /// # Errors
    ///
    /// Returns a [`ReplayError`] if the log doesn't replay.
    pub fn resume(
        game: &'g Game,
        seed: Seed,
        epoch: AuthorityEpoch,
        log: GameLog,
    ) -> Result<Self, ReplayError> {
        let state = replay(&log)?;
        Ok(Self {
            game,
            seed,
            epoch,
            log,
            state,
        })
    }

    /// Accepts an input, works out its outcome and appends the batch to the log.
    ///
    /// # Errors
    ///
    /// Returns a [`Rejection`] if the input isn't allowed now. Nothing is logged.
    pub fn submit(&mut self, input: Input) -> Result<&Batch, Rejection> {
        let at = self.log.next_index();
        if let Input::Rewind { to, .. } = input
            && !self.log.can_rewind_to(to)
        {
            return Err(LogError::BadRewind(to).into());
        }
        let (outcomes, mut next) = self.game.decide_with_state(
            &self.state,
            &self.log.history(),
            at,
            &input,
            &self.seed,
        )?;
        let batch = Batch {
            index: at,
            authority: self.epoch,
            engine: EngineVersion::current(),
            input,
            outcomes,
        };
        if matches!(batch.input, Input::Rewind { .. }) {
            // The game now stands as its effective history says, without the replaced batches.
            // Rewinds are rare, so check the replay on a copy before committing to it.
            let mut log = self.log.clone();
            log.push(batch)?;
            next = replay(&log).map_err(|e| Fault::Apply(e.error))?;
            self.log = log;
        } else {
            // `push` leaves the log unchanged if it fails.
            self.log.push(batch)?;
        }
        self.state = next;
        self.log.batches().last().ok_or(Rejection::NoSuchExit)
    }

    /// The log so far.
    #[must_use]
    pub fn log(&self) -> &GameLog {
        &self.log
    }

    /// The whole state, for truth viewers.
    #[must_use]
    pub fn state(&self) -> &GameState {
        &self.state
    }

    /// What `viewer` may see.
    #[must_use]
    pub fn project(&self, viewer: Viewer) -> Projection {
        project(&self.log, &self.state, viewer)
    }

    /// What `viewer`'s screen draws.
    #[must_use]
    pub fn view(&self, viewer: Viewer) -> View {
        self.game.view(&self.log, &self.state, viewer)
    }

    /// The whole story log as `viewer` sees it, oldest first.
    #[must_use]
    pub fn story(&self, viewer: Viewer) -> Vec<Line> {
        self.game.story(&self.log, &self.state, viewer)
    }

    /// Takes an answer to a prompt, turns it into the input it stands for and submits that. See
    /// [`Game::respond`] for who may answer what.
    ///
    /// # Errors
    ///
    /// Returns an [`AnswerError`] if the prompt isn't open, doesn't offer the answer, or the
    /// engine refuses what it does. Nothing is logged.
    pub fn answer(&mut self, by: Viewer, given: &PromptAnswer) -> Result<&Batch, AnswerError> {
        let input = self.game.respond(&self.log, &self.state, by, given)?;
        Ok(self.submit(input)?)
    }

    /// Whether [`answer`](Self::answer) would accept an answer. Nothing is logged.
    #[cfg(feature = "toy")]
    pub(crate) fn try_answer(&self, by: Viewer, given: &PromptAnswer) -> Result<(), AnswerError> {
        self.would_take(&self.game.respond(&self.log, &self.state, by, given)?)
    }

    /// Whether the host's answer would be accepted. Nothing is logged.
    #[cfg(feature = "toy")]
    pub(crate) fn try_host(&self, given: &PromptAnswer) -> Result<(), AnswerError> {
        self.would_take(&self.game.respond_as_host(&self.log, &self.state, given)?)
    }

    #[cfg(feature = "toy")]
    fn would_take(&self, input: &Input) -> Result<(), AnswerError> {
        let at = self.log.next_index();
        self.game
            .decide_with_state(&self.state, &self.log.history(), at, input, &self.seed)?;
        Ok(())
    }

    /// The seed, once the game has ended and it can be published. `None` while the game runs.
    #[must_use]
    pub fn seed_after_end(&self) -> Option<&Seed> {
        (self.state.phase == PhaseStatus::Ended).then_some(&self.seed)
    }
}

/// A correction ([engine section 6](../../../../docs/design/engine.md#6-correcting-mistakes)): go
/// back to the batch where the mistake happened, enter the right inputs in its place, and play
/// again every later input that still fits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Correction {
    /// Who corrects. The Narrator, or a policy acting for a moderator in a game without one.
    pub by: Actor,
    /// The first batch to replace.
    pub to: BatchIndex,
    /// The inputs entered in its place. None simply undoes it.
    pub inputs: Vec<Input>,
    /// Whether the Narrator has confirmed undoing something hard to undo
    /// ([`Authority::hard_to_undo`]).
    pub confirmed: bool,
}

/// Something a correction would undo that's hard to undo at a table, so it's confirmed first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HardToUndo {
    /// A player died.
    Death(SeatId),
    /// The game ended.
    End,
}

/// What a correction changed. It's for the Narrator alone: it holds every player's private events,
/// so it's never sent to a player as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Corrected {
    /// Later inputs that no longer fit, left out, in order.
    pub left_out: Vec<Input>,
    /// For each player, and the public, whose view changed: what they were told that no longer
    /// stands, and what they're told now. Nothing a player already saw changes quietly: the
    /// Narrator decides what to say at the table.
    pub told: BTreeMap<Viewer, Told>,
}

/// What one viewer was told that's now different.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Told {
    /// Events they saw that are no longer part of the game.
    pub withdrawn: Vec<PlayerEvent>,
    /// Events they see now that they didn't before.
    pub added: Vec<PlayerEvent>,
}
