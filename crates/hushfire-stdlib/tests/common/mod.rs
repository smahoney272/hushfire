//! A game with only a setup phase, for the setup module's integration tests.

#![allow(
    clippy::unwrap_used,
    unreachable_pub,
    dead_code,
    reason = "shared test helpers; each test file uses only some of them"
)]

use std::collections::BTreeMap;

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::id::{AuthorityEpoch, Fact, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::rng::Seed;
use hushfire_engine::value::Value;
use hushfire_stdlib::setup::module::{ALL_SEEN, SETUP_FAILED};
use hushfire_stdlib::setup::{ROLE, RoleId, SETUP, SetupConfig, SetupModule, TEAM};

pub const SETUP_PHASE: PhaseId = PhaseId(name!("setup"));
pub const PLAY: PhaseId = PhaseId(name!("play"));

pub fn config() -> SetupConfig {
    serde_json::from_str(include_str!("../fixtures/setup.json")).unwrap()
}

/// How the setup phase is set up.
#[derive(Debug, Clone, Copy)]
pub enum Mode {
    Random,
    /// At random, with a minute to read roles.
    RandomTimed,
    RandomReviewed,
    ByHand,
    /// By hand without review, which the module refuses.
    ByHandUnreviewed,
}

fn settings(mode: Mode) -> Value {
    let (deal, review) = match mode {
        Mode::Random => return Value::Unit,
        Mode::RandomTimed => {
            let seconds = (name!("seconds"), Value::Int(60));
            return Value::Map(BTreeMap::from([seconds]));
        }
        Mode::RandomReviewed => ("random", true),
        Mode::ByHand => ("by-hand", true),
        Mode::ByHandUnreviewed => ("by-hand", false),
    };
    Value::Map(BTreeMap::from([
        (name!("deal"), Value::Name(Name::new(deal).unwrap())),
        (name!("review"), Value::Bool(review)),
    ]))
}

/// `setup` → (everyone has seen their role) → `play` → (advance) → end. A failed setup ends the
/// game.
pub fn game(seats: u16, mode: Mode) -> Game {
    game_with(seats, mode, config())
}

/// [`game`] with another setup.
pub fn game_with(seats: u16, mode: Mode, config: SetupConfig) -> Game {
    let plan = PhasePlan {
        start: SETUP_PHASE,
        phases: vec![
            Phase {
                id: SETUP_PHASE,
                modules: vec![ModuleUse {
                    module: SETUP,
                    settings: settings(mode),
                }],
                exits: vec![
                    Exit {
                        when: Trigger::Event {
                            module: SETUP,
                            name: ALL_SEEN,
                        },
                        to: Transition::To(PLAY),
                    },
                    Exit {
                        when: Trigger::Event {
                            module: SETUP,
                            name: SETUP_FAILED,
                        },
                        to: Transition::End,
                    },
                ],
            },
            Phase {
                id: PLAY,
                modules: vec![],
                exits: vec![Exit {
                    when: Trigger::Advance,
                    to: Transition::End,
                }],
            },
        ],
    };
    let module = SetupModule::new(config).unwrap();
    Game::new(plan, vec![Box::new(module)], seats).unwrap()
}

pub fn authority(game: &Game, seed: u64) -> Authority<'_> {
    Authority::new(game, Seed::from_u64(seed), AuthorityEpoch(0), None)
}

pub fn command(actor: Actor, action: &str, args: Value) -> Input {
    Input::Command(Command {
        actor,
        module: SETUP,
        action: Name::new(action).unwrap(),
        args,
    })
}

pub fn narrator(action: &str, args: &[(&str, Value)]) -> Input {
    let args = args
        .iter()
        .map(|(k, v)| (Name::new(*k).unwrap(), v.clone()))
        .collect();
    command(Actor::Facilitator, action, Value::Map(args))
}

pub fn seen(seat: u16) -> Input {
    command(Actor::Seat(SeatId(seat)), "seen", Value::Unit)
}

pub fn role_name(s: &str) -> Value {
    Value::Name(Name::new(s).unwrap())
}

fn seat_fact(authority: &Authority<'_>, seat: SeatId, fact: &Fact) -> Option<Value> {
    authority
        .state()
        .truth
        .get(Subject::Seat(seat), fact)
        .cloned()
}

/// Each seat's dealt role, from the truth layer.
pub fn roles(authority: &Authority<'_>) -> BTreeMap<SeatId, RoleId> {
    authority
        .state()
        .seats
        .iter()
        .filter_map(|s| {
            let role = seat_fact(authority, *s, &ROLE)?;
            Some((*s, RoleId(role.as_name()?.clone())))
        })
        .collect()
}

/// A seat's dealt team, from the truth layer.
pub fn team(authority: &Authority<'_>, seat: SeatId) -> Option<Name> {
    seat_fact(authority, seat, &TEAM)?.as_name().cloned()
}
