//! What a new version of a pack changes for those who play one of its games, so they can choose whether to
//! ([ADR 0011](../../../docs/adr/0011-pack-versioning.md)).

use hushfire_schema::release::{Change, Level, changes};

use crate::catalog::Entry;

/// Something that plays differently in a new version. Roles and modifiers go by their identifiers in the pack.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Difference {
    /// A role plays differently.
    RoleChanged(String),
    /// A role is gone.
    RoleRemoved(String),
    /// A modifier does something else.
    ModifierChanged(String),
    /// A modifier is gone.
    ModifierRemoved(String),
    /// Something that isn't one role's or modifier's, such as how the game goes from day to night.
    Rules,
}

/// What plays differently in `new` for whoever plays `old`, another version of the same game. With nothing here,
/// a game can follow the update by itself: what's new, or worded differently, changes nothing they've chosen.
#[must_use]
pub fn differences(old: &Entry, new: &Entry) -> Vec<Difference> {
    let major = changes(old.pack(), new.pack()).into_iter();
    let major = major.filter(|change| change.level() == Level::Major);
    let mut found: Vec<Difference> = major
        .filter_map(|change| match change {
            Change::RoleChanged(role) => Some(Difference::RoleChanged(role.to_string())),
            Change::RoleRemoved(role) => Some(Difference::RoleRemoved(role.to_string())),
            Change::ModifierChanged(id) => Some(Difference::ModifierChanged(id.to_string())),
            Change::ModifierRemoved(id) => Some(Difference::ModifierRemoved(id.to_string())),
            // Another game in the pack.
            Change::SetupRemoved(setup)
            | Change::SetupPlanChanged(setup)
            | Change::NarratorNarrowed(setup)
            | Change::WithoutNarratorChanged(setup)
            | Change::InformationChanged(setup)
                if setup.as_str() != old.setup() =>
            {
                None
            }
            _ => Some(Difference::Rules),
        })
        .collect();
    found.sort();
    found.dedup();
    found
}
