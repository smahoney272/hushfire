//! The role sheet: every role a game's setup lists, grouped as the pack groups them, and the
//! published night order, built only from public facts.

use hushfire_games::sheet::{GroupedBy, NightSlot, RoleSheet, SheetError, role_sheet};
use hushfire_schema::pack::RoleOrder;

fn names(roles: &[hushfire_engine::id::Name]) -> Vec<&str> {
    roles
        .iter()
        .map(hushfire_engine::id::Name::as_str)
        .collect()
}

fn order(slots: &[NightSlot]) -> Vec<Vec<&str>> {
    slots.iter().map(|slot| names(&slot.roles)).collect()
}

fn groups(sheet: &RoleSheet) -> Vec<(&str, Vec<&str>)> {
    sheet
        .groups
        .iter()
        .map(|g| (g.name.as_str(), names(&g.roles)))
        .collect()
}

#[test]
fn folk_werewolf_lists_its_roles_by_team_with_its_night_order() {
    let sheet = role_sheet("werewolf").unwrap();
    assert_eq!(sheet.game, "werewolf");
    assert_eq!(sheet.grouped_by, GroupedBy::Team);
    assert_eq!(sheet.role_order, RoleOrder::Listed);
    assert_eq!(
        groups(&sheet),
        [
            ("village", vec!["villager", "seer", "protector", "hunter"]),
            ("werewolves", vec!["werewolf"]),
        ]
    );
    let nights = sheet.nights.unwrap();
    let every = [vec!["protector"], vec!["werewolf"], vec!["seer"]];
    assert_eq!(order(&nights.first), every);
    assert_eq!(order(&nights.later), every);
}

#[test]
fn low_tide_lists_its_roles_by_category_and_its_first_and_later_nights() {
    let sheet = role_sheet("low-tide").unwrap();
    assert_eq!(sheet.grouped_by, GroupedBy::Category);
    let categories: Vec<&str> = groups(&sheet).into_iter().map(|(name, _)| name).collect();
    assert_eq!(
        categories,
        ["warden", "wanderer", "thrall", "wisp"],
        "in the order the pack lists them"
    );
    let listed: usize = sheet.groups.iter().map(|g| g.roles.len()).sum();
    assert_eq!(listed, 14, "every role on the setup's list, in play or not");
    let nights = sheet.nights.unwrap();
    assert_eq!(
        order(&nights.first),
        [
            vec!["mire-brewer"],
            vec!["netmender"],
            vec!["eelcatcher"],
            vec!["reed-reader"],
            vec!["lanternkeeper"],
            vec!["hanger-on"],
            vec!["glimmer-eye"],
        ]
    );
    assert_eq!(
        order(&nights.later),
        [
            vec!["mire-brewer"],
            vec!["wardwife"],
            vec!["corpse-candle"],
            vec!["eelcatcher"],
            vec!["reed-reader"],
            vec!["lanternkeeper"],
            vec!["hanger-on"],
            vec!["glimmer-eye"],
        ]
    );
}

#[test]
fn a_game_the_catalog_lacks_has_no_sheet() {
    assert_eq!(
        role_sheet("chess"),
        Err(SheetError::UnknownGame("chess".to_owned()))
    );
}

#[test]
fn a_sheet_lists_the_rules_its_setup_shows() {
    let long_night = role_sheet("long-night").unwrap();
    assert_eq!(
        names(&long_night.rules),
        [
            "understudy-takes-the-first-word",
            "understudy-hushes-the-night",
            "the-fever-gift"
        ]
    );
    assert_eq!(
        names(&role_sheet("low-tide").unwrap().rules),
        Vec::<&str>::new()
    );
    let json = serde_json::to_value(role_sheet("werewolf").unwrap()).unwrap();
    assert!(json.get("rules").is_none(), "{json}");
}
