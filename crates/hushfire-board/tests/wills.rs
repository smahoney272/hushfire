//! What's found with the dead (ADR 0186): their will, one forged or lost, and a note from whoever killed them.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use std::collections::BTreeSet;

use common::{NOON, Play};
use hushfire_board::{Action, Board, Found, Page, WillShown, Wills};
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::name;
use hushfire_engine::screen::message::Outcome;
use hushfire_engine::screen::prompt::Answer;

const LODGER: u16 = 0;
const INSPECTOR: u16 = 1;
const PHYSICIAN: u16 = 2;
const WATCHMAN: u16 = 3;
const RINGLEADER: u16 = 4;
const FIREBUG: u16 = 5;
const FORGER: u16 = 6;

/// The first night in Gaslight Row, with a role each.
fn night() -> Play {
    let mut play = Play {
        board: Board::start("gaslight-row-long-fog", 7, [7; 32], NOON).unwrap(),
        now: NOON,
    };
    let dealt = [
        "lodger",
        "inspector",
        "physician",
        "watchman",
        "ringleader",
        "firebug",
        "mountebank",
    ];
    for (seat, role) in dealt.iter().enumerate() {
        let id = format!("assign-{seat}");
        let prompts = play.narrator().prompts;
        let prompt = prompts.into_iter().find(|p| p.id.0 == id).unwrap();
        let role = Name::new(*role).unwrap();
        play.answer(None, &prompt, Answer::Options(vec![role]));
    }
    play.tap("reveal");
    for seat in 0..7 {
        for prompt in play.seat(usize::from(seat)).you.prompts {
            if prompt.label.as_str() == "see-role" {
                play.answer(Some(seat), &prompt, Answer::Acknowledge);
            }
        }
    }
    // A table of seven has only one of the syndicate until the Narrator changes that.
    let forger = Action::SetRole {
        seat: SeatId(FORGER),
        role: name!("forger"),
        tell: true,
        team: None,
    };
    assert_eq!(play.act(forger), Outcome::Accepted);
    play
}

/// Has someone choose who they go to tonight.
fn goes(play: &mut Play, seat: u16, to: u16) {
    let prompts = play.seat(usize::from(seat)).you.prompts;
    let prompt = prompts.first().unwrap().clone();
    play.answer(Some(seat), &prompt, Answer::Seats(vec![SeatId(to)]));
}

fn dawn(play: &mut Play) {
    while play.phase() == "night" {
        play.moves_on();
    }
}

fn wills(play: &Play) -> Wills {
    play.board.wills().unwrap().unwrap()
}

fn seats(numbers: &[u16]) -> BTreeSet<SeatId> {
    numbers.iter().copied().map(SeatId).collect()
}

#[test]
fn everyone_alive_keeps_a_will_and_only_the_syndicate_leave_notes() {
    let mut play = night();
    let writers = wills(&play).writers;
    assert_eq!(writers[&Page::Will], seats(&[0, 1, 2, 3, 4, 5, 6]));
    assert_eq!(writers[&Page::Note], seats(&[RINGLEADER, FORGER]));
    assert_eq!(writers[&Page::Forgery], seats(&[FORGER]));
    let dies = Action::SetAlive {
        seat: SeatId(FORGER),
        alive: false,
    };
    assert_eq!(play.act(dies), Outcome::Accepted);
    let after = wills(&play);
    assert_eq!(after.writers.get(&Page::Forgery), None);
    // The Narrator marked them dead, so nobody left a note.
    let with_forger = Found {
        victim: SeatId(FORGER),
        nth: 1,
        will: WillShown::Own,
        note: None,
    };
    assert_eq!(after.found, [with_forger]);
    assert_eq!(play.act(Action::Undo), Outcome::Accepted);
    assert_eq!(wills(&play).found, []);
}

#[test]
fn a_forged_will_is_found_with_whoever_the_papers_were_planted_on_and_a_note_with_them() {
    let mut play = night();
    // Someone made the forger in the night has nothing to do until the next one.
    goes(&mut play, RINGLEADER, WATCHMAN);
    goes(&mut play, PHYSICIAN, WATCHMAN);
    dawn(&mut play);
    while play.phase() != "night" {
        play.moves_on();
    }
    goes(&mut play, FORGER, LODGER);
    goes(&mut play, RINGLEADER, LODGER);
    goes(&mut play, PHYSICIAN, WATCHMAN);
    goes(&mut play, FIREBUG, INSPECTOR);
    assert_eq!(wills(&play).found, [], "the table hasn't been told");
    dawn(&mut play);
    let found = Found {
        victim: SeatId(LODGER),
        nth: 1,
        will: WillShown::Forged(SeatId(FORGER)),
        note: Some(SeatId(RINGLEADER)),
    };
    assert_eq!(wills(&play).found, [found]);
}

#[test]
fn a_will_burns_with_its_house() {
    let mut play = night();
    goes(&mut play, FIREBUG, INSPECTOR);
    goes(&mut play, RINGLEADER, WATCHMAN);
    goes(&mut play, PHYSICIAN, WATCHMAN);
    dawn(&mut play);
    while play.phase() != "night" {
        play.moves_on();
    }
    goes(&mut play, FIREBUG, FIREBUG);
    goes(&mut play, RINGLEADER, WATCHMAN);
    goes(&mut play, PHYSICIAN, WATCHMAN);
    dawn(&mut play);
    let found = Found {
        victim: SeatId(INSPECTOR),
        nth: 1,
        will: WillShown::Lost,
        note: None,
    };
    assert_eq!(wills(&play).found, [found]);
}

#[test]
fn a_game_without_wills_has_none() {
    let play = Play::start();
    assert_eq!(play.board.wills().unwrap(), None);
}
