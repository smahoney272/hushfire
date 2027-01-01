//! Folk Werewolf run by the rules, with nobody at the table who sees more than a player
//! ([ADR 0070](../../../docs/adr/0070-games-without-a-narrator.md)).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use common::NOON;
use hushfire_board::{Action, Board, BoardError};
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{DeadlineId, SeatId};
use hushfire_engine::name;
use hushfire_engine::projection::Projection;
use hushfire_engine::screen::check;
use hushfire_engine::screen::message::{Outcome, PromptAnswer};
use hushfire_engine::screen::prompt::{Answer, PromptId};
use hushfire_engine::state::PhaseStatus;
use hushfire_engine::visibility::Viewer;
use hushfire_schema::narrator::RunBy;
use proptest::prelude::*;

fn start(seats: u16, seed: u8) -> Board {
    Board::start_played("werewolf", seats, [seed; 32], NOON, RunBy::Rules.into()).unwrap()
}

fn act(board: &mut Board, action: Action) -> Outcome {
    board.act(action, NOON).unwrap()
}

fn phase(board: &Board) -> Option<String> {
    let authority = board.authority().unwrap();
    authority.state().phase.current().map(ToString::to_string)
}

fn ended(board: &Board) -> bool {
    board.authority().unwrap().state().phase == PhaseStatus::Ended
}

/// The timer that's running. There's always one, or nothing would move the game on.
fn running(board: &Board) -> DeadlineId {
    let timers = board.timers();
    assert_eq!(timers.len(), 1, "in {:?}: {timers:?}", phase(board));
    timers[0].id.clone()
}

fn time_up(board: &mut Board) {
    let deadline = running(board);
    assert_eq!(act(board, Action::TimeUp { deadline }), Outcome::Accepted);
}

fn events(board: &Board, viewer: Viewer) -> Vec<PlayerEvent> {
    match board.authority().unwrap().project(viewer) {
        Projection::Seat(view) => view.events,
        Projection::Public(view) => view.events,
        Projection::Truth(_) => panic!("nobody sees the truth"),
    }
}

/// Plays a game with only players and timers, checking as it goes that a timer is always running
/// and every screen holds. Returns whether it ended.
fn play_out(mut board: Board, picks: Vec<(usize, u8)>) -> Result<bool, TestCaseError> {
    for (pick, luck) in picks {
        // How it went is shown the moment it's over, and never before.
        let shown = board.authority().unwrap().view(Viewer::Public).reveal;
        prop_assert_eq!(shown.is_some(), ended(&board));
        if ended(&board) {
            break;
        }
        running(&board);
        let open = {
            let authority = board.authority().unwrap();
            prop_assert_eq!(check::problems(&authority), Vec::<String>::new());
            let mut open = check::open_answers(&authority);
            open.retain(|(by, _)| *by != Viewer::Truth);
            open
        };
        // One time in five they let the timer run out.
        match pick.checked_rem(open.len()).filter(|_| luck > 50) {
            Some(at) => {
                let (by, answer) = &open[at];
                prop_assert_eq!(board.answer(*by, answer, NOON).unwrap(), Outcome::Accepted);
            }
            None => time_up(&mut board),
        }
    }
    Ok(ended(&board))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Whatever players do, or don't do, there's always a timer to move the game on, and a game
    /// where they mostly play comes to its end.
    #[test]
    fn a_game_reaches_its_end_with_only_players_and_timers(
        seed in any::<u8>(),
        seats in 5_u16..10,
        picks in prop::collection::vec(any::<(usize, u8)>(), 600),
    ) {
        prop_assert!(play_out(start(seats, seed), picks)?);
    }
}

proptest! {
    // Its day is one long phase with many answers open, so each game is slow to check.
    #![proptest_config(ProptestConfig::with_cases(8))]

    /// The same in Folk Mafia, where a vote can change until the day's timer runs out.
    #[test]
    fn folk_mafia_holds_with_only_players_and_timers(
        seed in any::<u8>(),
        seats in 7_u16..10,
        big in any::<bool>(),
        picks in prop::collection::vec(any::<(usize, u8)>(), 80),
    ) {
        let game = if big { "mafia-big-city" } else { "mafia-small-town" };
        let board = Board::start_played(game, seats, [seed; 32], NOON, RunBy::Rules.into()).unwrap();
        play_out(board, picks)?;
    }
}

#[test]
fn a_game_where_nobody_does_anything_still_goes_round() {
    let mut board = start(7, 3);
    let mut seen = Vec::new();
    for _ in 0..8 {
        seen.push(phase(&board).unwrap());
        time_up(&mut board);
    }
    seen.dedup();
    assert_eq!(
        seen,
        [
            "setup",
            "night",
            "discussion",
            "voting",
            "night",
            "discussion",
            "voting",
            "night"
        ]
    );
}

#[test]
fn a_host_pauses_gives_more_time_and_takes_out_a_player_in_front_of_everyone() {
    let mut board = start(6, 1);
    while phase(&board).as_deref() != Some("discussion") {
        time_up(&mut board);
    }
    let before = board_timer(&board);
    assert_eq!(act(&mut board, Action::MoreTime), Outcome::Accepted);
    assert_eq!(board_timer(&board), before + 60);
    assert_eq!(act(&mut board, Action::Pause), Outcome::Accepted);
    assert!(board.timers().iter().all(|t| t.ends_at.is_none()));
    assert_eq!(act(&mut board, Action::Resume), Outcome::Accepted);
    let gone = SeatId(2);
    assert_eq!(
        act(&mut board, Action::Leave { seat: gone }),
        Outcome::Accepted
    );
    for viewer in [Viewer::Public, Viewer::Seat(SeatId(0))] {
        let events = events(&board, viewer);
        assert!(events.contains(&PlayerEvent::SeatLeft { seat: gone }));
    }
}

/// What the host can do now, by label, as everyone is told.
fn hosts(board: &Board) -> Vec<String> {
    let view = board.authority().unwrap().view(Viewer::Public);
    let prompts = view.host.unwrap().prompts;
    prompts.iter().map(|p| p.label.to_string()).collect()
}

#[test]
fn a_host_closes_the_vote_without_being_shown_anything_hidden() {
    let mut board = start(6, 1);
    assert_eq!(hosts(&board), Vec::<String>::new());
    while phase(&board).as_deref() != Some("voting") {
        time_up(&mut board);
    }
    assert_eq!(hosts(&board), ["close-vote"]);
    let authority = board.authority().unwrap();
    let public = authority.view(Viewer::Public);
    let theirs = authority.view(Viewer::Seat(SeatId(0)));
    assert_eq!(theirs.host, public.host);
    drop(authority);
    let given = |for_seat| PromptAnswer {
        prompt: public.host.as_ref().unwrap().prompts[0].id.clone(),
        for_seat,
        answer: Answer::Acknowledge,
    };
    let refused = |reason| Outcome::Refused { reason };
    let seat = Viewer::Seat(SeatId(0));
    let as_player = board.answer(seat, &given(None), NOON).unwrap();
    assert_eq!(as_player, refused(name!("prompt-closed")));
    let for_player = act(&mut board, Action::Answer(given(Some(SeatId(0)))));
    assert_eq!(for_player, refused(name!("not-allowed")));
    let closed = act(&mut board, Action::Answer(given(None)));
    assert_eq!(closed, Outcome::Accepted);
    assert_ne!(phase(&board).as_deref(), Some("voting"));
    assert_eq!(hosts(&board), Vec::<String>::new());
    // Tapping twice does it once.
    let again = act(&mut board, Action::Answer(given(None)));
    assert_eq!(again, refused(name!("prompt-closed")));
}

#[test]
fn a_game_with_a_narrator_has_no_host() {
    let board = Board::start_played("werewolf", 6, [1; 32], NOON, RunBy::Narrator.into()).unwrap();
    let authority = board.authority().unwrap();
    for viewer in [Viewer::Public, Viewer::Truth, Viewer::Seat(SeatId(0))] {
        assert_eq!(authority.view(viewer).host, None);
    }
}

/// The length of the day's timer.
fn board_timer(board: &Board) -> u32 {
    let authority = board.authority().unwrap();
    let deadlines = &authority.state().deadlines;
    deadlines.values().next().unwrap().seconds
}

#[test]
fn nobody_can_do_what_only_a_narrator_could() {
    let mut board = start(5, 2);
    let seat = SeatId(0);
    let refused = [
        Action::Undo,
        Action::SetAlive { seat, alive: false },
        Action::SetRole {
            seat,
            role: name!("seer"),
            tell: false,
            team: None,
        },
        Action::TellRole {
            seat,
            about: SeatId(1),
            role: name!("seer"),
        },
        Action::Join { after: None },
        Action::Move { seat, after: None },
        Action::Answer(PromptAnswer {
            prompt: PromptId("see-role".to_owned()),
            for_seat: Some(seat),
            answer: Answer::Acknowledge,
        }),
    ];
    let before = board.saved().batches().count();
    for action in refused {
        let shown = format!("{action:?}");
        let outcome = act(&mut board, action);
        assert_eq!(
            outcome,
            Outcome::Refused {
                reason: name!("not-allowed")
            },
            "{shown}"
        );
    }
    assert_eq!(board.saved().batches().count(), before);
}

#[test]
fn nobody_has_a_private_line_to_a_narrator_who_isnt_there() {
    let board = start(5, 2);
    let channels = board.channels().unwrap();
    let ids: Vec<&str> = channels.iter().map(|c| c.id.as_str()).collect();
    assert!(ids.contains(&"square"), "{ids:?}");
    assert!(channels.iter().all(|c| !c.private), "{ids:?}");
}

#[test]
fn a_game_opens_again_run_as_it_was() {
    let board = start(5, 2);
    let saved = board.save().unwrap();
    assert_eq!(Board::open(&saved).unwrap().run_by(), RunBy::Rules);

    // Games saved before there was a choice had a Narrator.
    let board = Board::start("werewolf", 5, [2; 32], NOON).unwrap();
    let mut old: serde_json::Value = serde_json::from_str(&board.save().unwrap()).unwrap();
    assert!(old.as_object_mut().unwrap().remove("run_by").is_some());
    let opened = Board::open(&old.to_string()).unwrap();
    assert_eq!(opened.run_by(), RunBy::Narrator);
}

#[test]
fn a_setup_that_needs_a_narrator_isnt_started_without_one() {
    let started = Board::start_played("werewolf-wise-woman", 6, [0; 32], NOON, RunBy::Rules.into());
    assert!(matches!(started, Err(BoardError::Build(_))), "{started:?}");
}
