//! The engine holds modules to their declarations.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use hushfire_engine::engine::{Authority, Fault, Game, GameError, Rejection};
use hushfire_engine::event::{Event, PhaseEntry};
use hushfire_engine::id::{AuthorityEpoch, BatchIndex, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Input};
use hushfire_engine::language::rules::{Rules, RulesDef};
use hushfire_engine::module::{EventDecl, Module, ModuleContext, Refusal};
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, PlanError, Transition, Trigger};
use hushfire_engine::projection::{PublicView, SeatView};
use hushfire_engine::rng::{DetRng, Seed};
use hushfire_engine::screen::check::problems;
use hushfire_engine::screen::prompt::{Args, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

/// A module that publishes whatever event it's built with, whenever it gets a command.
#[derive(Debug)]
struct Emits(Event);

impl Module for Emits {
    fn id(&self) -> ModuleId {
        ModuleId(name!("emitter"))
    }
    fn events(&self) -> Vec<EventDecl> {
        vec![EventDecl::new(name!("said"), VisibilityClass::Public)]
    }
    fn handle(
        &self,
        _: &ModuleContext<'_>,
        _: &Command,
        _: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        Ok(vec![self.0.clone()])
    }
}

/// A module whose entry step loops the game straight back into its own phase.
#[derive(Debug)]
struct Loops;

impl Module for Loops {
    fn id(&self) -> ModuleId {
        ModuleId(name!("looper"))
    }
    fn events(&self) -> Vec<EventDecl> {
        vec![EventDecl::new(name!("again"), VisibilityClass::Public)]
    }
    fn on_enter(&self, _: &ModuleContext<'_>, _: &mut DetRng) -> Vec<Event> {
        vec![Event::Module {
            module: self.id(),
            name: name!("again"),
            data: Value::Unit,
            visibility: Visibility::Public,
        }]
    }
    fn handle(
        &self,
        _: &ModuleContext<'_>,
        _: &Command,
        _: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        Err(Refusal(name!("no")))
    }
}

fn one_phase(module: &str, exits: Vec<Exit>) -> PhasePlan {
    PhasePlan {
        start: PhaseId(name!("only")),
        phases: vec![Phase {
            id: PhaseId(name!("only")),
            modules: vec![ModuleUse {
                module: ModuleId::new(module).unwrap(),
                settings: Value::Unit,
            }],
            exits,
        }],
    }
}

fn advance_ends() -> Vec<Exit> {
    vec![Exit {
        when: Trigger::Advance,
        to: Transition::End,
    }]
}

fn outcome(event: Event) -> Result<Vec<Event>, Rejection> {
    let game = Game::new(
        one_phase("emitter", advance_ends()),
        vec![Box::new(Emits(event))],
        2,
    )
    .unwrap();
    let seed = Seed::from_u64(0);
    let mut state = GameState::new(2);
    for e in game
        .decide(&state, &[], BatchIndex(0), &Input::Start, &seed)
        .unwrap()
    {
        state.apply(&e, BatchIndex(0)).unwrap();
    }
    let command = Input::Command(Command {
        actor: Actor::Seat(SeatId(0)),
        module: ModuleId(name!("emitter")),
        action: name!("say"),
        args: Value::Unit,
    });
    game.decide(&state, &[], BatchIndex(1), &command, &seed)
}

fn module_event(module: &str, name: &str, visibility: Visibility) -> Event {
    Event::Module {
        module: ModuleId::new(module).unwrap(),
        name: Name::new(name).unwrap(),
        data: Value::Unit,
        visibility,
    }
}

#[test]
fn a_declared_event_passes() {
    let event = module_event("emitter", "said", Visibility::Public);
    assert_eq!(outcome(event.clone()), Ok(vec![event]));
}

#[test]
fn an_undeclared_event_is_a_fault() {
    assert!(matches!(
        outcome(module_event("emitter", "shouted", Visibility::Public)),
        Err(Rejection::Fault(Fault::UndeclaredEvent { .. }))
    ));
}

#[test]
fn an_event_more_private_or_public_than_declared_is_a_fault() {
    assert!(matches!(
        outcome(module_event("emitter", "said", Visibility::seat(SeatId(1)))),
        Err(Rejection::Fault(Fault::WrongVisibility { .. }))
    ));
}

#[test]
fn an_event_in_another_modules_name_is_a_fault() {
    assert!(matches!(
        outcome(module_event("someone-else", "said", Visibility::Public)),
        Err(Rejection::Fault(Fault::ForeignEvent { .. }))
    ));
}

#[test]
fn only_the_engine_changes_phases_or_ends_the_game() {
    for event in [
        Event::GameEnded,
        Event::PhaseEntered {
            phase: PhaseId(name!("only")),
            entry: PhaseEntry::Next,
        },
        Event::ChainStopped,
    ] {
        assert!(matches!(
            outcome(event),
            Err(Rejection::Fault(Fault::EngineOnlyEvent(_)))
        ));
    }
}

#[test]
fn an_event_about_a_missing_seat_is_a_fault() {
    assert!(matches!(
        outcome(Event::Told {
            seat: SeatId(7),
            about: hushfire_engine::layers::Subject::Game,
            fact: hushfire_engine::id::Fact(name!("x")),
            look: hushfire_engine::layers::Look {
                truth: Value::Unit,
                shown: Value::Unit,
                chosen_by: hushfire_engine::layers::Chooser::Truth,
            },
        }),
        Err(Rejection::Fault(Fault::Apply(_)))
    ));
}

#[test]
fn a_runaway_chain_is_stopped_and_logged() {
    let exits = vec![
        Exit {
            when: Trigger::Event {
                module: ModuleId(name!("looper")),
                name: name!("again"),
            },
            to: Transition::To(PhaseId(name!("only"))),
        },
        Exit {
            when: Trigger::Advance,
            to: Transition::End,
        },
    ];
    let game = Game::new(one_phase("looper", exits), vec![Box::new(Loops)], 1).unwrap();
    let events = game
        .decide(
            &GameState::new(1),
            &[],
            BatchIndex(0),
            &Input::Start,
            &Seed::from_u64(0),
        )
        .unwrap();
    assert_eq!(events.last(), Some(&Event::ChainStopped));
    let entered = events
        .iter()
        .filter(|e| matches!(e, Event::PhaseEntered { .. }))
        .count();
    assert_eq!(entered, hushfire_engine::engine::MAX_TRANSITIONS_PER_INPUT);
}

#[test]
fn a_bad_plan_or_duplicate_module_stops_setup() {
    let missing = Game::new(one_phase("ghost", advance_ends()), vec![], 2).unwrap_err();
    assert_eq!(
        missing,
        GameError::Plan(vec![PlanError::UnknownModule {
            phase: PhaseId(name!("only")),
            module: ModuleId(name!("ghost")),
        }])
    );
    let dup = Game::new(
        one_phase("looper", advance_ends()),
        vec![Box::new(Loops), Box::new(Loops)],
        2,
    )
    .unwrap_err();
    assert_eq!(dup, GameError::DuplicateModule(ModuleId(name!("looper"))));
}

/// A module that runs abilities, and when it starts publishes what it's built with in the
/// language's name.
#[derive(Debug)]
struct Speaks(Rules, Event);

impl Module for Speaks {
    fn id(&self) -> ModuleId {
        ModuleId(name!("speaker"))
    }
    fn events(&self) -> Vec<EventDecl> {
        Vec::new()
    }
    fn on_enter(&self, ctx: &ModuleContext<'_>, _: &mut DetRng) -> Vec<Event> {
        // Every module sees what came before it, this batch included.
        assert!(matches!(ctx.history, [Event::PhaseEntered { .. }]));
        vec![self.1.clone()]
    }
    fn handle(
        &self,
        _: &ModuleContext<'_>,
        _: &Command,
        _: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        Err(Refusal(name!("no")))
    }
    fn abilities(&self) -> Option<&Rules> {
        Some(&self.0)
    }
}

fn spoken(event: Event) -> Result<Vec<Event>, Rejection> {
    let rules = Rules::compile(RulesDef::default()).unwrap();
    let game = Game::new(
        one_phase("speaker", advance_ends()),
        vec![Box::new(Speaks(rules, event))],
        2,
    )
    .unwrap();
    let seed = Seed::from_u64(0);
    game.decide(&GameState::new(2), &[], BatchIndex(0), &Input::Start, &seed)
}

#[test]
fn a_module_that_runs_abilities_may_publish_the_languages_events() {
    let death = module_event("abilities", "death", Visibility::TruthOnly);
    assert_eq!(spoken(death.clone()).unwrap().last(), Some(&death));
}

#[test]
fn the_languages_events_are_held_to_their_declarations() {
    assert!(matches!(
        spoken(module_event("abilities", "death", Visibility::Public)),
        Err(Rejection::Fault(Fault::WrongVisibility { .. }))
    ));
    assert!(matches!(
        spoken(module_event("abilities", "said", Visibility::Public)),
        Err(Rejection::Fault(Fault::UndeclaredEvent { .. }))
    ));
}

#[test]
fn a_module_without_abilities_cant_speak_for_them() {
    assert!(matches!(
        outcome(module_event("abilities", "death", Visibility::TruthOnly)),
        Err(Rejection::Fault(Fault::ForeignEvent { .. }))
    ));
}

/// A module that takes no settings but the number it's built with.
#[derive(Debug)]
struct Picky(&'static str, i64);

impl Module for Picky {
    fn id(&self) -> ModuleId {
        ModuleId::new(self.0).unwrap()
    }
    fn events(&self) -> Vec<EventDecl> {
        Vec::new()
    }
    fn handle(
        &self,
        _: &ModuleContext<'_>,
        _: &Command,
        _: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        Err(Refusal(name!("no")))
    }
    fn check_settings(&self, _: &PhaseId, settings: &Value) -> Result<(), String> {
        if *settings == Value::Int(self.1) {
            Ok(())
        } else {
            Err(format!("only {} will do", self.1))
        }
    }
}

#[test]
fn each_modules_settings_are_checked_by_that_module() {
    let (one, two) = (Picky("one", 1), Picky("two", 2));
    let modules: [&dyn Module; 2] = [&one, &two];
    let with = |settings: [i64; 2]| {
        let mut plan = one_phase("one", advance_ends());
        plan.phases[0].modules = ["one", "two"]
            .into_iter()
            .zip(settings)
            .map(|(module, settings)| ModuleUse {
                module: ModuleId::new(module).unwrap(),
                settings: Value::Int(settings),
            })
            .collect();
        plan
    };
    assert_eq!(with([1, 2]).check_settings(&modules), Ok(()));
    assert_eq!(
        with([1, 1]).check_settings(&modules),
        Err(vec![PlanError::BadSettings {
            phase: PhaseId(name!("only")),
            module: ModuleId(name!("two")),
            problem: "only 2 will do".to_owned(),
        }])
    );
}

/// A module whose prompts, to players and to the host, are for something it always refuses.
#[derive(Debug)]
struct Stubborn;

impl Stubborn {
    fn offer() -> Offer {
        Offer {
            prompt: Prompt::offered(
                "ask",
                name!("ask"),
                PromptKind::one_seat(vec![SeatId(0)]),
                Text::new("ask"),
            ),
            reply: Reply::new(name!("ask"), Args::Answer),
        }
    }
}

impl Module for Stubborn {
    fn id(&self) -> ModuleId {
        ModuleId(name!("stubborn"))
    }
    fn events(&self) -> Vec<EventDecl> {
        Vec::new()
    }
    fn handle(
        &self,
        _: &ModuleContext<'_>,
        _: &Command,
        _: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        Err(Refusal(name!("no")))
    }
    fn prompts(&self, _: &SeatView, _: &Value) -> Vec<Offer> {
        vec![Self::offer()]
    }
    fn host(&self, _: &PublicView, _: &Value) -> Vec<Offer> {
        vec![Self::offer()]
    }
}

/// The check that every game's tests use for its screens.
#[test]
fn the_screen_check_finds_prompts_whose_answers_are_refused() {
    let game = || {
        Game::new(
            one_phase("stubborn", advance_ends()),
            vec![Box::new(Stubborn)],
            2,
        )
        .unwrap()
    };
    let found = |game: &Game| {
        let mut authority = Authority::new(game, Seed::from_u64(0), AuthorityEpoch(0), None);
        authority.submit(Input::Start).unwrap();
        problems(&authority)
    };
    let refused = found(&game());
    assert!(refused.iter().any(|p| p.contains("can't answer")));
    assert!(!refused.iter().any(|p| p.contains("the host can't answer")));
    let refused = found(&game().with_host());
    assert!(refused.iter().any(|p| p.contains("the host can't answer")));
}
