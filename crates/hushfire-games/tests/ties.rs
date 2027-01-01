//! A tie the Narrator breaks, in a pack that's also played without one.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod packs;

use hushfire_engine::engine::Game;
use hushfire_engine::id::PhaseId;
use hushfire_engine::name;
use hushfire_engine::value::Value;
use hushfire_games::pack;
use hushfire_schema::narrator::RunBy;

/// What the voting phase does with a tie.
fn ties(game: &Game) -> Option<Value> {
    let phase = game.plan().phase(&PhaseId(name!("voting")))?;
    let vote = phase.modules.iter().find(|m| m.module.0 == name!("vote"))?;
    vote.settings.get(&name!("ties")).cloned()
}

#[test]
fn a_tie_left_to_the_narrator_puts_nobody_out_in_a_game_without_one() {
    let mut files = packs::files("official/werewolf");
    let manifest = String::from_utf8(files["pack.yaml"].clone()).unwrap();
    assert!(manifest.contains("ties: no-one"));
    let manifest = manifest.replace("ties: no-one", "ties: narrator");
    files.insert("pack.yaml".to_owned(), manifest.into_bytes());

    let pack = pack::compile_files(&files).unwrap().compiled.pack;
    let setup = pack.setups.keys().next().unwrap().to_string();
    for (by, expected) in [
        (RunBy::Narrator, name!("narrator")),
        (RunBy::Rules, name!("no-one")),
    ] {
        let game = pack::build_played(&pack, &setup, 6, &by.into()).unwrap();
        assert_eq!(ties(&game), Some(Value::Name(expected)), "{by:?}");
    }
}
