//! What the setup tells players beyond their own role, and what it places before play.
//!
//! - **Knowledge**: seats matching one selector learn a fact about each seat matching another,
//!   such as thralls learning which seat is the wisp. Games below or above a size can skip it.
//! - **Bluffs**: roles from the role list that aren't in play, shown to some seats.
//! - **Beliefs**: a seat dealt certain roles is told it holds another role, one of a category,
//!   that isn't in play.
//! - **Marks**: a marker the ability language reads, placed on a seat when a role is in play,
//!   such as a decoy that a check always reads as guilty.
//!
//! These are public rules, like the rest of the [configuration](super::config). Which roles and
//! seats they pick is secret. The Narrator may pick them during review; otherwise they're drawn
//! from the seed when roles are revealed.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::name;
use hushfire_engine::rng::DetRng;
use serde::{Deserialize, Serialize};

use super::config::{Category, RoleDef, RoleId, SetupConfig};
use super::seating::Selector;

/// Seats matching `who` learn `fact` about each other seat matching `learns`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Knowledge {
    /// The seats that learn.
    pub who: Selector,
    /// The seats they learn about.
    pub learns: Selector,
    /// What they learn about them.
    pub fact: Learned,
    /// The smallest game where they learn it. Smaller games skip it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub players_at_least: Option<u16>,
    /// The largest game where they learn it. Bigger games skip it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub players_at_most: Option<u16>,
}

/// Which of a seat's facts others learn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Learned {
    /// Its role.
    Role,
    /// Its team.
    Team,
    /// Its role's category.
    Category,
}

/// Roles not in play, shown to some seats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Bluffs {
    /// The seats shown them.
    pub to: Selector,
    /// How many to show, at most.
    pub count: u16,
    /// The categories they're drawn from.
    pub from: Vec<Category>,
}

/// A marker placed on a seat when `role` is in play, owned by the seat holding it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct SetupMark {
    /// The role it's placed for.
    pub role: RoleId,
    /// The marker's kind, as the role's abilities read it.
    pub mark: Name,
    /// The seats it may be placed on.
    pub on: Selector,
}

/// What the Narrator picked during review: beliefs by seat, the bluffs, and where each mark
/// goes. Each is used at the reveal if it still fits the deal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Chosen {
    /// The role each seat is to believe it holds.
    pub beliefs: BTreeMap<SeatId, RoleId>,
    /// The bluffs, if the Narrator picked them.
    pub bluffs: Option<Vec<RoleId>>,
    /// The seat each mark goes on, by the mark's kind.
    pub marks: BTreeMap<Name, SeatId>,
}

/// Whether the seat holding `role` matches `selector`.
pub(crate) fn matches(selector: &Selector, def: Option<&RoleDef>) -> bool {
    def.is_some_and(|def| selector.matches(def))
}

/// The roles in play.
pub(crate) fn in_play(roles: &BTreeMap<SeatId, RoleId>) -> BTreeSet<RoleId> {
    roles.values().cloned().collect()
}

/// Whether a role can be believed by a seat dealt `holder`: it's in the category the holder's
/// role believes in, and isn't in play.
pub(crate) fn can_believe(
    config: &SetupConfig,
    holder: &RoleId,
    role: &RoleId,
    roles: &BTreeMap<SeatId, RoleId>,
) -> Result<(), Name> {
    let category = config.believes.get(holder).ok_or(name!("no-belief"))?;
    let def = config.role(role).ok_or(name!("unknown-role"))?;
    if in_play(roles).contains(role) {
        return Err(name!("role-in-play"));
    }
    if &def.category != category {
        return Err(name!("wrong-category"));
    }
    Ok(())
}

/// Picks what each believing seat believes, keeping the beliefs in `chosen` that still fit.
/// No two seats believe the same role. Beliefs come before bluffs: a seat avoids the roles in
/// `bluffs` when it can, but believes one of them rather than nothing.
pub(crate) fn beliefs(
    config: &SetupConfig,
    roles: &BTreeMap<SeatId, RoleId>,
    chosen: &BTreeMap<SeatId, RoleId>,
    bluffs: &[RoleId],
    rng: &mut DetRng,
) -> BTreeMap<SeatId, RoleId> {
    let mut out: BTreeMap<SeatId, RoleId> = BTreeMap::new();
    for (seat, holder) in roles {
        if !config.believes.contains_key(holder) {
            continue;
        }
        if let Some(role) = chosen.get(seat)
            && can_believe(config, holder, role, roles).is_ok()
            && !out.values().any(|r| r == role)
        {
            out.insert(*seat, role.clone());
        }
    }
    for (seat, holder) in roles {
        if out.contains_key(seat) || !config.believes.contains_key(holder) {
            continue;
        }
        let free: Vec<&RoleId> = config
            .roles
            .iter()
            .map(|def| &def.id)
            .filter(|role| {
                can_believe(config, holder, role, roles).is_ok()
                    && !out.values().any(|r| r == *role)
            })
            .collect();
        let unbluffed: Vec<&RoleId> = free
            .iter()
            .copied()
            .filter(|role| !bluffs.contains(role))
            .collect();
        let options = if unbluffed.is_empty() {
            free
        } else {
            unbluffed
        };
        let Some(role) = rng.choose(&options).map(|role| (*role).clone()) else {
            continue;
        };
        out.insert(*seat, role);
    }
    out
}

/// Whether a role can be a bluff: it's in the role list, in one of the bluff categories, and
/// not in play.
pub(crate) fn can_bluff(
    config: &SetupConfig,
    role: &RoleId,
    roles: &BTreeMap<SeatId, RoleId>,
) -> Result<(), Name> {
    let Some(bluffs) = &config.bluffs else {
        return Err(name!("no-bluffs"));
    };
    let def = config.role(role).ok_or(name!("unknown-role"))?;
    if in_play(roles).contains(role) {
        return Err(name!("role-in-play"));
    }
    if !bluffs.from.contains(&def.category) {
        return Err(name!("wrong-category"));
    }
    Ok(())
}

/// Draws bluffs not already believed, keeping `chosen` if the Narrator picked them. A pick that a
/// seat has since come to believe is drawn again, so the bluffs shown stay as many as were picked.
pub(crate) fn bluffs(
    config: &SetupConfig,
    roles: &BTreeMap<SeatId, RoleId>,
    chosen: Option<&[RoleId]>,
    believed: &BTreeSet<RoleId>,
    rng: &mut DetRng,
) -> Vec<RoleId> {
    let Some(setting) = &config.bluffs else {
        return Vec::new();
    };
    let mut options: Vec<RoleId> = config
        .roles
        .iter()
        .map(|def| def.id.clone())
        .filter(|role| can_bluff(config, role, roles).is_ok() && !believed.contains(role))
        .collect();
    if let Some(chosen) = chosen {
        let fitting = chosen
            .iter()
            .filter(|role| can_bluff(config, role, roles).is_ok());
        let (displaced, kept): (Vec<&RoleId>, Vec<&RoleId>) =
            fitting.partition(|role| believed.contains(*role));
        let mut kept: Vec<RoleId> = kept.into_iter().cloned().collect();
        if !displaced.is_empty() {
            options.retain(|role| !kept.contains(role));
            rng.shuffle(&mut options);
            options.truncate(displaced.len());
            kept.extend(options);
        }
        return kept;
    }
    rng.shuffle(&mut options);
    options.truncate(usize::from(setting.count));
    options.sort();
    options
}

/// Places each mark whose role is in play: on the seat the Narrator chose, if it still fits,
/// else on a seat drawn from those matching. Returns (seat, kind, owner).
pub(crate) fn marks(
    config: &SetupConfig,
    roles: &BTreeMap<SeatId, RoleId>,
    chosen: &BTreeMap<Name, SeatId>,
    rng: &mut DetRng,
) -> Vec<(SeatId, Name, SeatId)> {
    let mut out = Vec::new();
    for mark in &config.marks {
        let Some(owner) = roles
            .iter()
            .find(|(_, role)| **role == mark.role)
            .map(|(seat, _)| *seat)
        else {
            continue;
        };
        let fits = |seat: &SeatId| matches(&mark.on, roles.get(seat).and_then(|r| config.role(r)));
        let seat = if let Some(seat) = chosen.get(&mark.mark).filter(|seat| fits(seat)) {
            *seat
        } else {
            let options: Vec<SeatId> = roles.keys().copied().filter(|s| fits(s)).collect();
            let Some(seat) = rng.choose(&options).copied() else {
                continue;
            };
            seat
        };
        out.push((seat, mark.mark.clone(), owner));
    }
    out
}
