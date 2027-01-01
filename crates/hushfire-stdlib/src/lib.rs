//! Hushfire standard library.
//!
//! Whole mechanics, such as night order, nominate-and-vote and setup, written as modules over the
//! `hushfire-engine` core ([ADR 0008](../../../docs/adr/0008-core-modules-and-packs.md)). Modules
//! meet only through published events, queries and calls.
//!
//! - [`abilities`]: running a pack's abilities from the modules that give turns.
//! - [`bluffs`]: claiming something to take an action, and challenging or blocking it.
//! - [`cards`]: decks, hands, and choosing which cards to give up.
//! - [`channels`]: who can read and write in which text channel.
//! - [`day`]: day phases with deadlines, actions by day, nominate-and-vote, trials and end checks.
//! - [`last_shot`]: a role that takes another player with it when it dies.
//! - [`missions`]: a rotating leader, team proposals, secret contributions and tracks.
//! - [`narrators`]: two Narrators, one who tells the truth and one who lies.
//! - [`night`]: who wakes in what order, and when they learn the results.
//! - [`choices`]: secret simultaneous choices, revealed together.
//! - [`notes`]: the Narrator's free-form notes, kept outside the log.
//! - [`cues`]: a moment when the game's own abilities do something.
//! - [`polls`]: a question for everyone, that isn't about a player.
//! - [`records`]: claims, the madness ledger, statement verdicts and a secret word, as the
//!   Narrator records them.
//! - [`scores`]: points for each player over several rounds, and who wins the match.
//! - [`wills`]: what players leave to be read once they're dead.
//! - [`setup`]: count tables, constraints, seating, dealing and the review before the reveal.

// Modules run inside the engine, which never panics (AGENTS.md invariant 2).
#![cfg_attr(
    not(test),
    deny(
        clippy::panic,
        clippy::unreachable,
        clippy::unimplemented,
        clippy::indexing_slicing
    )
)]

pub mod abilities;
pub mod bluffs;
pub mod cards;
pub mod channels;
pub mod choices;
pub mod cues;
mod data;
pub mod day;
pub mod last_shot;
pub mod missions;
pub mod narrators;
pub mod night;
pub mod notes;
pub mod polls;
pub mod records;
pub mod scores;
pub mod setup;
pub mod states;
pub mod unattended;
pub mod wills;

/// The English wording for everything the engine and these modules put on screens, as Fluent
/// source. A pack's own wording comes first, and this fills in the rest. See
/// [`Text`](hushfire_engine::screen::text::Text) for how keys and details are worded.
pub const ENGLISH: &str = include_str!("../i18n/en.ftl");
