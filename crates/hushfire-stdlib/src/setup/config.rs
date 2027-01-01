//! A setup's configuration: the role list, count tables, constraints and seat rules.
//!
//! The pack sets these and the setup adjusts them ([game-model section 7b](../../../../docs/design/game-model.md#7b-setups-and-dealing)).
//! Everything here is public to the table: the role list and its rules are shown on the setup
//! screen. What's secret is only which seat got which role.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use hushfire_engine::id::Name;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::knowledge::{Bluffs, Knowledge, SetupMark};
use super::seating::{SeatRule, Selector, Shape};

macro_rules! name_newtype {
    ($(#[$doc:meta])* $ty:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $ty(pub Name);

        impl fmt::Display for $ty {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

name_newtype!(
    /// A role in the setup's role list.
    RoleId
);
name_newtype!(
    /// A team, which decides who wins with whom.
    Team
);
name_newtype!(
    /// A category that count tables count, such as a team or a kind of role within a team.
    Category
);

/// One role in the setup's role list (the pool), which can be larger than what's dealt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct RoleDef {
    /// The role.
    pub id: RoleId,
    /// Its team.
    pub team: Team,
    /// The category count tables count it in.
    pub category: Category,
    /// How many copies may be in play at once.
    #[serde(default = "one")]
    pub max_copies: u16,
    /// How this role changes the counts while it's in play: every option it allows. One option
    /// is a fixed change; with several, the Narrator or the seeded random source picks one. Each
    /// option's changes must add up to zero, so the player count still fits.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub adjusts: Vec<Adjustment>,
}

/// One way a role can change the counts, such as one more of one category and one fewer of
/// another.
pub type Adjustment = BTreeMap<Category, i16>;

impl RoleDef {
    /// Whether someone has to pick which of this role's changes applies.
    #[must_use]
    pub fn needs_a_pick(&self) -> bool {
        self.adjusts.len() > 1
    }
}

fn one() -> u16 {
    1
}

/// How many of each category to deal at each player count.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CountTable(pub BTreeMap<u16, BTreeMap<Category, u16>>);

impl CountTable {
    /// The counts for `players` players, if the table has a row for it.
    #[must_use]
    pub fn row(&self, players: u16) -> Option<&BTreeMap<Category, u16>> {
        self.0.get(&players)
    }
}

/// A rule about which roles can be in play together.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum Constraint {
    /// This role is always in play.
    Required(RoleId),
    /// These two roles are never in play together.
    Excludes(RoleId, RoleId),
    /// `role` is in play only if `needs` is too.
    Needs {
        /// The role with the condition.
        role: RoleId,
        /// The role it needs.
        needs: RoleId,
    },
    /// These two roles can be in play together, but work badly. A drawn deal has both only when
    /// nothing else fits, and a Narrator who deals both is warned.
    Clashes(RoleId, RoleId),
}

/// Everything that decides how a setup is composed, seated and dealt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct SetupConfig {
    /// The role list.
    pub roles: Vec<RoleDef>,
    /// How many of each category to deal at each player count.
    pub counts: CountTable,
    /// Which roles can be in play together.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub constraints: Vec<Constraint>,
    /// The shape of the table, which seat rules measure distance around.
    #[serde(default)]
    pub shape: Shape,
    /// Where roles may sit relative to each other.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seat_rules: Vec<SeatRule>,
    /// Teams whose members learn each other's team when roles are revealed.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub teams_that_know_each_other: BTreeSet<Team>,
    /// What some seats learn about others when roles are revealed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub knows: Vec<Knowledge>,
    /// Roles not in play shown to some seats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bluffs: Option<Bluffs>,
    /// Roles whose holders believe they hold a role of this category that isn't in play.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub believes: BTreeMap<RoleId, Category>,
    /// Markers placed when roles are revealed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<SetupMark>,
}

impl SetupConfig {
    /// The role with this identifier, if it's in the role list.
    #[must_use]
    pub fn role(&self, id: &RoleId) -> Option<&RoleDef> {
        self.roles.iter().find(|r| &r.id == id)
    }

    /// Checks that the configuration makes sense on its own, before any game uses it.
    ///
    /// # Errors
    ///
    /// Returns every problem found, in a stable order.
    pub fn check(&self) -> Result<(), Vec<ConfigError>> {
        let mut errors = BTreeSet::new();
        let mut ids = BTreeSet::new();
        let categories: BTreeSet<&Category> = self.roles.iter().map(|r| &r.category).collect();
        for role in &self.roles {
            if !ids.insert(&role.id) {
                errors.insert(ConfigError::DuplicateRole(role.id.clone()));
            }
            if role.max_copies == 0 {
                errors.insert(ConfigError::NoCopies(role.id.clone()));
            }
            for option in &role.adjusts {
                let total: i32 = option.values().map(|d| i32::from(*d)).sum();
                if total != 0 {
                    errors.insert(ConfigError::UnbalancedAdjustment(role.id.clone()));
                }
            }
        }
        let mut known = |role: &RoleId| {
            if !ids.contains(role) {
                errors.insert(ConfigError::UnknownRole(role.clone()));
            }
        };
        for constraint in &self.constraints {
            match constraint {
                Constraint::Required(role) => known(role),
                Constraint::Excludes(a, b)
                | Constraint::Clashes(a, b)
                | Constraint::Needs {
                    role: a, needs: b, ..
                } => {
                    known(a);
                    known(b);
                }
            }
        }
        let mut selectors: Vec<&Selector> = self
            .seat_rules
            .iter()
            .flat_map(SeatRule::selectors)
            .collect();
        selectors.extend(self.knows.iter().flat_map(|k| [&k.who, &k.learns]));
        selectors.extend(self.bluffs.iter().map(|b| &b.to));
        selectors.extend(self.marks.iter().map(|m| &m.on));
        let mut named: Vec<&Category> = Vec::new();
        for selector in selectors {
            match selector {
                Selector::Role(role) => known(role),
                Selector::Category(category) => named.push(category),
                Selector::Team(_) => {}
            }
        }
        for mark in &self.marks {
            known(&mark.role);
        }
        for (role, category) in &self.believes {
            known(role);
            named.push(category);
        }
        named.extend(self.bluffs.iter().flat_map(|b| &b.from));
        for category in named {
            if !categories.contains(category) {
                errors.insert(ConfigError::EmptyCategory(category.clone()));
            }
        }
        for (players, row) in &self.counts.0 {
            let total: u32 = row.values().map(|n| u32::from(*n)).sum();
            if total != u32::from(*players) {
                errors.insert(ConfigError::RowTotal {
                    players: *players,
                    total,
                });
            }
            for (category, n) in row {
                if *n > 0 && !categories.contains(category) {
                    errors.insert(ConfigError::EmptyCategory(category.clone()));
                }
            }
        }
        if self.shape == Shape::Circle
            && self
                .seat_rules
                .iter()
                .any(|r| matches!(r, SeatRule::NotAtEnd(_)))
        {
            errors.insert(ConfigError::EndsNeedARow);
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.into_iter().collect())
        }
    }
}

/// Something wrong with a [`SetupConfig`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Error)]
pub enum ConfigError {
    /// Two roles in the list share an identifier.
    #[error("role {0} is listed more than once")]
    DuplicateRole(RoleId),
    /// A role allows no copies, so it could never be dealt.
    #[error("role {0} allows no copies")]
    NoCopies(RoleId),
    /// One of a role's count changes doesn't add up to zero.
    #[error("role {0} changes the counts by a total other than zero")]
    UnbalancedAdjustment(RoleId),
    /// A constraint or seat rule names a role that isn't in the list.
    #[error("role {0} isn't in the role list")]
    UnknownRole(RoleId),
    /// A count table row doesn't add up to its player count.
    #[error("the counts for {players} players add up to {total}")]
    RowTotal {
        /// The row's player count.
        players: u16,
        /// What its counts add up to.
        total: u32,
    },
    /// A count table asks for a category that no role is in.
    #[error("no role is in category {0}")]
    EmptyCategory(Category),
    /// A "not at an end" rule on a circular table, which has no ends.
    #[error("a circle has no ends, so \"not at an end\" needs a row")]
    EndsNeedARow,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::testing::{config, id};

    fn cat(s: &str) -> Category {
        Category(Name::new(s).unwrap())
    }

    #[test]
    fn the_test_setup_passes_its_checks() {
        assert_eq!(config().check(), Ok(()));
    }

    #[test]
    fn check_reports_every_problem() {
        let mut bad = config();
        bad.roles.push(bad.roles[0].clone());
        bad.roles[1].max_copies = 0;
        bad.roles[2].adjusts = vec![
            BTreeMap::from([(cat("pack"), 1), (cat("village"), -1)]),
            BTreeMap::from([(cat("pack"), 1)]),
        ];
        bad.constraints.push(Constraint::Required(id("ghost")));
        bad.seat_rules
            .push(SeatRule::NotAtEnd(Selector::Role(id("phantom"))));
        bad.counts
            .0
            .insert(4, BTreeMap::from([(cat("village"), 2), (cat("moon"), 1)]));
        let errors = bad.check().unwrap_err();
        for expected in [
            ConfigError::DuplicateRole(id("farmer")),
            ConfigError::NoCopies(id("lookout")),
            ConfigError::UnbalancedAdjustment(id("healer")),
            ConfigError::UnknownRole(id("ghost")),
            ConfigError::UnknownRole(id("phantom")),
            ConfigError::RowTotal {
                players: 4,
                total: 3,
            },
            ConfigError::EmptyCategory(cat("moon")),
            ConfigError::EndsNeedARow,
        ] {
            assert!(
                errors.contains(&expected),
                "missing {expected:?} in {errors:?}"
            );
        }
    }

    #[test]
    fn a_config_round_trips_through_json_and_fills_defaults() {
        let original = config();
        let json = serde_json::to_string(&original).unwrap();
        assert_eq!(
            serde_json::from_str::<SetupConfig>(&json).unwrap(),
            original
        );

        let minimal: SetupConfig = serde_json::from_str(
            r#"{"roles": [{"id": "farmer", "team": "village", "category": "village"}],
                "counts": {"1": {"village": 1}}}"#,
        )
        .unwrap();
        assert_eq!(minimal.roles[0].max_copies, 1);
        assert_eq!(minimal.shape, Shape::Circle);
        assert_eq!(minimal.check(), Ok(()));
        assert!(
            serde_json::from_str::<SetupConfig>(r#"{"roles": [], "counts": {}, "extra": 1}"#)
                .is_err(),
            "unknown fields are refused"
        );
    }
}
