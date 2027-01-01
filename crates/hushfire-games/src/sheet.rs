//! The role sheet ([table section 7](../../../docs/design/table.md#7-in-person)): every role a
//! game's setup lists, with what each does, the night order the pack publishes, and the rules the
//! setup shows ([ADR 0031](../../../docs/adr/0031-setups-add-to-the-plan.md)).
//!
//! Groups come in the order the pack lists its teams or categories. Roles in a group come in the
//! order the setup lists them, or by when they act where the setup says `role-order: by-timing`:
//! first-night wakers in night order, then those that wake only on later nights, then the rest.
//!
//! A setup's drop-in roles, for players who join mid-game
//! ([ADR 0034](../../../docs/adr/0034-drop-in-roles.md)), are listed apart, in the setup's order,
//! and the night order includes them, since a newcomer's role wakes as any role does.
//!
//! It's built from the pack and the setup alone, never from a game, so it holds only what everyone
//! may know and never says which roles are in play. The night order comes from the night
//! module's public [`Schedule`], which reads public facts only.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::id::{ModuleId, Name};
use hushfire_engine::name;
use hushfire_schema::pack::{CategoryId, CompiledPack, RoleOrder, Setup, TeamId};
use hushfire_stdlib::night::{NightSettings, PublicFacts, Schedule, Slot, Style};
use serde::Serialize;
use thiserror::Error;

use crate::catalog;
use crate::exact::{Exact, exact};

/// A game's role sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleSheet {
    /// The game's id in the [catalog](catalog::built_in).
    pub game: String,
    /// What the roles are grouped by.
    pub grouped_by: GroupedBy,
    /// How the roles in each group are ordered.
    pub role_order: RoleOrder,
    /// The roles, in groups.
    pub groups: Vec<RoleGroup>,
    /// The setup's drop-in roles, never dealt at the start, in the order it lists them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub drop_ins: Vec<Name>,
    /// The night order, where the pack orders its nights.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nights: Option<NightOrder>,
    /// The rules the setup shows, as the game abilities that hold them, each worded by its
    /// `rule-<id>` message. They apply whichever roles are in play.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Name>,
    /// The modifiers a game can be started with, each worded by its `modifier-<id>` message
    /// ([ADR 0080](../../../docs/adr/0080-game-modifiers.md)).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<Name>,
    /// Exactly what its abilities do.
    pub exact: ExactRules,
}

/// Exactly what a sheet's roles and rules do ([ADR 0101](../../../docs/adr/0101-exact-rules-text.md)).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ExactRules {
    /// Each role's abilities. One with none isn't here.
    pub roles: BTreeMap<Name, Vec<Exact>>,
    /// Each rule the setup shows.
    pub rules: BTreeMap<Name, Exact>,
}

/// What a sheet's roles are grouped by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum GroupedBy {
    /// Their teams, where the pack declares no categories.
    Team,
    /// Their categories.
    Category,
}

/// A team's or category's roles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RoleGroup {
    /// The team or category.
    pub name: Name,
    /// Its roles on the setup's list, in the sheet's [role order](RoleSheet::role_order).
    pub roles: Vec<Name>,
}

/// Who wakes when, on the first night and on the nights after.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NightOrder {
    /// The first night.
    pub first: Vec<NightSlot>,
    /// Every night after it.
    pub later: Vec<NightSlot>,
}

/// One step of a night.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NightSlot {
    /// The roles that wake in it, together.
    pub roles: Vec<Name>,
    /// Whether it's the Narrator's time to prepare, with nobody awake.
    pub planning: bool,
}

/// Why there's no sheet.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SheetError {
    /// The catalog has no game with this id.
    #[error("there's no game called {0}")]
    UnknownGame(String),
    /// The game's pack is broken.
    #[error("the game's pack is broken: {0}")]
    Pack(String),
}

const NIGHT_ORDER: ModuleId = ModuleId(name!("night-order"));

/// The role sheet of a game in the [catalog](catalog::built_in), such as `werewolf`.
///
/// # Errors
///
/// Returns a [`SheetError`] if there's no such game or its pack is broken.
pub fn role_sheet(game: &str) -> Result<RoleSheet, SheetError> {
    let entry = catalog::built_in()
        .map_err(|error| SheetError::Pack(error.to_string()))?
        .find(game)
        .ok_or_else(|| SheetError::UnknownGame(game.to_owned()))?;
    sheet(game, entry.pack(), entry.setup())
}

/// The role sheet of the game called `game`, from its pack and setup.
///
/// # Errors
///
/// Returns a [`SheetError`] if the pack is broken.
pub fn sheet(game: &str, pack: &CompiledPack, setup: &str) -> Result<RoleSheet, SheetError> {
    let (id, setup) = pack
        .setups
        .iter()
        .find(|(id, _)| id.as_str() == setup)
        .ok_or_else(|| SheetError::Pack(format!("there's no setup {setup}")))?;
    let modifiers = pack.modifiers_for(id).map(|(id, _)| id.clone());
    let modifiers = modifiers.collect();
    let grouped_by = if pack.categories.is_empty() {
        GroupedBy::Team
    } else {
        GroupedBy::Category
    };
    let order: Vec<&str> = match grouped_by {
        GroupedBy::Team => pack.teams.iter().map(TeamId::as_str).collect(),
        GroupedBy::Category => pack.categories.iter().map(CategoryId::as_str).collect(),
    };
    let mut groups: Vec<RoleGroup> = Vec::new();
    for id in &setup.roles {
        let role = pack
            .roles
            .get(id)
            .ok_or_else(|| SheetError::Pack(format!("role {id} isn't in the pack")))?;
        let group = to_name(match grouped_by {
            GroupedBy::Team => role.team.as_str(),
            GroupedBy::Category => role.category.as_str(),
        })?;
        let name = to_name(id.as_str())?;
        match groups.iter_mut().find(|g| g.name == group) {
            Some(found) => found.roles.push(name),
            None => groups.push(RoleGroup {
                name: group,
                roles: vec![name],
            }),
        }
    }
    // A group the pack doesn't list keeps its place after those it does.
    groups.sort_by_key(|g| {
        order
            .iter()
            .position(|listed| *listed == g.name.as_str())
            .unwrap_or(usize::MAX)
    });
    let drop_ins = setup
        .drop_ins
        .iter()
        .map(|id| to_name(id.as_str()))
        .collect::<Result<Vec<Name>, SheetError>>()?;
    let roles: BTreeSet<Name> = groups
        .iter()
        .flat_map(|g| g.roles.clone())
        .chain(drop_ins.iter().cloned())
        .collect();
    let nights = nights(pack, &roles)?;
    if setup.role_order == RoleOrder::ByTiming {
        let woken: Vec<&Name> = nights
            .iter()
            .flat_map(|n| n.first.iter().chain(&n.later))
            .flat_map(|slot| &slot.roles)
            .collect();
        for group in &mut groups {
            group
                .roles
                .sort_by_key(|role| woken.iter().position(|w| *w == role).unwrap_or(usize::MAX));
        }
    }
    Ok(RoleSheet {
        game: game.to_owned(),
        grouped_by,
        role_order: setup.role_order,
        groups,
        drop_ins,
        nights,
        exact: exact_rules(pack, &roles, setup),
        rules: setup.rules.clone(),
        modifiers,
    })
}

fn exact_rules(pack: &CompiledPack, roles: &BTreeSet<Name>, setup: &Setup) -> ExactRules {
    let find = |id: &Name| {
        let ability = pack.rules.abilities.iter().find(|a| a.id == *id)?;
        Some(exact(ability, &pack.rules.overrides))
    };
    let mut all = ExactRules::default();
    for (id, role) in &pack.roles {
        let abilities: Vec<Exact> = role.abilities.iter().filter_map(find).collect();
        if roles.contains(&id.0) && !abilities.is_empty() {
            all.roles.insert(id.0.clone(), abilities);
        }
    }
    let shown = setup
        .rules
        .iter()
        .filter_map(|id| Some((id.clone(), find(id)?)));
    all.rules = shown.collect();
    all
}

fn to_name(text: &str) -> Result<Name, SheetError> {
    Name::new(text).map_err(|e| SheetError::Pack(e.to_string()))
}

/// The night order of the pack's first phase with an ordered night, for these listed roles.
fn nights(pack: &CompiledPack, listed: &BTreeSet<Name>) -> Result<Option<NightOrder>, SheetError> {
    let settings = pack
        .plan
        .phases
        .iter()
        .flat_map(|phase| &phase.modules)
        .find(|used| used.module == NIGHT_ORDER)
        .map(|used| NightSettings::parse(&used.settings))
        .transpose()
        .map_err(|e| SheetError::Pack(e.to_string()))?;
    let Some(settings) = settings.filter(|s| s.style == Style::Ordered) else {
        return Ok(None);
    };
    let night = |number: u32| {
        let facts = PublicFacts {
            night: number,
            role_list: Some(listed.clone()),
            dead: BTreeSet::new(),
        };
        let schedule = Schedule::build(&settings, &facts, &BTreeSet::new());
        schedule
            .slots
            .iter()
            .map(|slot| match slot {
                Slot::Planning => NightSlot {
                    roles: Vec::new(),
                    planning: true,
                },
                Slot::Steps(steps) => NightSlot {
                    roles: steps
                        .iter()
                        .filter_map(|&at| settings.steps.get(at))
                        .map(|step| step.role.clone())
                        .collect(),
                    planning: false,
                },
            })
            .collect()
    };
    Ok(Some(NightOrder {
        first: night(1),
        later: night(2),
    }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests may panic")]

    use hushfire_schema::pack::RoleId;

    use super::*;

    fn names(roles: &[Name]) -> Vec<&str> {
        roles.iter().map(Name::as_str).collect()
    }

    #[test]
    fn a_setup_can_order_its_roles_by_when_they_act() {
        let entry = catalog::built_in().unwrap().find("werewolf").unwrap();
        let mut pack = entry.pack().clone();
        for setup in pack.setups.values_mut() {
            setup.role_order = RoleOrder::ByTiming;
        }
        let sheet = sheet("werewolf", &pack, entry.setup()).unwrap();
        assert_eq!(sheet.role_order, RoleOrder::ByTiming);
        let village = &sheet.groups[0];
        assert_eq!(village.name.as_str(), "village");
        assert_eq!(
            names(&village.roles),
            ["protector", "seer", "villager", "hunter"],
            "wakers in night order, then the rest in the setup's order"
        );
    }

    #[test]
    fn a_setups_drop_in_roles_are_listed_apart_and_wake_in_the_night_order() {
        let entry = catalog::built_in().unwrap().find("low-tide").unwrap();
        let mut pack = entry.pack().clone();
        for setup in pack.setups.values_mut() {
            setup.drop_ins = vec![RoleId::new("compass-woman").unwrap()];
        }
        let sheet = sheet("low-tide", &pack, entry.setup()).unwrap();
        assert_eq!(names(&sheet.drop_ins), ["compass-woman"]);
        let grouped: Vec<&str> = sheet.groups.iter().flat_map(|g| names(&g.roles)).collect();
        assert!(
            !grouped.contains(&"compass-woman"),
            "never among those dealt"
        );
        let nights = sheet.nights.unwrap();
        let wakes = |slots: &[NightSlot]| {
            slots
                .iter()
                .any(|slot| names(&slot.roles).contains(&"compass-woman"))
        };
        assert!(
            wakes(&nights.first),
            "a newcomer's role wakes as any role does"
        );
    }

    #[test]
    fn a_setup_without_drop_ins_lists_none() {
        let sheet = role_sheet("low-tide").unwrap();
        assert_eq!(sheet.drop_ins, Vec::<Name>::new());
        let json = serde_json::to_value(&sheet).unwrap();
        assert!(json.get("dropIns").is_none(), "left out of the sheet");
    }
}
