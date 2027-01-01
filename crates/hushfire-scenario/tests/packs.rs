//! `hushfire-scenario --pack` plays a pack from its folder or a zip, as it is now.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use hushfire_packs::PackFiles;
use hushfire_schema::compile::Limits;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

/// Folk Werewolf under another name: a pack the app doesn't come with.
fn harvest_moon() -> PackFiles {
    let werewolf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/official/werewolf");
    let mut files = hushfire_packs::read(&werewolf, &Limits::default()).unwrap();
    let manifest = String::from_utf8(files["pack.yaml"].clone()).unwrap();
    assert!(manifest.contains("id: werewolf\n"));
    let manifest = manifest.replacen("id: werewolf\n", "id: harvest-moon\n", 1);
    files.insert("pack.yaml".to_owned(), manifest.into_bytes());
    files
}

fn write_folder(folder: &Path, files: &PackFiles) {
    for (path, bytes) in files {
        let path = folder.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
}

/// Folk Werewolf's vocabulary and scenarios, for the game called `game`.
fn write_scenarios(folder: &Path, game: &str) {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("games/werewolf");
    fs::create_dir(folder.join("scenarios")).unwrap();
    fs::copy(from.join("vocabulary.yaml"), folder.join("vocabulary.yaml")).unwrap();
    for entry in fs::read_dir(from.join("scenarios")).unwrap() {
        let entry = entry.unwrap();
        let text = fs::read_to_string(entry.path()).unwrap();
        assert!(text.contains("game: werewolf\n"));
        let text = text.replacen("game: werewolf\n", &format!("game: {game}\n"), 1);
        fs::write(folder.join("scenarios").join(entry.file_name()), text).unwrap();
    }
}

/// Runs the scenarios with a pack: the exit code, and everything it wrote.
fn run(pack: &Path, scenarios: &Path) -> (Option<i32>, String) {
    let ran = Command::new(env!("CARGO_BIN_EXE_hushfire-scenario"))
        .arg("--pack")
        .args([pack, scenarios])
        .output()
        .unwrap();
    let wrote = [ran.stdout, ran.stderr].concat();
    (ran.status.code(), String::from_utf8(wrote).unwrap())
}

fn folder() -> (tempfile::TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let pack = folder.path().join("pack");
    (folder, pack)
}

#[test]
fn a_packs_scenarios_run_from_its_folder_and_from_a_zip() {
    let (folder, pack) = folder();
    let files = harvest_moon();
    write_folder(&pack, &files);
    let zipped = folder.path().join("harvest-moon.zip");
    let mut zip = ZipWriter::new(File::create(&zipped).unwrap());
    for (path, bytes) in &files {
        let path = format!("harvest-moon/{path}");
        zip.start_file(path, SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
    let game = folder.path().join("game");
    fs::create_dir(&game).unwrap();
    write_scenarios(&game, "harvest-moon-village-green");

    for pack in [&pack, &zipped] {
        let (code, wrote) = run(pack, &game);
        assert_eq!(code, Some(0), "{}: {wrote}", pack.display());
        assert!(wrote.contains(", 0 failed"), "{wrote}");
    }
}

#[test]
fn a_built_in_pack_can_be_tried_as_its_folder_is_now() {
    let (folder, pack) = folder();
    let werewolf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/official/werewolf");
    let mut files = hushfire_packs::read(&werewolf, &Limits::default()).unwrap();
    let manifest = String::from_utf8(files["pack.yaml"].clone()).unwrap();
    assert!(manifest.contains("  start: setup\n"), "{manifest}");
    let manifest = manifest.replacen("id: setup\n", "id: gathering\n", 1);
    let manifest = manifest.replacen("  start: setup\n", "  start: gathering\n", 1);
    let unattended = "without-narrator:\n  setup:\n";
    let manifest = manifest.replacen(unattended, "without-narrator:\n  gathering:\n", 1);
    let manifest = manifest.replacen("timers:\n  setup:", "timers:\n  gathering:", 1);
    files.insert("pack.yaml".to_owned(), manifest.into_bytes());
    write_folder(&pack, &files);
    let scenario = folder.path().join("start.yaml");
    let text = "name: n\ngame: werewolf\nseats: [Ana, Ben, Cai, Dee, Eli]\nexpect:\n  \
                everyone: [phase is gathering]\n";
    fs::write(&scenario, text).unwrap();
    let (code, wrote) = run(&pack, &scenario);
    assert_eq!(code, Some(0), "{wrote}");
    let (code, wrote) = run(&werewolf, &scenario);
    assert_eq!(
        code,
        Some(1),
        "the pack as it is has no such phase: {wrote}"
    );
}

#[test]
fn a_pack_that_doesnt_compile_says_where() {
    let (folder, pack) = folder();
    let mut files = harvest_moon();
    files.insert("roles/seer.yaml".to_owned(), b"team: vilage\n".to_vec());
    write_folder(&pack, &files);
    let scenario = folder.path().join("any.yaml");
    fs::write(&scenario, "").unwrap();
    let (code, wrote) = run(&pack, &scenario);
    assert_eq!(code, Some(2), "{wrote}");
    assert!(wrote.contains("--> roles/seer.yaml:1:7"), "{wrote}");
}
