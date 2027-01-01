//! Changing phase timers during a game ([ADR 0073](../../../docs/adr/0073-changing-timers.md)).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use common::{NOON, Play};
use hushfire_board::{Action, Board};
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{PhaseId, SeatId};
use hushfire_engine::name;
use hushfire_engine::projection::Projection;
use hushfire_engine::screen::message::Outcome;
use hushfire_engine::timing::{Layer, PhaseTiming, TimeUp, Timing};
use hushfire_engine::visibility::Viewer;
use hushfire_schema::narrator::RunBy;

const DISCUSSION: PhaseId = PhaseId(name!("discussion"));
const VOTING: PhaseId = PhaseId(name!("voting"));

fn start(by: RunBy) -> Board {
    Board::start_played("werewolf", 7, [3; 32], NOON, by.into()).unwrap()
}

fn act(board: &mut Board, action: Action) -> Outcome {
    board.act(action, NOON).unwrap()
}

fn set(board: &mut Board, phase: PhaseId, seconds: Option<u32>, then: TimeUp) -> Outcome {
    let timers = [(phase, Timing { seconds, then })].into();
    act(board, Action::SetTimers { timers })
}

fn phase(board: &Board) -> PhaseId {
    let authority = board.authority().unwrap();
    authority.state().phase.current().unwrap().clone()
}

fn timing(board: &Board, phase: &PhaseId) -> PhaseTiming {
    let view = board.show().unwrap().update.view;
    let all = view.narrator.unwrap().timers;
    all.into_iter().find(|t| t.phase == *phase).unwrap()
}

fn lengths(board: &Board) -> Vec<u32> {
    board.timers().iter().map(|t| t.left).collect()
}

fn refused(reason: hushfire_engine::id::Name) -> Outcome {
    Outcome::Refused { reason }
}

#[test]
fn a_changed_limit_counts_from_the_next_time_the_timer_is_set() {
    let mut board = Play::at_discussion().board;
    let before = lengths(&board);
    assert_eq!(
        set(&mut board, DISCUSSION, Some(77), TimeUp::GoOn),
        Outcome::Accepted
    );
    assert_eq!(lengths(&board), before, "the running timer stays as it is");
    let mut play = Play { board, now: NOON };
    play.tap("restart");
    assert_eq!(lengths(&play.board), [77]);
}

#[test]
fn limits_outside_the_packs_and_phases_it_doesnt_list_are_refused() {
    let mut board = start(RunBy::Narrator);
    for (phase, seconds) in [
        (DISCUSSION, 29),
        (DISCUSSION, 3601),
        (PhaseId(name!("daybreak")), 60),
        (PhaseId(name!("nonesuch")), 60),
    ] {
        assert_eq!(
            set(&mut board, phase, Some(seconds), TimeUp::GoOn),
            refused(name!("bad-timer"))
        );
    }
}

#[test]
fn several_change_together_or_not_at_all() {
    let mut board = start(RunBy::Narrator);
    let good = Timing {
        seconds: Some(60),
        then: TimeUp::GoOn,
    };
    let bad = Timing {
        seconds: Some(1),
        ..good
    };
    let before = timing(&board, &DISCUSSION);
    let timers = [(DISCUSSION, good), (VOTING, bad)].into();
    assert_eq!(
        act(&mut board, Action::SetTimers { timers }),
        refused(name!("bad-timer"))
    );
    assert_eq!(timing(&board, &DISCUSSION), before);
}

#[test]
fn time_can_run_out_and_wait_for_the_narrator() {
    let mut play = Play::start();
    assert_eq!(
        set(&mut play.board, DISCUSSION, Some(60), TimeUp::Wait),
        Outcome::Accepted
    );
    play.play_to_discussion();
    let mut board = play.board;
    assert_eq!(lengths(&board), [60]);
    let deadline = board.timers()[0].id.clone();
    let again = Action::TimeUp { deadline };
    assert_eq!(act(&mut board, again), Outcome::Accepted);
    assert_eq!(phase(&board), DISCUSSION);
    assert_eq!(lengths(&board), [0; 0]);
    let story = board.show().unwrap().update.lines;
    let told = |id: &str| story.iter().any(|line| format!("{line:?}").contains(id));
    assert!(told("deadline-ran-out"));
}

#[test]
fn a_timer_can_be_turned_off() {
    let mut play = Play::start();
    assert_eq!(
        set(&mut play.board, DISCUSSION, None, TimeUp::Wait),
        Outcome::Accepted
    );
    play.play_to_discussion();
    assert_eq!(lengths(&play.board), [0; 0]);
}

#[test]
fn a_host_cant_change_timers() {
    let mut board = start(RunBy::Rules);
    assert_eq!(
        set(&mut board, DISCUSSION, Some(60), TimeUp::GoOn),
        refused(name!("not-allowed"))
    );
}

#[test]
fn the_narrator_sees_where_each_limit_comes_from() {
    let mut board = start(RunBy::Narrator);
    assert_eq!(timing(&board, &DISCUSSION).from, Layer::Pack);
    set(&mut board, DISCUSSION, Some(60), TimeUp::GoOn);
    let now = timing(&board, &DISCUSSION);
    assert_eq!((now.from, now.timing.seconds), (Layer::Game, Some(60)));
}

#[test]
fn setting_what_is_so_already_says_nothing() {
    let mut board = start(RunBy::Narrator);
    let now = timing(&board, &DISCUSSION).timing;
    set(&mut board, DISCUSSION, now.seconds, now.then);
    assert_eq!(timing(&board, &DISCUSSION).from, Layer::Pack);
}

#[test]
fn everyone_sees_a_change_and_only_the_narrator_sees_the_settings() {
    let mut board = start(RunBy::Narrator);
    set(&mut board, VOTING, Some(45), TimeUp::GoOn);
    let changed = PlayerEvent::TimingSet {
        phase: VOTING,
        timing: Timing {
            seconds: Some(45),
            then: TimeUp::GoOn,
        },
    };
    let authority = board.authority().unwrap();
    for viewer in [
        Viewer::Seat(SeatId(0)),
        Viewer::Seat(SeatId(6)),
        Viewer::Public,
    ] {
        let events = match authority.project(viewer) {
            Projection::Seat(view) => view.events,
            Projection::Public(view) => view.events,
            Projection::Truth(_) => panic!("{viewer:?} sees the truth"),
        };
        assert!(events.contains(&changed), "{viewer:?}");
        assert_eq!(authority.view(viewer).narrator, None, "{viewer:?}");
    }
}

#[test]
fn a_change_is_still_there_when_the_game_is_opened_again() {
    let mut board = start(RunBy::Narrator);
    set(&mut board, VOTING, Some(45), TimeUp::GoOn);
    let opened = Board::open(&board.save().unwrap()).unwrap();
    assert_eq!(opened.show().unwrap(), board.show().unwrap());
    assert_eq!(timing(&opened, &VOTING).timing.seconds, Some(45));
}
