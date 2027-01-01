//! Hushfire rules engine.
//!
//! A pure, deterministic engine for social deduction games. Given a game definition, an event
//! log and a seed, it derives game state and each player's *projection* (what that player may
//! know). It performs no I/O, reads no clock and never panics, so the same code runs on the
//! server and, compiled to WebAssembly, in the offline in-person app.
//!
//! # How the pieces fit
//!
//! - A player or the Narrator sends an [`Input`](input::Input). The [`Authority`](engine::Authority)
//!   runs it through [`Game::decide`](engine::Game::decide), which rejects it or produces
//!   [`Event`](event::Event)s.
//! - The input and its outcomes are appended to the [`GameLog`](log::GameLog) as one
//!   [`Batch`](log::Batch) ([ADR 0006](../../../docs/adr/0006-game-log.md)). Loading applies
//!   outcomes with [`replay`](engine::replay); [`rerun`](engine::rerun) checks inputs and outcomes
//!   agree.
//! - Events update the three [`layers`]: truth, appearance and knowledge
//!   ([ADR 0010](../../../docs/adr/0010-three-layers.md)).
//! - Every event declares its [`Visibility`](visibility::Visibility), and each viewer gets only
//!   their [`Projection`](projection::Projection).
//! - Screens draw a ready-made [`View`](screen::view::View) of it, and answer its prompts
//!   ([ADR 0019](../../../docs/adr/0019-screen-format.md)).
//! - Mechanics are [`Module`](module::Module)s, run in the phases a
//!   [`PhasePlan`](plan::PhasePlan) names ([ADR 0008](../../../docs/adr/0008-core-modules-and-packs.md)).
//! - Abilities are written in the [ability language](language), which runs inside modules.
//! - Randomness comes only from the authority's [`Seed`](rng::Seed).

#![cfg_attr(
    not(test),
    deny(
        clippy::panic,
        clippy::unreachable,
        clippy::unimplemented,
        clippy::indexing_slicing
    )
)]

pub mod deadline;
pub mod deciding;
pub mod engine;
pub mod event;
pub mod id;
pub mod input;
pub mod language;
pub mod layers;
pub mod log;
pub mod module;
pub mod plan;
pub mod projection;
pub mod rng;
pub mod screen;
pub mod state;
pub mod steps;
pub mod suggest;
pub mod timing;
#[cfg(feature = "toy")]
pub mod toy;
pub mod value;
pub mod visibility;
