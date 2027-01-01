//! A last shot: a role that, on dying, takes another player with it, or does whatever else its
//! ability says.
//!
//! A plan puts the module in a short phase after anything that can kill, before the end check,
//! with exits on [`LAST_SHOT`] and [`NO_LAST_SHOT`]. When the phase starts, the module looks for
//! a seat whose death the table was told of, whose role has the ability, and that hasn't had its
//! shot yet. A death nobody was told of brings no shot, and that seat can be shot as the living
//! can ([ADR 0040](../../../docs/adr/0040-shown-alive-and-hidden-deaths.md)), so looking reveals
//! nothing the shot itself doesn't.
//!
//! - If there is one, it publishes [`LAST_SHOT_READY`] naming the seat, and waits. The seat (or
//!   the Narrator for it) sends `shoot` with a living seat, and the ability runs on it at once, or
//!   `pass`. A choice the ability doesn't allow uses up the shot and does nothing.
//! - If there isn't, it publishes [`NO_LAST_SHOT`] straight away and the phase moves on.
//!
//! Each seat gets one shot, so a phase that runs again later doesn't offer it twice.
//!
//! # Settings
//!
//! - `ability` (a name, needed): the ability that is the shot. It asks for one seat, and its
//!   trigger is `act` with the phase or `any` as its window.
//! - `reveal` (a name): a seat fact announced with each death the shot causes, such as `role`.
//! - `seconds` (a whole number): how long the seat has. When [`LAST_SHOT_TIMER`] runs out, it has
//!   passed. Without it, the phase waits.
//!
//! # Events
//!
//! | Event             | Seen by  | Data              |
//! | ----------------- | -------- | ----------------- |
//! | `last-shot-ready` | everyone | `{seat}`          |
//! | `last-shot`       | everyone | `{by, target}`    |
//! | `no-last-shot`    | everyone | nothing           |
//!
//! Any death the shot causes is announced at once.

use std::collections::BTreeMap;
use std::sync::Arc;

use hushfire_engine::event::Event;
use hushfire_engine::id::{DeadlineId, Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command};
use hushfire_engine::language::ast::Trigger;
use hushfire_engine::language::rules::Rules;
use hushfire_engine::language::store::WORKING;
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{EventDecl, Heard, Module, ModuleContext, Refusal, Unattended};
use hushfire_engine::name;
use hushfire_engine::projection::SeatView;
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{self, of_module};
use hushfire_engine::screen::prompt::{Args, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use crate::abilities::answer_correction;
use crate::abilities::{Others, Table, Which, check_one_seat, takes_turns};
use crate::data::{end_timer, set_timer, set_truth};
use crate::day::settings::{Fields, SECONDS, SettingsError};
use crate::day::shown_alive;
use crate::setup::ROLE;

/// The module's identifier.
pub const LAST_SHOT_MODULE: ModuleId = ModuleId(name!("last-shot"));

/// Public: a seat may take its last shot now. Data: `{seat}`.
pub const LAST_SHOT_READY: Name = name!("last-shot-ready");
/// Public: a seat took its last shot. Data: `{by, target}`.
pub const LAST_SHOT: Name = name!("last-shot");
/// Public: nobody takes a last shot this time.
pub const NO_LAST_SHOT: Name = name!("no-last-shot");

/// The `shoot` action: a living seat.
pub const SHOOT: Name = name!("shoot");
/// The `pass` action.
pub const PASS: Name = name!("pass");

/// The timer for a last shot, when the settings give it one.
pub const LAST_SHOT_TIMER: DeadlineId = DeadlineId(name!("last-shot-timer"));

/// Truth only: the seat whose shot is awaited, on the game.
const PENDING: Fact = Fact(name!("last-shot-pending"));
/// Truth only: a seat has been offered its shot.
const USED: Fact = Fact(name!("last-shot-used"));

const SEAT: Name = name!("seat");
const BY: Name = name!("by");
const TARGET: Name = name!("target");
const ABILITY: Name = name!("ability");
const REVEAL: Name = name!("reveal");

/// The last shot module.
#[derive(Debug, Clone, Default)]
pub struct LastShot {
    rules: Option<Arc<Rules>>,
}

fn public(name: Name, data: Value) -> Event {
    Event::Module {
        module: LAST_SHOT_MODULE,
        name,
        data,
        visibility: Visibility::Public,
    }
}

/// The last shot's settings in one phase.
#[derive(Debug)]
struct LastShotSettings {
    ability: Name,
    reveal: Option<Fact>,
    seconds: Option<u32>,
}

impl LastShotSettings {
    fn parse(settings: &Value) -> Result<Self, SettingsError> {
        let f = Fields::new(settings, &[ABILITY, REVEAL, SECONDS])?;
        Ok(Self {
            ability: f.name(&ABILITY)?.ok_or(SettingsError::Missing(ABILITY))?,
            reveal: f.name(&REVEAL)?.map(Fact),
            seconds: f.seconds()?,
        })
    }
}

fn pending(ctx: &ModuleContext<'_>) -> Option<SeatId> {
    ctx.state.truth.get(Subject::Game, &PENDING)?.as_seat()
}

/// The shot is taken or passed up: nobody's is awaited, and its timer ends.
fn over(state: &GameState) -> Vec<Event> {
    let timer = end_timer(state, LAST_SHOT_MODULE, LAST_SHOT_TIMER);
    [set_truth(Subject::Game, PENDING, Value::Unit)]
        .into_iter()
        .chain(timer)
        .collect()
}

fn pass(state: &GameState) -> Vec<Event> {
    let mut events = over(state);
    events.push(public(NO_LAST_SHOT, Value::Unit));
    events
}

/// The ability these settings give a turn.
pub(crate) fn turn(settings: &Value) -> Option<Name> {
    LastShotSettings::parse(settings).ok().map(|s| s.ability)
}

impl LastShot {
    /// A last shot using the abilities in a pack's rules. Without rules, nobody has one.
    #[must_use]
    pub fn with_rules(rules: Arc<Rules>) -> Self {
        Self { rules: Some(rules) }
    }

    fn shoot(
        &self,
        ctx: &ModuleContext<'_>,
        by: SeatId,
        target: &Value,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let chosen = target.as_seat().ok_or(Refusal(name!("bad-target")))?;
        if chosen == by || !ctx.state.seats.contains(&chosen) || !shown_alive(ctx.state, chosen) {
            return Err(Refusal(name!("bad-target")));
        }
        let settings =
            LastShotSettings::parse(ctx.settings).map_err(|_| Refusal(name!("bad-settings")))?;
        let mut events = over(ctx.state);
        if let Some(rules) = &self.rules {
            events.extend(take_turn(rules, ctx, by, &settings, target, rng));
        }
        events.push(public(
            LAST_SHOT,
            Value::Map(BTreeMap::from([
                (BY, Value::Seat(by)),
                (TARGET, Value::Seat(chosen)),
            ])),
        ));
        Ok(events)
    }
}

/// Runs the ability, announces any deaths, then ends what lasts only for this phase.
fn take_turn(
    rules: &Rules,
    ctx: &ModuleContext<'_>,
    by: SeatId,
    settings: &LastShotSettings,
    target: &Value,
    rng: &mut DetRng,
) -> Vec<Event> {
    let table = Table::new(rules, ctx);
    let done = table
        .turn(
            by,
            &settings.ability,
            Which::default(),
            target,
            true,
            Others::Nobody,
            rng,
        )
        .events();
    table.settle(done, settings.reveal.as_ref(), rng)
}

impl Module for LastShot {
    fn id(&self) -> ModuleId {
        LAST_SHOT_MODULE
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![
            EventDecl::new(LAST_SHOT_READY, VisibilityClass::Public),
            EventDecl::new(LAST_SHOT, VisibilityClass::Public),
            EventDecl::new(NO_LAST_SHOT, VisibilityClass::Public),
        ]
    }

    fn on_heard(
        &self,
        ctx: &ModuleContext<'_>,
        from: &Heard,
        events: &[Event],
        rng: &mut DetRng,
    ) -> Vec<Event> {
        answer_correction(self.rules.as_deref(), ctx, from, events, rng)
    }

    fn abilities(&self) -> Option<&Rules> {
        self.rules.as_deref()
    }

    fn waits_for_answers(&self) -> bool {
        true
    }

    fn check_settings(&self, phase: &PhaseId, settings: &Value) -> Result<(), String> {
        let settings = LastShotSettings::parse(settings).map_err(|e| e.to_string())?;
        let Some(rules) = &self.rules else {
            return Ok(());
        };
        let id = settings.ability;
        let ability = rules
            .ability(&id)
            .ok_or_else(|| format!("there's no ability {id}"))?;
        if !matches!(ability.trigger, Trigger::Act { .. }) || !takes_turns(ability, phase) {
            return Err(format!("{id} can't be used in this phase"));
        }
        if !check_one_seat(rules, [ability])? {
            return Err(format!("{id} doesn't ask for a seat"));
        }
        Ok(())
    }

    fn unattended(&self, settings: &Value) -> Unattended {
        match LastShotSettings::parse(settings) {
            Ok(s) if s.seconds.is_some() => Unattended::Ends(vec![LAST_SHOT, NO_LAST_SHOT]),
            _ => Unattended::Waits,
        }
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, _: &mut DetRng) -> Vec<Event> {
        // Bad settings are caught when the pack is compiled; here they mean nobody has the shot.
        let settings = LastShotSettings::parse(ctx.settings).ok();
        let ability = settings.as_ref().map(|s| &s.ability);
        let has_shot = |seat: SeatId| {
            let role = ctx.state.truth.get(Subject::Seat(seat), &ROLE);
            let (Some(rules), Some(role)) = (&self.rules, role.and_then(Value::as_name)) else {
                return false;
            };
            rules.held_by(role).any(|a| Some(&a.id) == ability)
        };
        let shooter = ctx.state.seats.iter().copied().find(|seat| {
            let subject = Subject::Seat(*seat);
            has_shot(*seat)
                && !shown_alive(ctx.state, *seat)
                && ctx.state.truth.get(subject, &USED) != Some(&Value::Bool(true))
        });
        match shooter {
            Some(seat) => {
                let seconds = settings.as_ref().and_then(|s| s.seconds);
                let timer = seconds.map(|s| set_timer(LAST_SHOT_MODULE, LAST_SHOT_TIMER, s));
                [
                    set_truth(Subject::Seat(seat), USED, Value::Bool(true)),
                    set_truth(Subject::Game, PENDING, Value::Seat(seat)),
                    public(
                        LAST_SHOT_READY,
                        Value::Map(BTreeMap::from([(SEAT, Value::Seat(seat))])),
                    ),
                ]
                .into_iter()
                .chain(timer)
                .collect()
            }
            None => vec![public(NO_LAST_SHOT, Value::Unit)],
        }
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let by = pending(ctx).ok_or(Refusal(name!("no-shot-pending")))?;
        match command.actor {
            Actor::Facilitator => {}
            Actor::Seat(seat) if seat == by => {}
            _ => return Err(Refusal(name!("not-allowed"))),
        }
        if command.action == SHOOT {
            self.shoot(ctx, by, &command.args, rng)
        } else if command.action == PASS {
            Ok(pass(ctx.state))
        } else {
            Err(Refusal(name!("unknown-action")))
        }
    }

    fn on_deadline(
        &self,
        ctx: &ModuleContext<'_>,
        deadline: &DeadlineId,
        _: &mut DetRng,
    ) -> Vec<Event> {
        if *deadline == LAST_SHOT_TIMER && pending(ctx).is_some() {
            pass(ctx.state)
        } else {
            Vec::new()
        }
    }

    fn prompts(&self, view: &SeatView, _settings: &Value) -> Vec<Offer> {
        // The shot is pending while its offer is the module's latest event this phase.
        let offered = of_module(view.this_phase(), &LAST_SHOT_MODULE)
            .next_back()
            .filter(|(name, _)| **name == LAST_SHOT_READY)
            .and_then(|(_, data)| data.get(&SEAT)?.as_seat());
        if offered != Some(view.seat) {
            return Vec::new();
        }
        let choices = view.alive().into_iter().filter(|s| *s != view.seat);
        let mut prompt = Prompt::asked(
            format!("last-shot-{}", view.phases_entered()),
            LAST_SHOT,
            PromptKind::one_seat(choices.collect()),
            Text::new("take-last-shot"),
        );
        prompt.pass = Some(Text::new("pass-last-shot"));
        vec![Offer {
            prompt,
            reply: Reply::new(SHOOT, Args::Answer).passing(PASS, Value::Unit),
        }]
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        (*name != NO_LAST_SHOT).then(|| describe::story(name, data))
    }

    fn working_facts(&self) -> Vec<Fact> {
        let language = WORKING.into_iter().map(Fact);
        std::iter::once(USED).chain(language).collect()
    }
}
