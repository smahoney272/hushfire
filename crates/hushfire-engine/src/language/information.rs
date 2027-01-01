//! Named policies: what players are told when an answer is open and nobody is there to decide it
//! ([ADR 0072](../../../../docs/adr/0072-information-policies.md)).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::{Fact, Name, SeatId};
use crate::language::run::Run;
use crate::language::store;
use crate::layers::Subject;
use crate::name;
use crate::value::Value;

/// How an open answer is chosen with no Narrator.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Policy {
    /// Any allowed answer, at random.
    #[default]
    Random,
    /// The true answer where the ability allows it, and otherwise a false one at random.
    TrueWhenAllowed,
    /// The false answer furthest from the truth: a heuristic, from what the answers are rather than
    /// from how the game stands. Answers equally far away are drawn from at random.
    MostMisleading,
}

impl Policy {
    /// Every policy, for a list to choose from.
    pub const ALL: [Self; 3] = [Self::Random, Self::TrueWhenAllowed, Self::MostMisleading];

    /// Its name, as packs write it and the log keeps it.
    #[must_use]
    pub fn name(self) -> Name {
        match self {
            Self::Random => name!("random"),
            Self::TrueWhenAllowed => name!("true-when-allowed"),
            Self::MostMisleading => name!("most-misleading"),
        }
    }
}

/// Which policies a setup's games use.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Policies {
    /// The one for every ability that isn't listed.
    #[serde(default)]
    pub policy: Policy,
    /// The ones for particular abilities.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub abilities: BTreeMap<Name, Policy>,
}

impl Policies {
    /// Whether it says nothing beyond the defaults, which a compiled pack leaves out.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

impl Run<'_> {
    /// The allowed answers a policy draws from at random. `seen` is the true answer, and allowed
    /// only if it's among the options.
    pub(super) fn policy_options(
        &self,
        policy: Policy,
        options: &[Value],
        seen: &Value,
    ) -> Vec<Value> {
        match policy {
            Policy::TrueWhenAllowed if options.contains(seen) => vec![seen.clone()],
            Policy::Random | Policy::TrueWhenAllowed => options.to_vec(),
            Policy::MostMisleading => {
                let far = |option: &Value| self.misleads_by(option, seen);
                let furthest = options.iter().map(far).max();
                let kept = options.iter().filter(|o| Some(far(o)) == furthest);
                kept.cloned().collect()
            }
        }
    }

    /// How far a false answer is from the truth: the difference between numbers, and for roles and
    /// players whether they're on another team.
    fn misleads_by(&self, option: &Value, truth: &Value) -> u64 {
        match (option, truth) {
            _ if option == truth => 0,
            (Value::Int(a), Value::Int(b)) => a.abs_diff(*b),
            (Value::Map(a), Value::Map(b)) => a
                .iter()
                .filter_map(|(key, value)| Some(self.misleads_by(value, b.get(key)?)))
                .fold(0, u64::saturating_add),
            (Value::Name(a), Value::Name(b)) => {
                let team = |role| self.rules.role(role)?.facets.get(&store::TEAM);
                1 + u64::from(team(a) != team(b))
            }
            (Value::Seat(a), Value::Seat(b)) => {
                let team = |seat: SeatId| {
                    let team = Fact(store::TEAM);
                    self.state.truth.get(Subject::Seat(seat), &team)
                };
                1 + u64::from(team(*a) != team(*b))
            }
            _ => 1,
        }
    }
}
