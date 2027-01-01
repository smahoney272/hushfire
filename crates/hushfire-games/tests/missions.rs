//! A small pack of team missions, from its files to a finished game: what the modules in
//! `hushfire_stdlib::missions` need of a pack, with a Narrator and without.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::collections::BTreeMap;

use hushfire_engine::engine::Authority;
use hushfire_engine::id::{AuthorityEpoch, Name};
use hushfire_engine::input::Input;
use hushfire_engine::rng::Seed;
use hushfire_engine::state::PhaseStatus;
use hushfire_engine::visibility::Viewer;
use hushfire_games::pack::{build_played, compile_files};
use hushfire_schema::modifier::Played;
use hushfire_schema::narrator::RunBy;

const PACK: &str = "
id: lamplighters
version: 0.1.0
licence: CC0-1.0
provenance: original
rating: everyone
base-language: en
teams: [keepers, snuffers]
narrator: optional
without-narrator:
  setup:
    setup: { deal: random, review: false, seconds: 60 }
  propose:
    proposals: { seconds: 60 }
  climb:
    contributions: { seconds: 30 }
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
          then: { to: propose }
    - id: propose
      modules:
        - module: proposals
          settings:
            size:
              - { players: 5, rounds: [2, 3, 2, 3, 3] }
            limit: 5
      exits:
        - when: { event: { module: proposals, name: team-approved } }
          then: { to: climb }
        - when: { event: { module: proposals, name: team-rejected } }
          then: { to: lead }
        - when: { event: { module: proposals, name: proposals-failed } }
          then: { to: count }
    - id: climb
      modules:
        - module: contributions
          settings: { may-harm: [snuffers] }
      exits:
        - when: { event: { module: contributions, name: contributions-passed } }
          then: { to: count }
        - when: { event: { module: contributions, name: contributions-failed } }
          then: { to: count }
    - id: count
      modules:
        - module: tracks
          settings:
            tracks:
              - track: lit
                counts: [{ module: contributions, event: contributions-passed }]
                steps: [3]
              - track: dark
                counts: [{ module: contributions, event: contributions-failed }]
                steps: [2, 3]
              - track: stalled
                counts: [{ module: proposals, event: proposals-failed }]
                steps: [1]
        - module: end-check
          settings:
            rules:
              - { wins: snuffers, when: track-reaches, track: stalled, count: 1 }
              - { wins: keepers, when: track-reaches, track: lit, count: 3 }
              - { wins: snuffers, when: track-reaches, track: dark, count: 3 }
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
roles: [keeper, snuffer]
settings:
  max-copies: { keeper: 3, snuffer: 2 }
  teams-that-know-each-other: [snuffers]
  counts:
    - { players: 5, keepers: 3, snuffers: 2 }
";

/// The rules have the snuffers win a stalled game. This gives it to the keepers instead.
const RULES: &str = "
game-abilities:
  - ability:
      id: patience-pays
      trigger:
        event:
          event: track-reached
          filter: { cmp: [{ field: { of: event, field: track } }, eq, { name: stalled }] }
      body:
        - win: { who: { of: [{ name: keepers }] } }
";

const ENGLISH: &str = "
pack-name = Lamplighters
pack-description = Climb the towers and light the lamps.
team-keepers = Keepers
team-snuffers = Snuffers
role-keeper = Keeper
role-keeper-rules = You want the lamps lit.
role-snuffer = Snuffer
role-snuffer-rules = You want them dark.
setup-five = Five
phase-setup = Setup
phase-lead = Lead
phase-propose = Propose
phase-climb = Climb
phase-count = Count
track-lit = Lamps lit
track-dark = Lamps out
track-stalled = Nights without a team
";

fn files(pack: &str, rules: Option<&str>) -> BTreeMap<String, Vec<u8>> {
    let mut files = vec![
        ("pack.yaml", pack),
        ("setups/five.yaml", SETUP),
        ("roles/keeper.yaml", "team: keepers\n"),
        ("roles/snuffer.yaml", "team: snuffers\n"),
        ("i18n/en.ftl", ENGLISH),
    ];
    files.extend(rules.map(|rules| ("rules/dark.yaml", rules)));
    files
        .into_iter()
        .map(|(path, text)| (path.to_owned(), text.as_bytes().to_vec()))
        .collect()
}

/// Plays a game nobody answers in, on its timers alone, and returns every public story line
/// and who won.
fn play_on_timers(rules: Option<&str>, seed: u64) -> (Vec<String>, Option<Name>) {
    let output = compile_files(&files(PACK, rules)).unwrap_or_else(|e| panic!("{e}"));
    let played = Played {
        by: RunBy::Rules,
        ..Played::default()
    };
    let game = build_played(&output.compiled.pack, "five", 5, &played).unwrap();
    let mut a = Authority::new(&game, Seed::from_u64(seed), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    for _ in 0..200 {
        if a.state().phase == PhaseStatus::Ended {
            break;
        }
        let deadline = a.state().deadlines.keys().next().unwrap().clone();
        a.submit(Input::TimerFired { deadline }).unwrap();
    }
    assert_eq!(a.state().phase, PhaseStatus::Ended, "it always ends");
    let story = a.story(Viewer::Public);
    let story = story.iter().map(|line| line.text.key.clone()).collect();
    (story, a.view(Viewer::Public).table.winner)
}

#[test]
fn a_pack_of_missions_ends_even_if_nobody_ever_answers() {
    // Every team is turned down when nobody votes.
    let (story, _) = play_on_timers(None, 3);
    let turned_down = |key: &String| key == "team-rejected-limited";
    assert_eq!(story.iter().filter(|k| turned_down(k)).count(), 4);
    assert!(story.contains(&"proposals-failed".to_owned()));
    assert!(story.contains(&"team-won".to_owned()));
}

#[test]
fn a_pack_whose_track_counts_nothing_real_doesnt_compile() {
    let typo = PACK.replace(
        "event: contributions-passed }]",
        "event: contribution-passed }]",
    );
    assert_ne!(typo, PACK);
    let error = compile_files(&files(&typo, None)).unwrap_err().to_string();
    assert!(error.contains("track lit waits for"), "{error}");
}

#[test]
fn abilities_hear_a_track_reach_a_step() {
    let winner = |rules| {
        let (_, winner) = play_on_timers(rules, 3);
        winner.map(|team| team.to_string())
    };
    assert_eq!(winner(None).as_deref(), Some("snuffers"));
    assert_eq!(winner(Some(RULES)).as_deref(), Some("keepers"));
}
