//! Going back to an earlier step, putting back what came after, and what's left to put right
//! ([ADR 0178](../../../docs/adr/0178-going-back-to-an-earlier-step.md)).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use common::Play;
use hushfire_board::{Action, Board, MOST_REASON};
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::name;
use hushfire_engine::screen::back::WentBack;
use hushfire_engine::screen::message::Outcome;
use hushfire_engine::visibility::Viewer;

fn kill(seat: u16) -> Action {
    Action::SetAlive {
        seat: SeatId(seat),
        alive: false,
    }
}

fn tell(seat: u16, about: u16, role: &str) -> Action {
    Action::TellRole {
        seat: SeatId(seat),
        about: SeatId(about),
        role: Name::new(role).unwrap(),
    }
}

fn refused(reason: Name) -> Outcome {
    Outcome::Refused { reason }
}

fn does(play: &mut Play, action: Action) {
    assert_eq!(play.act(action), Outcome::Accepted);
}

/// The step the last line of the Narrator's story is part of.
fn last_step(play: &Play) -> u64 {
    play.show().update.lines.last().unwrap().step.unwrap().0
}

fn back(play: &Play) -> WentBack {
    play.narrator().back.unwrap()
}

/// Who was told what no longer stands: a seat, or everyone.
fn said(play: &Play) -> Vec<(Option<u16>, String)> {
    let said = back(play).said.into_iter();
    said.map(|one| (one.seat.map(|s| s.0), one.text.key))
        .collect()
}

/// A Narrator tells Ana the wrong thing, then marks two players dead.
fn mistaken() -> (Play, u64) {
    let mut play = Play::at_discussion();
    does(&mut play, tell(0, 1, "villager"));
    let wrong = last_step(&play);
    does(&mut play, kill(3));
    does(&mut play, tell(2, 4, "seer"));
    (play, wrong)
}

#[test]
fn undoing_a_death_has_to_be_confirmed() {
    let (mut play, to) = mistaken();
    let before = play.show();
    let unsure = Action::UndoTo {
        to,
        confirmed: false,
    };
    assert_eq!(play.act(unsure), refused(name!("needs-confirmation")));
    assert_eq!(play.show(), before);
    let sure = Action::UndoTo {
        to,
        confirmed: true,
    };
    does(&mut play, sure.clone());
    assert_eq!(play.alive(), [true; 5]);
    // It's gone, so there's no going back to it again.
    assert_eq!(play.act(sure), refused(name!("not-now")));
    // Nothing was undone that needs confirming here.
    does(&mut play, tell(0, 1, "seer"));
    let to = last_step(&play);
    let confirmed = false;
    does(&mut play, Action::UndoTo { to, confirmed });
}

#[test]
fn any_part_of_a_step_goes_back_to_all_of_it() {
    let mut play = Play::at_discussion();
    does(&mut play, kill(3));
    let first = last_step(&play);
    does(&mut play, tell(0, 1, "seer"));
    // Its last batch told the table.
    for to in [first, first + 1] {
        let mut play = Play {
            board: Board::open(&play.board.save().unwrap()).unwrap(),
            now: play.now,
        };
        let confirmed = true;
        does(&mut play, Action::UndoTo { to, confirmed });
        assert_eq!(play.alive(), [true; 5]);
        let table = play.show().update.view.table;
        assert!(table.seats.iter().all(|seat| seat.alive));
    }
}

#[test]
fn one_step_is_put_right_and_the_rest_is_put_back() {
    let (mut play, to) = mistaken();
    does(
        &mut play,
        Action::UndoTo {
            to,
            confirmed: true,
        },
    );
    assert_eq!(back(&play).again, 3);
    does(&mut play, tell(0, 1, "seer"));
    assert_eq!(back(&play).again, 2);
    does(&mut play, Action::PlayAgain);
    assert_eq!(play.alive(), [true, true, true, false, true]);
    // Only the wrong thing Ana was told is left to put right.
    assert_eq!(said(&play), [(Some(0), "told-role".to_owned())]);
    assert_eq!(back(&play).again, 0);
    assert_eq!(play.act(Action::PlayAgain), refused(name!("not-now")));
    // It's all in the save.
    let opened = Board::open(&play.board.save().unwrap()).unwrap();
    assert_eq!(opened.show().unwrap(), play.show());
}

#[test]
fn going_back_can_itself_be_undone() {
    let (mut play, to) = mistaken();
    let table = |play: &Play| play.show().update.view.table;
    let before = table(&play);
    let confirmed = true;
    does(&mut play, Action::UndoTo { to, confirmed });
    assert_eq!(said(&play).len(), 3);
    assert_eq!(said(&play)[0].0, None);
    does(&mut play, Action::PlayAgain);
    assert_eq!(table(&play), before);
    assert_eq!(said(&play), []);
}

#[test]
fn only_the_narrator_sees_that_anything_was_put_right() {
    let (mut play, to) = mistaken();
    let confirmed = true;
    does(&mut play, Action::UndoTo { to, confirmed });
    let why = "I showed the wrong card".to_owned();
    let action = Box::new(tell(0, 1, "seer"));
    does(&mut play, Action::Because { action, why });
    let authority = play.board.authority().unwrap();
    let seats = (0..5).map(|seat| Viewer::Seat(SeatId(seat)));
    for viewer in seats.chain([Viewer::Public]) {
        assert_eq!(authority.view(viewer).narrator, None);
        let story = authority.story(viewer);
        assert!(story.iter().all(|line| line.step.is_none()));
        let keys: Vec<_> = story.iter().map(|line| line.text.key.as_str()).collect();
        assert!(!keys.contains(&"rewound") && !keys.contains(&"edited-because"));
    }
    let shown = play.show().update;
    let words: Vec<_> = shown.texts.values().collect();
    assert_eq!(words, ["I showed the wrong card"]);
    assert_eq!(shown.lines.last().unwrap().text.key, "edited-because");
}

#[test]
fn a_reason_goes_with_a_correction_and_isnt_too_long() {
    let mut play = Play::at_discussion();
    let because = |action, why: &str| Action::Because {
        action: Box::new(action),
        why: why.to_owned(),
    };
    let long = "a".repeat(MOST_REASON + 1);
    for why in ["  ", &long] {
        assert_eq!(
            play.act(because(kill(1), why)),
            refused(name!("bad-answer"))
        );
    }
    for action in [Action::Undo, Action::Pause, because(kill(1), "Twice")] {
        assert_eq!(
            play.act(because(action, "Why")),
            refused(name!("not-allowed"))
        );
    }
    assert_eq!(play.show().update.texts.len(), 0);
    does(&mut play, because(kill(1), "They'd left"));
    // The whole correction is still one step.
    does(&mut play, Action::Undo);
    assert_eq!(play.alive(), [true; 5]);
}

#[test]
fn everyone_reads_what_was_put_right_once_the_game_is_shown() {
    let mut play = Play::at_discussion();
    does(&mut play, tell(0, 1, "villager"));
    does(&mut play, Action::Undo);
    let action = Box::new(kill(0));
    let why = "They'd left".to_owned();
    does(&mut play, Action::Because { action, why });
    for _ in 0..20 {
        if play.show().update.view.table.status == hushfire_engine::screen::view::Status::Ended {
            break;
        }
        play.everyone_answers();
        play.moves_on();
    }
    play.tap("reveal-game");
    let authority = play.board.authority().unwrap();
    let reveal = authority.view(Viewer::Public).reveal.unwrap();
    let keys: Vec<_> = reveal
        .put_right
        .iter()
        .map(|one| one.what.key.as_str())
        .collect();
    assert_eq!(keys, ["went-back", "changed-alive"]);
    assert!(reveal.put_right.iter().all(|one| one.when.is_some()));
}
