//! Role categories and the count changes a role makes while it's in play
//! ([ADR 0023](../../../docs/adr/0023-role-categories-in-packs.md)).

mod common;

use std::collections::BTreeMap;

use common::{
    Files, compile_err, compile_ok, compile_with, expansion, fixture, put, role, text, with_version,
};
use hushfire_schema::pack::CategoryId;
use hushfire_schema::release::{Change, check};

#[expect(clippy::unwrap_used, reason = "a test helper, given only valid names")]
fn category(id: &str) -> CategoryId {
    CategoryId::new(id).unwrap()
}

/// The test pack with two categories for the keepers and one for the shades, and a shade that
/// offers two count changes.
fn categorised() -> Files {
    let mut files = fixture();
    let manifest = text(&files, "pack.yaml").replace(
        "teams: [keepers, shades]",
        "teams: [keepers, shades]\ncategories: [wardens, strays, shadows]",
    );
    put(&mut files, "pack.yaml", &manifest);
    put(
        &mut files,
        "roles/lamplighter.yaml",
        "team: keepers\ncategory: wardens\nicon: lamplighter.svg\n",
    );
    let watcher = text(&files, "roles/watcher.yaml")
        .replace("team: keepers", "team: keepers\ncategory: strays");
    put(&mut files, "roles/watcher.yaml", &watcher);
    put(
        &mut files,
        "roles/shade.yaml",
        "team: shades\ncategory: shadows\nadjusts:\n  - { strays: 1, wardens: -1 }\n  \
         - { strays: -1, wardens: 1 }\n",
    );
    let en = text(&files, "i18n/en.ftl")
        + "category-wardens = Wardens\ncategory-strays = Strays\ncategory-shadows = Shadows\n";
    put(&mut files, "i18n/en.ftl", &en);
    files
}

#[test]
fn without_categories_each_role_counts_in_its_team() {
    let pack = compile_ok(&fixture()).compiled.pack;
    assert_eq!(pack.categories, []);
    let shade = &pack.roles[&role("shade")];
    assert_eq!(shade.category, category("shades"));
    assert_eq!(shade.adjusts, []);
    assert_eq!(pack.roles[&role("watcher")].category, category("keepers"));
}

#[test]
fn a_role_names_its_category_and_every_count_change_it_offers() {
    let pack = compile_ok(&categorised()).compiled.pack;
    assert_eq!(
        pack.categories
            .iter()
            .map(CategoryId::as_str)
            .collect::<Vec<_>>(),
        ["wardens", "strays", "shadows"],
        "in the order the pack lists them"
    );
    assert_eq!(pack.roles[&role("watcher")].category, category("strays"));
    let shade = &pack.roles[&role("shade")];
    assert_eq!(shade.category, category("shadows"));
    assert_eq!(
        shade.adjusts,
        [
            BTreeMap::from([(category("strays"), 1), (category("wardens"), -1)]),
            BTreeMap::from([(category("strays"), -1), (category("wardens"), 1)]),
        ]
    );
}

#[test]
fn a_category_must_be_declared() {
    let mut files = categorised();
    put(
        &mut files,
        "roles/lamplighter.yaml",
        "team: keepers\ncategory: wardns\n",
    );
    let problems = compile_err(&files).to_string();
    assert!(
        problems.contains(
            "roles/lamplighter.yaml:2:11: error: category `wardns` isn't defined in pack.yaml or \
             a dependency; did you mean `wardens`?"
        ),
        "{problems}"
    );
}

#[test]
fn a_count_change_names_known_categories_and_adds_up_to_zero() {
    let mut files = categorised();
    put(
        &mut files,
        "roles/shade.yaml",
        "team: shades\ncategory: shadows\nadjusts:\n  - { strays: 2, wardens: -1 }\n  \
         - { ghosts: 1, wardens: -1 }\n",
    );
    let problems: Vec<String> = compile_err(&files)
        .0
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        problems,
        [
            "roles/shade.yaml:4:5: error: this count change adds up to 1, but each must add up \
             to 0 so the player count still fits",
            "roles/shade.yaml:5:5: error: category `ghosts` isn't defined in pack.yaml or a \
             dependency",
        ]
    );
}

#[test]
fn a_count_change_may_name_a_team_when_its_roles_count_in_their_team() {
    let mut files = fixture();
    put(
        &mut files,
        "roles/shade.yaml",
        "team: shades\nadjusts:\n  - { keepers: -1, shades: 1 }\n",
    );
    let pack = compile_ok(&files).compiled.pack;
    assert_eq!(
        pack.roles[&role("shade")].adjusts,
        [BTreeMap::from([
            (category("keepers"), -1),
            (category("shades"), 1)
        ])]
    );
}

#[test]
fn categories_are_named_once_and_used() {
    let mut files = categorised();
    let manifest = text(&files, "pack.yaml").replace(
        "categories: [wardens, strays, shadows]",
        "categories: [wardens, strays, shadows, strays, drifters]",
    );
    put(&mut files, "pack.yaml", &manifest);
    let problems = compile_err(&files).to_string();
    assert!(
        problems.contains("error: category `strays` is listed more than once"),
        "{problems}"
    );

    let mut files = categorised();
    let manifest = text(&files, "pack.yaml").replace(
        "categories: [wardens, strays, shadows]",
        "categories: [wardens, strays, shadows, drifters]",
    );
    put(&mut files, "pack.yaml", &manifest);
    let en = text(&files, "i18n/en.ftl") + "category-drifters = Drifters\n";
    put(&mut files, "i18n/en.ftl", &en);
    let warnings = compile_ok(&files).warnings.to_string();
    assert_eq!(
        warnings,
        "pack.yaml:10:13: warning: no role is in category `drifters`\n"
    );
}

#[test]
fn the_base_language_names_every_category() {
    let mut files = categorised();
    let en = text(&files, "i18n/en.ftl").replace("category-strays = Strays\n", "");
    put(&mut files, "i18n/en.ftl", &en);
    assert_eq!(
        compile_err(&files).to_string(),
        "i18n/en.ftl: error: the base language has no message `category-strays`, to name \
         category `strays`\n"
    );
}

#[test]
fn an_expansion_uses_its_dependency_s_categories() {
    let base = compile_ok(&categorised()).compiled;
    let mut files = expansion("^1.0");
    put(
        &mut files,
        "roles/lantern-thief.yaml",
        "team: shades\ncategory: shadows\nadjusts:\n  - { strays: 1, wardens: -1 }\n",
    );
    let pack = compile_with(&files, &[base])
        .unwrap_or_else(|e| panic!("{e}"))
        .compiled
        .pack;
    assert_eq!(
        pack.roles[&role("lantern-thief")].category,
        category("shadows")
    );
}

#[test]
fn changing_a_role_s_category_or_count_changes_is_major() {
    let old = compile_ok(&categorised()).compiled.pack;
    for (path, from, to) in [
        (
            "roles/watcher.yaml",
            "category: strays",
            "category: wardens",
        ),
        (
            "roles/shade.yaml",
            "{ strays: -1, wardens: 1 }",
            "{ strays: -2, wardens: 2 }",
        ),
    ] {
        let mut files = with_version(&categorised(), "1.1.0");
        let edited = text(&files, path).replace(from, to);
        assert_ne!(edited, text(&files, path));
        put(&mut files, path, &edited);
        let new = compile_ok(&files).compiled.pack;
        let id = path.trim_start_matches("roles/").trim_end_matches(".yaml");
        assert!(
            check(&old, &new).is_err_and(|e| e.to_string().contains("plays differently")),
            "{path}"
        );
        assert!(
            hushfire_schema::release::changes(&old, &new).contains(&Change::RoleChanged(role(id)))
        );
    }
}

#[test]
fn adding_a_category_is_minor_and_removing_one_is_major() {
    let old = compile_ok(&fixture()).compiled.pack;
    let mut files = with_version(&categorised(), "1.1.0");
    // Counting the same roles in new categories still changes how they're counted.
    put(
        &mut files,
        "roles/shade.yaml",
        "team: shades\ncategory: shadows\n",
    );
    let new = compile_ok(&files).compiled.pack;
    let changes = hushfire_schema::release::changes(&old, &new);
    assert!(changes.contains(&Change::CategoryAdded(category("wardens"))));
    assert!(
        hushfire_schema::release::changes(&new, &old)
            .contains(&Change::CategoryRemoved(category("wardens")))
    );
}
