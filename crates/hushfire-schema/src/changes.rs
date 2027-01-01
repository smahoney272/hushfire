//! What someone changes of a pack's setup to make one of their own
//! ([ADR 0102](../../../docs/adr/0102-setups-of-your-own.md)).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::pack::{CategoryId, PlayerRange, RoleId};

/// Changes to one of a pack's setups. Whether they can be played is for `hushfire-games` to say.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct SetupChanges {
    /// How many can play, if that's fewer tables than the setup is for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub players: Option<PlayerRange>,
    /// The setup's roles that are never dealt.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub without: BTreeSet<RoleId>,
    /// The most copies of a role there can be, where that isn't as the setup says.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub copies: BTreeMap<RoleId, u16>,
    /// How many of each category are dealt, for the player counts where that isn't as the setup says.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub counts: BTreeMap<u16, BTreeMap<CategoryId, u16>>,
}

impl SetupChanges {
    /// Whether it changes nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}
