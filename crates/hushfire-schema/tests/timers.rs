//! The timers a pack lets a Narrator change ([ADR
//! 0073](../../../docs/adr/0073-changing-timers.md)).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use common::{Files, compile_err, compile_ok, fixture, put, text};
use hushfire_engine::id::PhaseId;
use hushfire_engine::name;
use hushfire_schema::narrator::RunBy;
use hushfire_schema::pack::CompiledPack;
use hushfire_schema::release::{Change, Level, changes};

const SETUP: &str = "setups/small-circle.yaml";
const VOTE: &str = "day: { module: vote, least: 30, most: 600, usual: 90 }";

/// The fixture with one timer that can change.
fn with(timer: &str) -> Files {
    let mut files = fixture();
    let own = text(&files, "pack.yaml");
    let changed = own.replacen("\nplan:", &format!("\ntimers:\n  {timer}\nplan:"), 1);
    assert_ne!(own, changed);
    put(&mut files, "pack.yaml", &changed);
    files
}

fn compiled(files: &Files) -> CompiledPack {
    compile_ok(files).compiled.pack
}

#[test]
fn a_pack_says_which_timers_can_change_and_a_setups_own_are_known() {
    let pack = compiled(&with(VOTE));
    let day = PhaseId(name!("day"));
    assert!(pack.timers.get(&day).unwrap().allows(600));
    let id = pack.setups.keys().next().unwrap().clone();
    assert_eq!(pack.timed_by(&id, &RunBy::Narrator.into()), [].into());

    let mut files = with(VOTE);
    let own = text(&files, SETUP);
    let timed = "plan:\n  settings:\n    day:\n      vote: { seconds: 60 }\n";
    put(&mut files, SETUP, &format!("{own}\n{timed}"));
    let pack = compiled(&files);
    assert_eq!(pack.timed_by(&id, &RunBy::Narrator.into()), [day].into());

    // What isn't said isn't written, so packs that don't say compile as they did.
    let json = compile_ok(&fixture()).compiled.json;
    assert!(!json.contains("\"timers\""));
}

#[test]
fn a_timer_that_couldnt_change_is_refused() {
    for (timer, why) in [
        (
            VOTE.replace("day:", "dusk:"),
            "the plan doesn't have that phase",
        ),
        (
            VOTE.replace("module: vote", "module: night-order"),
            "it doesn't run `night-order`",
        ),
        (
            VOTE.replace("usual: 90", "usual: 601"),
            "`usual` has to be from `least` to `most`",
        ),
        (VOTE.replace("least: 30", "least: 0"), "`least` at least 1"),
    ] {
        let problems = compile_err(&with(&timer)).to_string();
        assert!(problems.contains(why), "{timer}: {problems}");
    }

    let mut files = with(VOTE);
    let own = text(&files, "pack.yaml");
    let short = own.replace("{ length: 300 }", "{ seconds: 20 }");
    put(&mut files, "pack.yaml", &short);
    let problems = compile_err(&files).to_string();
    assert!(problems.contains("its own 20 seconds"), "{problems}");

    // Without its deadline, only the vote could end the day.
    let own = text(&with(VOTE), "pack.yaml");
    let stuck = own.replacen(
        "- when: advance\n          then: { interrupt: pause }",
        "- when: { event: { module: vote, name: executed } }\n          then: { interrupt: pause }",
        1,
    );
    assert_ne!(own, stuck);
    put(&mut files, "pack.yaml", &stuck);
    let problems = compile_err(&files).to_string();
    assert!(
        problems.contains("needs an exit on `advance`"),
        "{problems}"
    );
}

#[test]
fn a_setups_own_limit_is_within_the_packs() {
    let mut files = with(VOTE);
    let own = text(&files, SETUP);
    let timed = "plan:\n  settings:\n    day:\n      vote: { seconds: 5 }\n";
    put(&mut files, SETUP, &format!("{own}\n{timed}"));
    let problems = compile_err(&files).to_string();
    assert!(problems.contains("its own 5 seconds"), "{problems}");
    assert!(problems.contains(SETUP), "it says where: {problems}");
}

#[test]
fn changing_what_can_change_is_minor() {
    let (old, new) = (compiled(&fixture()), compiled(&with(VOTE)));
    let found = changes(&old, &new);
    assert_eq!(found, [Change::TimersChanged]);
    assert_eq!(found[0].level(), Level::Minor);
}
