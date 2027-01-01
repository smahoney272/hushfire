//! Lists the vocabulary of each game in `games/`, so a game's scenarios are added there without
//! any Rust.

#![allow(
    clippy::print_stdout,
    reason = "how a build script tells Cargo what it read"
)]

use std::error::Error;
use std::fmt::Write as _;
use std::path::Path;
use std::{env, fs};

fn main() -> Result<(), Box<dyn Error>> {
    let games = Path::new(env!("CARGO_MANIFEST_DIR")).join("games");
    println!("cargo::rerun-if-changed={}", games.display());
    let mut found = Vec::new();
    for entry in fs::read_dir(&games)? {
        let entry = entry?;
        let vocabulary = entry.path().join("vocabulary.yaml");
        if vocabulary.is_file() {
            let name = entry.file_name().into_string();
            let name = name.map_err(|name| format!("{} isn't UTF-8", name.display()))?;
            let path = vocabulary.into_os_string().into_string();
            found.push((name, path.map_err(|_| "the repository's path isn't UTF-8")?));
        }
    }
    found.sort();
    let mut list = String::from("&[\n");
    for (name, path) in found {
        writeln!(list, "    ({name:?}, include_str!({path:?})),")?;
    }
    list.push_str("]\n");
    fs::write(
        Path::new(&env::var("OUT_DIR")?).join("vocabularies.rs"),
        list,
    )?;
    Ok(())
}
