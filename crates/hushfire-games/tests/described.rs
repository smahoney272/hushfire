//! The JSON Schemas of packs' files take every file the compiler does in the packs here, and refuse what it
//! refuses in one file alone.

#![allow(clippy::unwrap_used, reason = "tests may panic on setup failures")]

use std::collections::BTreeMap;
use std::path::Path;

use hushfire_packs::{Limits, read};
use hushfire_schema::{describe, yaml};
use jsonschema::Validator;
use serde_json::{Value, json};

fn validators() -> BTreeMap<&'static str, Validator> {
    let schemas = describe::schemas().into_iter();
    schemas
        .map(|(kind, schema)| (kind, jsonschema::validator_for(schema.as_value()).unwrap()))
        .collect()
}

/// The kind of file at this path in a pack, unless it's text, art or for people.
fn kind(path: &str) -> Option<&'static str> {
    let (folder, _) = path.split_once('/').unwrap_or(("", path));
    match folder {
        "" if path == "pack.yaml" => Some("pack"),
        "roles" => Some("role"),
        "setups" => Some("setup"),
        "rules" => Some("rules"),
        "modifiers" => Some("modifier"),
        _ => None,
    }
}

#[test]
fn every_file_of_every_pack_here_fits_its_schema() {
    let validators = validators();
    let mut seen = BTreeMap::new();
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    for pack in [
        "official/werewolf",
        "official/mafia",
        "conformance/fenlight",
        "conformance/gaslight-row",
        "conformance/borrowed-coats",
        "conformance/moonlit-ball",
        "conformance/wrong-postcard",
        "conformance/locked-box",
        "conformance/parted-decks",
        "conformance/silent-supper",
        "conformance/guild-hall",
        "conformance/salt-road",
        "conformance/velvet-court",
        "conformance/winter-station",
    ] {
        for (path, bytes) in read(&content.join(pack), &Limits::default()).unwrap() {
            let Some(kind) = kind(&path) else { continue };
            let file: Value = yaml::from_str(&String::from_utf8(bytes).unwrap()).unwrap();
            let wrong: Vec<String> = validators[kind]
                .iter_errors(&file)
                .map(|error| format!("{}: {error}", error.instance_path()))
                .collect();
            assert!(wrong.is_empty(), "{pack}/{path}: {wrong:#?}");
            *seen.entry(kind).or_insert(0) += 1;
        }
    }
    assert_eq!(seen.len(), 5, "a kind of file is in none of them: {seen:?}");
}

#[test]
fn a_file_with_a_mistake_of_its_own_doesnt() {
    let validators = validators();
    let role = |field: &str, value: Value| {
        let mut role = json!({ "team": "village" });
        role[field] = value;
        role
    };
    assert!(validators["role"].is_valid(&json!({ "team": "village" })));
    for (what, wrong) in [
        ("no team", json!({})),
        ("a misspelt field", role("abilites", json!([]))),
        ("a name with a space", role("team", json!("The Village"))),
        ("a number for yes or no", role("complex", json!(1))),
        (
            "an icon of a kind the app can't show",
            role("icon", json!("seer.gif")),
        ),
        (
            "an ability that's neither kind",
            role("abilities", json!([{ "seer": {} }])),
        ),
    ] {
        assert!(!validators["role"].is_valid(&wrong), "{what}");
    }
    let settings = |value: Value| json!({ "settings": { "day": { "vote": value } } });
    for open in [
        json!(null),
        json!({ "seconds": 90, "who": ["village", true] }),
    ] {
        assert!(validators["modifier"].is_valid(&settings(open)));
    }
    for free in [json!("Free text"), json!({ "Two words": 1 }), json!(1.5)] {
        assert!(!validators["modifier"].is_valid(&settings(free)));
    }
}
