//! Extra time for a player who needs it ([ADR 0076](../../../docs/adr/0076-extra-time-for-a-player.md)).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use common::{NOON, Play};
use hushfire_board::{Action, Board};
use hushfire_engine::deadline::DeadlineChange;
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{PhaseId, SeatId};
use hushfire_engine::name;
use hushfire_engine::projection::Projection;
use hushfire_engine::screen::message::Outcome;
use hushfire_engine::timing::{TimeUp, Timing};
use hushfire_engine::visibility::Viewer;
use hushfire_schema::narrator::RunBy;

const CAI: SeatId = SeatId(2);

fn start(by: RunBy) -> Board {
    Board::start_played("werewolf", 7, [3; 32], NOON, by.into()).unwrap()
}

fn give(board: &mut Board, seat: SeatId, percent: u16) -> Outcome {
    let action = Action::ExtraTime { seat, percent };
    board.act(action, NOON).unwrap()
}

fn phase(board: &Board) -> String {
    let authority = board.authority().unwrap();
    authority.state().phase.current().unwrap().to_string()
}

/// Lets every timer run out until `phase`, and says how long each one was.
fn until(board: &mut Board, wanted: &str) -> Vec<(String, u32)> {
    let mut seen = Vec::new();
    while phase(board) != wanted {
        let timer = board.timers()[0].clone();
        seen.push((phase(board), timer.left));
        let deadline = timer.id;
        let outcome = board.act(Action::TimeUp { deadline }, NOON).unwrap();
        assert_eq!(outcome, Outcome::Accepted);
    }
    seen
}

fn events(board: &Board, viewer: Viewer) -> Vec<PlayerEvent> {
    match board.authority().unwrap().project(viewer) {
        Projection::Seat(view) => view.events,
        Projection::Public(view) => view.events,
        Projection::Truth(_) => panic!("{viewer:?} sees the truth"),
    }
}

#[test]
fn every_wait_for_answers_is_longer_and_the_day_isnt() {
    let mut board = start(RunBy::Rules);
    assert_eq!(give(&mut board, CAI, 50), Outcome::Accepted);
    assert_eq!(give(&mut board, SeatId(4), 100), Outcome::Accepted);
    let mut waits = until(&mut board, "discussion");
    assert_eq!(waits.remove(0).0, "setup", "that timer had started");
    let nights = [("night".to_owned(), 60)];
    assert_eq!(waits, nights, "twice 30, for the one step they share");
    assert_eq!(board.timers()[0].left, 300);
    until(&mut board, "voting");
    assert_eq!(board.timers()[0].left, 180);
}

#[test]
fn only_the_player_and_the_narrator_know_who_has_it() {
    let mut board = start(RunBy::Narrator);
    give(&mut board, CAI, 100);
    let told = PlayerEvent::ExtraTimeSet { percent: 100 };
    assert!(events(&board, Viewer::Seat(CAI)).contains(&told));
    for viewer in [Viewer::Seat(SeatId(0)), Viewer::Public] {
        assert!(!events(&board, viewer).contains(&told), "{viewer:?}");
        let authority = board.authority().unwrap();
        let shown = format!("{:?}{:?}", authority.view(viewer), authority.story(viewer));
        assert!(!shown.contains("extra"), "{viewer:?}: {shown}");
    }
    let seats = board.show().unwrap().update.view.narrator.unwrap().seats;
    let extra: Vec<u16> = seats.iter().map(|seat| seat.extra_time).collect();
    assert_eq!(extra, [0, 0, 100, 0, 0, 0, 0]);
}

#[test]
fn taking_it_back_puts_the_timers_back() {
    let mut board = start(RunBy::Rules);
    give(&mut board, CAI, 100);
    give(&mut board, CAI, 0);
    until(&mut board, "night");
    assert_eq!(board.timers()[0].left, 30);
}

#[test]
fn it_counts_on_top_of_a_changed_timer_and_leaves_no_limit_alone() {
    let voting = PhaseId(name!("voting"));
    for (seconds, expected) in [(Some(41), vec![62]), (None, vec![])] {
        let mut play = Play::at_discussion();
        give(&mut play.board, CAI, 50);
        let timing = Timing {
            seconds,
            then: TimeUp::GoOn,
        };
        let timers = [(voting.clone(), timing)].into();
        assert_eq!(play.act(Action::SetTimers { timers }), Outcome::Accepted);
        play.tap("advance");
        assert_eq!(play.phase(), "voting");
        let left: Vec<u32> = play.board.timers().iter().map(|t| t.left).collect();
        assert_eq!(left, expected);
    }
}

#[test]
fn reading_a_role_can_take_longer() {
    let mut play = Play::start();
    let timing = Timing {
        seconds: Some(40),
        then: TimeUp::GoOn,
    };
    let timers = [(PhaseId(name!("setup")), timing)].into();
    assert_eq!(play.act(Action::SetTimers { timers }), Outcome::Accepted);
    give(&mut play.board, CAI, 200);
    play.play_to_discussion();
    let set = events(&play.board, Viewer::Public)
        .into_iter()
        .find_map(|event| match event {
            PlayerEvent::Deadline {
                change: DeadlineChange::Set { seconds },
                ..
            } => Some(seconds),
            _ => None,
        });
    assert_eq!(set, Some(120));
}

#[test]
fn more_than_ten_times_as_long_and_seats_that_arent_there_are_refused() {
    let mut board = start(RunBy::Narrator);
    assert_eq!(give(&mut board, CAI, 900), Outcome::Accepted);
    for (seat, percent, reason) in [
        (CAI, 901, name!("bad-timer")),
        (SeatId(7), 50, name!("bad-seat")),
    ] {
        assert_eq!(give(&mut board, seat, percent), Outcome::Refused { reason });
    }
}
