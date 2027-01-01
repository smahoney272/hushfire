//! A small pack where players claim the cards in their hands, from its files to a player who's out:
//! abilities say who owes a card, and each picks which of theirs to lose.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::collections::BTreeMap;

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::id::{AuthorityEpoch, Fact, ModuleId, Name, SeatId};
use hushfire_engine::input::{Actor, Command, Input};
use hushfire_engine::language::store;
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::rng::Seed;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_games::pack::{build_played, compile_files};
use hushfire_schema::modifier::Played;
use hushfire_schema::narrator::RunBy;
use hushfire_stdlib::bluffs::{BLUFF_TIMER, BLUFFS};
use hushfire_stdlib::cards::{CARDS, HAND};

const PACK: &str = "
id: card-road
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
  pay:
    cards: { seconds: 30 }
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
            steps:
              - fill: deck
                with: { warden: 6, smuggler: 6 }
              - deal: 2
      exits:
        - when: { event: { module: cards, name: cards-done } }
          then: { to: lead }
    - id: lead
      modules: [{ module: leader }]
      exits:
        - when: { event: { module: leader, name: leader-chosen } }
          then: { to: turn }
    - id: turn
      modules:
        - module: bluffs
          settings:
            proof: { zone: hand }
            actions:
              - action: wait
              - action: banish
                claims: warden
                target: true
                blocked-by: [smuggler]
      exits:
        - when: { event: { module: bluffs, name: action-stood } }
          then: { to: pay }
        - when: { event: { module: bluffs, name: action-stopped } }
          then: { to: pay }
        - when: { event: { module: bluffs, name: turn-passed } }
          then: { to: pay }
    - id: pay
      modules:
        - module: cards
          settings:
            steps:
              - put: 1
                who: { marked: owes }
                shown: true
              - out: empty-handed
      exits:
        - when: { event: { module: cards, name: cards-done } }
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

/// Whoever loses a challenge owes a card, and so does whoever is banished.
const RULES: &str = "
decls:
  markers:
    owes: { stacks: true }
game-abilities:
  - ability:
      id: caught-out
      trigger: { event: { event: challenge-lost } }
      body:
        - mark: { on: { field: { of: event, field: seat } }, kind: owes }
  - ability:
      id: banished
      trigger:
        event:
          event: action-stood
          filter: { cmp: [{ field: { of: event, field: action } }, eq, { name: banish }] }
      body:
        - mark: { on: { field: { of: event, field: target } }, kind: owes }
";

const ENGLISH: &str = "
pack-name = Card road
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
phase-deal = Deal
phase-pay = Pay
phase-count = Count
action-wait = Wait
action-banish = Banish
card-warden = Warden
card-smuggler = Smuggler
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
    let output = compile_files(&files(PACK)).unwrap_or_else(|e| panic!("{e}"));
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

fn hand(a: &Authority<'_>, seat: SeatId) -> Vec<Name> {
    let cards = store::zone(a.state(), Subject::Seat(seat), &HAND);
    cards.iter().map(|c| c.as_name().unwrap().clone()).collect()
}

fn alive(a: &Authority<'_>) -> Vec<SeatId> {
    let table = a.view(Viewer::Public).table;
    let alive = table.seats.iter().filter(|seat| seat.alive);
    alive.map(|seat| seat.seat).collect()
}

fn sends(a: &mut Authority<'_>, seat: SeatId, module: ModuleId, action: &str, args: Value) {
    a.submit(Input::Command(Command {
        actor: Actor::Seat(seat),
        module,
        action: Name::new(action).unwrap(),
        args,
    }))
    .unwrap();
}

/// A turn's player banishes someone by claiming a warden, and a third player challenges it. Returns
/// who that player is, who they aimed at, who challenged, and whether they had a warden.
fn banish(a: &mut Authority<'_>) -> (SeatId, SeatId, SeatId, bool) {
    let by = truth(a, Subject::Game, name!("leader")).unwrap();
    let by = by.as_seat().unwrap();
    let others: Vec<SeatId> = alive(a).into_iter().filter(|s| *s != by).collect();
    let (target, challenger) = (others[0], others[1]);
    let honest = hand(a, by).contains(&name!("warden"));
    sends(a, by, BLUFFS, "choose", Value::Name(name!("banish")));
    sends(a, by, BLUFFS, "aim", Value::Seat(target));
    sends(
        a,
        challenger,
        BLUFFS,
        "challenge",
        Value::Name(name!("yes")),
    );
    (by, target, challenger, honest)
}

#[test]
fn a_card_for_a_team_that_isnt_there_doesnt_compile() {
    let turns = "- turns: { smuggler: smuglers }";
    let typo = PACK.replace(
        "- deal: 2\n",
        &format!("- deal: 2\n              {turns}\n"),
    );
    let error = compile_files(&files(&typo)).unwrap_err().to_string();
    assert!(error.contains("smuglers, which isn't a team"), "{error}");
    let right = typo.replace("smuglers", "smugglers");
    assert!(compile_files(&files(&right)).is_ok());
}

#[test]
fn whoever_loses_a_challenge_picks_a_card_to_lose() {
    let game = game();
    let mut seen = [0, 0];
    for seed in 0..16 {
        let mut a = first_turn(&game, seed);
        let (by, target, challenger, honest) = banish(&mut a);
        let owes = if honest {
            sends(&mut a, target, BLUFFS, "let-pass", Value::Unit);
            vec![challenger, target]
        } else {
            vec![by]
        };
        for seat in &owes {
            assert_eq!(hand(&a, *seat).len(), 2, "until everyone has picked");
        }
        for seat in &owes {
            let picked = Value::Name(name!("card-1"));
            sends(&mut a, *seat, CARDS, "pick", picked);
        }
        for seat in alive(&a) {
            let left = if owes.contains(&seat) { 1 } else { 2 };
            assert_eq!(hand(&a, seat).len(), left);
        }
        assert_eq!(alive(&a).len(), 5);
        seen[usize::from(honest)] += 1;
    }
    assert!(seen.iter().all(|n| *n > 0), "true claims and false ones");
}

#[test]
fn a_player_with_no_cards_left_is_out() {
    let game = game();
    let mut a = first_turn(&game, 1);
    let leader = |a: &Authority<'_>| truth(a, Subject::Game, name!("leader"));
    for _ in 0..12 {
        let was = leader(&a);
        banish(&mut a);
        // Nobody blocks, and the cards to lose are picked at random.
        for _ in 0..4 {
            if leader(&a) != was {
                break;
            }
            let deadline = a.state().deadlines.keys().next().unwrap().clone();
            a.submit(Input::TimerFired { deadline }).unwrap();
        }
        assert_ne!(leader(&a), was, "it's someone else's turn");
        let empty = |seat: &SeatId| hand(&a, *seat).is_empty();
        assert!(!alive(&a).iter().any(empty));
        if alive(&a).len() < 5 {
            return;
        }
    }
    panic!("nobody ran out of cards");
}
