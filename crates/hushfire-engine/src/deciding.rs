//! Who chooses what an ability tells a player when more than one answer is allowed, and how a
//! Narrator changes that during a game
//! ([ADR 0085](../../../docs/adr/0085-changing-who-decides.md)).
//!
//! A change is the Narrator's own business: nobody else is told, because it would say that an
//! ability may be failing. It holds for the rest of the game, from the next answer that's needed.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::Name;
use crate::language::information::Policy;
use crate::timing::Layer;

/// Who or what chooses between the answers an ability may give.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Decider {
    /// The Narrator is asked each time.
    Narrator,
    /// [`Policy::Random`].
    Random,
    /// [`Policy::TrueWhenAllowed`].
    TrueWhenAllowed,
    /// [`Policy::MostMisleading`].
    MostMisleading,
}

impl Decider {
    /// The policy that chooses, unless the Narrator does.
    #[must_use]
    pub fn policy(self) -> Option<Policy> {
        match self {
            Self::Narrator => None,
            Self::Random => Some(Policy::Random),
            Self::TrueWhenAllowed => Some(Policy::TrueWhenAllowed),
            Self::MostMisleading => Some(Policy::MostMisleading),
        }
    }
}

impl From<Policy> for Decider {
    fn from(policy: Policy) -> Self {
        match policy {
            Policy::Random => Self::Random,
            Policy::TrueWhenAllowed => Self::TrueWhenAllowed,
            Policy::MostMisleading => Self::MostMisleading,
        }
    }
}

/// The changes made in this game, by ability.
pub type Deciders = BTreeMap<Name, Decider>;

/// Who decides for one ability, for the Narrator's screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    /// The ability.
    pub ability: Name,
    /// The roles that have it, or none for one of the game's own.
    pub roles: Vec<Name>,
    /// Who decides now.
    pub by: Decider,
    /// Where that comes from.
    pub from: Layer,
    /// Everyone and everything that could, the usual one first.
    pub choices: Vec<Decider>,
}
