//! Problems with a deal, as the Narrator's board shows them before the reveal.

use std::collections::BTreeMap;

use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::name;
use hushfire_engine::value::Value;

use super::config::{Category, RoleId};

/// Something about a deal that breaks the setup's rules. An automated deal never has any but a
/// clash it couldn't avoid; a Narrator dealing by hand sees them as warnings and has the final say.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Problem {
    /// A seat has no role yet.
    Unassigned(SeatId),
    /// A role isn't in the role list.
    UnknownRole(RoleId),
    /// The count table has no row for this many players.
    NoCountRow,
    /// A category has the wrong number of roles.
    CountMismatch {
        /// The category.
        category: Category,
        /// How many it should have, after adjustments.
        want: i32,
        /// How many it has.
        got: i32,
    },
    /// A role is in play more times than it allows.
    TooManyCopies(RoleId),
    /// A required role isn't in play.
    RequiredMissing(RoleId),
    /// Two roles that exclude each other are both in play.
    ExcludedTogether(RoleId, RoleId),
    /// Two roles that work badly together are both in play. It's allowed, so it's only advice.
    Clashing(RoleId, RoleId),
    /// A role is in play without a role it needs.
    NeedsMissing {
        /// The role with the condition.
        role: RoleId,
        /// The role it needs.
        needs: RoleId,
    },
    /// A seat rule doesn't hold. Rules are numbered from 0 in the order the setup lists them.
    SeatRuleBroken(usize),
    /// A role in play offers several count changes and none has been picked.
    AdjustmentUnpicked(RoleId),
}

impl Problem {
    /// The problem as event data, for the Narrator's board.
    #[must_use]
    pub fn to_value(&self) -> Value {
        let role = |id: &RoleId| Value::Name(id.0.clone());
        let (kind, fields): (Name, Vec<(Name, Value)>) = match self {
            Self::Unassigned(seat) => (
                name!("unassigned"),
                vec![(name!("seat"), Value::Seat(*seat))],
            ),
            Self::UnknownRole(id) => (name!("unknown-role"), vec![(name!("role"), role(id))]),
            Self::NoCountRow => (name!("no-count-row"), vec![]),
            Self::CountMismatch {
                category,
                want,
                got,
            } => (
                name!("count-mismatch"),
                vec![
                    (name!("category"), Value::Name(category.0.clone())),
                    (name!("want"), Value::Int(i64::from(*want))),
                    (name!("got"), Value::Int(i64::from(*got))),
                ],
            ),
            Self::TooManyCopies(id) => (name!("too-many-copies"), vec![(name!("role"), role(id))]),
            Self::RequiredMissing(id) => {
                (name!("required-missing"), vec![(name!("role"), role(id))])
            }
            Self::ExcludedTogether(a, b) => (
                name!("excluded-together"),
                vec![(name!("role"), role(a)), (name!("with"), role(b))],
            ),
            Self::Clashing(a, b) => (
                name!("clashing"),
                vec![(name!("role"), role(a)), (name!("with"), role(b))],
            ),
            Self::NeedsMissing { role: r, needs } => (
                name!("needs-missing"),
                vec![(name!("role"), role(r)), (name!("needs"), role(needs))],
            ),
            Self::AdjustmentUnpicked(id) => (
                name!("adjustment-unpicked"),
                vec![(name!("role"), role(id))],
            ),
            Self::SeatRuleBroken(index) => (
                name!("seat-rule-broken"),
                vec![(
                    name!("rule"),
                    Value::Int(i64::try_from(*index).unwrap_or(i64::MAX)),
                )],
            ),
        };
        let mut map: BTreeMap<Name, Value> = fields.into_iter().collect();
        map.insert(name!("kind"), Value::Name(kind));
        Value::Map(map)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::testing::id;

    #[test]
    fn a_problem_becomes_a_map_with_its_kind() {
        let value = Problem::NeedsMissing {
            role: id("apprentice"),
            needs: id("lookout"),
        }
        .to_value();
        assert_eq!(
            value.get(&name!("kind")),
            Some(&Value::Name(name!("needs-missing")))
        );
        assert_eq!(
            value.get(&name!("needs")),
            Some(&Value::Name(name!("lookout")))
        );
        assert_eq!(
            Problem::SeatRuleBroken(2).to_value().get(&name!("rule")),
            Some(&Value::Int(2))
        );
    }
}
