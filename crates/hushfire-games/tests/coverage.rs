//! Every pattern and hard interaction listed in `docs/design/pattern-coverage.md` names a test that
//! shows it, and every test named there exists.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers outside #[test] functions may panic too"
)]
#![allow(clippy::disallowed_methods, reason = "it reads the docs and the tests")]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).expect(path)
}

/// Whether `id` matches a pattern ID (`INFO-ALIGN-1`) or a hard interaction ID (`H4`).
fn is_valid_id(id: &str) -> bool {
    let hard = id
        .strip_prefix('H')
        .is_some_and(|n| n.parse::<u8>().is_ok());
    hard || id.split('-').count() == 3 && id.ends_with(|c: char| c.is_ascii_digit())
}

/// Each row's last cell, by its pattern. A row names a pattern once.
fn rows() -> BTreeMap<String, String> {
    let mut rows = BTreeMap::new();
    for line in read("docs/design/pattern-coverage.md").lines() {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        if let ["", id, _, tests, ""] = cells[..]
            && id.starts_with('`')
        {
            let id = id.trim_matches('`').to_owned();
            assert!(!rows.contains_key(&id), "{id} has two rows");
            rows.insert(id, tests.to_owned());
        }
    }
    rows
}

/// The names in backticks.
fn named(tests: &str) -> Vec<&str> {
    tests.split('`').skip(1).step_by(2).collect()
}

/// Whether a test is where its name says: a scenario, or a function marked as a test.
fn exists(test: &str) -> bool {
    let Some((place, function)) = test.split_once("::") else {
        let Some((game, scenario)) = test.split_once('/') else {
            return false;
        };
        return root()
            .join("crates/hushfire-scenario/games")
            .join(game)
            .join("scenarios")
            .join(format!("{scenario}.yaml"))
            .is_file();
    };
    let Some((krate, file)) = place.split_once(':') else {
        return false;
    };
    ["tests", "src/language/tests", "src"].iter().any(|dir| {
        let path = root().join(format!("crates/hushfire-{krate}/{dir}/{file}.rs"));
        let Ok(source) = fs::read_to_string(path) else {
            return false;
        };
        source
            .split_once(&format!("fn {function}("))
            .is_some_and(|(before, _)| {
                before
                    .trim_end()
                    .lines()
                    .rev()
                    .take_while(|line| !line.trim().is_empty() && line.trim() != "}")
                    .any(|line| line.trim().starts_with("#[") && line.contains("test"))
            })
    })
}

#[test]
fn every_pattern_and_hard_interaction_has_a_row_and_no_row_is_stray() {
    let rows = rows();
    assert_eq!(
        rows.len(),
        140 + 14,
        "expected 140 patterns and 14 hard interactions"
    );
    let invalid: Vec<_> = rows.keys().filter(|id| !is_valid_id(id)).collect();
    assert!(invalid.is_empty(), "invalid pattern ids: {invalid:?}");
}

#[test]
fn every_row_names_a_test_and_every_test_named_exists() {
    let rows = rows();
    let missing: Vec<_> = rows
        .iter()
        .flat_map(|(id, tests)| named(tests).into_iter().map(move |t| (id, t)))
        .filter(|(_, test)| !exists(test))
        .collect();
    assert!(missing.is_empty(), "no such test: {missing:#?}");
    let untested: Vec<_> = rows
        .iter()
        .filter(|(_, tests)| named(tests).is_empty())
        .map(|(id, _)| id.as_str())
        .collect();
    assert_eq!(untested, [""; 0]);
}

#[test]
fn a_test_that_isnt_there_is_noticed() {
    assert!(exists("low-tide/the-harpooner-strikes-the-wisp"));
    assert!(!exists("low-tide/the-harpooner-goes-fishing"));
    assert!(exists("stdlib:vote::ballots_must_fit_the_vote"));
    assert!(!exists("stdlib:vote::ballots_must"));
    assert!(!exists("engine:patterns::pick"), "a helper isn't a test");
}
