//! Games started with modifiers ([ADR 0080](../../../docs/adr/0080-game-modifiers.md)).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::collections::BTreeSet;

use hushfire_board::{Board, Played, RunBy, catalog};
use hushfire_engine::id::Name;

const NOON: u32 = 1_800_000_000;

fn start(game: &str, by: RunBy, modifiers: &[&str]) -> Result<Board, String> {
    let modifiers = modifiers.iter().map(|id| Name::new(*id).unwrap()).collect();
    let played = Played {
        by,
        modifiers,
        ..Played::default()
    };
    Board::start_played(game, 7, [3; 32], NOON, played).map_err(|error| error.to_string())
}

#[test]
fn a_game_keeps_its_modifiers_when_its_opened_again() {
    let board = start("werewolf", RunBy::Narrator, &["secret-ballots"]).unwrap();
    let chosen = BTreeSet::from([Name::new("secret-ballots").unwrap()]);
    assert_eq!(board.modifiers(), &chosen);
    assert_eq!(board.show().unwrap().modifiers, chosen);
    let opened = Board::open(&board.save().unwrap()).unwrap();
    assert_eq!(opened.show().unwrap(), board.show().unwrap());
    // Its rules are the same too, not only what it says of them.
    assert!(format!("{opened:?}").contains("secret"));
    assert_eq!(format!("{opened:?}"), format!("{board:?}"));
}

#[test]
fn a_game_with_none_is_saved_as_games_were_before_there_were_any() {
    let board = start("werewolf", RunBy::Narrator, &[]).unwrap();
    let saved: serde_json::Value = serde_json::from_str(&board.save().unwrap()).unwrap();
    assert_eq!(saved.get("modifiers"), None);
    let opened = Board::open(&saved.to_string()).unwrap();
    assert_eq!(opened.modifiers(), &BTreeSet::new());
}

#[test]
fn a_modifier_the_game_doesnt_have_is_refused() {
    for (game, id) in [("werewolf", "nonesuch"), ("low-tide", "secret-ballots")] {
        let refused = start(game, RunBy::Narrator, &[id]).unwrap_err();
        assert!(refused.contains("those modifiers"), "{refused}");
    }
}

#[test]
fn every_game_starts_with_each_of_its_modifiers_however_its_run() {
    let mut tried = 0;
    for game in catalog::built_in().unwrap().games() {
        for (id, _) in game.modifiers() {
            for by in [RunBy::Narrator, RunBy::Rules] {
                if game.narrator().allows(by) {
                    start(game.id(), by, &[id.as_str()]).unwrap();
                    tried += 1;
                }
            }
        }
    }
    assert!(tried > 0);
}
