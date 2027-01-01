//! Release checks: is a new version numbered for what changed
//! ([ADR 0011](../../../docs/adr/0011-pack-versioning.md))?
//!
//! - **Patch:** wording, translations, art and metadata. Nothing plays differently.
//! - **Minor:** new roles, teams, categories or setups, or changed setups. Existing roles play
//!   the same.
//! - **Major:** existing roles play differently or are removed, the shared rules or flow change,
//!   a setup's own phases or exits change, or a setup or dependency is removed or changed in a
//!   way setups following the pack would notice.
//!
//! Before 1.0.0, the minor number acts as the major one and the patch number as the minor one,
//! as Cargo does. The changes found are the summary a Narrator sees before choosing to upgrade.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use hushfire_engine::id::Name;
use hushfire_engine::language::ast::Ability;
use semver::Version;
use thiserror::Error;

use crate::narrator::RunBy;
use crate::pack::{CategoryId, CompiledPack, PackId, PackRules, Role, RoleId, SetupId, TeamId};

/// How big a change is. Ordered from smallest to largest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    /// Nothing plays differently.
    Patch,
    /// Additions; existing roles play the same.
    Minor,
    /// Existing roles play differently or are removed.
    Major,
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Patch => "patch",
            Self::Minor => "minor",
            Self::Major => "major",
        })
    }
}

/// One change between two versions of a pack.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Error)]
pub enum Change {
    /// A role was removed.
    #[error("role `{0}` was removed")]
    RoleRemoved(RoleId),
    /// A role's team, category, count changes or abilities changed.
    #[error("role `{0}` plays differently")]
    RoleChanged(RoleId),
    /// A team was removed.
    #[error("team `{0}` was removed")]
    TeamRemoved(TeamId),
    /// A category was removed.
    #[error("category `{0}` was removed")]
    CategoryRemoved(CategoryId),
    /// Rules that aren't one role's changed.
    #[error("the rules shared by the whole game changed")]
    RulesChanged,
    /// The phase plan changed.
    #[error("the game's flow changed")]
    PlanChanged,
    /// A setup was removed.
    #[error("setup `{0}` was removed")]
    SetupRemoved(SetupId),
    /// The phases or exits a setup adds to the plan changed.
    #[error("setup `{0}`'s flow changed")]
    SetupPlanChanged(SetupId),
    /// Games that could be played with a Narrator, or without one, no longer can.
    #[error("setup `{0}` can no longer be played with a Narrator, or without one")]
    NarratorNarrowed(SetupId),
    /// How a setup's games play without a Narrator changed.
    #[error("setup `{0}` plays differently without a Narrator")]
    WithoutNarratorChanged(SetupId),
    /// Which timers can change during a game, or how far, changed.
    #[error("the timers that can change during a game are different")]
    TimersChanged,
    /// A modifier was removed.
    #[error("modifier `{0}` was removed")]
    ModifierRemoved(Name),
    /// What a modifier does, or what it can be played with, changed.
    #[error("modifier `{0}` changed")]
    ModifierChanged(Name),
    /// A modifier was added.
    #[error("modifier `{0}` was added")]
    ModifierAdded(Name),
    /// How a setup's games decide what players are told changed.
    #[error("setup `{0}` decides what players are told differently")]
    InformationChanged(SetupId),
    /// A dependency was added, removed or given a different version range.
    #[error("the dependency on `{0}` changed")]
    DependencyChanged(PackId),
    /// A role was added.
    #[error("role `{0}` was added")]
    RoleAdded(RoleId),
    /// A team was added.
    #[error("team `{0}` was added")]
    TeamAdded(TeamId),
    /// A category was added.
    #[error("category `{0}` was added")]
    CategoryAdded(CategoryId),
    /// A setup was added.
    #[error("setup `{0}` was added")]
    SetupAdded(SetupId),
    /// A setup's players, roles, settings, channels or shown rules changed.
    #[error("setup `{0}` changed")]
    SetupChanged(SetupId),
    /// Games can now be played with a Narrator, or without one, that couldn't before.
    #[error("setup `{0}` can now be played with a Narrator, or without one")]
    NarratorWidened(SetupId),
    /// Text, art, an icon or metadata changed.
    #[error("text, art or details changed")]
    Presentation,
    /// A dependency is pinned to another release in the same range.
    #[error("`{0}` is pinned to a newer release")]
    DependencyUpdated(PackId),
}

impl Change {
    /// How big this change is.
    #[must_use]
    pub fn level(&self) -> Level {
        match self {
            Self::RoleRemoved(_)
            | Self::RoleChanged(_)
            | Self::TeamRemoved(_)
            | Self::CategoryRemoved(_)
            | Self::RulesChanged
            | Self::PlanChanged
            | Self::SetupRemoved(_)
            | Self::SetupPlanChanged(_)
            | Self::NarratorNarrowed(_)
            | Self::WithoutNarratorChanged(_)
            | Self::InformationChanged(_)
            | Self::ModifierRemoved(_)
            | Self::ModifierChanged(_)
            | Self::DependencyChanged(_) => Level::Major,
            Self::RoleAdded(_)
            | Self::TeamAdded(_)
            | Self::CategoryAdded(_)
            | Self::SetupAdded(_)
            | Self::SetupChanged(_)
            | Self::ModifierAdded(_)
            | Self::TimersChanged
            | Self::NarratorWidened(_) => Level::Minor,
            Self::Presentation | Self::DependencyUpdated(_) => Level::Patch,
        }
    }
}

/// Why a release is refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ReleaseError {
    /// The two versions are of different packs.
    #[error("`{new}` isn't a new version of `{old}`")]
    DifferentPack {
        /// The old pack.
        old: PackId,
        /// The new pack.
        new: PackId,
    },
    /// The new version number isn't higher.
    #[error("version {new} must be higher than {old}")]
    NotNewer {
        /// The old version.
        old: Version,
        /// The new version.
        new: Version,
    },
    /// Nothing changed, so there's nothing to release.
    #[error("nothing changed since {0}")]
    NothingChanged(Version),
    /// The version number understates the changes.
    #[error(
        "{new} is a {declared} release, but these changes need a {needed} release: {}",
        changes.iter().filter(|c| c.level() > *declared).map(ToString::to_string)
            .collect::<Vec<_>>().join("; ")
    )]
    Understated {
        /// The new version.
        new: Version,
        /// The level its number declares.
        declared: Level,
        /// The level the changes need.
        needed: Level,
        /// Every change found.
        changes: Vec<Change>,
    },
    /// The pack still has its released version number, and has changed since by more than a
    /// patch release allows.
    #[error(
        "{released} was released, and these changes since need a {needed} release: {}",
        changes.iter().filter(|c| c.level() > Level::Patch).map(ToString::to_string)
            .collect::<Vec<_>>().join("; ")
    )]
    NotRenumbered {
        /// The released version, which the pack still has.
        released: Version,
        /// The level the changes need.
        needed: Level,
        /// Every change found.
        changes: Vec<Change>,
    },
}

/// Every change from `old` to `new`, largest first.
#[must_use]
pub fn changes(old: &CompiledPack, new: &CompiledPack) -> Vec<Change> {
    let mut found = BTreeSet::new();

    diff_keys(
        &old.roles,
        &new.roles,
        &mut found,
        Change::RoleRemoved,
        Change::RoleAdded,
    );
    for (id, role) in &old.roles {
        if let Some(next) = new.roles.get(id) {
            let counted = role.category != next.category || role.adjusts != next.adjusts;
            if role.team != next.team || counted || abilities(old, role) != abilities(new, next) {
                found.insert(Change::RoleChanged(id.clone()));
            } else if role.icon != next.icon || role.complex != next.complex {
                found.insert(Change::Presentation);
            }
        }
    }
    if shared_rules(old) != shared_rules(new) {
        found.insert(Change::RulesChanged);
    }
    let (old_teams, new_teams) = (set(&old.teams), set(&new.teams));
    for team in old_teams.difference(&new_teams) {
        found.insert(Change::TeamRemoved((*team).clone()));
    }
    for team in new_teams.difference(&old_teams) {
        found.insert(Change::TeamAdded((*team).clone()));
    }
    let (old_categories, new_categories) = (set(&old.categories), set(&new.categories));
    for category in old_categories.difference(&new_categories) {
        found.insert(Change::CategoryRemoved((*category).clone()));
    }
    for category in new_categories.difference(&old_categories) {
        found.insert(Change::CategoryAdded((*category).clone()));
    }
    // The order things are listed in, and how screens order a setup's roles, change only how
    // they're shown.
    if old.teams != new.teams || old.categories != new.categories {
        found.insert(Change::Presentation);
    }
    if old.plan != new.plan {
        found.insert(Change::PlanChanged);
    }
    if old.timers != new.timers {
        found.insert(Change::TimersChanged);
    }
    modifier_changes(old, new, &mut found);
    diff_keys(
        &old.setups,
        &new.setups,
        &mut found,
        Change::SetupRemoved,
        Change::SetupAdded,
    );
    for (id, setup) in &old.setups {
        if let Some(next) = new.setups.get(id) {
            let flows_alike = setup.plan == next.plan;
            if !flows_alike {
                found.insert(Change::SetupPlanChanged(id.clone()));
            }
            let plays_alike = setup.players == next.players
                && set(&setup.roles) == set(&next.roles)
                && set(&setup.drop_ins) == set(&next.drop_ins)
                && setup.settings == next.settings
                && setup.channels == next.channels
                && setup.private_talk == next.private_talk
                && setup.cameras == next.cameras
                && setup.offers_seats_after == next.offers_seats_after
                && set(&setup.rules) == set(&next.rules);
            if !plays_alike {
                found.insert(Change::SetupChanged(id.clone()));
            } else if flows_alike
                && (next.role_order != setup.role_order || next.table != setup.table)
            {
                found.insert(Change::Presentation);
            }
            if setup.information != next.information {
                found.insert(Change::InformationChanged(id.clone()));
            }
            found.extend(narrator_changes(old, new, id));
        }
    }
    for id in old.dependencies.keys().chain(new.dependencies.keys()) {
        match (old.dependencies.get(id), new.dependencies.get(id)) {
            (Some(a), Some(b)) if a.requires == b.requires => {
                if a.fingerprint != b.fingerprint {
                    found.insert(Change::DependencyUpdated(id.clone()));
                }
            }
            _ => {
                found.insert(Change::DependencyChanged(id.clone()));
            }
        }
    }
    if presented_differently(old, new) {
        found.insert(Change::Presentation);
    }

    let mut changes: Vec<Change> = found.into_iter().collect();
    changes.sort_by_key(|c| std::cmp::Reverse(c.level()));
    changes
}

fn presented_differently(old: &CompiledPack, new: &CompiledPack) -> bool {
    old.text != new.text
        || old.art != new.art
        || old.licence != new.licence
        || old.provenance != new.provenance
        || old.rating != new.rating
        || old.content_tags != new.content_tags
        || old.base_language != new.base_language
}

fn modifier_changes(old: &CompiledPack, new: &CompiledPack, found: &mut BTreeSet<Change>) {
    diff_keys(
        &old.modifiers,
        &new.modifiers,
        found,
        Change::ModifierRemoved,
        Change::ModifierAdded,
    );
    for (id, modifier) in &old.modifiers {
        if new.modifiers.get(id).is_some_and(|next| next != modifier) {
            found.insert(Change::ModifierChanged(id.clone()));
        }
    }
}

/// What changed about playing one of the setups with a Narrator or without one.
fn narrator_changes(old: &CompiledPack, new: &CompiledPack, id: &SetupId) -> Vec<Change> {
    let allows = |pack: &CompiledPack, by| pack.narrator_for(id).is_some_and(|n| n.allows(by));
    let mut found = Vec::new();
    for by in [RunBy::Narrator, RunBy::Rules] {
        match (allows(old, by), allows(new, by)) {
            (true, false) => found.push(Change::NarratorNarrowed(id.clone())),
            (false, true) => found.push(Change::NarratorWidened(id.clone())),
            _ => {}
        }
    }
    let settings = |pack: &CompiledPack| {
        let own = pack.setups.get(id).map(|s| s.without_narrator.clone());
        (pack.without_narrator.clone(), own)
    };
    let both = allows(old, RunBy::Rules) && allows(new, RunBy::Rules);
    if both && settings(old) != settings(new) {
        found.push(Change::WithoutNarratorChanged(id.clone()));
    }
    found
}

/// The items of a list, ignoring their order.
fn set<T: Ord>(items: &[T]) -> BTreeSet<&T> {
    items.iter().collect()
}

/// What a role's abilities do.
fn abilities<'a>(pack: &'a CompiledPack, role: &'a Role) -> Vec<Option<&'a Ability>> {
    let find = |id: &Name| pack.rules.abilities.iter().find(|a| a.id == *id);
    role.abilities.iter().map(find).collect()
}

/// The pack's rules without the abilities that belong to roles.
fn shared_rules(pack: &CompiledPack) -> PackRules {
    let mut rules = pack.rules.clone();
    let held: BTreeSet<&Name> = pack.roles.values().flat_map(|r| &r.abilities).collect();
    rules.abilities.retain(|a| !held.contains(&a.id));
    rules
}

fn diff_keys<K: Ord + Clone, V>(
    old: &BTreeMap<K, V>,
    new: &BTreeMap<K, V>,
    found: &mut BTreeSet<Change>,
    removed: impl Fn(K) -> Change,
    added: impl Fn(K) -> Change,
) {
    for id in old.keys().filter(|k| !new.contains_key(*k)) {
        found.insert(removed(id.clone()));
    }
    for id in new.keys().filter(|k| !old.contains_key(*k)) {
        found.insert(added(id.clone()));
    }
}

/// The level a version number declares over the previous one.
fn declared(old: &Version, new: &Version) -> Level {
    let (breaking, adding) = if old.major == 0 {
        (new.minor != old.minor, new.patch != old.patch)
    } else {
        (new.major != old.major, new.minor != old.minor)
    };
    if new.major != old.major || breaking {
        Level::Major
    } else if adding {
        Level::Minor
    } else {
        Level::Patch
    }
}

/// Checks that `new` is a properly numbered release after `old`, and returns what changed.
///
/// # Errors
///
/// Returns a [`ReleaseError`] if the packs differ, the version isn't higher, nothing changed, or
/// the number understates the changes.
pub fn check(old: &CompiledPack, new: &CompiledPack) -> Result<Vec<Change>, ReleaseError> {
    if old.id != new.id {
        return Err(ReleaseError::DifferentPack {
            old: old.id.clone(),
            new: new.id.clone(),
        });
    }
    if new.version <= old.version {
        return Err(ReleaseError::NotNewer {
            old: old.version.clone(),
            new: new.version.clone(),
        });
    }
    let changes = changes(old, new);
    let Some(needed) = changes.iter().map(Change::level).max() else {
        return Err(ReleaseError::NothingChanged(old.version.clone()));
    };
    let declared = declared(&old.version, &new.version);
    if declared < needed {
        return Err(ReleaseError::Understated {
            new: new.version.clone(),
            declared,
            needed,
            changes,
        });
    }
    Ok(changes)
}

/// Checks a pack as it stands against its last release, as CI does for the packs in `content/`,
/// and returns what changed since.
///
/// A pack with a new version number is checked as that release. A pack that still has the
/// released number holds unreleased work, which may only change what a patch does: text, art and
/// details. Anything bigger needs a new number first.
///
/// # Errors
///
/// Returns a [`ReleaseError`] if the packs differ, work under the released number needs more than
/// a patch release, or a new number is refused by [`check`].
pub fn since_release(
    released: &CompiledPack,
    current: &CompiledPack,
) -> Result<Vec<Change>, ReleaseError> {
    if current.version != released.version {
        return check(released, current);
    }
    if current.id != released.id {
        return Err(ReleaseError::DifferentPack {
            old: released.id.clone(),
            new: current.id.clone(),
        });
    }
    let changes = changes(released, current);
    match changes.iter().map(Change::level).max() {
        Some(needed) if needed > Level::Patch => Err(ReleaseError::NotRenumbered {
            released: released.version.clone(),
            needed,
            changes,
        }),
        _ => Ok(changes),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn version_numbers_declare_a_level() {
        assert_eq!(declared(&v("1.2.3"), &v("1.2.4")), Level::Patch);
        assert_eq!(declared(&v("1.2.3"), &v("1.3.0")), Level::Minor);
        assert_eq!(declared(&v("1.2.3"), &v("2.0.0")), Level::Major);
    }

    #[test]
    fn before_one_the_minor_number_is_the_breaking_one() {
        assert_eq!(declared(&v("0.2.0"), &v("0.2.1")), Level::Minor);
        assert_eq!(declared(&v("0.2.1"), &v("0.3.0")), Level::Major);
        assert_eq!(declared(&v("0.2.1"), &v("1.0.0")), Level::Major);
    }
}
