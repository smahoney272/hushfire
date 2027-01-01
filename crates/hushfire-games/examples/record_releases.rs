//! Records the current version of each pack the catalog offers as released, in
//! `content/releases/<pack>/<version>.json`. Run it when a pack is released, after giving it a
//! new version number:
//!
//! ```sh
//! cargo run -p hushfire-games --example record_releases
//! ```
//!
//! A version already recorded is never rewritten. The `releases` test checks each pack against
//! its last record ([ADR 0011](../../../docs/adr/0011-pack-versioning.md)).

#![allow(
    clippy::disallowed_methods,
    reason = "this writes files for people to commit; it isn't part of the pure crate"
)]
#![allow(
    clippy::print_stdout,
    reason = "a command-line tool says what it recorded"
)]

use std::error::Error;
use std::fs;
use std::path::Path;

use hushfire_games::catalog::built_in;

fn main() -> Result<(), Box<dyn Error>> {
    let releases = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/releases");
    for game in built_in()?.games() {
        let compiled = game.compiled();
        let pack = &compiled.pack;
        let dir = releases.join(pack.id.to_string());
        let path = dir.join(format!("{}.json", pack.version));
        if path.exists() {
            println!("{} {} is already recorded", pack.id, pack.version);
            continue;
        }
        fs::create_dir_all(&dir)?;
        fs::write(&path, format!("{}\n", compiled.json))?;
        println!("recorded {} {}", pack.id, pack.version);
    }
    Ok(())
}
