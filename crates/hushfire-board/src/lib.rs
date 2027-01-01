//! The authority for one game, on the Narrator's own device or in a server's room.
//!
//! [`Board`] runs one game from the games' catalog, such as Folk Werewolf
//! ([engine section 2](../../../docs/design/engine.md#2-who-runs-the-game)). It answers the
//! Narrator's prompts, makes corrections, works out when timers end, and turns the whole game into
//! text to keep on the device, so it can carry on after a restart.
//!
//! Like the engine it does no I/O. The app brings the time and the randomness, and stores what
//! [`Board::save`] returns. In WebAssembly, `web` offers the same calls with JSON, and
//! `packages/engine` wraps those in TypeScript.

mod behind;
pub mod board;
mod putting_right;
mod recap;
pub mod relay;
pub mod timers;
#[cfg(target_arch = "wasm32")]
pub mod web;
mod winners;

pub use board::{Action, Board, BoardError, MOST_REASON, OfferedGame, PlayerLimits, Saved, Shown};
/// The games a board can start.
pub use hushfire_engine::language::rules::{CameraUse, PrivateTalk};
pub use hushfire_engine::screen::reveal::When;
pub use hushfire_games::{catalog, check, update, words};
pub use hushfire_schema::changes::SetupChanges;
pub use hushfire_schema::modifier::{Played, Wish};
pub use hushfire_schema::narrator::{NarratorUse, RunBy};
pub use hushfire_schema::pack::TeamId;
pub use hushfire_stdlib::channels::Channel;
pub use hushfire_stdlib::wills::{Found, Page, Shown as WillShown, Wills};
pub use recap::Chapter;
pub use relay::Relay;
pub use timers::Timer;
pub use winners::{EndedAs, Ending};
