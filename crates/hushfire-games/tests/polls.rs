//! A small pack where a poll decides which way the plan goes, from its files to the end: its words
//! compile, and abilities hear what won.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::collections::BTreeMap;

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::id::{AuthorityEpoch, Name, SeatId};
use hushfire_engine::input::{Actor, Command, Input};
use hushfire_engine::language::store;
use hushfire_engine::name;
use hushfire_engine::rng::Seed;
use hushfire_engine::state::PhaseStatus;
use hushfire_engine::value::Value;
use hushfire_games::pack::{build_played, compile_files};
use hushfire_schema::modifier::Played;
use hushfire_schema::narrator::RunBy;
use hushfire_stdlib::polls::POLLS;

const PACK: &str = "
id: river-road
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
  river:
    polls: { seconds: 30 }
plan:
  start: setup
  phases:
    - id: setup
      modules: [{ module: setup }]
      exits:
        - when: { event: { module: setup, name: all-seen } }
          then: { to: river }
        - when: { event: { module: setup, name: setup-failed } }
          then: end
    - id: river
      modules:
        - module: polls
          settings: { question: cross, answers: [yes, no, wait], passes: yes }
      exits:
        - when: { event: { module: polls, name: poll-passed } }
          then: end
        - when: { event: { module: polls, name: poll-failed } }
          then: { to: river }
";

const SETUP: &str = "
players: { min: 5, max: 5 }
roles: [warden, smuggler]
settings:
  max-copies: { warden: 4 }
  counts:
    - { players: 5, wardens: 4, smugglers: 1 }
";

/// Every warden is marked each time they stay.
const WARDEN: &str = "
team: wardens
abilities:
  - ability:
      id: stayed
      trigger: { event: { event: poll-failed, filter: { cmp: [{ field: { of: event, field: question } }, eq, { name: cross }] } } }
      body:
        - mark: { on: me, kind: stayed }
";

const ENGLISH: &str = "
pack-name = River road
pack-description = Decide together whether to cross.
team-wardens = Wardens
team-smugglers = Smugglers
role-warden = Warden
role-warden-rules = Find the smuggler.
role-smuggler = Smuggler
role-smuggler-rules = Don't be found.
setup-five = Five
phase-setup = Setup
phase-river = River
question-cross = Do we cross the river?
answer-wait = Wait
";

fn game() -> Game {
    let files: BTreeMap<String, Vec<u8>> = [
        ("pack.yaml", PACK),
        ("setups/five.yaml", SETUP),
        ("roles/warden.yaml", WARDEN),
        ("roles/smuggler.yaml", "team: smugglers\n"),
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

fn answer(a: &mut Authority<'_>, given: [&str; 5]) {
    for (seat, answer) in (0..).zip(given) {
        a.submit(Input::Command(Command {
            actor: Actor::Seat(SeatId(seat)),
            module: POLLS,
            action: name!("answer"),
            args: Value::Name(Name::new(answer).unwrap()),
        }))
        .unwrap();
    }
}

#[test]
fn a_poll_decides_which_way_the_plan_goes() {
    let game = game();
    let mut a = Authority::new(&game, Seed::from_u64(3), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    let deadline = a.state().deadlines.keys().next().unwrap().clone();
    a.submit(Input::TimerFired { deadline }).unwrap();
    let stayed = |a: &Authority<'_>| -> i64 {
        let marks = |seat: &SeatId| store::count_markers(a.state(), *seat, &name!("stayed"));
        a.state().seats.iter().map(marks).sum()
    };
    answer(&mut a, ["yes", "yes", "no", "no", "wait"]);
    assert_eq!(stayed(&a), 4, "a tie, which each warden's ability heard");
    answer(&mut a, ["yes", "yes", "yes", "no", "wait"]);
    assert_eq!(a.state().phase, PhaseStatus::Ended);
}
