//! A small pack of claims and challenges, from its files to a finished game: abilities make
//! whoever loses a challenge pay for it, and carry the actions out.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::id::{AuthorityEpoch, Fact, Name, SeatId};
use hushfire_engine::input::{Actor, Command, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::rng::Seed;
use hushfire_engine::state::PhaseStatus;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_games::pack::{build_played, compile_files};
use hushfire_schema::modifier::Played;
use hushfire_schema::narrator::RunBy;
use hushfire_stdlib::bluffs::{BLUFF_TIMER, BLUFFS};

const PACK: &str = "
id: toll-road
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
  turn:
    bluffs: { seconds: 30 }
plan:
  start: setup
  phases:
    - id: setup
      modules: [{ module: setup }]
      exits:
        - when: { event: { module: setup, name: all-seen } }
          then: { to: lead }
        - when: { event: { module: setup, name: setup-failed } }
          then: end
    - id: lead
      modules: [{ module: leader }]
      exits:
        - when: { event: { module: leader, name: leader-chosen } }
          then: { to: turn }
    - id: turn
      modules:
        - module: bluffs
          settings:
            actions:
              - action: wait
              - action: banish
                claims: warden
                target: true
                blocked-by: [smuggler]
      exits:
        - when: { event: { module: bluffs, name: action-stood } }
          then: { to: count }
        - when: { event: { module: bluffs, name: action-stopped } }
          then: { to: count }
        - when: { event: { module: bluffs, name: turn-passed } }
          then: { to: count }
    - id: count
      modules:
        - module: end-check
          settings:
            rules:
              - { wins: wardens, when: none-left, of: smugglers }
              - { wins: smugglers, when: none-left, of: wardens }
      exits:
        - when: { event: { module: end-check, name: team-won } }
          then: end
        - when: { event: { module: end-check, name: game-continues } }
          then: { to: lead }
        - when: { event: { module: end-check, name: game-drawn } }
          then: end
";

const SETUP: &str = "
players: { min: 5, max: 5 }
roles: [warden, smuggler]
settings:
  max-copies: { warden: 3, smuggler: 2 }
  counts:
    - { players: 5, wardens: 3, smugglers: 2 }
";

/// Whoever loses a challenge is out, and so is whoever is banished.
const RULES: &str = "
game-abilities:
  - ability:
      id: caught-out
      trigger: { event: { event: challenge-lost } }
      body:
        - kill: { target: { field: { of: event, field: seat } } }
  - ability:
      id: banished
      trigger:
        event:
          event: action-stood
          filter: { cmp: [{ field: { of: event, field: action } }, eq, { name: banish }] }
      body:
        - kill: { target: { field: { of: event, field: target } } }
";

const ENGLISH: &str = "
pack-name = Toll road
pack-description = Hold the road, or slip past it.
team-wardens = Wardens
team-smugglers = Smugglers
role-warden = Warden
role-warden-rules = You can banish someone.
role-smuggler = Smuggler
role-smuggler-rules = You can't be banished.
setup-five = Five
phase-setup = Setup
phase-lead = Lead
phase-turn = Turn
phase-count = Count
action-wait = Wait
action-banish = Banish
claim-warden = the Warden
claim-smuggler = a Smuggler
";

fn files(pack: &str) -> BTreeMap<String, Vec<u8>> {
    [
        ("pack.yaml", pack),
        ("setups/five.yaml", SETUP),
        ("roles/warden.yaml", "team: wardens\n"),
        ("roles/smuggler.yaml", "team: smugglers\n"),
        ("rules/road.yaml", RULES),
        ("i18n/en.ftl", ENGLISH),
    ]
    .into_iter()
    .map(|(path, text)| (path.to_owned(), text.as_bytes().to_vec()))
    .collect()
}

fn game() -> Game {
    build(&files(PACK))
}

fn build(files: &BTreeMap<String, Vec<u8>>) -> Game {
    let output = compile_files(files).unwrap_or_else(|e| panic!("{e}"));
    let played = Played {
        by: RunBy::Rules,
        ..Played::default()
    };
    build_played(&output.compiled.pack, "five", 5, &played).unwrap()
}

/// The first turn, once everyone has read their role.
fn first_turn(game: &Game, seed: u64) -> Authority<'_> {
    let mut a = Authority::new(game, Seed::from_u64(seed), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    let deadline = a.state().deadlines.keys().next().unwrap().clone();
    a.submit(Input::TimerFired { deadline }).unwrap();
    assert!(a.state().deadlines.contains_key(&BLUFF_TIMER));
    a
}

fn truth(a: &Authority<'_>, subject: Subject, fact: Name) -> Option<Value> {
    a.state().truth.get(subject, &Fact(fact)).cloned()
}

fn is(a: &Authority<'_>, seat: SeatId, role: &str) -> bool {
    let is = truth(a, Subject::Seat(seat), name!("role"));
    is.is_some_and(|r| r.as_name().is_some_and(|r| r.as_str() == role))
}

fn alive(a: &Authority<'_>) -> Vec<SeatId> {
    let table = a.view(Viewer::Public).table;
    let alive = table.seats.iter().filter(|seat| seat.alive);
    alive.map(|seat| seat.seat).collect()
}

fn does(a: &mut Authority<'_>, seat: SeatId, action: &str, args: Value) {
    a.submit(Input::Command(Command {
        actor: Actor::Seat(seat),
        module: BLUFFS,
        action: Name::new(action).unwrap(),
        args,
    }))
    .unwrap();
}

/// One player banishes another by claiming to be a warden, and a third challenges it. Returns
/// whether the claim was true.
fn banish(game: &Game, seed: u64) -> bool {
    let mut a = first_turn(game, seed);
    let by = truth(&a, Subject::Game, name!("leader")).unwrap();
    let by = by.as_seat().unwrap();
    let others: Vec<SeatId> = alive(&a).into_iter().filter(|s| *s != by).collect();
    let (target, challenger) = (others[0], others[1]);
    does(&mut a, by, "choose", Value::Name(name!("banish")));
    does(&mut a, by, "aim", Value::Seat(target));
    let honest = is(&a, by, "warden");
    does(&mut a, challenger, "challenge", Value::Name(name!("yes")));
    let loser = if honest { challenger } else { by };
    assert!(!alive(&a).contains(&loser), "whoever lost is out");
    if honest {
        does(&mut a, target, "let-pass", Value::Unit);
    }
    let banished = !alive(&a).contains(&target);
    assert_eq!(banished, honest, "only a claim that holds banishes anyone");
    honest
}

#[test]
fn abilities_carry_an_action_out_and_make_the_loser_pay() {
    let game = game();
    let honest: BTreeSet<bool> = (0..12).map(|seed| banish(&game, seed)).collect();
    assert_eq!(honest.len(), 2, "both a true claim and a false one");
}

#[test]
fn turns_go_by_on_timers_alone() {
    let game = game();
    let mut a = first_turn(&game, 3);
    for _ in 0..12 {
        let deadline = a.state().deadlines.keys().next().unwrap().clone();
        a.submit(Input::TimerFired { deadline }).unwrap();
        assert_ne!(a.state().phase, PhaseStatus::Ended);
    }
    assert_eq!(alive(&a).len(), 5);
}

/// A warden who has saved up enough retires, which their own ability works out.
const RETIRES: &str = "
team: wardens
abilities:
  - ability:
      id: retires
      trigger: { event: { event: action-stood } }
      guard: { cmp: [{ var: { name: coins, scope: player } }, ge, { lit: { int: 5 } }] }
      body:
        - kill: { target: me }
";

#[test]
fn abilities_can_read_how_many_coins_their_player_has() {
    let coins = "coins: { start: 2 }\n            actions:";
    let pack = PACK.replace("actions:", coins);
    let pack = pack.replace("- action: wait", "- { action: wait, gains: 3 }");
    let mut files = files(&pack);
    let role = "roles/warden.yaml".to_owned();
    files.insert(role, RETIRES.as_bytes().to_vec());
    let game = build(&files);
    let mut a = first_turn(&game, 3);
    let mut saved = Vec::new();
    for _ in 0..5 {
        let by = truth(&a, Subject::Game, name!("leader")).unwrap();
        let by = by.as_seat().unwrap();
        does(&mut a, by, "choose", Value::Name(name!("wait")));
        saved.push(by);
        let retired = alive(&a).len() < 5;
        // The ability hears the action before its coins come in, so it takes one more turn.
        let rich = &saved[..saved.len() - 1];
        assert_eq!(retired, rich.iter().any(|seat| is(&a, *seat, "warden")));
        if retired {
            return;
        }
    }
    panic!("no warden retired");
}

#[test]
fn a_claim_to_be_a_role_that_isnt_there_doesnt_compile() {
    let typo = PACK.replace("claims: warden", "claims: wardne");
    assert_ne!(typo, PACK);
    let error = compile_files(&files(&typo)).unwrap_err().to_string();
    assert!(error.contains("wardne is claimed"), "{error}");
}
