//! Fuzzing what reads files people write
//! ([testing.md](../../../docs/design/testing.md#soak-tests-fuzzing-and-chaos)): the pack compiler,
//! with its YAML and Fluent text, and the scenario files. Whatever they're given, they return an
//! error or a result, never panic, and a pack that compiles builds a game or says why it can't.
//!
//! Inputs are the real files with random edits, which reach further into a reader than random
//! bytes do, and random text. Every `cargo test` tries a few; the nightly run tries many more:
//!
//! ```sh
//! HUSHFIRE_FUZZ_CASES=20000 cargo test -p hushfire-sim --test fuzz --locked --release
//! ```
//!
//! A failure is shrunk to a small input and kept in `proptest-regressions/`, which is committed,
//! so it's tried first on every run from then on: a crash found by fuzzing becomes a normal test
//! before it's fixed.

#![allow(
    clippy::unwrap_used,
    reason = "a test panics on setup failures, which aren't what it's testing"
)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use hushfire_games::pack;
use hushfire_scenario::format::Scenario;
use hushfire_scenario::phrase::Vocabulary;
use proptest::prelude::*;

/// Characters that mean something to YAML, Fluent or JSON, which edits put in.
const SYNTAX: &[u8] = b":-{}[]#\"'|>&*!%@$.,=\n\t \\0123456789";

/// How many inputs each property tries: a few unless the nightly run asks for more.
fn config() -> ProptestConfig {
    let cases = std::env::var("HUSHFIRE_FUZZ_CASES")
        .ok()
        .and_then(|cases| cases.parse().ok())
        .unwrap_or(24);
    ProptestConfig {
        cases,
        ..ProptestConfig::default()
    }
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every file under `dir`, by its path within it.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, into: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(base, &path, into);
            } else {
                let name = path.strip_prefix(base).unwrap().to_string_lossy();
                into.insert(name.replace('\\', "/"), fs::read(&path).unwrap());
            }
        }
    }
    let mut found = BTreeMap::new();
    walk(dir, dir, &mut found);
    found
}

fn werewolf() -> BTreeMap<String, Vec<u8>> {
    files(&root().join("content/official/werewolf"))
}

/// One random edit to a file.
#[derive(Debug, Clone)]
enum Edit {
    /// Writes a byte over the one at a place.
    Overwrite(usize, u8),
    /// Puts bytes in at a place.
    Insert(usize, Vec<u8>),
    /// Takes out up to this many bytes from a place.
    Remove(usize, usize),
    /// Copies a stretch of the file to another place, as a repeated key or line would.
    Repeat(usize, usize, usize),
}

fn byte() -> impl Strategy<Value = u8> {
    prop_oneof![
        3 => proptest::sample::select(SYNTAX),
        1 => any::<u8>(),
    ]
}

fn edit() -> impl Strategy<Value = Edit> {
    let at = any::<usize>();
    prop_oneof![
        (at, byte()).prop_map(|(at, b)| Edit::Overwrite(at, b)),
        (at, proptest::collection::vec(byte(), 1..8))
            .prop_map(|(at, bytes)| Edit::Insert(at, bytes)),
        (at, 1..40_usize).prop_map(|(at, n)| Edit::Remove(at, n)),
        (at, 1..200_usize, at).prop_map(|(from, n, to)| Edit::Repeat(from, n, to)),
    ]
}

/// The file with the edits made, each place taken modulo its length then.
fn apply(mut bytes: Vec<u8>, edits: &[Edit]) -> Vec<u8> {
    for edit in edits {
        let len = bytes.len().max(1);
        match edit {
            Edit::Overwrite(at, b) => {
                if let Some(slot) = bytes.get_mut(at % len) {
                    *slot = *b;
                }
            }
            Edit::Insert(at, new) => {
                let at = (at % len).min(bytes.len());
                bytes.splice(at..at, new.iter().copied());
            }
            Edit::Remove(at, n) => {
                let at = (at % len).min(bytes.len());
                let end = (at + n).min(bytes.len());
                bytes.drain(at..end);
            }
            Edit::Repeat(from, n, to) => {
                let from = (from % len).min(bytes.len());
                let end = (from + n).min(bytes.len());
                let copied: Vec<u8> = bytes.get(from..end).unwrap_or_default().to_vec();
                let to = (to % len).min(bytes.len());
                bytes.splice(to..to, copied);
            }
        }
    }
    bytes
}

fn edits() -> impl Strategy<Value = Vec<Edit>> {
    proptest::collection::vec(edit(), 1..6)
}

/// Compiles a pack and, if it compiles, builds its setups for every table size. Anything may be
/// refused; nothing may panic.
fn compile_and_build(files: &BTreeMap<String, Vec<u8>>) {
    if let Ok(output) = pack::compile_files(files) {
        for setup in output.compiled.pack.setups.keys() {
            for seats in [1, 5, 8, 15] {
                let _ = pack::build(&output.compiled.pack, setup.as_str(), seats);
            }
        }
    }
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn the_pack_compiler_never_panics_on_an_edited_pack(which in any::<usize>(), edits in edits()) {
        let mut files = werewolf();
        let name = files.keys().nth(which % files.len()).unwrap().clone();
        let edited = apply(files.remove(&name).unwrap(), &edits);
        files.insert(name, edited);
        compile_and_build(&files);
    }

    #[test]
    fn the_pack_compiler_never_panics_on_edited_fluent_text(edits in edits()) {
        let mut files = werewolf();
        let text = files.remove("i18n/en.ftl").unwrap();
        files.insert("i18n/en.ftl".to_owned(), apply(text, &edits));
        compile_and_build(&files);
    }

    #[test]
    fn the_pack_compiler_never_panics_on_a_pack_missing_a_file(which in any::<usize>()) {
        let mut files = werewolf();
        let name = files.keys().nth(which % files.len()).unwrap().clone();
        files.remove(&name);
        compile_and_build(&files);
    }

    #[test]
    fn the_pack_compiler_never_panics_on_random_text(text in ".{0,400}", which in any::<usize>()) {
        let mut files = werewolf();
        let name = files.keys().nth(which % files.len()).unwrap().clone();
        files.insert(name, text.into_bytes());
        compile_and_build(&files);
    }

    #[test]
    fn the_scenario_reader_never_panics_on_an_edited_scenario(
        which in any::<usize>(),
        edits in edits(),
    ) {
        let scenarios = files(&root().join("crates/hushfire-scenario/games/werewolf/scenarios"));
        let text = scenarios.values().nth(which % scenarios.len()).unwrap();
        let edited = apply(text.clone(), &edits);
        let _ = Scenario::from_yaml(&String::from_utf8_lossy(&edited));
    }

    #[test]
    fn the_vocabulary_reader_never_panics_on_an_edited_vocabulary(edits in edits()) {
        let path = root().join("crates/hushfire-scenario/games/werewolf/vocabulary.yaml");
        let edited = apply(fs::read(path).unwrap(), &edits);
        let _ = Vocabulary::from_yaml(&String::from_utf8_lossy(&edited));
    }

    #[test]
    fn the_scenario_readers_never_panic_on_random_text(text in "\\PC{0,400}") {
        let _ = Scenario::from_yaml(&text);
        let _ = Vocabulary::from_yaml(&text);
    }
}

#[test]
fn the_real_pack_compiles_so_edits_start_from_a_working_one() {
    let output = pack::compile_files(&werewolf()).unwrap();
    assert!(!output.compiled.pack.setups.is_empty());
    assert!(pack::build(&output.compiled.pack, "village-green", 8).is_ok());
}

#[test]
fn edits_land_inside_the_file_whatever_the_place() {
    let edited = apply(
        b"abc".to_vec(),
        &[
            Edit::Insert(7, b"X".to_vec()),
            Edit::Remove(100, 1),
            Edit::Repeat(0, 2, 1),
            Edit::Overwrite(0, b'z'),
        ],
    );
    assert_eq!(edited, b"zXbbc".to_vec());
}
