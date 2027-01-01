//! Putting right a game the rules run, with nothing hidden
//! ([ADR 0179](../../../docs/adr/0179-when-a-game-without-a-narrator-goes-wrong.md)).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use common::{NOON, Play};
use hushfire_board::{Action, Board, RunBy, When};
use hushfire_engine::id::SeatId;
use hushfire_engine::name;
use hushfire_engine::screen::message::Outcome;

const REFUSED: Outcome = Outcome::Refused {
    reason: name!("not-now"),
};

fn by_rules() -> Board {
    Board::start_played("werewolf", 5, [7; 32], NOON, RunBy::Rules.into()).unwrap()
}

#[test]
fn a_game_with_a_narrator_is_theirs_to_put_right() {
    let mut play = Play::at_discussion();
    let refused = Outcome::Refused {
        reason: name!("not-allowed"),
    };
    let when = play.board.begun().remove(0);
    assert_eq!(play.board.back_to(&when, NOON).unwrap(), refused);
    let dead = play.board.mark_alive(SeatId(1), false, NOON).unwrap();
    assert_eq!(dead, refused);
}

#[test]
fn a_game_the_rules_run_goes_back_to_when_a_phase_began() {
    let mut board = by_rules();
    let begun = board.begun();
    assert_eq!(begun.len(), 1);
    // Nothing has happened since.
    assert_eq!(board.back_to(&begun[0], NOON).unwrap(), REFUSED);
    let never = When {
        phase: begun[0].phase.clone(),
        number: Some(9),
    };
    assert_eq!(board.back_to(&never, NOON).unwrap(), REFUSED);
    let kill = |board: &mut Board, alive| board.mark_alive(SeatId(1), alive, NOON).unwrap();
    assert_eq!(kill(&mut board, true), REFUSED);
    assert_eq!(kill(&mut board, false), Outcome::Accepted);
    assert_eq!(kill(&mut board, false), REFUSED);
    let alive = |board: &Board| board.show().unwrap().update.view.table.seats[1].alive;
    assert!(!alive(&board));
    assert_eq!(board.back_to(&begun[0], NOON).unwrap(), Outcome::Accepted);
    assert!(alive(&board));
    // A host still can't.
    let undo = board.act(Action::Undo, NOON).unwrap();
    assert_ne!(undo, Outcome::Accepted);
    assert_eq!(board.offers_seats_after(), 2);
}
