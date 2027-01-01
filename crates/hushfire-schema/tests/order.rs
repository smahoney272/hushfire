//! A pack keeps the order its author writes teams, categories and a setup's roles in, for
//! screens such as the role sheet, and a setup can ask for its roles by when they act.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use common::{compile_ok, fixture, put, text, with_version};
use hushfire_schema::pack::{CompiledPack, RoleId, RoleOrder, SetupId, TableShape, TeamId};
use hushfire_schema::release::{Change, check};

fn compiled(files: &common::Files) -> CompiledPack {
    compile_ok(files).compiled.pack
}

fn small_circle(pack: &CompiledPack) -> &hushfire_schema::pack::Setup {
    pack.setups
        .get(&SetupId::new("small-circle").unwrap())
        .unwrap()
}

#[test]
fn teams_and_a_setups_roles_keep_the_order_they_are_written_in() {
    let mut files = fixture();
    let manifest =
        text(&files, "pack.yaml").replace("teams: [keepers, shades]", "teams: [shades, keepers]");
    put(&mut files, "pack.yaml", &manifest);
    let pack = compiled(&files);
    let teams: Vec<&str> = pack.teams.iter().map(TeamId::as_str).collect();
    assert_eq!(teams, ["shades", "keepers"]);
    let setup = small_circle(&pack);
    let roles: Vec<&str> = setup.roles.iter().map(RoleId::as_str).collect();
    assert_eq!(roles, ["lamplighter", "watcher", "shade"]);
    assert_eq!(setup.role_order, RoleOrder::Listed);
}

#[test]
fn a_setup_can_list_its_roles_by_when_they_act() {
    let mut files = fixture();
    let setup = text(&files, "setups/small-circle.yaml") + "role-order: by-timing\n";
    put(&mut files, "setups/small-circle.yaml", &setup);
    assert_eq!(
        small_circle(&compiled(&files)).role_order,
        RoleOrder::ByTiming
    );
}

#[test]
fn reordering_is_a_patch() {
    let old = compiled(&fixture());
    let mut files = with_version(&fixture(), "1.0.1");
    let manifest =
        text(&files, "pack.yaml").replace("teams: [keepers, shades]", "teams: [shades, keepers]");
    put(&mut files, "pack.yaml", &manifest);
    let setup = text(&files, "setups/small-circle.yaml").replace(
        "roles: [lamplighter, watcher, shade]",
        "roles: [shade, watcher, lamplighter]",
    ) + "role-order: by-timing\n";
    put(&mut files, "setups/small-circle.yaml", &setup);
    assert_eq!(
        check(&old, &compiled(&files)),
        Ok(vec![Change::Presentation])
    );
}

#[test]
fn a_setup_lays_out_its_table_as_the_pack_says_unless_it_says_otherwise() {
    let old = compiled(&fixture());
    assert_eq!(small_circle(&old).table, TableShape::Circle);

    let mut files = with_version(&fixture(), "1.0.1");
    let manifest = text(&files, "pack.yaml") + "table: cards\n";
    put(&mut files, "pack.yaml", &manifest);
    let cards = compiled(&files);
    assert_eq!(small_circle(&cards).table, TableShape::Cards);
    // It changes only how the game looks.
    assert_eq!(check(&old, &cards), Ok(vec![Change::Presentation]));

    let setup = text(&files, "setups/small-circle.yaml") + "table: sides\n";
    put(&mut files, "setups/small-circle.yaml", &setup);
    assert_eq!(small_circle(&compiled(&files)).table, TableShape::Sides);
}
