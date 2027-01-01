//! Game modifiers: rule changes for a whole game, which whoever starts it can add
//! ([ADR 0080](../../../docs/adr/0080-game-modifiers.md)).

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::id::{Name, SeatId};
use serde::{Deserialize, Serialize};

use crate::changes::SetupChanges;
use crate::narrator::{PhaseSettings, RunBy};
use crate::pack::{SetupId, TeamId};

/// A rule change for a whole game. Its `modifier-<id>` message names it, and that message's `help`
/// says what it does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Modifier {
    /// The setups it's for. Every one if it names none.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub setups: BTreeSet<SetupId>,
    /// The modifiers it can't be played with. Naming one in either is enough.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub excludes: BTreeSet<Name>,
    /// The settings it changes, by phase and then module, merged over all others.
    pub settings: PhaseSettings,
}

impl Modifier {
    /// Whether a setup's games can have it.
    #[must_use]
    pub fn is_for(&self, setup: &SetupId) -> bool {
        self.setups.is_empty() || self.setups.contains(setup)
    }

    /// Whether this one, called `own`, can't be played with `other`.
    #[must_use]
    pub fn excludes(&self, own: &Name, other: &Name, with: &Self) -> bool {
        self.excludes.contains(other) || with.excludes.contains(own)
    }
}

/// What a player would rather, when roles are dealt at random
/// ([ADR 0082](../../../docs/adr/0082-preferences-in-the-deal.md)). It makes some roles less likely for
/// them, never impossible. Only the Narrator is ever told.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Wish {
    /// Something simple, rather than a role the pack calls complex.
    #[serde(default, skip_serializing_if = "is_false")]
    pub simple: bool,
    /// The teams they'd rather not be on.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub avoids: BTreeSet<TeamId>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes fields by reference"
)]
pub(crate) const fn is_false(value: &bool) -> bool {
    !*value
}

/// How one game is played: who runs it, its modifiers and what its players would rather.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Played {
    /// Who runs it.
    pub by: RunBy,
    /// Its modifiers, by identifier.
    pub modifiers: BTreeSet<Name>,
    /// What's changed of its setup ([ADR 0102](../../../docs/adr/0102-setups-of-your-own.md)).
    #[serde(default, skip_serializing_if = "SetupChanges::is_empty")]
    pub changes: SetupChanges,
    /// What players would rather be dealt, for those who said.
    pub wishes: BTreeMap<SeatId, Wish>,
    /// The team each player was last on, if the table spreads teams around. A random deal makes that
    /// team a little less likely for them ([ADR 0084](../../../docs/adr/0084-spreading-teams-around.md)).
    pub last_teams: BTreeMap<SeatId, TeamId>,
}

impl From<RunBy> for Played {
    /// Run this way, with no modifiers or wishes.
    fn from(by: RunBy) -> Self {
        Self {
            by,
            ..Self::default()
        }
    }
}
