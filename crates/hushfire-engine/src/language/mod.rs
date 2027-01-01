//! The ability language, version 1 ([ADR 0007](../../../../docs/adr/0007-ability-language.md)).
//!
//! Abilities are data: a trigger, a guard, a body and options, built from 43 parts and 12
//! constructs ([`ast`]). A pack writes [`RulesDef`](rules::RulesDef); [`Rules::compile`](rules::Rules::compile)
//! expands presets and runs the load-time checks ([`check`]); [`resolve`](run::resolve) runs
//! what a phase, an action or an event sets off, and returns the events to log.
//!
//! - **Reads go through lenses.** Inside an ability a facet read sees how a seat appears
//!   (`seen`); `true` reads the truth and `believed` what the seat is shown about itself
//!   ([ADR 0010](../../../../docs/adr/0010-three-layers.md)).
//! - **Choices are inputs.** A `pick` nobody has answered stops the run with a
//!   [`Prompt`](run::Prompt). The host logs the answer and runs again, which reaches the same
//!   point because the run is pure.
//! - **State lives in facts** ([`store`]), so the log, replay and projections need nothing new.
//! - **Everything finishes.** Bodies are finite trees, and chains between abilities share a
//!   fixed [budget](run::CASCADE_BUDGET); a chain that runs out is stopped and logged.

pub mod ast;
pub mod check;
mod effects;
mod eval;
pub mod events;
pub mod information;
pub mod rules;
pub mod run;
pub mod script;
pub mod store;
pub mod survey;
mod walk;

#[cfg(test)]
mod tests;
