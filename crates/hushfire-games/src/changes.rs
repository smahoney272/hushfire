//! Playing a setup with someone's own changes
//! ([ADR 0102](../../../docs/adr/0102-setups-of-your-own.md)).
//!
//! Changes only narrow or rebalance a setup, so whatever its plan can play it can still play: roles are
//! left out, never brought in, since a role can need a place of its own in the night.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::id::BatchIndex;
use hushfire_engine::rng::{DetRng, Seed};
use hushfire_schema::changes::SetupChanges;
use hushfire_schema::pack::{CategoryId, RoleId};
use hushfire_stdlib::setup::composition::draw;
use hushfire_stdlib::setup::config::{Category, Constraint, RoleId as Dealt, SetupConfig};
use hushfire_stdlib::setup::{Bluffs, Selector};
use serde::Serialize;
use thiserror::Error;

/// Why a setup can't be played with some changes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Error, Serialize)]
#[serde(rename_all = "kebab-case", rename_all_fields = "kebab-case")]
pub enum ChangeProblem {
    /// The setup has no such role.
    #[error("the setup has no role {0}")]
    UnknownRole(RoleId),
    /// Every game of the setup has this role.
    #[error("{0} is in every game of the setup")]
    Required(RoleId),
    /// A role that's still there is only dealt beside one that isn't.
    #[error("{role} is only dealt beside {needs}")]
    Needs {
        /// The role that's still there.
        role: RoleId,
        /// The one that isn't.
        needs: RoleId,
    },
    /// A role is dealt, but no copies of it are allowed.
    #[error("{0} is dealt, but no copies of it are allowed")]
    NoCopies(RoleId),
    /// The setup isn't for any of these numbers of players.
    #[error("the setup isn't for {least} to {most} players")]
    Players {
        /// The fewest.
        least: u16,
        /// The most.
        most: u16,
    },
    /// The setup isn't for this many players.
    #[error("the setup isn't for {0} players")]
    UnknownCount(u16),
    /// The counts for this many players name a category the setup has none of.
    #[error("no role is in {category}, for {players} players")]
    UnknownCategory {
        /// How many players.
        players: u16,
        /// The category.
        category: CategoryId,
    },
    /// The counts for this many players add up to another number.
    #[error("the counts for {players} players add up to {total}")]
    Total {
        /// How many players.
        players: u16,
        /// What they add up to.
        total: u32,
    },
    /// The setup always deals somebody in this category, and these counts deal nobody.
    #[error("nobody is in {category}, for {players} players")]
    Nobody {
        /// How many players.
        players: u16,
        /// The category.
        category: CategoryId,
    },
    /// There aren't enough roles and copies of them to deal to this many players.
    #[error("there aren't enough roles to deal to {0} players")]
    TooFew(u16),
}

/// A setup as its pack has it, for someone to change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Dealing {
    /// Its roles, in its order.
    pub roles: Vec<DealtRole>,
    /// How many of each category are dealt, for each number of players.
    pub counts: BTreeMap<u16, BTreeMap<Category, u16>>,
}

/// A role a setup can deal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DealtRole {
    /// The role.
    pub role: Dealt,
    /// The category it's counted in.
    pub category: Category,
    /// The most copies of it there can be.
    pub copies: u16,
}

impl From<SetupConfig> for Dealing {
    fn from(config: SetupConfig) -> Self {
        let roles = config.roles.into_iter().map(|def| DealtRole {
            role: def.id,
            category: def.category,
            copies: def.max_copies,
        });
        Self {
            roles: roles.collect(),
            counts: config.counts.0,
        }
    }
}

/// Changes a setup's configuration.
///
/// # Errors
///
/// Returns everything that stops it being dealt, in a stable order.
pub fn change(
    mut config: SetupConfig,
    changes: &SetupChanges,
) -> Result<SetupConfig, BTreeSet<ChangeProblem>> {
    if changes.is_empty() {
        return Ok(config);
    }
    let mut problems = BTreeSet::new();
    let needed = always_dealt(&config);
    if let Some(players) = changes.players {
        let (least, most) = (players.min, players.max);
        let rows = &mut config.counts.0;
        if least > most || !rows.contains_key(&least) || !rows.contains_key(&most) {
            problems.insert(ChangeProblem::Players { least, most });
        }
        rows.retain(|count, _| (least..=most).contains(count));
    }
    named(&config, changes, &mut problems);
    leave_out(&mut config, changes, &mut problems);
    for role in &mut config.roles {
        if let Some(copies) = changes.copies.get(&RoleId(role.id.0.clone())) {
            role.max_copies = *copies;
            if *copies == 0 {
                problems.insert(ChangeProblem::NoCopies(RoleId(role.id.0.clone())));
            }
        }
    }
    for (players, row) in &changes.counts {
        recount(&mut config, *players, row, &mut problems);
    }
    for (players, row) in &config.counts.0 {
        for category in &needed {
            if row.get(category).copied().unwrap_or(0) == 0 {
                problems.insert(ChangeProblem::Nobody {
                    players: *players,
                    category: CategoryId(category.0.clone()),
                });
            }
        }
    }
    if problems.is_empty() {
        // The seed is always the same, so the answer is too.
        for players in config.counts.0.keys() {
            let mut rng = DetRng::for_batch(&Seed::from_u64(0), BatchIndex(0));
            if draw(&config, *players, &[], &BTreeMap::new(), &mut rng).is_err() {
                problems.insert(ChangeProblem::TooFew(*players));
            }
        }
    }
    if problems.is_empty() {
        Ok(config)
    } else {
        Err(problems)
    }
}

/// The categories every row of the setup's own counts has somebody in, which its game needs.
fn always_dealt(config: &SetupConfig) -> BTreeSet<Category> {
    let mut rows = config.counts.0.values().map(|row| {
        let dealt = row.iter().filter(|(_, count)| **count > 0);
        dealt.map(|(category, _)| category.clone()).collect()
    });
    let first: BTreeSet<Category> = rows.next().unwrap_or_default();
    rows.fold(first, |both, row| {
        both.intersection(&row).cloned().collect()
    })
}

/// Checks that the changes are about roles the setup has.
fn named(config: &SetupConfig, changes: &SetupChanges, problems: &mut BTreeSet<ChangeProblem>) {
    let ids: BTreeSet<_> = config.roles.iter().map(|role| &role.id.0).collect();
    let about = changes.without.iter().chain(changes.copies.keys());
    let unknown = about.filter(|role| !ids.contains(&role.0));
    problems.extend(unknown.cloned().map(ChangeProblem::UnknownRole));
}

/// Takes out the roles that aren't dealt, and whatever the setup says that was only about them.
fn leave_out(
    config: &mut SetupConfig,
    changes: &SetupChanges,
    problems: &mut BTreeSet<ChangeProblem>,
) {
    let gone = |role: &Dealt| changes.without.contains(&RoleId(role.0.clone()));
    config.roles.retain(|role| !gone(&role.id));
    config.constraints.retain(|constraint| match constraint {
        Constraint::Required(role) => {
            if gone(role) {
                problems.insert(ChangeProblem::Required(RoleId(role.0.clone())));
            }
            !gone(role)
        }
        Constraint::Needs { role, needs } => {
            if gone(needs) && !gone(role) {
                problems.insert(ChangeProblem::Needs {
                    role: RoleId(role.0.clone()),
                    needs: RoleId(needs.0.clone()),
                });
            }
            !gone(role) && !gone(needs)
        }
        Constraint::Excludes(a, b) | Constraint::Clashes(a, b) => !gone(a) && !gone(b),
    });
    let left: BTreeSet<Category> = config.roles.iter().map(|r| r.category.clone()).collect();
    let there = |selector: &Selector| match selector {
        Selector::Role(role) => !gone(role),
        Selector::Category(category) => left.contains(category),
        Selector::Team(_) => true,
    };
    let seated = &mut config.seat_rules;
    seated.retain(|rule| rule.selectors().into_iter().all(there));
    config.knows.retain(|k| there(&k.who) && there(&k.learns));
    config.marks.retain(|m| !gone(&m.role) && there(&m.on));
    let believed = &mut config.believes;
    believed.retain(|role, category| !gone(role) && left.contains(category));
    config.bluffs = config.bluffs.take().and_then(|bluffs| {
        let from: Vec<Category> = bluffs
            .from
            .into_iter()
            .filter(|c| left.contains(c))
            .collect();
        (there(&bluffs.to) && !from.is_empty()).then_some(Bluffs { from, ..bluffs })
    });
}

/// Deals this many of each category to this many players.
fn recount(
    config: &mut SetupConfig,
    players: u16,
    row: &BTreeMap<CategoryId, u16>,
    problems: &mut BTreeSet<ChangeProblem>,
) {
    let Some(counts) = config.counts.0.get_mut(&players) else {
        problems.insert(ChangeProblem::UnknownCount(players));
        return;
    };
    let total = row.values().map(|count| u32::from(*count)).sum();
    if total != u32::from(players) {
        problems.insert(ChangeProblem::Total { players, total });
    }
    for (category, count) in row {
        let known = config.roles.iter().any(|r| r.category.0 == category.0);
        if *count > 0 && !known {
            let category = category.clone();
            problems.insert(ChangeProblem::UnknownCategory { players, category });
        }
    }
    let row = row.iter().map(|(c, count)| (Category(c.0.clone()), *count));
    *counts = row.collect();
}
