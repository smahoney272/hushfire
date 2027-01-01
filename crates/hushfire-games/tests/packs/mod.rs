//! The packs in `content/`, read from their folders, and the games built from them.

#![allow(
    clippy::unwrap_used,
    dead_code,
    reason = "test helpers may panic, and each user needs only some of them"
)]

use std::path::Path;

use hushfire_engine::engine::Game;
use hushfire_games::catalog::{Entry, built_in};
use hushfire_packs::PackFiles;
use hushfire_schema::compile::Limits;

/// A pack's files, from its folder in `content/`, such as `official/werewolf`.
pub(crate) fn files(folder: &str) -> PackFiles {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    hushfire_packs::read(&content.join(folder), &Limits::default()).unwrap()
}

/// A built-in game, by id.
pub(crate) fn entry(id: &str) -> &'static Entry {
    built_in().unwrap().find(id).unwrap()
}

/// A built-in game for a number of seats.
pub(crate) fn game(id: &str, seats: u16) -> Game {
    entry(id).build(seats).unwrap()
}

/// The English wording of a built-in game's pack, as Fluent source.
pub(crate) fn english(id: &str) -> String {
    let text = &entry(id).pack().text;
    let (_, messages) = text.iter().find(|(l, _)| l.as_str() == "en").unwrap();
    let messages: Vec<&str> = messages.values().map(String::as_str).collect();
    messages.join("\n")
}
