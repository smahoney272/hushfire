//! Changing who decides what abilities tell players, on the board
//! ([ADR 0085](../../../docs/adr/0085-changing-who-decides.md)).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use common::NOON;
use hushfire_board::{Action, Board};
use hushfire_engine::deciding::{Decider, Decision};
use hushfire_engine::name;
use hushfire_engine::screen::message::Outcome;
use hushfire_schema::narrator::RunBy;

fn decisions(board: &Board) -> Vec<Decision> {
    let view = board.show().unwrap().update.view;
    view.narrator.unwrap().decisions
}

#[test]
fn the_narrator_hands_an_ability_over_and_can_undo_it() {
    let mut board =
        Board::start_played("low-tide", 7, [3; 32], NOON, RunBy::Narrator.into()).unwrap();
    let before = decisions(&board);
    let deciders = [(before[0].ability.clone(), Decider::Random)].into();
    let set = Action::SetDeciders { deciders };
    assert_eq!(board.act(set, NOON).unwrap(), Outcome::Accepted);
    assert_eq!(decisions(&board)[0].by, Decider::Random);
    assert_eq!(board.act(Action::Undo, NOON).unwrap(), Outcome::Accepted);
    assert_eq!(decisions(&board), before);
}

#[test]
fn an_ability_with_nothing_to_decide_is_refused() {
    let mut board =
        Board::start_played("werewolf", 7, [3; 32], NOON, RunBy::Narrator.into()).unwrap();
    let deciders = [(name!("see"), Decider::Random)].into();
    let reason = name!("bad-decider");
    let refused = board.act(Action::SetDeciders { deciders }, NOON).unwrap();
    assert_eq!(refused, Outcome::Refused { reason });
}
