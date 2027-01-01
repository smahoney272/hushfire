//! Setup and dealing: how a setup becomes a seated, dealt game
//! ([game-model section 7b](../../../../docs/design/game-model.md#7b-setups-and-dealing)).
//!
//! - [`config`] holds the public rules: the role list, count tables, constraints and seat rules.
//! - [`composition`] draws which roles are in play.
//! - [`seating`] holds the table's shape and the seat rules.
//! - [`deal`] puts roles on seats, re-drawing until the seat rules hold.
//! - [`knowledge`] holds what the setup tells players beyond their own role, and the marks it
//!   places.
//! - [`module::SetupModule`] runs it all in a game: it deals, holds the deal for the Narrator's
//!   review, and reveals each role privately.
//!
//! Every random choice comes from the batch's seeded stream, so the same seed and settings always
//! give the same deal, and re-running the log reproduces it.

pub mod composition;
pub mod config;
pub mod deal;
pub mod knowledge;
pub mod module;
pub mod problem;
mod screen;
pub mod seating;
#[cfg(test)]
mod testing;

pub use config::{
    Category, ConfigError, Constraint, CountTable, RoleDef, RoleId, SetupConfig, Team,
};
pub use knowledge::{Bluffs, Knowledge, Learned, SetupMark};
pub use module::{
    BELIEVES, BLUFFS, CATEGORY, DROP_IN_ROLE, ROLE, ROLE_LIST, SETUP, SetupModule, TEAM,
    is_traveller, travellers,
};
pub use problem::Problem;
pub use seating::{SeatRule, Selector, Shape};
