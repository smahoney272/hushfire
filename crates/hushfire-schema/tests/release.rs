//! Release checks between two compiled versions of a pack (ADR 0011).

mod common;

use common::{Files, compile_ok, fixture, put, role, text, with_version};
use hushfire_schema::pack::CompiledPack;
use hushfire_schema::release::{Change, Level, ReleaseError, changes, check, since_release};

fn compiled(files: &Files) -> CompiledPack {
    compile_ok(files).compiled.pack
}

fn edited(version: &str, path: &str, from: &str, to: &str) -> CompiledPack {
    let mut files = with_version(&fixture(), version);
    let edited = text(&files, path).replace(from, to);
    assert_ne!(edited, text(&files, path), "the edit should change {path}");
    put(&mut files, path, &edited);
    compiled(&files)
}

#[test]
fn a_wording_change_is_a_patch() {
    let old = compiled(&fixture());
    let new = edited("1.0.1", "i18n/en.ftl", "= Lamplighter", "= Lamp keeper");
    assert_eq!(check(&old, &new), Ok(vec![Change::Presentation]));
}

#[test]
fn a_new_role_needs_at_least_a_minor_release() {
    let old = compiled(&fixture());
    let add_role = |version: &str| {
        let mut files = with_version(&fixture(), version);
        put(&mut files, "roles/night-owl.yaml", "team: keepers\n");
        let text = text(&files, "i18n/en.ftl") + "role-night-owl = Night owl\n";
        put(&mut files, "i18n/en.ftl", &text);
        compiled(&files)
    };
    let changes = vec![Change::RoleAdded(role("night-owl")), Change::Presentation];
    assert_eq!(check(&old, &add_role("1.1.0")), Ok(changes.clone()));
    assert_eq!(
        check(&old, &add_role("1.0.1")),
        Err(ReleaseError::Understated {
            new: "1.0.1".parse().unwrap(),
            declared: Level::Patch,
            needed: Level::Minor,
            changes,
        })
    );
}

#[test]
fn a_role_that_plays_differently_needs_a_major_release() {
    let old = compiled(&fixture());
    let new = edited(
        "1.1.0",
        "roles/watcher.yaml",
        "facet: team }",
        "facet: role }",
    );
    let err = check(&old, &new).unwrap_err();
    assert_eq!(
        err.to_string(),
        "1.1.0 is a minor release, but these changes need a major release: role `watcher` plays \
         differently"
    );
    let new = edited(
        "2.0.0",
        "roles/watcher.yaml",
        "facet: team }",
        "facet: role }",
    );
    assert!(check(&old, &new).is_ok());
}

#[test]
fn changing_the_flow_or_removing_a_role_is_major() {
    let old = compiled(&fixture());
    let new = edited("1.1.0", "pack.yaml", "length: 300", "length: 240");
    assert!(matches!(
        check(&old, &new),
        Err(ReleaseError::Understated {
            needed: Level::Major,
            ..
        })
    ));

    let mut files = with_version(&fixture(), "1.1.0");
    files.remove("roles/lamplighter.yaml");
    files.remove("art/lamplighter.svg");
    let edited = text(&files, "setups/small-circle.yaml").replace("lamplighter, ", "");
    put(&mut files, "setups/small-circle.yaml", &edited);
    let err = check(&old, &compiled(&files)).unwrap_err();
    assert!(
        err.to_string().contains("role `lamplighter` was removed"),
        "{err}"
    );
}

#[test]
fn the_version_must_go_up_and_something_must_change() {
    let old = compiled(&fixture());
    assert_eq!(
        check(&old, &old).unwrap_err().to_string(),
        "version 1.0.0 must be higher than 1.0.0"
    );
    let same = compiled(&with_version(&fixture(), "1.0.1"));
    assert_eq!(
        check(&old, &same),
        Err(ReleaseError::NothingChanged("1.0.0".parse().unwrap()))
    );
}

#[test]
fn a_change_to_rules_every_role_shares_is_major() {
    let shared = |layer: &str| {
        let mut files = fixture();
        put(
            &mut files,
            "rules/shared.yaml",
            &format!(
                "game-abilities:\n  - ability:\n      id: dusk\n      \
                 trigger: {{ static: {{ query: defence, value: {{ int: {layer} }} }} }}\n"
            ),
        );
        compile_ok(&files).compiled.pack
    };
    assert_eq!(changes(&shared("1"), &shared("2")), [Change::RulesChanged]);
    assert_eq!(Change::RulesChanged.level(), Level::Major);
}

#[test]
fn a_pack_unchanged_since_its_release_passes() {
    let released = compiled(&fixture());
    assert_eq!(since_release(&released, &released), Ok(Vec::new()));
}

#[test]
fn unreleased_work_under_the_released_number_may_be_a_patch() {
    let released = compiled(&fixture());
    let reworded = edited("1.0.0", "i18n/en.ftl", "= Lamplighter", "= Lamp keeper");
    assert_eq!(
        since_release(&released, &reworded),
        Ok(vec![Change::Presentation])
    );
}

#[test]
fn bigger_unreleased_work_needs_a_new_number() {
    let released = compiled(&fixture());
    let changed = edited(
        "1.0.0",
        "roles/watcher.yaml",
        "facet: team }",
        "facet: role }",
    );
    let err = since_release(&released, &changed).unwrap_err();
    let ReleaseError::NotRenumbered {
        released: version,
        needed,
        ..
    } = &err
    else {
        panic!("expected NotRenumbered, got {err:?}");
    };
    assert_eq!(
        (version.to_string(), *needed),
        ("1.0.0".to_owned(), Level::Major)
    );
    assert!(
        err.to_string()
            .starts_with("1.0.0 was released, and these changes since need a major release: "),
        "{err}"
    );
}

#[test]
fn a_renumbered_pack_is_checked_as_a_release() {
    let released = compiled(&fixture());
    let changed = edited(
        "1.0.1",
        "roles/watcher.yaml",
        "facet: team }",
        "facet: role }",
    );
    assert_eq!(
        since_release(&released, &changed),
        check(&released, &changed)
    );
    assert!(matches!(
        since_release(&released, &changed),
        Err(ReleaseError::Understated { .. })
    ));
}
