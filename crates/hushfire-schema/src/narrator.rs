//! Whether a pack's games have a Narrator, and how they play without one
//! ([ADR 0070](../../../docs/adr/0070-games-without-a-narrator.md)).

use std::collections::BTreeMap;

use hushfire_engine::id::{ModuleId, PhaseId};
use hushfire_engine::plan::PhasePlan;
use hushfire_engine::value::Value;
use serde::{Deserialize, Serialize};

/// Module settings on a plan's phases, by phase and then module.
pub type PhaseSettings = BTreeMap<PhaseId, BTreeMap<ModuleId, Value>>;

/// Whether games have a Narrator.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum NarratorUse {
    /// Every game has one.
    #[default]
    Needed,
    /// A game can have one, or be run by the rules.
    Optional,
    /// The rules run every game.
    Never,
}

impl NarratorUse {
    /// Whether it's the default, which the canonical form leaves out.
    #[must_use]
    pub fn is_needed(&self) -> bool {
        *self == Self::Needed
    }

    /// Whether a game can be run by a Narrator, or by the rules.
    #[must_use]
    pub fn allows(self, by: RunBy) -> bool {
        match by {
            RunBy::Narrator => self != Self::Never,
            RunBy::Rules => self != Self::Needed,
        }
    }
}

/// Who runs one game.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum RunBy {
    /// A Narrator, who sees everything and makes the choices the rules leave open.
    #[default]
    Narrator,
    /// The rules alone. Nobody at the table sees more than a player does.
    Rules,
}

/// Merges settings over a plan's own: each key given replaces the plan's, one level deep. Where
/// either isn't a map, the given one replaces the plan's whole.
pub(crate) fn set_on(plan: &mut PhasePlan, settings: &PhaseSettings) {
    for phase in &mut plan.phases {
        let Some(given) = settings.get(&phase.id) else {
            continue;
        };
        for used in &mut phase.modules {
            if let Some(given) = given.get(&used.module) {
                used.settings = merged(&used.settings, given);
            }
        }
    }
}

fn merged(own: &Value, given: &Value) -> Value {
    match (own, given) {
        (Value::Map(own), Value::Map(given)) => {
            let mut all = own.clone();
            all.extend(given.iter().map(|(k, v)| (k.clone(), v.clone())));
            Value::Map(all)
        }
        _ => given.clone(),
    }
}
