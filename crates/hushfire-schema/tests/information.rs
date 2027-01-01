//! How a setup's games decide what players are told
//! ([ADR 0072](../../../docs/adr/0072-information-policies.md)).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use common::{Files, compile_err, compile_ok, fixture, put, text};
use hushfire_engine::language::information::Policy;
use hushfire_engine::name;
use hushfire_schema::pack::CompiledPack;
use hushfire_schema::release::{Change, Level, changes};

const SETUP: &str = "setups/small-circle.yaml";
const SUITED: &str = "decls:\n  policies:\n    watch: [true-when-allowed, random]\n";

/// The fixture with `information` in its setup.
fn with(information: &str) -> Files {
    let mut files = fixture();
    let own = text(&files, SETUP);
    put(
        &mut files,
        SETUP,
        &format!("{own}\ninformation: {information}\n"),
    );
    files
}

fn compiled(files: &Files) -> CompiledPack {
    compile_ok(files).compiled.pack
}

#[test]
fn a_setup_chooses_its_policies() {
    let pack = compiled(&with(
        "{ policy: most-misleading, abilities: { watch: random } }",
    ));
    let information = &pack.setups.values().next().unwrap().information;
    assert_eq!(information.policy, Policy::MostMisleading);
    let watch = information.abilities.get(&name!("watch"));
    assert_eq!(watch, Some(&Policy::Random));

    // What isn't said isn't written, so packs that don't say compile as they did.
    let json = compile_ok(&fixture()).compiled.json;
    assert!(!json.contains("\"information\"") && !json.contains("\"policies\""));
}

#[test]
fn a_policy_for_an_ability_that_isnt_there_or_doesnt_suit_is_refused() {
    let missing = with("{ abilities: { whittle: random } }");
    let problems = compile_err(&missing).to_string();
    assert!(problems.contains("the ability `whittle`"), "{problems}");

    let mut unsuited = with("{ abilities: { watch: most-misleading } }");
    put(&mut unsuited, "rules/told.yaml", SUITED);
    let problems = compile_err(&unsuited).to_string();
    let expected = "`most-misleading` doesn't suit `watch`";
    assert!(problems.contains(expected), "{problems}");
    assert!(problems.contains(SETUP), "it says where: {problems}");

    // For the whole game it's allowed, and the ability uses its usual one instead.
    let mut whole = with("{ policy: most-misleading }");
    put(&mut whole, "rules/told.yaml", SUITED);
    let pack = compiled(&whole);
    let information = pack.setups.values().next().unwrap().information.clone();
    let rules = pack.rules().unwrap().with_policies(information);
    let watch = rules.policy_for(&name!("watch"));
    assert_eq!(watch, Policy::TrueWhenAllowed);
}

#[test]
fn changing_a_setups_policy_is_major() {
    let old = compiled(&fixture());
    let new = compiled(&with("{ policy: true-when-allowed }"));
    let id = old.setups.keys().next().unwrap().clone();
    let found = changes(&old, &new);
    assert_eq!(found, [Change::InformationChanged(id)]);
    assert_eq!(found[0].level(), Level::Major);
}
