//! Makes a game pack from a [`Recipe`]: a game that comes with the app, and new roles for it, each described by
//! [patterns](Pattern) and their settings ([ADR 0104](../../../docs/adr/0104-the-role-maker.md)).
//!
//! What comes out is the files of an ordinary pack, as if someone had written them by hand. It's checked, installed
//! and played like any other, so making one here can do nothing that writing one can't.

mod base;
mod pattern;
mod recipe;
mod rule;

use std::collections::BTreeMap;

use hushfire_games::catalog;
use serde::Serialize;
use thiserror::Error;

pub use pattern::{Pattern, Votes};
pub use recipe::{NewRole, Recipe, RecipeProblem};
pub use rule::{How, Only, Rule, Then, When, Who};

/// A pack's files, by path within the pack.
pub type PackFiles = BTreeMap<String, Vec<u8>>;

/// The packs whose games new roles can be added to.
const BASES: [&str; 2] = ["mafia", "werewolf"];

/// Why a pack couldn't be made.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MakeError {
    /// The recipe asks for something that can't be made.
    #[error(transparent)]
    Recipe(#[from] RecipeProblem),
    /// The game to start from can't be read. It comes with the app, so this never happens.
    #[error("the game to start from can't be read: {0}")]
    Base(String),
}

/// A game roles can be added to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Base {
    /// The game's id, such as `mafia-big-city`.
    pub game: String,
    /// Its teams, for new roles to play for.
    pub teams: Vec<String>,
}

/// The games roles can be added to, the one played where nothing else is chosen first.
#[must_use]
pub fn bases() -> Vec<Base> {
    let Ok(games) = catalog::built_in() else {
        return Vec::new();
    };
    let mut bases: Vec<_> = games
        .games()
        .filter(|game| BASES.contains(&game.pack().id.as_str()))
        .map(|game| Base {
            game: game.id().to_owned(),
            teams: game.teams().iter().map(ToString::to_string).collect(),
        })
        .collect();
    bases.sort_by_key(|base| base.game != catalog::DEFAULT);
    bases
}

/// Makes a pack.
///
/// # Errors
///
/// Returns a [`MakeError`] if the recipe asks for something that can't be made.
pub fn make(recipe: &Recipe) -> Result<PackFiles, MakeError> {
    let base = bases().into_iter().find(|base| base.game == recipe.base);
    let base = base.ok_or(RecipeProblem::UnknownGame)?;
    recipe.check(&base)?;
    base::add_roles(recipe)
}
