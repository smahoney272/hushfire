//! Packs read the same from a folder and from a zip, and neither can hold too much or lead
//! outside itself.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::fs;
use std::io::{Cursor, Write};
use std::path::Path;

use hushfire_packs::{PackFiles, ReadError, read, read_zip, write_zip};
use hushfire_schema::compile::Limits;
use proptest::prelude::*;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

const FILES: [(&str, &str); 3] = [
    ("pack.yaml", "id: lantern-vigil"),
    ("roles/watcher.yaml", "team: keepers"),
    ("i18n/en.ftl", "pack-name = Lantern Vigil"),
];

fn expected() -> PackFiles {
    FILES
        .iter()
        .map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()))
        .collect()
}

fn zipped<'a>(files: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> Cursor<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (path, bytes) in files {
        zip.start_file(path, SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap()
}

fn write(folder: &Path, path: &str, text: &str) {
    let path = folder.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn small(max_files: usize, max_pack_bytes: usize) -> Limits {
    Limits {
        max_files,
        max_pack_bytes,
        ..Limits::default()
    }
}

#[test]
fn a_folder_gives_its_files_by_path_without_the_clutter() {
    let folder = tempfile::tempdir().unwrap();
    for (path, text) in FILES {
        write(folder.path(), path, text);
    }
    write(folder.path(), ".git/config", "not the pack's");
    write(folder.path(), "roles/.DS_Store", "not the pack's");
    let files = read(folder.path(), &Limits::default()).unwrap();
    assert_eq!(files, expected());
}

#[test]
fn a_zip_of_the_files_or_of_their_folder_gives_the_same() {
    let plain = zipped(FILES.map(|(path, text)| (path, text.as_bytes())));
    assert_eq!(read_zip(plain, &Limits::default()).unwrap(), expected());

    let inside = FILES.map(|(path, text)| (format!("lantern-vigil/{path}"), text));
    let mut files: Vec<(&str, &[u8])> = inside
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_bytes()))
        .collect();
    files.push(("__MACOSX/lantern-vigil/._pack.yaml", b"not the pack's"));
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("lantern-vigil.zip");
    fs::write(&path, zipped(files).into_inner()).unwrap();
    assert_eq!(read(&path, &Limits::default()).unwrap(), expected());
}

#[test]
fn a_zip_that_unpacks_to_too_much_is_refused() {
    let zeros = vec![0; 1024 * 1024];
    let bomb = zipped([("pack.yaml", zeros.as_slice())]);
    assert!(bomb.get_ref().len() < 10_000, "small until it's unpacked");
    let refused = read_zip(bomb, &small(10, 50_000)).unwrap_err();
    assert!(matches!(refused, ReadError::TooLarge(50_000)), "{refused}");
}

#[test]
fn a_pack_of_too_many_files_is_refused() {
    let zip = zipped(FILES.map(|(path, text)| (path, text.as_bytes())));
    let refused = read_zip(zip, &small(2, 1000)).unwrap_err();
    assert!(matches!(refused, ReadError::TooMany(2)), "{refused}");

    let folder = tempfile::tempdir().unwrap();
    for (path, text) in FILES {
        write(folder.path(), path, text);
    }
    let refused = read(folder.path(), &small(2, 1000)).unwrap_err();
    assert!(matches!(refused, ReadError::TooMany(2)), "{refused}");
    let refused = read(folder.path(), &small(3, 20)).unwrap_err();
    assert!(matches!(refused, ReadError::TooLarge(20)), "{refused}");
    assert_eq!(read(folder.path(), &small(3, 1000)).unwrap(), expected());
}

proptest! {
    /// A zip someone was sent can hold anything, so a damaged one is an error and never a panic.
    #[test]
    fn a_damaged_zip_never_panics(
        edits in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..12),
        cut in any::<prop::sample::Index>(),
    ) {
        let mut bytes = zipped(FILES.map(|(path, text)| (path, text.as_bytes()))).into_inner();
        for (at, byte) in &edits {
            let at = at.index(bytes.len());
            bytes[at] = *byte;
        }
        let _ = read_zip(Cursor::new(&bytes), &small(10, 10_000));
        bytes.truncate(cut.index(bytes.len()));
        let _ = read_zip(Cursor::new(&bytes), &small(10, 10_000));
    }
}

#[test]
fn a_link_in_a_zip_is_refused() {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.add_symlink("README.md", "/etc/passwd", SimpleFileOptions::default())
        .unwrap();
    let refused = read_zip(zip.finish().unwrap(), &Limits::default()).unwrap_err();
    assert!(matches!(refused, ReadError::Link(ref path) if path == "README.md"));
}

#[cfg(unix)]
#[test]
fn a_link_in_a_folder_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    write(folder.path(), "pack.yaml", "id: lantern-vigil");
    std::os::unix::fs::symlink("/etc/passwd", folder.path().join("README.md")).unwrap();
    let refused = read(folder.path(), &Limits::default()).unwrap_err();
    assert!(matches!(refused, ReadError::Link(ref path) if path == "README.md"));
}

#[test]
fn a_path_that_climbs_out_keeps_its_name_for_the_compiler_to_refuse() {
    let climbing = [
        ("../pack.yaml", b"id: x".as_slice()),
        ("pack.yaml", b"id: y"),
    ];
    let files = read_zip(zipped(climbing), &Limits::default()).unwrap();
    assert!(files.contains_key("../pack.yaml"), "{files:?}");
}

#[test]
fn something_else_is_refused_with_its_path_or_why() {
    let folder = tempfile::tempdir().unwrap();
    let missing = folder.path().join("nonesuch");
    let refused = read(&missing, &Limits::default()).unwrap_err().to_string();
    assert!(refused.contains("nonesuch"), "{refused}");

    write(folder.path(), "notes.txt", "not a zip");
    let refused = read(&folder.path().join("notes.txt"), &Limits::default()).unwrap_err();
    assert!(matches!(refused, ReadError::Zip(_)), "{refused}");
}

#[test]
fn a_zip_thats_written_reads_back_the_same() {
    let zip = write_zip(&expected()).unwrap();
    assert_eq!(zip, write_zip(&expected()).unwrap());
    let back = read_zip(Cursor::new(zip), &Limits::default()).unwrap();
    assert_eq!(back, expected());
}
