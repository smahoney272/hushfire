//! The day clock: counts days and runs a phase's deadline.
//!
//! The engine never reads a clock ([engine section 5](../../../../docs/design/engine.md#5-time)).
//! Instead, deadlines are events ([ADR 0030](../../../../docs/adr/0030-module-timers.md)): when
//! its phase starts the clock sets the deadline with its length, and the authority starts a real
//! timer and sends [`Input::TimerFired`] when it runs out. The phase plan's exit on that deadline
//! ends the phase. Pausing, resuming, extending and restarting are events too, so replays never
//! depend on the clock.
//!
//! # Settings
//!
//! - `deadline` (a name): the deadline the plan's exit waits for. No deadline by default.
//! - `seconds` (1 to 2,592,000, which is 30 days): its length. Each of `deadline` and `seconds`
//!   needs the other.
//! - `counts-day` (true or false, default true): whether entering the phase starts a new day.
//!
//! # Commands
//!
//! The Narrator or a host may send `pause`, `resume`, `restart` and `extend` (with a number of
//! seconds). A host may, because a deadline is public and needs no hidden information.

use std::collections::BTreeMap;

use hushfire_engine::deadline::DeadlineChange;
use hushfire_engine::event::{Event, PlayerEvent};
use hushfire_engine::id::{DeadlineId, Fact, ModuleId, Name, PhaseId};
use hushfire_engine::input::{Actor, Command, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{EventDecl, Module, ModuleContext, Refusal};
use hushfire_engine::name;
use hushfire_engine::projection::PublicView;
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{NarratorParts, TableParts, of_module};
use hushfire_engine::screen::prompt::{Args, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use super::game_fact;
pub use super::settings::MAX_SECONDS;
use super::settings::{Fields, SECONDS, SettingsError};

/// The day clock's identifier.
pub const DAY_CLOCK: ModuleId = ModuleId(name!("day-clock"));

/// The day number, from 1. A game fact.
pub const DAY_NUMBER: Fact = Fact(name!("day-number"));

/// A new day started. Public. Data: `{day}`.
pub const DAY_STARTED: Name = name!("day-started");

/// How many seconds the Narrator's extend button adds.
const EXTEND_BY: i64 = 60;

const DEADLINE: Name = name!("deadline");
const COUNTS_DAY: Name = name!("counts-day");
const DAY: Name = name!("day");

/// The day clock's settings in one phase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockSettings {
    /// The phase's deadline and its length in seconds, if it has one.
    pub deadline: Option<(DeadlineId, u32)>,
    /// Whether entering the phase starts a new day.
    pub counts_day: bool,
}

impl ClockSettings {
    /// Reads the settings from a phase plan.
    ///
    /// # Errors
    ///
    /// Returns a [`SettingsError`] if a setting is unknown or wrong, or only one of `deadline`
    /// and `seconds` is given.
    pub fn parse(settings: &Value) -> Result<Self, SettingsError> {
        let fields = Fields::new(settings, &[DEADLINE, SECONDS, COUNTS_DAY])?;
        let deadline = fields.name(&DEADLINE)?.map(DeadlineId);
        let seconds = fields.seconds()?;
        // Written as nothing, it's turned off. Left out, it's forgotten.
        let off = settings.get(&SECONDS) == Some(&Value::Unit);
        let deadline = match (deadline, seconds) {
            (Some(d), Some(s)) => Some((d, s)),
            (Some(_), None) if off => None,
            (None, None) => None,
            (Some(_), None) => return Err(SettingsError::Needs(DEADLINE, SECONDS)),
            (None, Some(_)) => return Err(SettingsError::Needs(SECONDS, DEADLINE)),
        };
        Ok(Self {
            deadline,
            counts_day: fields.flag(&COUNTS_DAY, true)?,
        })
    }
}

/// The current day number, or 0 before the first day.
#[must_use]
pub fn day_number(state: &GameState) -> u32 {
    game_fact(state, &DAY_NUMBER)
        .as_int()
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(0)
}

/// An input in which `by` sends the day clock `action` (`pause`, `resume` or `restart`).
#[must_use]
pub fn command(by: Actor, action: Name) -> Input {
    Input::Command(Command {
        actor: by,
        module: DAY_CLOCK,
        action,
        args: Value::Unit,
    })
}

/// An input in which `by` extends the deadline by `seconds`.
#[must_use]
pub fn extend(by: Actor, seconds: u32) -> Input {
    Input::Command(Command {
        actor: by,
        module: DAY_CLOCK,
        action: name!("extend"),
        args: Value::Int(i64::from(seconds)),
    })
}

/// Counts days and runs the phase's deadline. See the [module docs](self).
#[derive(Debug, Clone, Copy, Default)]
pub struct DayClock;

impl Module for DayClock {
    fn id(&self) -> ModuleId {
        DAY_CLOCK
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![EventDecl::new(DAY_STARTED, VisibilityClass::Public)]
    }

    fn check_settings(&self, _: &PhaseId, settings: &Value) -> Result<(), String> {
        ClockSettings::parse(settings)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, _rng: &mut DetRng) -> Vec<Event> {
        // Bad settings are caught when the pack is compiled; here they mean no clock.
        let Ok(settings) = ClockSettings::parse(ctx.settings) else {
            return Vec::new();
        };
        let mut events = Vec::new();
        if settings.counts_day {
            let day = day_number(ctx.state).saturating_add(1);
            events.push(Event::TruthSet {
                subject: Subject::Game,
                fact: DAY_NUMBER,
                value: Value::Int(i64::from(day)),
            });
            events.push(public(DAY_STARTED, [(DAY, Value::Int(i64::from(day)))]));
        }
        if let Some((deadline, seconds)) = settings.deadline {
            events.push(change(deadline, DeadlineChange::Set { seconds }));
        }
        events
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        _rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        if !matches!(command.actor, Actor::Facilitator | Actor::Host) {
            return Err(Refusal(name!("not-allowed")));
        }
        let settings =
            ClockSettings::parse(ctx.settings).map_err(|_| Refusal(name!("bad-settings")))?;
        let (deadline, seconds) = settings.deadline.ok_or(Refusal(name!("no-deadline")))?;
        // Only restarting sets a deadline that has ended, for example after an interruption.
        let set = ctx.state.deadlines.get(&deadline).map(|d| d.paused);
        let action = command.action.as_str();
        let change_to = match (action, set) {
            ("restart", _) => DeadlineChange::Set { seconds },
            ("pause" | "resume" | "extend", None) => {
                return Err(Refusal(name!("no-deadline")));
            }
            ("pause", Some(true)) => return Err(Refusal(name!("already-paused"))),
            ("pause", Some(false)) => DeadlineChange::Paused,
            ("resume", Some(false)) => return Err(Refusal(name!("not-paused"))),
            ("resume", Some(true)) => DeadlineChange::Resumed,
            ("extend", Some(_)) => {
                let by = command
                    .args
                    .as_int()
                    .and_then(|n| u32::try_from(n).ok())
                    .filter(|n| (1..=MAX_SECONDS).contains(n))
                    .ok_or(Refusal(name!("bad-seconds")))?;
                DeadlineChange::Extended { seconds: by }
            }
            _ => return Err(Refusal(name!("unknown-action"))),
        };
        Ok(vec![change(deadline, change_to)])
    }

    fn table(&self, view: &PublicView, _settings: &Value) -> TableParts {
        let day = of_module(&view.events, &DAY_CLOCK)
            .rev()
            .find(|(name, _)| **name == DAY_STARTED)
            .and_then(|(_, data)| data.get(&DAY)?.as_int())
            .and_then(|n| u32::try_from(n).ok());
        TableParts {
            day,
            ..TableParts::default()
        }
    }

    fn narrator(&self, _state: &GameState, view: &PublicView, settings: &Value) -> NarratorParts {
        let Some((ours, _)) = ClockSettings::parse(settings).ok().and_then(|s| s.deadline) else {
            return NarratorParts::default();
        };
        let set = view.deadlines().into_iter().find(|d| d.id == ours);
        // Every change to the deadline, and every phase, makes new buttons, so a double tap
        // counts once.
        let changes = view
            .events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::Deadline { module, .. } if *module == DAY_CLOCK))
            .count();
        let count = changes + view.phases_entered();
        let button = |action: Name, args: Value| Offer {
            prompt: Prompt::offered(
                format!("{action}-{count}"),
                action.clone(),
                PromptKind::Acknowledge,
                Text::new(format!("{action}-deadline")),
            ),
            reply: Reply::new(action, Args::Fixed(args)),
        };
        let restart = button(name!("restart"), Value::Unit);
        let offers = match set {
            Some(deadline) => vec![
                if deadline.paused {
                    button(name!("resume"), Value::Unit)
                } else {
                    button(name!("pause"), Value::Unit)
                },
                button(name!("extend"), Value::Int(EXTEND_BY)),
                restart,
            ],
            // An interruption ended it: it can only be started again.
            None => vec![restart],
        };
        NarratorParts {
            offers,
            ..NarratorParts::default()
        }
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        let text = Text::new(name.as_str());
        Some(if *name == DAY_STARTED {
            text.with(DAY, data.get(&DAY)?)
        } else {
            text
        })
    }
}

/// The day clock's change to `deadline`.
fn change(deadline: DeadlineId, change: DeadlineChange) -> Event {
    Event::Deadline {
        module: DAY_CLOCK,
        deadline,
        change,
    }
}

fn public(name: Name, data: impl IntoIterator<Item = (Name, Value)>) -> Event {
    Event::Module {
        module: DAY_CLOCK,
        name,
        data: Value::Map(data.into_iter().collect::<BTreeMap<_, _>>()),
        visibility: Visibility::Public,
    }
}

// Settings errors are only checked here: the module's behaviour is tested through the engine in
// `tests/day_clock.rs`.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::day::settings::wrong;

    fn settings(entries: &[(Name, Value)]) -> Value {
        Value::Map(entries.iter().cloned().collect())
    }

    #[test]
    fn no_settings_means_a_new_day_without_a_deadline() {
        assert_eq!(
            ClockSettings::parse(&Value::Unit),
            Ok(ClockSettings {
                deadline: None,
                counts_day: true
            })
        );
    }

    #[test]
    fn a_deadline_needs_its_length_and_the_length_its_deadline() {
        let only_deadline = settings(&[(DEADLINE, Value::Name(name!("day-timer")))]);
        assert_eq!(
            ClockSettings::parse(&only_deadline),
            Err(SettingsError::Needs(DEADLINE, SECONDS))
        );
        let only_seconds = settings(&[(SECONDS, Value::Int(60))]);
        assert_eq!(
            ClockSettings::parse(&only_seconds),
            Err(SettingsError::Needs(SECONDS, DEADLINE))
        );
    }

    #[test]
    fn deadlines_longer_than_thirty_days_are_refused() {
        let s = settings(&[
            (DEADLINE, Value::Name(name!("day-timer"))),
            (SECONDS, Value::Int(i64::from(MAX_SECONDS) + 1)),
        ]);
        assert!(matches!(
            ClockSettings::parse(&s),
            Err(SettingsError::Wrong { .. })
        ));
    }

    #[test]
    fn a_deadline_an_interruption_ended_can_only_be_restarted() {
        use hushfire_engine::event::PhaseEntry;
        use hushfire_engine::id::PhaseId;
        use hushfire_engine::state::PhaseStatus;

        let day = PhaseId(name!("discussion"));
        let settings = settings(&[
            (DEADLINE, Value::Name(name!("day-timer"))),
            (SECONDS, Value::Int(300)),
        ]);
        let entered = |entry| PlayerEvent::PhaseEntered {
            phase: day.clone(),
            entry,
        };
        let set = PlayerEvent::Deadline {
            module: DAY_CLOCK,
            deadline: DeadlineId(name!("day-timer")),
            change: DeadlineChange::Set { seconds: 300 },
        };
        let buttons = |events: Vec<PlayerEvent>| -> Vec<String> {
            let view = PublicView {
                phase: PhaseStatus::In {
                    phase: day.clone(),
                    interrupted: Vec::new(),
                },
                seats: Vec::new(),
                known: Vec::new(),
                events,
            };
            DayClock
                .narrator(&GameState::new(0), &view, &settings)
                .offers
                .into_iter()
                .map(|offer| offer.prompt.label.to_string())
                .collect()
        };
        assert_eq!(
            buttons(vec![entered(PhaseEntry::Next), set.clone()]),
            ["pause", "extend", "restart"]
        );
        // Interrupted, then resumed: entering the phase again ended the deadline.
        let pause = PlayerEvent::PhaseEntered {
            phase: PhaseId(name!("pause")),
            entry: PhaseEntry::Interrupt,
        };
        assert_eq!(
            buttons(vec![
                entered(PhaseEntry::Next),
                set,
                pause,
                entered(PhaseEntry::Resume)
            ]),
            ["restart"]
        );
    }

    #[test]
    fn wrong_is_used_for_values_of_the_wrong_kind() {
        let s = settings(&[(COUNTS_DAY, Value::Int(1))]);
        assert_eq!(
            ClockSettings::parse(&s),
            Err(wrong(&COUNTS_DAY, "true or false"))
        );
    }
}
