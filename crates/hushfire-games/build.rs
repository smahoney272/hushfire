//! Lists the packs built into the app: every folder in `content/official` and
//! `content/conformance`, with every file in it. Adding a pack or a file there is all it takes
//! ([ADR 0043](../../docs/adr/0043-the-games-come-from-the-packs.md)). The app's own build leaves out
//! their notes, such as `README.md`, which no game reads and every phone would download.

#![allow(
    clippy::disallowed_methods,
    reason = "a build script reads files and Cargo's environment; the crate it builds doesn't"
)]
#![allow(
    clippy::print_stdout,
    reason = "how a build script tells Cargo what it read"
)]

use std::error::Error;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

/// The folders of packs, from the repository's root.
const CONTENT: [&str; 2] = ["content/official", "content/conformance"];

fn main() -> Result<(), Box<dyn Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let notes = env::var("CARGO_CFG_TARGET_ARCH")? != "wasm32";
    let mut list = String::from("&[\n");
    for content in CONTENT {
        let content = root.join(content);
        // Cargo looks through the whole folder for changes.
        println!("cargo::rerun-if-changed={}", content.display());
        for pack in entries(&content)? {
            if pack.is_dir() {
                writeln!(list, "    &[")?;
                add_files(&pack, "", notes, &mut list)?;
                writeln!(list, "    ],")?;
            }
        }
    }
    list.push_str("]\n");
    let out = env::var("OUT_DIR")?;
    fs::write(Path::new(&out).join("packs.rs"), list)?;
    Ok(())
}

/// Adds every file under `folder`, by its path within the pack, with its notes or without.
fn add_files(
    folder: &Path,
    within: &str,
    notes: bool,
    list: &mut String,
) -> Result<(), Box<dyn Error>> {
    for path in entries(folder)? {
        let name = path.file_name().and_then(|name| name.to_str());
        let name = name.ok_or_else(|| format!("{} isn't UTF-8", path.display()))?;
        let inside = format!("{within}{name}");
        if path.is_dir() {
            add_files(&path, &format!("{inside}/"), notes, list)?;
        } else if notes || path.extension().is_none_or(|kind| kind != "md") {
            let file = path.to_str().ok_or("the repository's path isn't UTF-8")?;
            writeln!(list, "        ({inside:?}, include_bytes!({file:?})),")?;
        }
    }
    Ok(())
}

/// What's in a folder, in order, without files that systems and editors leave.
fn entries(folder: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if !entry.file_name().to_string_lossy().starts_with('.') {
            found.push(entry.path());
        }
    }
    found.sort();
    Ok(found)
}
