//! Playable games, built from compiled packs.
//!
//! The in-person board, the server and the scenario runner all start games here, so a pack plays
//! the same everywhere. [`pack`] builds a game from any compiled pack, [`catalog`] lists the games
//! of the packs installed by id, starting with the packs that come with the app, and [`sheet`]
//! gives their role sheets. No game has code of its own.
//!
//! The crate does no I/O and builds for WebAssembly, like the engine. Its build script puts the
//! packs in `content/` into it.
//!
//! The packs' own files keep their licence, CC BY 4.0, wherever they're embedded. See
//! `LICENSE.md`.

pub mod catalog;
pub mod changes;
pub mod check;
mod deciding;
pub mod exact;
pub mod pack;
pub mod sheet;
pub mod update;
pub mod words;
