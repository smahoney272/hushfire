//! Exact rules text says what each ability does (`docs/adr/0101-exact-rules-text.md`).
#![allow(clippy::unwrap_used, reason = "tests may panic")]

mod packs;

use hushfire_games::catalog;
use hushfire_games::pack::compile_files;
use hushfire_games::sheet::role_sheet;

#[test]
fn every_role_and_rule_with_an_ability_has_exact_text() {
    for game in catalog::built_in().unwrap().games() {
        let sheet = role_sheet(game.id()).unwrap();
        let listed = sheet.groups.iter().flat_map(|group| &group.roles);
        for role in listed.chain(&sheet.drop_ins) {
            let (_, held) = game
                .pack()
                .roles
                .iter()
                .find(|(id, _)| id.0 == *role)
                .unwrap();
            let said = sheet.exact.roles.get(role).map_or(0, Vec::len);
            assert_eq!(said, held.abilities.len(), "{role} in {}", game.id());
        }
        for rule in &sheet.rules {
            let said = &sheet.exact.rules[rule];
            assert!(said.lines.len() > 1, "{rule} in {}", game.id());
        }
    }
}

/// A change to this is a change to what players are told the rules are.
#[test]
fn what_folk_werewolfs_roles_do_is_said_in_full() {
    let sheet = role_sheet("werewolf").unwrap();
    insta::assert_json_snapshot!(sheet.exact.roles);
}

#[test]
fn the_card_text_of_every_pack_here_matches_its_abilities() {
    for folder in [
        "official/werewolf",
        "official/mafia",
        "conformance/fenlight",
        "conformance/gaslight-row",
        "conformance/borrowed-coats",
        "conformance/moonlit-ball",
        "conformance/wrong-postcard",
        "conformance/locked-box",
        "conformance/parted-decks",
        "conformance/silent-supper",
        "conformance/guild-hall",
        "conformance/salt-road",
        "conformance/velvet-court",
        "conformance/winter-station",
    ] {
        let output = compile_files(&packs::files(folder)).unwrap();
        assert!(
            output.warnings.0.is_empty(),
            "{folder}: {}",
            output.warnings
        );
    }
}
