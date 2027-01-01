//! The day: day phases with deadlines, actions by day, nominate-and-vote and end checks.
//!
//! Five modules, which a phase plan combines as it likes:
//!
//! - [`DayClock`](clock::DayClock) counts days and runs the phase's deadline: it tells the
//!   authority when to fire it, and lets the Narrator or host pause, resume, extend or restart it.
//! - [`Vote`](vote::Vote) runs nominations and votes, and executes whoever the vote picks. Every
//!   common variation is a setting: who sees ballots and when, voting together or round the circle,
//!   yes or no on a nominee or a choice between players, what counts as passing, ties, abstaining,
//!   changing a vote, nomination limits, dead players' votes and vote weights. The design is in
//!   [voting.md](../../../../docs/design/voting.md).
//! - [`Ready`](ready::Ready) lets players end a phase early, once enough of them are ready.
//! - [`DayActions`](actions::DayActions) lets players use abilities by day, publicly or
//!   privately: shots, public guesses, claims, and actions that need another player's consent.
//! - [`EndCheck`](end_check::EndCheck) checks whether a team has won. It runs when its phase
//!   starts, so a plan puts it in a short check phase after anything that can kill.
//!
//! A typical plan: `discussion` (clock with a deadline) → `voting` (clock and vote) → `dusk`
//! (end check) → `night` → `dawn` (end check) → `discussion`.
//!
//! # Facts
//!
//! The modules share these seat facts with the rest of the standard library:
//!
//! - [`ALIVE`]: `Bool`. A seat without it is alive. Deaths are announced publicly, usually at
//!   once, and a seat is **shown alive** until its death is announced. What the modules tell the
//!   table, offer a seat or refuse it, they decide from who is shown alive: who may nominate, be
//!   nominated and vote, how many make "more than half of the living", which day actions are
//!   offered, and whose last shot comes. What the rules decide, such as end checks and whether a
//!   dead seat's ability runs, comes from the truth
//!   ([ADR 0040](../../../../docs/adr/0040-shown-alive-and-hidden-deaths.md)). Where the two
//!   differ, a module accepts what a living seat could do, and nothing comes of it.
//! - [`TEAM`]: `Name`. The team the end check counts a seat towards. [Setup](crate::setup) sets
//!   it.
//!
//! Each module keeps its working state in truth facts named after it (`day-…`, `vote-…`), which
//! only truth viewers see. What players may know is published as events.

use hushfire_engine::id::{Fact, SeatId};
use hushfire_engine::layers::Subject;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;

pub mod actions;
pub mod clock;
pub mod end_check;
pub mod ready;
pub mod settings;
pub mod trial;
pub mod vote;

/// Whether a seat is alive. A seat without the fact is alive. Screens read the same fact.
pub use hushfire_engine::screen::ALIVE;

/// The team a seat counts towards in end checks, as dealing sets it.
pub use crate::setup::TEAM;

/// Whether `seat` is alive in the truth.
pub(crate) fn is_alive(state: &GameState, seat: SeatId) -> bool {
    state
        .truth
        .get(Subject::Seat(seat), &ALIVE)
        .and_then(Value::as_bool)
        .unwrap_or(true)
}

/// The living seats, in table order.
pub(crate) fn living(state: &GameState) -> impl Iterator<Item = SeatId> + '_ {
    state.seats.iter().copied().filter(|s| is_alive(state, *s))
}

/// Whether `seat` is shown alive: the table wasn't told it died, or was told since that it lives.
/// Whatever reaches the table, or is offered to or refused a seat, is decided from this (ADR 0040).
pub(crate) fn shown_alive(state: &GameState, seat: SeatId) -> bool {
    state
        .knowledge
        .public
        .iter()
        .rev()
        .find(|known| known.about == Subject::Seat(seat) && known.fact == ALIVE)
        .is_none_or(|known| known.value != Value::Bool(false))
}

/// The seats shown alive, in table order.
pub(crate) fn shown_living(state: &GameState) -> impl Iterator<Item = SeatId> + '_ {
    state
        .seats
        .iter()
        .copied()
        .filter(|s| shown_alive(state, *s))
}

/// A truth fact about the game, or `Unit` if it isn't set.
pub(crate) fn game_fact<'s>(state: &'s GameState, fact: &Fact) -> &'s Value {
    state.truth.get(Subject::Game, fact).unwrap_or(&Value::Unit)
}

/// A truth fact about a seat, or `Unit` if it isn't set.
pub(crate) fn seat_fact<'s>(state: &'s GameState, seat: SeatId, fact: &Fact) -> &'s Value {
    state
        .truth
        .get(Subject::Seat(seat), fact)
        .unwrap_or(&Value::Unit)
}

#[cfg(test)]
mod tests {
    use hushfire_engine::event::Event;
    use hushfire_engine::id::BatchIndex;

    use super::*;

    #[test]
    fn seats_are_alive_until_the_truth_says_otherwise() {
        let mut state = GameState::new(3);
        state
            .apply(
                &Event::TruthSet {
                    subject: Subject::Seat(SeatId(1)),
                    fact: ALIVE,
                    value: Value::Bool(false),
                },
                BatchIndex(0),
            )
            .unwrap();
        assert!(is_alive(&state, SeatId(0)));
        assert!(!is_alive(&state, SeatId(1)));
        assert_eq!(living(&state).collect::<Vec<_>>(), [SeatId(0), SeatId(2)]);
    }

    #[test]
    fn seats_are_shown_alive_until_the_table_is_told_otherwise() {
        let mut state = GameState::new(3);
        let seat = |n| Subject::Seat(SeatId(n));
        let events = [
            Event::TruthSet {
                subject: seat(0),
                fact: ALIVE,
                value: Value::Bool(false),
            },
            Event::Announced {
                about: seat(1),
                fact: ALIVE,
                value: Value::Bool(false),
            },
            Event::Announced {
                about: seat(2),
                fact: ALIVE,
                value: Value::Bool(false),
            },
            Event::Announced {
                about: seat(2),
                fact: ALIVE,
                value: Value::Bool(true),
            },
        ];
        for event in &events {
            state.apply(event, BatchIndex(0)).unwrap();
        }
        assert!(shown_alive(&state, SeatId(0)), "nobody was told");
        assert!(!shown_alive(&state, SeatId(1)));
        assert!(shown_alive(&state, SeatId(2)), "told it lives again");
        assert_eq!(
            shown_living(&state).collect::<Vec<_>>(),
            [SeatId(0), SeatId(2)]
        );
    }
}
