//! Whether a pack's games have a Narrator, and the settings they play with when they don't
//! ([ADR 0070](../../../docs/adr/0070-games-without-a-narrator.md)).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use common::{Files, compile_err, compile_ok, fixture, put, text};
use hushfire_engine::id::{Name, PhaseId};
use hushfire_engine::name;
use hushfire_engine::value::Value;
use hushfire_schema::narrator::{NarratorUse, RunBy};
use hushfire_schema::pack::{CompiledPack, SetupId};
use hushfire_schema::release::{Change, Level, changes};

/// The fixture with more in its manifest, before the plan.
fn with(manifest: &str) -> Files {
    let mut files = fixture();
    let own = text(&files, "pack.yaml");
    let changed = own.replacen("\nplan:", &format!("\n{manifest}plan:"), 1);
    assert_ne!(own, changed);
    put(&mut files, "pack.yaml", &changed);
    files
}

fn compiled(files: &Files) -> CompiledPack {
    compile_ok(files).compiled.pack
}

/// The fixture's one setup.
fn setup(pack: &CompiledPack) -> SetupId {
    pack.setups.keys().next().unwrap().clone()
}

/// A setting of the vote by day, as games run that way play it.
fn vote_setting(pack: &CompiledPack, by: RunBy, key: &str) -> Option<Value> {
    let plan = pack.plan_played(&setup(pack), &by.into()).unwrap();
    let day = plan.phase(&PhaseId(name!("day"))).unwrap();
    let vote = day.modules.iter().find(|m| m.module.0.as_str() == "vote");
    vote.unwrap()
        .settings
        .get(&Name::new(key).unwrap())
        .cloned()
}

const TIMED: &str = "narrator: optional\nwithout-narrator:\n  day:\n    vote: { seconds: 90 }\n";

#[test]
fn every_game_has_a_narrator_unless_the_pack_says_otherwise() {
    let pack = compiled(&fixture());
    assert_eq!(pack.narrator_for(&setup(&pack)), Some(NarratorUse::Needed));
    // What isn't said isn't written, so packs that don't say compile as they did.
    let json = compile_ok(&fixture()).compiled.json;
    assert!(!json.contains("narrator"));
}

#[test]
fn a_game_without_a_narrator_plays_with_its_own_settings() {
    let pack = compiled(&with(TIMED));
    assert_eq!(vote_setting(&pack, RunBy::Narrator, "seconds"), None);
    let seconds = vote_setting(&pack, RunBy::Rules, "seconds");
    assert_eq!(seconds, Some(Value::Int(90)));

    // A setup's own go over the pack's, and it can say for itself who runs its games.
    let mut files = with(TIMED);
    let path = files
        .keys()
        .find(|path| path.starts_with("setups/"))
        .unwrap()
        .clone();
    let own = text(&files, &path);
    let more = "narrator: never\nwithout-narrator:\n  day:\n    vote: { seconds: 20 }\n";
    put(&mut files, &path, &format!("{own}\n{more}"));
    let pack = compiled(&files);
    let seconds = vote_setting(&pack, RunBy::Rules, "seconds");
    assert_eq!(seconds, Some(Value::Int(20)));
    assert_eq!(pack.narrator, NarratorUse::Optional);
    assert_eq!(pack.narrator_for(&setup(&pack)), Some(NarratorUse::Never));
}

#[test]
fn settings_for_a_phase_or_module_that_isnt_there_are_refused() {
    let nowhere = with("without-narrator:\n  dusk:\n    vote: { seconds: 90 }\n");
    let problems = compile_err(&nowhere).to_string();
    assert!(problems.contains("the phase `dusk`"), "{problems}");
    let nothing = with("without-narrator:\n  day:\n    last-shot: { seconds: 90 }\n");
    let problems = compile_err(&nothing).to_string();
    assert!(
        problems.contains("`last-shot`, which `day` doesn't run"),
        "{problems}"
    );
}

#[test]
fn letting_games_do_without_a_narrator_is_minor_and_taking_a_way_to_play_away_is_major() {
    let needed = compiled(&fixture());
    let optional = compiled(&with(TIMED));
    let id = setup(&needed);
    let found = changes(&needed, &optional);
    assert_eq!(found, [Change::NarratorWidened(id.clone())]);
    assert_eq!(found[0].level(), Level::Minor);
    let found = changes(&optional, &needed);
    assert_eq!(found, [Change::NarratorNarrowed(id.clone())]);
    assert_eq!(found[0].level(), Level::Major);

    let slower = compiled(&with(&TIMED.replace("90", "120")));
    let found = changes(&optional, &slower);
    assert_eq!(found, [Change::WithoutNarratorChanged(id)]);
    assert_eq!(found[0].level(), Level::Major);
}
