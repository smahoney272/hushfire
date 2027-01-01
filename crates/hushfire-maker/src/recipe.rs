//! What someone fills in to have a pack made.

use std::collections::BTreeSet;

use hushfire_engine::id::Name;
use hushfire_schema::pack::Rating;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::Base;
use crate::pattern::Pattern;

/// The longest a name can be, in characters.
const LONGEST_NAME: usize = 40;
/// The longest a card's words or a question can be, in characters.
const LONGEST_WORDS: usize = 400;
/// The most new roles a pack can have.
const MOST_ROLES: usize = 12;
/// The most abilities a role can have.
const MOST_ABILITIES: usize = 3;
/// The longest an id can be. A game's id is the pack's and the setup's, and is at most 64.
const LONGEST_ID: usize = 30;

/// A pack to make: a game that comes with the app, with new roles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    /// The pack's id, which never changes once it's played.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Name,
    /// What it's called.
    pub name: String,
    /// The game it starts from, by id.
    pub base: String,
    /// Which release of it this is, from 1. Any change can be a big one, so each is a whole number.
    pub release: u32,
    /// Who it's suitable for.
    #[cfg_attr(feature = "ts", ts(type = "\"everyone\" | \"teen\" | \"adult\""))]
    pub rating: Rating,
    /// The new roles.
    pub roles: Vec<NewRole>,
}

/// A new role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct NewRole {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Name,
    /// What it's called.
    pub name: String,
    /// What its card says it does.
    pub card: String,
    /// The team it plays for: one of the game's.
    pub team: String,
    /// Whether every game has it. Otherwise it may be dealt or not, like the game's own.
    pub always: bool,
    /// What it's asked at night, if it acts then.
    pub asks: Option<String>,
    /// What it can do.
    pub abilities: Vec<Pattern>,
}

/// Something in a recipe that can't be made. Those about a role say which, counted from 0.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "why", rename_all = "kebab-case")]
pub enum RecipeProblem {
    /// Roles can't be added to that game.
    #[error("roles can't be added to that game")]
    UnknownGame,
    /// The pack's name is missing or too long, or its id is.
    #[error("the pack's name is missing or too long")]
    BadName,
    /// It has no new roles, or too many.
    #[error("a pack has 1 to 12 new roles")]
    RoleCount,
    /// Two roles have the same id, or one has the id of one of the game's own.
    #[error("role {role} has the id of another")]
    SameRole {
        /// Which.
        role: usize,
    },
    /// A role's name is missing or too long, or its id is.
    #[error("role {role}'s name is missing or too long")]
    BadRoleName {
        /// Which.
        role: usize,
    },
    /// A role's card or question is missing or too long.
    #[error("role {role}'s words are missing or too long")]
    BadWords {
        /// Which.
        role: usize,
    },
    /// A role, or one of its abilities, names a team the game doesn't have.
    #[error("role {role} names a team the game doesn't have")]
    UnknownTeam {
        /// Which.
        role: usize,
    },
    /// A role has too many abilities, or the same one twice.
    #[error("role {role} has too many abilities, or one twice")]
    TooManyAbilities {
        /// Which.
        role: usize,
    },
    /// A role has a rule whose parts don't go together.
    #[error("role {role} has a rule whose parts don't go together")]
    BadRule {
        /// Which.
        role: usize,
    },
    /// A role acts at night in more than one way.
    #[error("role {role} acts at night in more than one way")]
    TwoAtNight {
        /// Which.
        role: usize,
    },
}

impl Recipe {
    /// Makes sure it can be made.
    pub(crate) fn check(&self, base: &Base) -> Result<(), RecipeProblem> {
        if !fits(&self.name, LONGEST_NAME) || self.id.as_str().len() > LONGEST_ID {
            return Err(RecipeProblem::BadName);
        }
        if self.release == 0 {
            return Err(RecipeProblem::BadName);
        }
        if !(1..=MOST_ROLES).contains(&self.roles.len()) {
            return Err(RecipeProblem::RoleCount);
        }
        let mut ids = BTreeSet::new();
        for (role, new) in self.roles.iter().enumerate() {
            if !ids.insert(&new.id) {
                return Err(RecipeProblem::SameRole { role });
            }
            new.check(role, base)?;
        }
        Ok(())
    }

    /// Whether a role needs a Narrator to say what happens.
    pub(crate) fn needs_narrator(&self) -> bool {
        self.abilities()
            .any(|ability| matches!(ability, Pattern::Judged { .. }))
    }

    /// Every new role's abilities.
    pub(crate) fn abilities(&self) -> impl Iterator<Item = &Pattern> {
        self.roles.iter().flat_map(|role| &role.abilities)
    }
}

impl NewRole {
    fn check(&self, role: usize, base: &Base) -> Result<(), RecipeProblem> {
        if !fits(&self.name, LONGEST_NAME) || self.id.as_str().len() > LONGEST_ID {
            return Err(RecipeProblem::BadRoleName { role });
        }
        let at_night = self.abilities.iter().filter(|a| a.turn().is_some()).count();
        let asks = self.asks.as_deref();
        if !fits(&self.card, LONGEST_WORDS)
            || asks.is_some_and(|asks| !fits(asks, LONGEST_WORDS))
            || self.is_complex() && asks.is_none()
        {
            return Err(RecipeProblem::BadWords { role });
        }
        let teams = self.abilities.iter().flat_map(Pattern::teams);
        if !teams
            .chain([&self.team])
            .all(|team| base.teams.contains(team))
        {
            return Err(RecipeProblem::UnknownTeam { role });
        }
        // A role can have several rules, but not the same one twice.
        let one_each = |ability: &Pattern| match ability {
            Pattern::Rule(own) => (ability.id(), Some(own.clone())),
            _ => (ability.id(), None),
        };
        let kinds: BTreeSet<_> = self.abilities.iter().map(one_each).collect();
        if self.abilities.len() > MOST_ABILITIES || kinds.len() < self.abilities.len() {
            return Err(RecipeProblem::TooManyAbilities { role });
        }
        let sound = |ability: &Pattern| match ability {
            Pattern::Rule(own) => own.is_sound(),
            _ => true,
        };
        if !self.abilities.iter().all(sound) {
            return Err(RecipeProblem::BadRule { role });
        }
        if at_night > 1 {
            return Err(RecipeProblem::TwoAtNight { role });
        }
        Ok(())
    }

    /// Whether playing it asks something of someone, beyond talking and voting.
    pub(crate) fn is_complex(&self) -> bool {
        self.abilities.iter().any(Pattern::acts_at_night)
    }
}

/// Whether text says something, and isn't too long.
fn fits(text: &str, longest: usize) -> bool {
    !text.trim().is_empty() && text.chars().count() <= longest
}
