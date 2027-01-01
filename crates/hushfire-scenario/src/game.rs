//! The games scenarios can play.
//!
//! A [`GameDef`] is what the runner needs from a game: how to build it for a number of seats,
//! and the [`Vocabulary`] its scenarios are written in. [`builtin`] gives the engine's toy game
//! and every game that comes with the app, and [`of_catalog`] those of any other packs.

use std::fmt;
use std::sync::Arc;

use hushfire_engine::engine::Game;
use hushfire_engine::toy;
use hushfire_games::catalog::{self, Catalog, InstallError};
use hushfire_games::pack::BuildError;
use thiserror::Error;

use crate::phrase::{Vocabulary, VocabularyError};

/// Builds a game for a number of seats.
pub type Build = Arc<dyn Fn(u16) -> Result<Game, BuildError> + Send + Sync>;

/// The vocabularies in `games/`, by game, as `build.rs` found them.
const VOCABULARIES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/vocabularies.rs"));

/// A game scenarios can play.
#[derive(Clone)]
pub struct GameDef {
    /// The name scenarios give in their `game` field.
    pub name: String,
    /// Builds the game for a number of seats.
    pub build: Build,
    /// The game's readable phrases.
    pub vocabulary: Vocabulary,
}

impl fmt::Debug for GameDef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GameDef")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// Why the built-in games can't be listed. A test catches either first.
#[derive(Debug, Error)]
pub enum BuiltInError {
    /// A pack that comes with the app is broken.
    #[error(transparent)]
    Pack(#[from] InstallError),
    /// A vocabulary in `games/` is broken.
    #[error("the vocabulary of {0}: {1}")]
    Vocabulary(&'static str, Box<VocabularyError>),
}

/// The games built into the runner: the engine's toy game, and those of the packs that come with
/// the app.
///
/// # Errors
///
/// Returns a [`BuiltInError`] if a built-in pack or vocabulary is broken.
pub fn builtin() -> Result<Vec<GameDef>, BuiltInError> {
    let mut games = vec![GameDef {
        name: "toy".to_owned(),
        build: Arc::new(|seats| Ok(toy::game(seats)?)),
        vocabulary: Vocabulary::default(),
    }];
    games.extend(of_catalog(catalog::built_in()?));
    for (name, text) in VOCABULARIES {
        if let Some(game) = games.iter_mut().find(|game| game.name == *name) {
            game.vocabulary = Vocabulary::from_yaml(text)
                .map_err(|e| BuiltInError::Vocabulary(name, Box::new(e)))?;
        }
    }
    Ok(games)
}

/// Every game in a catalog, by its id there. Their scenarios are written in core syntax until
/// they're given a vocabulary.
#[must_use]
pub fn of_catalog(catalog: &Catalog) -> Vec<GameDef> {
    let game = |entry: &catalog::Entry| {
        let entry = entry.clone();
        GameDef {
            name: entry.id().to_owned(),
            build: Arc::new(move |seats| entry.build(seats)),
            vocabulary: Vocabulary::default(),
        }
    };
    catalog.games().map(game).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_game_has_a_vocabulary_and_no_vocabulary_is_left_over() {
        let games = builtin().unwrap();
        let mut names: Vec<&str> = games.iter().map(|g| g.name.as_str()).collect();
        names.sort_unstable();
        let worded: Vec<&str> = VOCABULARIES.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, worded);
    }
}
