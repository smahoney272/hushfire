//! Scenario runner: plays readable scenario files against a game and checks what each person
//! sees ([testing.md](../../../docs/design/testing.md#scenario-files)).
//!
//! A scenario gives the seats and their setup, the actions in order, and what each viewer should
//! and shouldn't see. The runner checks it three ways, played live, rebuilt from the log and with
//! its inputs re-run, and all three must agree.
//!
//! # How the pieces fit
//!
//! - [`mod@format`] reads a scenario file's YAML into a [`Scenario`](format::Scenario).
//! - [`phrase`] understands its sentences: a game's [`Vocabulary`](phrase::Vocabulary) turns
//!   readable phrases into core syntax, which becomes engine inputs and
//!   [`Statement`](phrase::Statement)s about a projection.
//! - [`game`] lists the games scenarios can play.
//! - [`run`] plays a scenario and checks it.
//!
//! The format is described for pack authors in `docs/pack-authors/scenarios.md`.

pub mod format;
pub mod game;
pub mod phrase;
pub mod run;
