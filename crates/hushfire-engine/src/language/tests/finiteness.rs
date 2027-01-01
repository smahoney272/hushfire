//! Every ability finishes, every chain stops within budget, and games built on the language
//! replay identically ([ADR 0007](../../../../../docs/adr/0007-ability-language.md)).

use std::collections::BTreeMap;

use proptest::prelude::*;
use serde_json::json;

use crate::engine::{Authority, Game, replay, rerun};
use crate::event::Event;
use crate::id::{AuthorityEpoch, BatchIndex, DeadlineId, ModuleId, Name, PhaseId, SeatId};
use crate::input::{Actor, Command, Input};
use crate::module::{EventDecl, Module, ModuleContext, Refusal};
use crate::name;
use crate::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use crate::rng::{DetRng, Seed};
use crate::state::GameState;
use crate::value::Value;

use super::super::ast::Edge;
use super::super::events::{self, ABILITIES};
use super::super::rules::{Rules, RulesDef};
use super::super::run::{self, CASCADE_BUDGET, Choices, Fire, Host, Prompts, Resolution};
use super::{Table, role, rules};

/// Two abilities that revive and kill each other forever.
fn ping_pong() -> Rules {
    rules(json!({
        "roles": { "a": role("good", "folk", &["raise", "strike"]) },
        "abilities": [
            { "ability": { "id": "raise", "trigger": { "event": { "event": "death" } }, "body": [
                { "become": { "target": { "field": { "of": "event", "field": "victim" } },
                              "set": { "alive": { "lit": { "bool": true } } } } }
            ] } },
            { "ability": { "id": "strike", "trigger": { "event": { "event": "revived" } }, "body": [
                { "kill": { "target": { "field": { "of": "event", "field": "seat" } } } }
            ] } },
        ],
    }))
}

#[test]
fn a_runaway_chain_stops_at_the_budget_and_what_happened_stands() {
    let mut t = Table::new(ping_pong(), &["a", "a"]);
    t.set(
        crate::layers::Subject::Seat(SeatId(1)),
        "alive",
        Value::Bool(false),
    );
    let done = t.happen(vec![Event::Module {
        module: ABILITIES,
        name: events::DEATH,
        data: Value::Map([(name!("victim"), Value::Seat(SeatId(1)))].into()),
        visibility: crate::visibility::Visibility::TruthOnly,
    }]);
    assert!(done.stopped);
    assert_eq!(done.fired, CASCADE_BUDGET);
    assert_eq!(t.raised(&events::CHAIN_STOPPED).len(), 1, "logged once");
    assert!(
        !t.rules.report().may_cascade.is_empty(),
        "and the loop was flagged at load"
    );
}

#[derive(Debug, Clone)]
enum Effect {
    Kill(u16),
    Revive(u16),
    Mark(u16),
    Emit(bool),
    Cancel,
}

#[derive(Debug, Clone)]
struct Gen {
    listens: usize,
    intercept: bool,
    effects: Vec<Effect>,
}

const EVENTS: [&str; 5] = ["death", "revived", "marked", "ping", "pong"];

fn effect() -> impl Strategy<Value = Effect> {
    prop_oneof![
        (0..4_u16).prop_map(Effect::Kill),
        (0..4_u16).prop_map(Effect::Revive),
        (0..4_u16).prop_map(Effect::Mark),
        any::<bool>().prop_map(Effect::Emit),
        Just(Effect::Cancel),
    ]
}

fn generated() -> impl Strategy<Value = Gen> {
    (
        0..EVENTS.len(),
        any::<bool>(),
        prop::collection::vec(effect(), 0..4),
    )
        .prop_map(|(listens, intercept, effects)| Gen {
            listens,
            intercept,
            effects,
        })
}

fn step(e: &Effect, intercept: bool) -> Option<serde_json::Value> {
    let lit = |s: u16| json!({ "lit": { "seat": s } });
    Some(match e {
        Effect::Kill(s) => json!({ "kill": { "target": lit(*s) } }),
        Effect::Revive(s) => {
            json!({ "become": { "target": lit(*s), "set": { "alive": { "lit": { "bool": true } } } } })
        }
        Effect::Mark(s) => json!({ "mark": { "on": lit(*s), "kind": "x" } }),
        Effect::Emit(p) => json!({ "emit": { "event": if *p { "ping" } else { "pong" } } }),
        Effect::Cancel if intercept => json!("cancel"),
        Effect::Cancel => return None,
    })
}

/// Rules of random abilities that react to each other, as a rule builder might make.
fn random_rules(gens: &[Gen]) -> Rules {
    let mut abilities = Vec::new();
    let mut ids = Vec::new();
    for (i, g) in gens.iter().enumerate() {
        let id = format!("a{i}");
        let kind = if g.intercept { "intercept" } else { "event" };
        let body: Vec<_> = g
            .effects
            .iter()
            .filter_map(|e| step(e, g.intercept))
            .collect();
        abilities.push(json!({ "ability": {
            "id": id,
            "trigger": { kind: { "event": EVENTS[g.listens] } },
            "body": body,
        } }));
        ids.push(id);
    }
    abilities.push(json!({ "ability": { "id": "start", "trigger": { "phase": { "phase": "night" } },
        "body": [{ "emit": { "event": "ping" } }, { "kill": { "target": { "lit": { "seat": 0 } } } }] } }));
    ids.push("start".into());
    let def: RulesDef = serde_json::from_value(json!({
        "roles": { "r": { "abilities": ids } },
        "abilities": abilities,
        "decls": { "events": { "ping": "truth-only", "pong": "truth-only" } },
    }))
    .unwrap();
    Rules::compile(def).unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    /// Random reacting abilities always finish within budget, give the same result every run,
    /// and their events apply cleanly to the state they started from.
    #[test]
    fn random_abilities_finish_within_budget_and_are_deterministic(
        gens in prop::collection::vec(generated(), 0..8),
        seed in any::<u64>(),
    ) {
        let rules = random_rules(&gens);
        let mut state = GameState::new(4);
        for s in 0..4 {
            state.apply(&Event::TruthSet {
                subject: crate::layers::Subject::Seat(SeatId(s)),
                fact: crate::id::Fact(name!("role")),
                value: Value::Name(name!("r")),
            }, BatchIndex(0)).unwrap();
        }
        state.apply(&Event::PhaseEntered {
            phase: PhaseId(name!("night")),
            entry: crate::event::PhaseEntry::Next,
        }, BatchIndex(0)).unwrap();
        let counters = BTreeMap::new();
        let choices = Choices::default();
        let host = Host {
            rules: &rules,
            history: &[],
            counters: &counters,
            choices: &choices,
            prompts: Prompts::Defaults,
            facilitator: false,
            at: BatchIndex(1),
        };
        let fire = Fire::Phase { phase: PhaseId(name!("night")), edge: Edge::Start };
        let run_once = || {
            let mut rng = DetRng::for_batch(&Seed::from_u64(seed), BatchIndex(1));
            run::resolve(&host, &state, &fire, &mut rng).unwrap()
        };
        let first = run_once();
        prop_assert_eq!(&first, &run_once());
        let Resolution::Done(done) = first else { panic!("defaults never ask") };
        prop_assert!(done.fired <= CASCADE_BUDGET);
        let stops = done.events.iter().filter(|e| matches!(e,
            Event::Module { name, .. } if *name == events::CHAIN_STOPPED)).count();
        prop_assert_eq!(stops, usize::from(done.stopped));
        let mut replayed = state.clone();
        for e in &done.events {
            replayed.apply(e, BatchIndex(1)).unwrap();
        }
    }
}

/// A module that runs abilities, as the night and day modules will: phase starts fire phase
/// abilities, and an `act` command activates one.
#[derive(Debug)]
struct Abilities(Rules);

impl Abilities {
    fn run(
        &self,
        ctx: &ModuleContext<'_>,
        fire: &Fire,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let counters = BTreeMap::new();
        let choices = Choices::default();
        let host = Host {
            rules: &self.0,
            history: &[],
            counters: &counters,
            choices: &choices,
            prompts: Prompts::Defaults,
            facilitator: false,
            at: ctx.at,
        };
        match run::resolve(&host, ctx.state, fire, rng) {
            Ok(Resolution::Done(done)) => Ok(done.events),
            _ => Err(Refusal(name!("not-now"))),
        }
    }
}

impl Module for Abilities {
    fn id(&self) -> ModuleId {
        ABILITIES
    }
    fn events(&self) -> Vec<EventDecl> {
        events::declared(&self.0)
    }
    fn on_enter(&self, ctx: &ModuleContext<'_>, rng: &mut DetRng) -> Vec<Event> {
        let fire = Fire::Phase {
            phase: ctx.phase.clone(),
            edge: Edge::Start,
        };
        self.run(ctx, &fire, rng).unwrap_or_default()
    }
    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let Actor::Seat(seat) = command.actor else {
            return Err(Refusal(name!("not-allowed")));
        };
        let ability = command
            .args
            .as_name()
            .ok_or(Refusal(name!("bad-args")))?
            .clone();
        self.run(
            ctx,
            &Fire::Act {
                seat,
                ability,
                even_if_dead: false,
            },
            rng,
        )
    }
}

fn game() -> Game {
    let rules = rules(json!({
        "roles": {
            "warden": role("good", "folk", &["shield"]),
            "fiend": role("evil", "fiend", &["strike", "gather"]),
            "villager": role("good", "folk", &["count"]),
        },
        "abilities": [
            super::preset("shield", "shield", json!({})),
            super::preset("strike", "night-strike", json!({})),
            super::preset("gather", "gather-then-strike", json!({})),
            super::preset("count", "count-neighbours", json!({
                "team": { "expr": { "name": "evil" } }, "kind": { "expr": { "name": "fiend" } },
            })),
            super::preset("protected", "protect-markers", json!({})),
            { "ability": { "id": "deal", "trigger": { "phase": { "phase": "setup" } }, "body": [
                { "each": { "var": "s", "set": { "players": null }, "body": [
                    { "pick": { "var": "r", "from": { "of": [{ "name": "warden" }, { "name": "fiend" }, { "name": "villager" }] }, "by": "rand" } },
                    { "become": { "target": { "get": "s" }, "set": { "role": { "get": "r" } } } }
                ] } }
            ] } },
        ],
        "game-abilities": ["protected", "deal"],
    }));
    let phase = |id: &'static str, next: &'static str| Phase {
        id: PhaseId(Name::new(id).unwrap()),
        modules: vec![ModuleUse {
            module: ABILITIES,
            settings: Value::Unit,
        }],
        exits: vec![
            Exit {
                when: Trigger::Advance,
                to: Transition::To(PhaseId(Name::new(next).unwrap())),
            },
            Exit {
                when: Trigger::Deadline(DeadlineId(name!("end"))),
                to: Transition::End,
            },
        ],
    };
    let plan = PhasePlan {
        start: PhaseId(name!("setup")),
        phases: vec![
            phase("setup", "night"),
            phase("night", "day"),
            phase("day", "night"),
        ],
    };
    Game::new(plan, vec![Box::new(Abilities(rules))], 5).unwrap()
}

#[derive(Debug, Clone)]
enum Move {
    Advance,
    Act(u16),
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// A game played through the authority rebuilds from its log, and its inputs re-run to the
    /// same outcomes.
    #[test]
    fn games_built_on_abilities_replay_identically(
        seed in any::<u64>(),
        moves in prop::collection::vec(prop_oneof![
            2 => Just(Move::Advance),
            1 => (0..5_u16).prop_map(Move::Act),
        ], 0..16),
    ) {
        let game = game();
        let mut authority = Authority::new(&game, Seed::from_u64(seed), AuthorityEpoch(0), None);
        authority.submit(Input::Start).unwrap();
        for m in &moves {
            let input = match m {
                Move::Advance => Input::Advance { by: Actor::Facilitator },
                Move::Act(s) => Input::Command(Command {
                    actor: Actor::Seat(SeatId(*s)),
                    module: ABILITIES,
                    action: name!("act"),
                    args: Value::Name(name!("gather")),
                }),
            };
            let _ = authority.submit(input);
        }
        prop_assert_eq!(&replay(authority.log()).unwrap(), authority.state());
        prop_assert!(rerun(&game, authority.log(), &Seed::from_u64(seed)).is_ok());
    }
}
