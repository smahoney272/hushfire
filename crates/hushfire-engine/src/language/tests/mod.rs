//! Tests for the ability language: a small table to run abilities on, then one module of
//! scenarios per area. Role names here are placeholders, not content.

#![allow(
    clippy::needless_pass_by_value,
    reason = "tests build values inline and hand them over"
)]

mod beliefs;
mod checks;
mod finiteness;
mod hard;
mod hidden;
mod hosts;
mod information;
mod lied_to;
mod patterns;
mod presets;
mod scripts;
mod stopped;

use std::collections::{BTreeMap, VecDeque};

use serde_json::json;

use crate::event::{Event, PhaseEntry, PlayerEvent};
use crate::id::{BatchIndex, Fact, Name, PhaseId, SeatId};
use crate::layers::Subject;
use crate::rng::{DetRng, Seed};
use crate::state::GameState;
use crate::value::Value;
use crate::visibility::Viewer;

use super::ast::Edge;
use super::events;
use super::rules::{Preset, Rules, RulesDef};
use super::run::{self, Choices, Done, Fire, Host, LangError, Prompt, Prompts, Resolution};
use super::store::{self, Boundary};

/// Every preset in `presets.json`.
pub(super) fn presets() -> Vec<Preset> {
    serde_json::from_str(include_str!("../presets.json")).unwrap()
}

/// Compiles rules written as JSON, with every preset available.
pub(super) fn rules(def: serde_json::Value) -> Rules {
    let mut def: RulesDef = serde_json::from_value(def).unwrap();
    def.presets = presets();
    Rules::compile(def).unwrap()
}

/// A role with a team, a type and abilities.
pub(super) fn role(team: &str, kind: &str, abilities: &[&str]) -> serde_json::Value {
    json!({
        "facets": { "team": { "name": team }, "type": { "name": kind } },
        "abilities": abilities,
    })
}

/// An ability from a preset.
pub(super) fn preset(id: &str, preset: &str, args: serde_json::Value) -> serde_json::Value {
    json!({ "preset": { "id": id, "preset": preset, "args": args } })
}

pub(super) fn name(s: &str) -> Value {
    Value::Name(Name::new(s).unwrap())
}

pub(super) fn seat(n: u16) -> Value {
    Value::Seat(SeatId(n))
}

/// A game table: state, history and phase counters, with scripted answers to prompts.
pub(super) struct Table {
    pub(super) rules: Rules,
    pub(super) state: GameState,
    pub(super) history: Vec<Event>,
    counters: BTreeMap<Name, i64>,
    seed: Seed,
    answers: VecDeque<Value>,
    pub(super) prompts: Vec<Prompt>,
    pub(super) facilitator: bool,
    pub(super) prompts_mode: Prompts,
}

impl Table {
    /// A table whose seats hold these roles, in order.
    pub(super) fn new(rules: Rules, seats: &[&str]) -> Self {
        let n = u16::try_from(seats.len()).unwrap();
        let mut state = GameState::new(n);
        let mut history = Vec::new();
        for (i, r) in seats.iter().enumerate() {
            let s = SeatId(u16::try_from(i).unwrap());
            let mut facts = vec![(store::ROLE, name(r))];
            if let Some(def) = rules.role(&Name::new(*r).unwrap()) {
                facts.extend(def.facets.iter().map(|(k, v)| (k.clone(), v.clone())));
            }
            for (fact, value) in facts {
                let e = Event::TruthSet {
                    subject: Subject::Seat(s),
                    fact: Fact(fact),
                    value,
                };
                state.apply(&e, BatchIndex(0)).unwrap();
                history.push(e);
            }
        }
        Self {
            rules,
            state,
            history,
            counters: BTreeMap::new(),
            seed: Seed::from_u64(7),
            answers: VecDeque::new(),
            prompts: Vec::new(),
            facilitator: true,
            prompts_mode: Prompts::Ask,
        }
    }

    /// Queues answers to the next prompts, in order.
    pub(super) fn answer(&mut self, values: impl IntoIterator<Item = Value>) -> &mut Self {
        self.answers.extend(values);
        self
    }

    /// Sets a fact directly, as another module would.
    pub(super) fn set(&mut self, subject: Subject, fact: &str, value: Value) {
        let e = Event::TruthSet {
            subject,
            fact: Fact(Name::new(fact).unwrap()),
            value,
        };
        self.commit(vec![e]);
    }

    fn commit(&mut self, events: Vec<Event>) {
        let at = self.batch();
        for e in &events {
            self.state.apply(e, at).unwrap();
        }
        self.history.extend(events);
    }

    fn batch(&self) -> BatchIndex {
        BatchIndex(self.history.len() as u64)
    }

    /// Enters a phase and fires its start.
    pub(super) fn enter(&mut self, phase: &str) -> Done {
        let id = PhaseId::new(phase).unwrap();
        *self.counters.entry(id.0.clone()).or_default() += 1;
        *self
            .counters
            .entry(Name::new("phase").unwrap())
            .or_default() += 1;
        self.commit(vec![Event::PhaseEntered {
            phase: id.clone(),
            entry: PhaseEntry::Next,
        }]);
        self.fire(Fire::Phase {
            phase: id,
            edge: Edge::Start,
        })
        .unwrap()
    }

    /// Fires a named step of the current phase.
    pub(super) fn at_step(&mut self, step: &str) -> Done {
        let phase = self.state.phase.current().unwrap().clone();
        self.fire(Fire::Phase {
            phase,
            edge: Edge::Step(Name::new(step).unwrap()),
        })
        .unwrap()
    }

    /// A seat activates an ability.
    pub(super) fn act(&mut self, s: u16, ability: &str) -> Result<Done, LangError> {
        self.fire(Fire::Act {
            seat: SeatId(s),
            ability: Name::new(ability).unwrap(),
            even_if_dead: false,
        })
    }

    /// Ends a night or day.
    pub(super) fn expire(&mut self, boundary: Boundary) -> Done {
        self.fire(Fire::Expire(boundary)).unwrap()
    }

    /// Resolves, answering prompts from the script, and commits the result. Each resolution
    /// is run twice to check it's deterministic.
    pub(super) fn fire(&mut self, fire: Fire) -> Result<Done, LangError> {
        let mut choices = Choices::default();
        loop {
            let resolution = self.resolve(&fire, &choices)?;
            match resolution {
                Resolution::Asks(prompt) => {
                    let answer = self
                        .answers
                        .pop_front()
                        .unwrap_or_else(|| panic!("no answer for {prompt:?}"));
                    choices.0.insert(prompt.key.clone(), answer);
                    self.prompts.push(*prompt);
                }
                Resolution::Done(done) => {
                    let again = self.resolve(&fire, &choices)?;
                    assert_eq!(again, Resolution::Done(done.clone()), "not deterministic");
                    // Events the host passed in are already in the history and aren't returned.
                    self.commit(done.events.clone());
                    return Ok(done);
                }
            }
        }
    }

    fn resolve(&self, fire: &Fire, choices: &Choices) -> Result<Resolution, LangError> {
        let host = Host {
            rules: &self.rules,
            history: &self.history,
            counters: &self.counters,
            choices,
            prompts: self.prompts_mode,
            facilitator: self.facilitator,
            at: self.batch(),
        };
        let mut rng = DetRng::for_batch(&self.seed, self.batch());
        run::resolve(&host, &self.state, fire, &mut rng)
    }

    /// Another module commits events, and abilities listening to them run.
    pub(super) fn happen(&mut self, events: Vec<Event>) -> Done {
        self.commit(events.clone());
        self.fire(Fire::Events(events)).unwrap()
    }

    /// Who the rules and abilities put in a channel, or `None` if it's closed.
    pub(super) fn channel(&self, id: &str) -> Option<run::ChannelSeats> {
        let choices = Choices::default();
        let host = Host {
            rules: &self.rules,
            history: &self.history,
            counters: &self.counters,
            choices: &choices,
            prompts: self.prompts_mode,
            facilitator: self.facilitator,
            at: self.batch(),
        };
        run::channel_seats(&host, &self.state, &Name::new(id).unwrap()).unwrap()
    }

    /// Answers a query.
    pub(super) fn query(&self, q: &str, args: Vec<Value>) -> Value {
        let choices = Choices::default();
        let host = Host {
            rules: &self.rules,
            history: &self.history,
            counters: &self.counters,
            choices: &choices,
            prompts: self.prompts_mode,
            facilitator: self.facilitator,
            at: self.batch(),
        };
        run::query(&host, &self.state, &Name::new(q).unwrap(), args).unwrap()
    }

    /// What a seat has learned, as (subject, fact, value), in order.
    pub(super) fn learned(&self, s: u16) -> Vec<(Subject, String, Value)> {
        self.history
            .iter()
            .filter_map(|e| e.project(Viewer::Seat(SeatId(s))))
            .filter_map(|e| match e {
                PlayerEvent::Learned { about, fact, value } => {
                    Some((about, fact.0.as_str().to_owned(), value))
                }
                _ => None,
            })
            .collect()
    }

    /// The values a seat learned for one fact.
    pub(super) fn learned_fact(&self, s: u16, fact: &str) -> Vec<Value> {
        self.learned(s)
            .into_iter()
            .filter(|(_, f, _)| f == fact)
            .map(|(_, _, v)| v)
            .collect()
    }

    /// Language events of one name in the history.
    pub(super) fn raised(&self, event: &Name) -> Vec<&Event> {
        self.history
            .iter()
            .filter(|e| matches!(e, Event::Module { name, .. } if name == event))
            .collect()
    }

    pub(super) fn alive(&self, s: u16) -> bool {
        store::alive(&self.state, SeatId(s))
    }

    pub(super) fn fact(&self, subject: Subject, fact: &str) -> Value {
        store::fact(&self.state, subject, &Name::new(fact).unwrap())
    }

    pub(super) fn has_marker(&self, s: u16, kind: &str) -> bool {
        store::list(&self.state, Subject::Seat(SeatId(s)), &store::MARKERS)
            .iter()
            .any(|m| store::field(m, &store::F_KIND) == &name(kind))
    }
}

/// Every language event committed in a test has the visibility its declaration gives it.
pub(super) fn check_declared_visibility(table: &Table) {
    for e in &table.history {
        if let Event::Module {
            module,
            name,
            visibility,
            ..
        } = e
            && *module == events::ABILITIES
        {
            assert_eq!(
                events::class_of(&table.rules, name),
                Some(visibility.class()),
                "{name} has the wrong visibility"
            );
        }
    }
}
