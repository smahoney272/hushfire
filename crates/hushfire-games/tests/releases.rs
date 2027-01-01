//! Each pack the catalog offers, checked against its last release in `content/releases`
//! ([ADR 0011](../../../docs/adr/0011-pack-versioning.md)): a pack that changed since needs a
//! version number that says how much.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]
#![allow(
    clippy::disallowed_methods,
    reason = "reads the release records kept in the repository"
)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use hushfire_games::catalog::built_in;
use hushfire_schema::compile::Compiled;
use hushfire_schema::release::since_release;

const RECORD: &str = "cargo run -p hushfire-games --example record_releases";

fn releases() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/releases")
}

/// Every pack the catalog offers as it stands, by id.
fn packs() -> BTreeMap<String, Compiled> {
    built_in()
        .unwrap()
        .games()
        .map(|game| {
            let compiled = game.compiled().clone();
            (compiled.pack.id.to_string(), compiled)
        })
        .collect()
}

/// The release records of a pack, by file name.
fn records(pack: &str) -> BTreeMap<String, Compiled> {
    let Ok(dir) = fs::read_dir(releases().join(pack)) else {
        return BTreeMap::new();
    };
    dir.map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .map(|path| {
            let json = fs::read_to_string(&path).unwrap();
            let record = Compiled::from_json(json.trim_end())
                .unwrap_or_else(|e| panic!("{} isn't a compiled pack: {e}", path.display()));
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, record)
        })
        .collect()
}

#[test]
fn every_pack_is_numbered_for_what_changed_since_its_last_release() {
    let mut refused = Vec::new();
    for (id, current) in packs() {
        let records = records(&id);
        let Some(last) = records
            .values()
            .max_by(|a, b| a.pack.version.cmp(&b.pack.version))
        else {
            refused.push(format!("{id} has no release recorded: run `{RECORD}`"));
            continue;
        };
        if let Err(error) = since_release(&last.pack, &current.pack) {
            refused.push(format!("{id}: {error}"));
        }
    }
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}

#[test]
fn each_release_record_is_named_for_its_pack_and_version() {
    for id in packs().keys() {
        for (name, record) in records(id) {
            assert_eq!(record.pack.id.to_string(), *id, "{id}/{name}");
            assert_eq!(name, format!("{}.json", record.pack.version), "{id}/{name}");
        }
    }
}
