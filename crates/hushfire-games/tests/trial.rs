//! A small pack where the vote only decides who is tried, from its files to the verdict: abilities
//! hear a trial, and going back to the vote after an acquittal works.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::collections::BTreeMap;

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::id::{AuthorityEpoch, ModuleId, Name, SeatId};
use hushfire_engine::input::{Actor, Command, Input};
use hushfire_engine::language::store;
use hushfire_engine::name;
use hushfire_engine::rng::Seed;
use hushfire_engine::state::PhaseStatus;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_games::pack::{build_played, compile_files};
use hushfire_schema::modifier::Played;
use hushfire_schema::narrator::RunBy;
use hushfire_stdlib::day::trial::TRIAL;
use hushfire_stdlib::day::vote::VOTE;

const PACK: &str = "
id: court-day
version: 0.1.0
licence: CC0-1.0
provenance: original
rating: everyone
base-language: en
teams: [wardens, smugglers]
narrator: optional
without-narrator:
  setup:
    setup: { deal: random, review: false, seconds: 60 }
  day:
    vote: { seconds: 60 }
  court:
    trial: { defence: 30, seconds: 30 }
plan:
  start: setup
  phases:
    - id: setup
      modules: [{ module: setup }]
      exits:
        - when: { event: { module: setup, name: all-seen } }
          then: { to: day }
        - when: { event: { module: setup, name: setup-failed } }
          then: end
    - id: day
      modules:
        - module: vote
          settings: { kind: choose, needed: more-than-half, outcome: announce }
      exits:
        - when: { event: { module: vote, name: chosen } }
          then: { to: court }
        - when: { event: { module: vote, name: none-chosen } }
          then: { to: day }
    - id: court
      modules:
        - module: trial
          settings: { reveal: role }
      exits:
        - when: { event: { module: trial, name: convicted } }
          then: { to: dusk }
        - when: { event: { module: trial, name: acquitted } }
          then: { to: day }
        - when: { event: { module: trial, name: trial-dropped } }
          then: { to: dusk }
    - id: dusk
      modules:
        - module: end-check
          settings:
            rules:
              - { wins: wardens, when: none-left, of: smugglers }
              - { wins: smugglers, when: at-least-half }
      exits:
        - when: { event: { module: end-check, name: team-won } }
          then: end
        - when: { event: { module: end-check, name: game-continues } }
          then: { to: day }
        - when: { event: { module: end-check, name: game-drawn } }
          then: end
";

const SETUP: &str = "
players: { min: 5, max: 5 }
roles: [warden, smuggler]
settings:
  max-copies: { warden: 4 }
  counts:
    - { players: 5, wardens: 4, smugglers: 1 }
";

/// Whoever is let go carries a marker from then on.
const RULES: &str = "
game-abilities:
  - ability:
      id: let-go
      trigger: { event: { event: acquitted } }
      body:
        - mark: { on: { field: { of: event, field: seat } }, kind: cleared }
";

const ENGLISH: &str = "
pack-name = Court day
pack-description = Accuse someone, and then hear them out.
team-wardens = Wardens
team-smugglers = Smugglers
role-warden = Warden
role-warden-rules = Find the smuggler.
role-smuggler = Smuggler
role-smuggler-rules = Don't be found.
setup-five = Five
phase-setup = Setup
phase-day = Day
phase-court = Court
phase-dusk = Dusk
";

fn game() -> Game {
    let files: BTreeMap<String, Vec<u8>> = [
        ("pack.yaml", PACK),
        ("setups/five.yaml", SETUP),
        ("roles/warden.yaml", "team: wardens\n"),
        ("roles/smuggler.yaml", "team: smugglers\n"),
        ("rules/court.yaml", RULES),
        ("i18n/en.ftl", ENGLISH),
    ]
    .into_iter()
    .map(|(path, text)| (path.to_owned(), text.as_bytes().to_vec()))
    .collect();
    let output = compile_files(&files).unwrap_or_else(|e| panic!("{e}"));
    let played = Played {
        by: RunBy::Rules,
        ..Played::default()
    };
    build_played(&output.compiled.pack, "five", 5, &played).unwrap()
}

fn sends(a: &mut Authority<'_>, seat: u16, module: ModuleId, action: Name, args: Value) {
    a.submit(Input::Command(Command {
        actor: Actor::Seat(SeatId(seat)),
        module,
        action,
        args,
    }))
    .unwrap();
}

fn phase(a: &Authority<'_>) -> String {
    match &a.state().phase {
        PhaseStatus::In { phase, .. } => phase.to_string(),
        other => panic!("not in a phase: {other:?}"),
    }
}

fn alive(a: &Authority<'_>, seat: u16) -> bool {
    let table = a.view(Viewer::Public).table;
    let found = table.seats.iter().find(|s| s.seat == SeatId(seat));
    found.unwrap().alive
}

/// Everyone else votes for seat 0, who gives up their defence.
fn accuse(a: &mut Authority<'_>) {
    assert_eq!(phase(a), "day");
    for seat in 1..5 {
        if phase(a) == "day" {
            sends(a, seat, VOTE, name!("vote"), Value::Seat(SeatId(0)));
        }
    }
    if phase(a) == "day" {
        let deadline = a.state().deadlines.keys().next().unwrap().clone();
        a.submit(Input::TimerFired { deadline }).unwrap();
    }
    assert_eq!(phase(a), "court");
    assert!(alive(a, 0), "the vote only chose who is tried");
    sends(a, 0, TRIAL, name!("rest"), Value::Unit);
}

fn judge(a: &mut Authority<'_>, verdict: &Name) {
    for seat in 1..5 {
        let verdict = Value::Name(verdict.clone());
        sends(a, seat, TRIAL, name!("judge"), verdict);
    }
}

#[test]
fn a_player_let_go_can_be_tried_again_and_convicted() {
    let game = game();
    let mut a = Authority::new(&game, Seed::from_u64(3), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    let deadline = a.state().deadlines.keys().next().unwrap().clone();
    a.submit(Input::TimerFired { deadline }).unwrap();

    let cleared = |a: &Authority<'_>| store::count_markers(a.state(), SeatId(0), &name!("cleared"));
    accuse(&mut a);
    judge(&mut a, &name!("innocent"));
    assert_eq!(phase(&a), "day", "the voting goes on");
    assert!(alive(&a, 0));
    assert_eq!(cleared(&a), 1, "an ability heard the acquittal");

    accuse(&mut a);
    judge(&mut a, &name!("guilty"));
    assert!(!alive(&a, 0));
    assert_eq!(cleared(&a), 1);
}
