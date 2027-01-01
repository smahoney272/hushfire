//! What a screen receives, and how it answers
//! ([ADR 0019](../../../../docs/adr/0019-screen-format.md)).
//!
//! The engine builds a ready-to-draw [`View`](view::View) for each viewer, and screens only draw
//! it. The design is in [screen-format.md](../../../../docs/design/screen-format.md).
//!
//! - [`view`] holds the view: the public table, a player's private section and the Narrator's.
//! - [`prompt`] holds prompts, which say what a viewer can do, and their answers.
//! - [`text`] holds wording as keys and details. The sentences are in the pack's and the standard
//!   library's text.
//! - [`describe`] is how modules turn what a viewer may see into all of that.
//! - [`build`] puts a game's modules together into one view.
//! - [`back`] is what a correction left for the Narrator to put right.
//! - [`feed`] decides when a viewer is sent something, and numbers it on their own timeline.
//! - `check` has checks for tests, with the `toy` feature.
//! - `typescript` writes these types as TypeScript, with the `ts` feature.
//! - [`message`] holds the messages between a screen and the authority.
//! - [`written`] finds the free text a view mentions, whose words go beside it.
//!
//! # Why a view can't leak
//!
//! A player's view is built only from that player's [`Projection`](crate::projection::Projection)
//! and the game's public settings. The module methods that build it take a
//! [`PublicView`](crate::projection::PublicView) or [`SeatView`](crate::projection::SeatView), so
//! they can't read hidden state. Only [`Module::narrator`](crate::module::Module::narrator) is
//! given the truth, and only the Narrator's section holds what it returns. [`reveal`] and
//! [`moments`] are the exceptions, and they're empty until the log says that the game is over and
//! revealed.

pub mod back;
pub mod build;
#[cfg(feature = "toy")]
pub mod check;
pub mod describe;
pub mod feed;
pub mod message;
pub mod moments;
pub mod phone;
pub mod prompt;
pub mod reveal;
pub mod text;
#[cfg(feature = "ts")]
pub mod typescript;
pub mod view;
pub mod written;

use crate::id::Fact;
use crate::name;

/// The version of the screen format. A new optional field, prompt label, badge or text key
/// doesn't change it. Removing or renaming something, changing what it means or adding a prompt
/// kind raises it.
///
/// Version 2 added the `write` prompt kind and the words of free text beside the view
/// ([ADR 0025](../../../../docs/adr/0025-free-text-in-prompts.md)).
pub const SCREEN_FORMAT: u32 = 2;

/// The seat fact that says whether a seat is alive. A seat without it is alive. The table reads
/// it from public announcements only.
pub const ALIVE: Fact = Fact(name!("alive"));
