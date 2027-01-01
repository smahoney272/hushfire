//! The night order module itself.

use std::collections::BTreeSet;
use std::sync::Arc;

use hushfire_engine::event::Event;
use hushfire_engine::id::{BatchIndex, DeadlineId, Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command};
use hushfire_engine::language::ast::{Ability, Trigger};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::language::run::Prompt;
use hushfire_engine::language::store::{Boundary, FIRST_NIGHTS, GRANTED, WORKING};
use hushfire_engine::language::survey::{Enters, needs};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{EventDecl, Heard, Module, ModuleContext, Refusal, Unattended};
use hushfire_engine::name;
use hushfire_engine::projection::{PublicView, SeatView};
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{NarratorParts, TableParts};
use hushfire_engine::screen::prompt::Offer;
use hushfire_engine::screen::text::Text;
use hushfire_engine::screen::view::{DeathNews, NightAutomation};
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use super::record::{Firing, Record, Until};
use super::schedule::{PublicFacts, Schedule};
use super::screen;
use crate::abilities::answer_correction;
use crate::abilities::{
    JUDGE_NOTED, Table, check_asks_no_other, check_turn, judged, narrator_needed, takes_turns,
};
use crate::data::{event, set_timer};

use super::parallel::Parallel;
use super::settings::{Acts, NarratorChoices, Newcomers, NightSettings, Nights};
use super::{
    ANSWER, CHANGE_NIGHT, CHOICE_MADE, CHOOSE, CLOSE_SLOT, DAWN, DECIDE, HOLD_DEATHS, MODULE,
    NIGHT_ANSWERED, NIGHT_ASK_WITHDRAWN, NIGHT_ASKED, NIGHT_CHANGED, NIGHT_LEAST, NIGHT_SET,
    NIGHT_TIMER, PACE_CHANGED, PREPARE, RECORD, SET_NIGHT, SET_PACE, SLOT_OPENED, SLOT_TIMER, TELL,
    WOKEN,
};

pub use changing::{change_night, set_pace};
pub(crate) use preparing::{ID, PREPARED_ANSWER, news_name, read_news};
pub use preparing::{set_night, untold_death};

mod answers;
mod changing;
mod options;
mod preparing;
mod release;
mod resolving;
mod waking;

pub(crate) use options::{ask_value, fits, offers_seats, option_id, option_value};

/// The night order module.
#[derive(Debug, Clone, Default)]
pub struct NightOrder {
    rules: Option<Arc<Rules>>,
}

impl NightOrder {
    /// A night order that runs no abilities by itself. The Narrator tells seats their results.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A night order that runs the abilities in a pack's rules.
    #[must_use]
    pub fn with_rules(rules: Arc<Rules>) -> Self {
        Self { rules: Some(rules) }
    }

    /// Whether any steps of the next night could choose at the same time, by what everyone knows.
    fn could_join(&self, settings: &NightSettings, phase: &PhaseId, state: &GameState) -> bool {
        let night = number(state).saturating_add(1);
        let facts = PublicFacts::from_public(night, &state.knowledge.public);
        let late = self.late_steps(settings, phase);
        let slots = Schedule::build(settings, &facts, &late).slots;
        let before = slots.len();
        let parallel = Parallel::of(self.rules.as_deref(), settings, phase);
        parallel.join(settings, slots).len() < before
    }

    /// The first-night steps that keep a slot on later nights: newcomers wake for them, and the
    /// pack can make a seat their role mid-game, or grant one of its abilities late, owing a
    /// first night. Decided from the pack
    /// alone, so the night's shape says nothing about who holds what.
    fn late_steps(&self, settings: &NightSettings, phase: &PhaseId) -> BTreeSet<usize> {
        let Some(rules) = &self.rules else {
            return BTreeSet::new();
        };
        let (mut enters, mut grants) = (Enters::default(), Enters::default());
        for ability in rules.abilities() {
            for version in rules.versions(&ability.id) {
                let needs = needs(&version);
                enters.extend(&needs.enters);
                grants.extend(&needs.grants);
            }
        }
        let arrives = |role: &Name| {
            enters.includes(role)
                || role_turns(rules, role, phase).any(|ability| grants.includes(&ability.id))
        };
        let steps = settings.steps.iter().enumerate();
        steps
            .filter(|(_, step)| {
                step.nights == Nights::First
                    && step.newcomers == Newcomers::Wake
                    && arrives(&step.role)
            })
            .map(|(index, _)| index)
            .collect()
    }
}

/// The current or last night, counting from 1. 0 before the first.
pub(crate) fn number(state: &GameState) -> u32 {
    record_of(state).night
}

/// The abilities a role has for its step in this phase.
pub(super) fn role_turns<'r>(
    rules: &'r Rules,
    role: &Name,
    phase: &PhaseId,
) -> impl Iterator<Item = &'r Ability> {
    rules
        .held_by(role)
        .filter(move |ability| takes_turns(ability, phase))
}

/// Every ability these settings give a turn in `phase`.
pub(crate) fn turns(rules: &Rules, phase: &PhaseId, settings: &Value) -> BTreeSet<Name> {
    NightSettings::parse(settings).map_or_default(|settings| {
        let steps = settings.steps.iter();
        let mut turns: BTreeSet<Name> = steps
            .flat_map(|step| role_turns(rules, &step.role, phase))
            .map(|ability| ability.id.clone())
            .collect();
        // The game's own rules take turns too (ADR 0032).
        turns.extend(settings.rules);
        turns
    })
}

/// Which of a seat's turns a choice is for, when it isn't the first.
const TURN: Name = name!("turn");
/// The seat fact listing the roles a seat is owed a first night as.
const FIRST_NIGHTS_FACT: Fact = Fact(FIRST_NIGHTS);
/// The seat fact listing its granted copies.
const GRANTED_FACT: Fact = Fact(GRANTED);
const ABILITY: Name = name!("ability");

/// A Narrator's question a turn stopped on, and the firing that asked it.
type Asked = Box<(Firing, Prompt)>;

fn record_of(state: &GameState) -> Record {
    state
        .truth
        .get(Subject::Game, &RECORD)
        .and_then(Record::from_value)
        .unwrap_or_default()
}

fn module_event(name: Name, data: Value, visibility: Visibility) -> Event {
    event(MODULE, name, data, visibility)
}

impl Module for NightOrder {
    fn id(&self) -> ModuleId {
        MODULE
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![
            EventDecl::new(SLOT_OPENED, VisibilityClass::Public),
            EventDecl::new(WOKEN, VisibilityClass::Seats),
            EventDecl::new(CHOICE_MADE, VisibilityClass::Seats),
            EventDecl::new(DAWN, VisibilityClass::Public),
            EventDecl::new(NIGHT_CHANGED, VisibilityClass::Public),
            EventDecl::new(PACE_CHANGED, VisibilityClass::Public),
            EventDecl::new(NIGHT_SET, VisibilityClass::TruthOnly),
            EventDecl::new(NIGHT_ASKED, VisibilityClass::Seats),
            EventDecl::new(NIGHT_ANSWERED, VisibilityClass::Seats),
            EventDecl::new(NIGHT_ASK_WITHDRAWN, VisibilityClass::Seats),
            EventDecl::new(JUDGE_NOTED, VisibilityClass::TruthOnly),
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
        let settings = NightSettings::parse(settings).map_err(|e| e.to_string())?;
        let Some(rules) = &self.rules else {
            return Ok(());
        };
        for step in &settings.steps {
            let abilities: Vec<&Ability> = role_turns(rules, &step.role, phase).collect();
            let limited = |a: &&&Ability| {
                let versions = rules.versions(&a.id);
                versions.iter().any(|v| v.options.limit.is_some())
            };
            if step.acts == Acts::Together
                && let Some(ability) = abilities.iter().find(limited)
            {
                // Uses are counted for each seat, so a group could pass the limit around.
                return Err(format!(
                    "{} has a limit on its uses, which seats acting together can't share",
                    ability.id
                ));
            }
            if settings.narrator == NarratorChoices::Defaults
                && let Some(judged) = abilities.iter().find(|a| judged(rules, a))
            {
                return Err(narrator_needed(&judged.id));
            }
            if settings.seconds.is_some() {
                check_asks_no_other(rules, abilities.iter().copied())?;
            }
            check_turn(rules, abilities)?;
        }
        for id in &settings.rules {
            let ability = rules
                .ability(id)
                .ok_or_else(|| format!("there's no ability {id}"))?;
            if !rules.held_by_game(id) {
                return Err(format!("{id} isn't one of the game's own abilities"));
            }
            if !matches!(ability.trigger, Trigger::Act { .. }) || !takes_turns(ability, phase) {
                return Err(format!("{id} can't take a turn at night"));
            }
            check_turn(rules, [ability])?;
        }
        Ok(())
    }

    fn unattended(&self, settings: &Value) -> Unattended {
        match NightSettings::parse(settings) {
            Ok(s) if s.planning => {
                Unattended::NeedsNarrator("the Narrator plans the night".to_owned())
            }
            Ok(s) if s.deaths != DeathNews::Told => {
                Unattended::NeedsNarrator("the Narrator tells of the night's deaths".to_owned())
            }
            Ok(s) if s.narrator == NarratorChoices::Ask => {
                Unattended::NeedsNarrator("the night asks the Narrator to choose".to_owned())
            }
            Ok(s) if s.seconds.is_some() => Unattended::Ends(vec![DAWN]),
            _ => Unattended::Waits,
        }
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, rng: &mut DetRng) -> Vec<Event> {
        let previous = record_of(ctx.state);
        let record = Record {
            night: previous.night.saturating_add(1),
            parallel: previous.parallel,
            plans: previous.plans,
            deaths: previous.deaths,
            ..Record::default()
        };
        // Bad settings are caught when a pack is installed. If some get through, the night ends
        // at once rather than leaving the game stuck.
        let mut settings = NightSettings::parse(ctx.settings).unwrap_or(NightSettings {
            style: super::Style::Ordered,
            planning: false,
            deaths: DeathNews::Told,
            pad: false,
            reveal: None,
            narrator: NarratorChoices::Defaults,
            steps: Vec::new(),
            rules: Vec::new(),
            seconds: None,
            least_seconds: None,
            parallel: false,
        });
        settings.planning = record.plans.unwrap_or(settings.planning);
        let mut night = Night::new(self, ctx, settings, record);
        night.pass(Boundary::Dusk, rng);
        night.pass(Boundary::Start(ctx.phase.clone()), rng);
        night.release(Until::Dawn, rng);
        let facts = PublicFacts::from_public(night.record.night, &ctx.state.knowledge.public);
        let late = self.late_steps(&night.settings, ctx.phase);
        let slots = Schedule::build(&night.settings, &facts, &late).slots;
        night.record.slots = if night.record.parallel.unwrap_or(night.settings.parallel) {
            Parallel::of(night.rules, &night.settings, ctx.phase).join(&night.settings, slots)
        } else {
            slots
        };
        let least = night.settings.least_seconds;
        if let Some(seconds) = least.filter(|_| !night.record.slots.is_empty()) {
            night.publish(set_timer(MODULE, NIGHT_LEAST, seconds));
        }
        night.open(0, rng);
        night.finish()
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        if ![
            CHOOSE,
            TELL,
            CLOSE_SLOT,
            CHANGE_NIGHT,
            SET_PACE,
            SET_NIGHT,
            PREPARE,
            HOLD_DEATHS,
            DECIDE,
            ANSWER,
        ]
        .contains(&command.action)
        {
            return Err(Refusal(name!("unknown-action")));
        }
        let settings =
            NightSettings::parse(ctx.settings).map_err(|_| Refusal(name!("bad-settings")))?;
        let record = record_of(ctx.state);
        let slot = record.slot.ok_or(Refusal(name!("no-slot")))?;
        let mut night = Night::new(self, ctx, settings, record);
        let action = &command.action;
        if *action == CHOOSE {
            match &command.actor {
                Actor::Seat(seat) => night.choose(*seat, &command.args, rng)?,
                Actor::Facilitator => {
                    let seat = command
                        .args
                        .get(&name!("seat"))
                        .and_then(Value::as_seat)
                        .ok_or(Refusal(name!("bad-args")))?;
                    let target = command
                        .args
                        .get(&name!("target"))
                        .ok_or(Refusal(name!("bad-args")))?;
                    night.choose(seat, target, rng)?;
                }
                Actor::Host | Actor::Policy(_) => return Err(Refusal(name!("not-allowed"))),
            }
        } else if *action == TELL {
            if command.actor != Actor::Facilitator {
                return Err(Refusal(name!("not-allowed")));
            }
            night.tell(slot, &command.args)?;
        } else if *action == CLOSE_SLOT {
            let allowed = match &command.actor {
                Actor::Facilitator => true,
                Actor::Policy(policy) => *policy == SLOT_TIMER,
                Actor::Seat(_) | Actor::Host => false,
            };
            if !allowed {
                return Err(Refusal(name!("not-allowed")));
            }
            if command.actor == Actor::Facilitator {
                night.stop_waiting();
            }
            night.close_checked(slot, &command.args, rng)?;
        } else if [SET_NIGHT, PREPARE, HOLD_DEATHS].contains(action) {
            if command.actor != Actor::Facilitator {
                return Err(Refusal(name!("not-allowed")));
            }
            if *action == SET_NIGHT {
                night.set(&command.args)?;
            } else if *action == PREPARE {
                night.prepare(slot, &command.args, rng)?;
            } else {
                night.hold_deaths(slot, &command.args, rng)?;
            }
        } else if *action == SET_PACE {
            if command.actor != Actor::Facilitator {
                return Err(Refusal(name!("not-allowed")));
            }
            night.set_pace(&command.args)?;
        } else if *action == CHANGE_NIGHT {
            if command.actor != Actor::Facilitator {
                return Err(Refusal(name!("not-allowed")));
            }
            night.change(slot, &command.args)?;
        } else if *action == DECIDE {
            if command.actor != Actor::Facilitator {
                return Err(Refusal(name!("not-allowed")));
            }
            night.decide(slot, &command.args, rng)?;
        } else if *action == ANSWER {
            let Actor::Seat(seat) = command.actor else {
                return Err(Refusal(name!("not-allowed")));
            };
            night.answer(slot, seat, &command.args, rng)?;
        } else {
            return Err(Refusal(name!("unknown-action")));
        }
        Ok(night.finish())
    }

    fn on_deadline(
        &self,
        ctx: &ModuleContext<'_>,
        deadline: &DeadlineId,
        rng: &mut DetRng,
    ) -> Vec<Event> {
        let record = record_of(ctx.state);
        let (Ok(settings), Some(slot)) = (NightSettings::parse(ctx.settings), record.slot) else {
            return Vec::new();
        };
        // The least length running out ends only a night that was waiting for it.
        if *deadline != NIGHT_TIMER && !(*deadline == NIGHT_LEAST && record.ready) {
            return Vec::new();
        }
        let mut night = Night::new(self, ctx, settings, record);
        night.close(slot, rng);
        night.finish()
    }

    fn table(&self, view: &PublicView, _settings: &Value) -> TableParts {
        screen::table(view)
    }

    fn prompts(&self, view: &SeatView, _settings: &Value) -> Vec<Offer> {
        screen::prompts(view)
    }

    fn narrator(&self, state: &GameState, _view: &PublicView, settings: &Value) -> NarratorParts {
        let Ok(settings) = NightSettings::parse(settings) else {
            return NarratorParts::default();
        };
        let record = record_of(state);
        let mut parts = screen::narrator(state, &record, &settings);
        if let (Some(night), Some(phase)) = (&mut parts.night, state.phase.current())
            && self.could_join(&settings, phase, state)
        {
            night.parallel = Some(record.parallel.unwrap_or(settings.parallel));
        }
        if let Some(night) = &mut parts.night {
            night.automation = Some(NightAutomation {
                plans: record.plans.unwrap_or(settings.planning),
                deaths: record.deaths.unwrap_or(settings.deaths),
            });
        }
        parts
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        screen::story(name, data)
    }

    fn working_facts(&self) -> Vec<Fact> {
        WORKING.into_iter().map(Fact).collect()
    }
}

/// The working state while one command or phase entry is handled.
#[derive(Clone)]
struct Night<'a> {
    rules: Option<&'a Rules>,
    phase: &'a PhaseId,
    /// Everything that happened before the module was called.
    history: &'a [Event],
    settings: NightSettings,
    /// The state, with tonight's truth changes applied as steps resolve.
    state: GameState,
    at: BatchIndex,
    record: Record,
    events: Vec<Event>,
    /// Whose deaths the Narrator was shown before they said to end the night.
    shown: Option<Vec<SeatId>>,
    /// Whether the night's deaths are left for the Narrator to tell.
    holds: bool,
}

impl<'a> Night<'a> {
    fn new(
        order: &'a NightOrder,
        ctx: &ModuleContext<'a>,
        settings: NightSettings,
        record: Record,
    ) -> Self {
        Self {
            rules: order.rules.as_deref(),
            phase: ctx.phase,
            history: ctx.history,
            settings,
            state: ctx.state.clone(),
            at: ctx.at,
            record,
            events: Vec::new(),
            shown: None,
            holds: false,
        }
    }

    /// The events to publish: the updated record first, then the rest in order.
    fn finish(self) -> Vec<Event> {
        let mut events = vec![Event::TruthSet {
            subject: Subject::Game,
            fact: RECORD,
            value: self.record.to_value(),
        }];
        events.extend(self.events);
        events
    }

    fn publicly_dead(&self) -> BTreeSet<SeatId> {
        PublicFacts::from_public(self.record.night, &self.state.knowledge.public).dead
    }

    /// Hands the game as it stands to an ability.
    fn with_table<T>(&self, rules: &Rules, run: impl FnOnce(&Table<'_>) -> T) -> T {
        let history: Vec<Event> = self.history.iter().chain(&self.events).cloned().collect();
        run(&Table {
            rules,
            state: &self.state,
            history: &history,
            at: self.at,
        })
    }

    fn publish(&mut self, event: Event) {
        // An event that doesn't fit is a fault the engine reports when it applies the same one, so
        // it's enough to skip it here.
        let _ = self.state.apply(&event, self.at);
        self.events.push(event);
    }
}
