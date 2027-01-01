//! The last shot decides from deaths the table was told of: a seat whose death nobody was told
//! of isn't offered its shot, and can be shot as the living can (ADR 0040).
//! Role names here are placeholders, not content.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::sync::Arc;

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::event::{Event, PlayerEvent};
use hushfire_engine::id::{AuthorityEpoch, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Edit, Input};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{EventDecl, Module, ModuleContext, Refusal};
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::projection::Projection;
use hushfire_engine::rng::{DetRng, Seed};
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Viewer, Visibility, VisibilityClass};
use hushfire_stdlib::day::{ALIVE, TEAM};
use hushfire_stdlib::last_shot::{
    LAST_SHOT, LAST_SHOT_MODULE as SHOT_MODULE, LAST_SHOT_READY, LAST_SHOT_TIMER, LastShot,
    NO_LAST_SHOT,
};
use hushfire_stdlib::setup::ROLE;
use serde_json::json;

const SHOOTER: u16 = 0;
const TARGET: u16 = 1;

const DEAL: ModuleId = ModuleId(name!("test-deal"));

/// Seat 0 holds the shot. Everyone else holds nothing.
#[derive(Debug)]
struct Deal;

impl Module for Deal {
    fn id(&self) -> ModuleId {
        DEAL
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![EventDecl::new(name!("dealt"), VisibilityClass::Public)]
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, _: &mut DetRng) -> Vec<Event> {
        let mut events = Vec::new();
        for seat in &ctx.state.seats {
            let role = if *seat == SeatId(SHOOTER) {
                "marksman"
            } else {
                "farmer"
            };
            for (fact, value) in [(ROLE, n(role)), (TEAM, n("village"))] {
                events.push(Event::TruthSet {
                    subject: Subject::Seat(*seat),
                    fact,
                    value,
                });
            }
        }
        events.push(Event::Module {
            module: DEAL,
            name: name!("dealt"),
            data: Value::Unit,
            visibility: Visibility::Public,
        });
        events
    }

    fn handle(
        &self,
        _: &ModuleContext<'_>,
        _: &Command,
        _: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        Err(Refusal(name!("unknown-action")))
    }
}

fn n(s: &str) -> Value {
    Value::Name(Name::new(s).unwrap())
}

fn rules() -> Rules {
    let def = json!({
        "roles": {
            "marksman": { "facets": { "team": { "name": "village" } }, "abilities": ["aim"] },
            "farmer": { "facets": { "team": { "name": "village" } }, "abilities": [] },
        },
        "abilities": [
            { "ability": {
                "id": "aim",
                "trigger": { "act": { "window": "any" } },
                "body": [
                    { "pick": { "var": "t", "from": { "players": null } } },
                    { "kill": { "target": { "get": "t" }, "cause": "shot" } },
                ],
            } },
        ],
    });
    Rules::compile(serde_json::from_value(def).unwrap()).unwrap()
}

fn exit(module: ModuleId, name: Name, to: Transition) -> Exit {
    Exit {
        when: Trigger::Event { module, name },
        to,
    }
}

/// `deal` → `day`, where the Narrator kills by hand and advances → `shot` → `after`.
fn game() -> Game {
    game_with(&[])
}

/// [`game`] with more settings for the last shot.
fn game_with(extra: &[(Name, Value)]) -> Game {
    let settings = [(name!("ability"), n("aim"))]
        .into_iter()
        .chain(extra.iter().cloned())
        .collect();
    let day = PhaseId(name!("day"));
    let shot = PhaseId(name!("shot"));
    let after = PhaseId(name!("after"));
    let plan = PhasePlan {
        start: PhaseId(name!("deal")),
        phases: vec![
            Phase {
                id: PhaseId(name!("deal")),
                modules: vec![ModuleUse {
                    module: DEAL,
                    settings: Value::Unit,
                }],
                exits: vec![exit(DEAL, name!("dealt"), Transition::To(day.clone()))],
            },
            Phase {
                id: day,
                modules: vec![],
                exits: vec![Exit {
                    when: Trigger::Advance,
                    to: Transition::To(shot.clone()),
                }],
            },
            Phase {
                id: shot,
                modules: vec![ModuleUse {
                    module: SHOT_MODULE,
                    settings: Value::Map(settings),
                }],
                exits: vec![
                    exit(SHOT_MODULE, LAST_SHOT, Transition::To(after.clone())),
                    exit(SHOT_MODULE, NO_LAST_SHOT, Transition::To(after.clone())),
                ],
            },
            Phase {
                id: after,
                modules: vec![],
                exits: vec![Exit {
                    when: Trigger::Advance,
                    to: Transition::End,
                }],
            },
        ],
    };
    let modules: Vec<Box<dyn Module>> = vec![
        Box::new(Deal),
        Box::new(LastShot::with_rules(Arc::new(rules()))),
    ];
    Game::new(plan, modules, 4).unwrap()
}

fn edit(edit: Edit) -> Input {
    Input::Edit {
        by: Actor::Facilitator,
        edit,
        reason: None,
    }
}

/// The Narrator kills `seat` by hand. The table is told only if `told`.
fn kill(a: &mut Authority<'_>, seat: u16, told: bool) {
    let about = Subject::Seat(SeatId(seat));
    let dead = Value::Bool(false);
    a.submit(edit(Edit::Truth {
        subject: about,
        fact: ALIVE,
        value: dead.clone(),
    }))
    .unwrap();
    if told {
        a.submit(edit(Edit::Announce {
            about,
            fact: ALIVE,
            value: dead,
        }))
        .unwrap();
    }
}

fn start(game: &Game) -> Authority<'_> {
    let mut a = Authority::new(game, Seed::from_u64(5), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    a
}

fn advance(a: &mut Authority<'_>) {
    a.submit(Input::Advance {
        by: Actor::Facilitator,
    })
    .unwrap();
}

fn shoot(a: &mut Authority<'_>, target: u16) -> Result<(), String> {
    a.submit(Input::Command(Command {
        actor: Actor::Seat(SeatId(SHOOTER)),
        module: SHOT_MODULE,
        action: name!("shoot"),
        args: Value::Seat(SeatId(target)),
    }))
    .map(|_| ())
    .map_err(|e| format!("{e:?}"))
}

/// The names of the last shot's public events.
fn public(a: &Authority<'_>) -> Vec<Name> {
    let Projection::Public(view) = a.project(Viewer::Public) else {
        panic!("not a public view");
    };
    view.events
        .into_iter()
        .filter_map(|e| match e {
            PlayerEvent::Module { module, name, .. } if module == SHOT_MODULE => Some(name),
            _ => None,
        })
        .collect()
}

#[test]
fn a_seat_whose_death_was_told_takes_its_shot() {
    let game = game();
    let mut a = start(&game);
    kill(&mut a, SHOOTER, true);
    advance(&mut a);
    assert_eq!(public(&a), [LAST_SHOT_READY]);
}

#[test]
fn a_seat_whose_death_nobody_was_told_of_isnt_offered_its_shot() {
    let game = game();
    let mut a = start(&game);
    kill(&mut a, SHOOTER, false);
    advance(&mut a);
    assert_eq!(
        public(&a),
        [NO_LAST_SHOT],
        "offering it would tell the table"
    );
}

#[test]
fn a_seat_whose_death_nobody_was_told_of_can_be_shot() {
    let game = game();
    let mut a = start(&game);
    kill(&mut a, SHOOTER, true);
    kill(&mut a, TARGET, false);
    advance(&mut a);
    assert_eq!(
        shoot(&mut a, TARGET),
        Ok(()),
        "refusing it would tell the shooter"
    );
    assert_eq!(public(&a), [LAST_SHOT_READY, LAST_SHOT]);
}

#[test]
fn a_seat_that_doesnt_shoot_in_time_has_passed() {
    let game = game_with(&[(name!("seconds"), Value::Int(30))]);
    let mut a = start(&game);
    kill(&mut a, SHOOTER, true);
    advance(&mut a);
    assert_eq!(a.state().deadlines[&LAST_SHOT_TIMER].seconds, 30);
    let time_up = Input::TimerFired {
        deadline: LAST_SHOT_TIMER,
    };
    a.submit(time_up.clone()).unwrap();
    assert_eq!(public(&a), [LAST_SHOT_READY, NO_LAST_SHOT]);
    assert!(shoot(&mut a, TARGET).is_err());

    // Someone who shoots in time ends it, and nobody waits for a shot nobody has.
    let mut a = start(&game);
    kill(&mut a, SHOOTER, true);
    advance(&mut a);
    shoot(&mut a, TARGET).unwrap();
    assert!(a.submit(time_up).is_err());
    let mut a = start(&game);
    advance(&mut a);
    assert_eq!(public(&a), [NO_LAST_SHOT]);
    assert!(a.state().deadlines.is_empty());
}

#[test]
fn a_last_shot_is_longer_when_a_player_needs_extra_time() {
    let game = game_with(&[(name!("seconds"), Value::Int(30))]);
    let mut a = start(&game);
    a.submit(Input::Edit {
        by: Actor::Facilitator,
        edit: Edit::ExtraTime {
            seat: SeatId(TARGET),
            percent: 50,
        },
        reason: None,
    })
    .unwrap();
    kill(&mut a, SHOOTER, true);
    advance(&mut a);
    assert_eq!(a.state().deadlines[&LAST_SHOT_TIMER].seconds, 45);
}
