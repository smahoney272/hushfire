//! Modules hear what the others in their phase commit, and the Narrator's corrections
//! ([ADR 0042](../../../docs/adr/0042-modules-hear-each-other.md)).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::sync::{Arc, Mutex};

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::event::Event;
use hushfire_engine::id::{AuthorityEpoch, ModuleId, Name, PhaseId};
use hushfire_engine::input::{Actor, Command, Edit, Input};
use hushfire_engine::language::rules::{Rules, RulesDef};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{EventDecl, Heard, Module, ModuleContext, Refusal};
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::rng::{DetRng, Seed};
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

/// Says `said` on a command, and `echo` on hearing anything, unless what it heard was an echo
/// and `echoes_echoes` is off. Records what it heard, and from whom.
#[derive(Debug)]
struct Talker {
    id: &'static str,
    echoes_echoes: bool,
    rules: Option<Rules>,
    heard: Arc<Mutex<Vec<(Heard, usize)>>>,
}

impl Talker {
    fn new(id: &'static str, echoes_echoes: bool) -> Self {
        Self {
            id,
            echoes_echoes,
            rules: None,
            heard: Arc::default(),
        }
    }

    /// One that runs abilities.
    fn with_rules(id: &'static str) -> Self {
        Self {
            rules: Some(Rules::compile(RulesDef::default()).unwrap()),
            ..Self::new(id, false)
        }
    }

    fn event(&self, name: Name) -> Event {
        Event::Module {
            module: self.id(),
            name,
            data: Value::Unit,
            visibility: Visibility::Public,
        }
    }
}

impl Module for Talker {
    fn id(&self) -> ModuleId {
        ModuleId::new(self.id).unwrap()
    }
    fn events(&self) -> Vec<EventDecl> {
        vec![
            EventDecl::new(name!("said"), VisibilityClass::Public),
            EventDecl::new(name!("echo"), VisibilityClass::Public),
        ]
    }
    fn handle(
        &self,
        _: &ModuleContext<'_>,
        _: &Command,
        _: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        Ok(vec![self.event(name!("said"))])
    }
    fn abilities(&self) -> Option<&Rules> {
        self.rules.as_ref()
    }
    fn on_heard(
        &self,
        _: &ModuleContext<'_>,
        from: &Heard,
        events: &[Event],
        _: &mut DetRng,
    ) -> Vec<Event> {
        self.heard
            .lock()
            .unwrap()
            .push((from.clone(), events.len()));
        let echo = events
            .iter()
            .any(|e| matches!(e, Event::Module { name, .. } if *name == name!("echo")));
        if echo && !self.echoes_echoes {
            return Vec::new();
        }
        vec![self.event(name!("echo"))]
    }
}

fn game(talkers: Vec<Box<dyn Module>>) -> Game {
    let modules = talkers
        .iter()
        .map(|t| ModuleUse {
            module: t.id(),
            settings: Value::Unit,
        })
        .collect();
    let plan = PhasePlan {
        start: PhaseId(name!("only")),
        phases: vec![Phase {
            id: PhaseId(name!("only")),
            modules,
            exits: vec![Exit {
                when: Trigger::Advance,
                to: Transition::End,
            }],
        }],
    };
    Game::new(plan, talkers, 2).unwrap()
}

fn say(module: &str) -> Input {
    Input::Command(Command {
        actor: Actor::Facilitator,
        module: ModuleId::new(module).unwrap(),
        action: name!("say"),
        args: Value::Unit,
    })
}

fn names(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Module { module, name, .. } => Some(format!("{module}:{name}")),
            _ => None,
        })
        .collect()
}

#[test]
fn the_other_modules_hear_a_command_and_what_they_say_is_heard_in_turn() {
    let game = game(vec![
        Box::new(Talker::new("ann", false)),
        Box::new(Talker::new("bo", false)),
    ]);
    let mut a = Authority::new(&game, Seed::from_u64(1), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    let batch = a.submit(say("ann")).unwrap();
    // Bo hears Ann and echoes, and Ann hears the echo, which she doesn't echo back.
    assert_eq!(names(&batch.outcomes), ["ann:said", "bo:echo"]);
}

#[test]
fn hearing_stops_after_as_many_rounds_as_the_phase_has_modules() {
    let game = game(vec![
        Box::new(Talker::new("ann", true)),
        Box::new(Talker::new("bo", true)),
    ]);
    let mut a = Authority::new(&game, Seed::from_u64(1), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    let batch = a.submit(say("ann")).unwrap();
    assert_eq!(names(&batch.outcomes), ["ann:said", "bo:echo", "ann:echo"]);
}

#[test]
fn every_module_hears_a_correction_and_none_answers_without_abilities() {
    let game = game(vec![
        Box::new(Talker::new("ann", false)),
        Box::new(Talker::new("bo", false)),
    ]);
    let mut a = Authority::new(&game, Seed::from_u64(1), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    let batch = a
        .submit(Input::Edit {
            by: Actor::Facilitator,
            edit: Edit::Announce {
                about: Subject::Game,
                fact: hushfire_engine::id::Fact(name!("note")),
                value: Value::Unit,
            },
            reason: None,
        })
        .unwrap();
    assert_eq!(names(&batch.outcomes), ["ann:echo", "bo:echo"]);
    let rerun = hushfire_engine::engine::rerun(&game, a.log(), &Seed::from_u64(1)).unwrap();
    assert_eq!(
        rerun.checked,
        a.log().effective().len(),
        "replay runs the same hearing"
    );
}

/// The first module that runs abilities answers for the rules, so what a correction leads to happens once.
#[test]
fn one_module_answers_a_correction_for_the_rules() {
    let modules = [
        Talker::new("ann", false),
        Talker::with_rules("bo"),
        Talker::with_rules("cy"),
    ];
    let heard: Vec<_> = modules.iter().map(|t| Arc::clone(&t.heard)).collect();
    let game = game(modules.into_iter().map(|t| Box::new(t) as _).collect());
    let mut a = Authority::new(&game, Seed::from_u64(1), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    a.submit(Input::Edit {
        by: Actor::Facilitator,
        edit: Edit::Announce {
            about: Subject::Game,
            fact: hushfire_engine::id::Fact(name!("note")),
            value: Value::Unit,
        },
        reason: None,
    })
    .unwrap();
    let answers: Vec<_> = heard
        .iter()
        .map(|heard| {
            let heard = heard.lock().unwrap();
            heard.iter().find_map(|(from, _)| match from {
                Heard::Narrator { answers } => Some(*answers),
                Heard::Module(_) => None,
            })
        })
        .collect();
    assert_eq!(answers, [Some(false), Some(true), Some(false)]);
}
