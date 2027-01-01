//! Every built-in game has scenarios and they pass, and every scenario in `tests/should-fail` fails with the
//! message its first line names. The second set shows the runner catches what it should.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::fs;
use std::path::{Path, PathBuf};

use hushfire_scenario::game::{self, GameDef};
use hushfire_scenario::run::run_text;

fn yaml_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "yaml"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no scenarios in {}", dir.display());
    files
}

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Plays every scenario in a game's folder.
fn play_all(folder: &Path, games: &[GameDef]) {
    for path in yaml_files(&folder.join("scenarios")) {
        let text = fs::read_to_string(&path).unwrap();
        if let Err(error) = run_text(&text, games) {
            panic!("{}: {error}", path.display());
        }
    }
}

#[test]
fn every_games_scenarios_pass_all_three_ways() {
    let games = game::builtin().unwrap();
    let played: Vec<PathBuf> = games
        .iter()
        .map(|game| crate_dir().join("games").join(&game.name))
        .collect();
    std::thread::scope(|scope| {
        for folder in &played {
            scope.spawn(|| play_all(folder, &games));
        }
    });
}

#[test]
fn every_broken_scenario_fails_with_the_message_it_names() {
    let games = game::builtin().unwrap();
    for path in yaml_files(&crate_dir().join("tests/should-fail")) {
        let text = fs::read_to_string(&path).unwrap();
        let expected = text
            .lines()
            .next()
            .and_then(|line| line.strip_prefix("# fails: "))
            .unwrap_or_else(|| panic!("{} has no `# fails:` line", path.display()));
        match run_text(&text, &games) {
            Ok(report) => panic!("{} passed: {report:?}", path.display()),
            Err(error) => assert!(
                error.to_string().contains(expected),
                "{}\nexpected: {expected}\n     got: {error}",
                path.display()
            ),
        }
    }
}
