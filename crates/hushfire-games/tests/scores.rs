//! A small pack played over several rounds, from its files to who won the match: new sides are dealt
//! each round, whoever was out is back, and players on the winning side get points.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::id::{AuthorityEpoch, Fact, SeatId};
use hushfire_engine::input::{Actor, Command, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::projection::Projection;
use hushfire_engine::rng::Seed;
use hushfire_engine::screen::describe::of_module;
use hushfire_engine::state::PhaseStatus;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_games::pack::{build_played, compile_files};
use hushfire_schema::modifier::Played;
use hushfire_schema::narrator::RunBy;
use hushfire_stdlib::day::vote::VOTE;
use hushfire_stdlib::scores::{ROUND_SCORED, SCORE, SCORES};
use hushfire_stdlib::setup::TEAM;

const PACK: &str = "
id: three-roads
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
  deal:
    cards: { seconds: 30 }
  day:
    vote: { seconds: 60 }
plan:
  start: setup
  phases:
    - id: setup
      modules: [{ module: setup }]
      exits:
        - when: { event: { module: setup, name: all-seen } }
          then: { to: deal }
        - when: { event: { module: setup, name: setup-failed } }
          then: end
    - id: deal
      modules:
        - module: cards
          settings:
            kept-in: side
            steps:
              - { put: 1, who: everyone }
              - fill: deck
                with: { warden: 4, smuggler: 1 }
              - deal: 1
              - turns: { warden: wardens, smuggler: smugglers }
      exits:
        - when: { event: { module: cards, name: cards-done } }
          then: { to: day }
    - id: day
      modules:
        - module: vote
          settings: { kind: choose, needed: more-than-half }
      exits:
        - when: { event: { module: vote, name: executed } }
          then: { to: dusk }
        - when: { event: { module: vote, name: no-execution } }
          then: { to: dusk }
    - id: dusk
      modules:
        - module: end-check
          settings:
            rules:
              - { wins: wardens, when: none-left, of: smugglers }
              - { wins: smugglers, when: none-left, of: nobody }
      exits:
        - when: { event: { module: end-check, name: team-won } }
          then: { to: scores }
        - when: { event: { module: end-check, name: game-continues } }
          then: { to: scores }
        - when: { event: { module: end-check, name: game-drawn } }
          then: { to: scores }
    - id: scores
      modules:
        - module: scores
          settings:
            points: [{ to: winners, gives: 1 }]
            rounds: 3
      exits:
        - when: { event: { module: scores, name: match-won } }
          then: end
        - when: { event: { module: scores, name: next-round } }
          then: { to: deal }
";

const SETUP: &str = "
players: { min: 5, max: 5 }
roles: [traveller]
settings:
  max-copies: { traveller: 5 }
  counts:
    - { players: 5, wardens: 5, smugglers: 0 }
";

const ENGLISH: &str = "
pack-name = Three roads
pack-description = Three rounds, and new sides in each.
team-wardens = Wardens
team-smugglers = Smugglers
role-traveller = Traveller
role-traveller-rules = Your card says which side you are on.
setup-five = Five
phase-setup = Setup
phase-deal = Deal
phase-day = Day
phase-dusk = Dusk
phase-scores = Scores
side-warden = Warden
side-smuggler = Smuggler
told-own-side = Your side: { $side }
";

fn files(pack: &str) -> BTreeMap<String, Vec<u8>> {
    [
        ("pack.yaml", pack),
        ("setups/five.yaml", SETUP),
        ("roles/traveller.yaml", "team: wardens\n"),
        ("i18n/en.ftl", ENGLISH),
    ]
    .into_iter()
    .map(|(path, text)| (path.to_owned(), text.as_bytes().to_vec()))
    .collect()
}

fn game() -> Game {
    let output = compile_files(&files(PACK)).unwrap_or_else(|e| panic!("{e}"));
    let played = Played {
        by: RunBy::Rules,
        ..Played::default()
    };
    build_played(&output.compiled.pack, "five", 5, &played).unwrap()
}

fn truth(a: &Authority<'_>, seat: SeatId, fact: &Fact) -> Option<Value> {
    a.state().truth.get(Subject::Seat(seat), fact).cloned()
}

fn time_is_up(a: &mut Authority<'_>) {
    let deadline = a.state().deadlines.keys().next().unwrap().clone();
    a.submit(Input::TimerFired { deadline }).unwrap();
}

/// The seat dealt the smuggler this round, by its team.
fn smuggler(a: &Authority<'_>) -> SeatId {
    let on = |seat: &SeatId| truth(a, *seat, &TEAM) == Some(Value::Name(name!("smugglers")));
    let found: Vec<SeatId> = a.state().seats.iter().copied().filter(on).collect();
    assert_eq!(found.len(), 1, "one smuggler each round");
    found[0]
}

#[test]
fn each_round_has_new_sides_and_the_match_ends_after_three() {
    let game = game();
    let mut a = Authority::new(&game, Seed::from_u64(5), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    time_is_up(&mut a);
    let mut points: BTreeMap<SeatId, i64> = BTreeMap::new();
    let mut held = BTreeSet::new();
    for round in 1..=3 {
        let table = a.view(Viewer::Public).table;
        assert!(table.seats.iter().all(|seat| seat.alive), "everyone is in");
        let smuggler = smuggler(&a);
        held.insert(smuggler);
        // The smuggler gets away with it in the second round.
        let caught = round != 2;
        let everyone = a.state().seats.clone();
        for seat in everyone {
            if caught && seat != smuggler {
                // Enough votes may already have ended the vote.
                let _ = a.submit(Input::Command(Command {
                    actor: Actor::Seat(seat),
                    module: VOTE,
                    action: name!("vote"),
                    args: Value::Seat(smuggler),
                }));
            }
            if (seat == smuggler) != caught {
                *points.entry(seat).or_default() += 1;
            }
        }
        if !a.state().deadlines.is_empty() && last_round(&a) < round {
            time_is_up(&mut a);
        }
        assert_eq!(last_round(&a), round);
        for seat in &a.state().seats {
            let has = truth(&a, *seat, &SCORE).and_then(|n| n.as_int());
            let should = points.get(seat).copied();
            assert_eq!(has.unwrap_or(0), should.unwrap_or(0), "round {round}");
        }
    }
    assert!(held.len() > 1, "the smuggler wasn't the same each round");
    assert_eq!(a.state().phase, PhaseStatus::Ended);
}

/// How many rounds have been scored, as everyone sees it.
fn last_round(a: &Authority<'_>) -> usize {
    let Projection::Public(public) = a.project(Viewer::Public) else {
        panic!("not the public view");
    };
    of_module(&public.events, &SCORES)
        .filter(|(name, _)| **name == ROUND_SCORED)
        .count()
}

#[test]
fn a_next_round_that_deals_roles_again_doesnt_compile() {
    let next = "name: next-round } }\n          then: { to: deal }";
    assert!(PACK.contains(next));
    let again = PACK.replace(next, &next.replace("deal }", "setup }"));
    let error = compile_files(&files(&again)).unwrap_err().to_string();
    assert!(error.contains("roles are dealt once a game"), "{error}");
}
