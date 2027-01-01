//! Random games on the board, with everything the Narrator can do at any moment: answers for
//! anyone, corrections, going back and timers. An error here would stop an online room.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use hushfire_board::{Action, Board, BoardError};
use hushfire_engine::id::{DeadlineId, Name, SeatId};
use hushfire_engine::name;
use hushfire_engine::screen::check;
use hushfire_engine::screen::message::{Outcome, PromptAnswer};
use hushfire_engine::screen::prompt::{Answer, Prompt, Standing};
use hushfire_engine::screen::view::Status;
use hushfire_engine::visibility::Viewer;
use proptest::prelude::*;

const NOON: u32 = 1_800_000_000;
const SEATS: u16 = 6;
const ROLES: [&str; 5] = ["werewolf", "seer", "protector", "hunter", "villager"];

/// Something to try next.
#[derive(Debug, Clone)]
enum Step {
    /// One of the answers open to anyone, counted round.
    Answer(usize),
    /// Answers for whoever the game is waiting on, and moves it on.
    MoveOn,
    Do(Action),
}

fn seat() -> impl Strategy<Value = SeatId> {
    (0..SEATS).prop_map(SeatId)
}

/// A seat that may have joined, left or never been.
fn any_seat() -> impl Strategy<Value = SeatId> {
    (0..SEATS + 3).prop_map(SeatId)
}

fn role() -> impl Strategy<Value = Name> {
    prop::sample::select(&ROLES[..]).prop_map(|r| Name::new(r).unwrap())
}

fn steps() -> impl Strategy<Value = Vec<(Step, u32)>> {
    let step = prop_oneof![
        4 => any::<usize>().prop_map(Step::Answer),
        8 => Just(Step::MoveOn),
        1 => Just(Step::Do(Action::Undo)),
        1 => (seat(), any::<bool>())
            .prop_map(|(seat, alive)| Step::Do(Action::SetAlive { seat, alive })),
        1 => (seat(), role(), any::<bool>())
            .prop_map(|(seat, role, tell)| Step::Do(Action::SetRole { seat, role, tell, team: None })),
        1 => (seat(), seat(), role())
            .prop_map(|(seat, about, role)| Step::Do(Action::TellRole { seat, about, role })),
        1 => prop::option::of(any_seat()).prop_map(|after| Step::Do(Action::Join { after })),
        1 => any_seat().prop_map(|seat| Step::Do(Action::Leave { seat })),
        1 => (any_seat(), prop::option::of(any_seat()))
            .prop_map(|(seat, after)| Step::Do(Action::Move { seat, after })),
        1 => prop::sample::select(vec![name!("day-timer"), name!("nonsense")])
            .prop_map(|id| Step::Do(Action::TimeUp { deadline: DeadlineId(id) })),
    ];
    prop::collection::vec((step, 0_u32..400), 1..60)
}

/// The Narrator's buttons that move a game on, whichever phase it's in. Dealing comes first, for a
/// deal with gaps.
const ONWARDS: [&str; 8] = [
    "reveal",
    "redeal",
    "begin-waking",
    "close-slot",
    "end-night",
    "close-vote",
    "end-voting",
    "advance",
];

/// Answers for every player the game is waiting on, then moves it on.
fn move_on(board: &mut Board, now: u32) -> Result<Outcome, BoardError> {
    let seats = board.authority()?.state().seats.clone();
    for seat in seats {
        let you = board.authority()?.view(Viewer::Seat(seat)).you.unwrap();
        let waiting = |p: &&Prompt| p.standing == Standing::Asked && p.current.is_none();
        if let Some(prompt) = you.prompts.iter().find(waiting) {
            let answer = PromptAnswer {
                prompt: prompt.id.clone(),
                for_seat: Some(seat),
                answer: check::answers(prompt).swap_remove(0),
            };
            let outcome = board.answer(Viewer::Truth, &answer, now)?;
            assert_eq!(outcome, Outcome::Accepted, "for {seat}: {answer:?}");
        }
    }
    let prompts = board
        .authority()?
        .view(Viewer::Truth)
        .narrator
        .unwrap()
        .prompts;
    let button = |label: &&str| prompts.iter().find(|p| p.label.as_str() == *label);
    let Some(button) = ONWARDS.iter().find_map(button) else {
        return Ok(Outcome::Accepted);
    };
    let answer = PromptAnswer {
        prompt: button.id.clone(),
        for_seat: None,
        answer: Answer::Acknowledge,
    };
    board.answer(Viewer::Truth, &answer, now)
}

fn take(board: &mut Board, step: Step, now: u32) -> Result<Outcome, BoardError> {
    let pick = match step {
        Step::Do(action) => return board.act(action, now),
        Step::MoveOn => return move_on(board, now),
        Step::Answer(pick) => pick,
    };
    let open = check::open_answers(&board.authority()?);
    let Some((by, answer)) = pick.checked_rem(open.len()).and_then(|at| open.get(at)) else {
        return Ok(Outcome::Accepted);
    };
    let outcome = board.answer(*by, answer, now)?;
    assert_eq!(outcome, Outcome::Accepted, "{by:?} was offered {answer:?}");
    Ok(outcome)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// Whatever the Narrator does and whenever, the board carries on, every answer it offers is
    /// taken, every screen keeps the rules on who sees what, and a saved game opens as it was.
    #[test]
    fn corrections_never_break_a_game(seed in any::<[u8; 32]>(), steps in steps()) {
        let mut board = Board::start("werewolf", SEATS, seed, NOON).unwrap();
        let mut now = NOON;
        for (step, later) in steps {
            now += later;
            let before = board.save().unwrap();
            let outcome = take(&mut board, step.clone(), now);
            prop_assert!(outcome.is_ok(), "{step:?}: {outcome:?}");
            if outcome.unwrap() != Outcome::Accepted {
                prop_assert_eq!(board.save().unwrap(), before, "{:?} was refused", step);
            }

            let authority = board.authority().unwrap();
            prop_assert_eq!(check::problems(&authority), Vec::<String>::new(), "{:?}", step);
            // Someone can always do something until the game ends.
            if authority.view(Viewer::Public).table.status == Status::Playing {
                let open = check::open_answers(&authority);
                prop_assert!(!open.is_empty(), "stuck after {step:?}");
            }
        }
        let opened = Board::open(&board.save().unwrap()).unwrap();
        prop_assert_eq!(opened.show().unwrap(), board.show().unwrap());
    }

    /// The game as it stood a while ago is the one everyone had then, and holds nothing newer.
    #[test]
    fn a_game_seen_late_is_the_one_there_was(seed in any::<[u8; 32]>(), steps in steps(), late in 0_u32..2_000) {
        let mut board = Board::start("werewolf", SEATS, seed, NOON).unwrap();
        let seen = |board: &Board| {
            let authority = board.authority().unwrap();
            let viewers = check::viewers(&authority).into_iter();
            viewers.map(|v| (v, authority.view(v), authority.story(v))).collect::<Vec<_>>()
        };
        let mut now = NOON;
        let mut then = vec![(NOON, seen(&board), board.timers())];
        for (step, later) in steps {
            now += later;
            take(&mut board, step, now).unwrap();
            then.push((now, seen(&board), board.timers()));
        }
        let until = now.saturating_sub(late);
        let batches = board.saved().batches_by(until);
        let behind = board.after(batches).unwrap();
        let was = then.iter().rfind(|(at, ..)| *at <= until);
        prop_assert_eq!(behind.is_some(), was.is_some());
        if let (Some(behind), Some((_, view, timers))) = (behind, was) {
            prop_assert_eq!(&seen(&behind), view);
            prop_assert_eq!(&behind.timers(), timers);
            prop_assert!(behind.saved().batches().all(|(_, at)| at <= until));
            prop_assert!(behind.saved().texts().all(|(_, kept)| kept.at <= until));
        }
        // What's next is later than that.
        prop_assert!(board.saved().next_at(batches).is_none_or(|at| at > until));
    }

    /// A correction the table isn't told about changes nothing for anyone but the player it tells,
    /// if it tells one. Neither does going back over it.
    #[test]
    fn a_secret_correction_shows_only_to_whom_it_tells(
        seed in any::<[u8; 32]>(),
        steps in steps(),
        (seat, about) in (seat(), seat()),
        role in role(),
        kind in 0..3,
    ) {
        let mut board = Board::start("werewolf", SEATS, seed, NOON).unwrap();
        for (step, _) in steps {
            take(&mut board, step, NOON).unwrap();
        }
        let (secret, told) = match kind {
            0 => (Action::SetRole { seat, role, tell: false, team: None }, None),
            1 => (Action::SetRole { seat, role, tell: true, team: None }, Some(seat)),
            _ => (Action::TellRole { seat, about, role }, Some(seat)),
        };
        let seen = |board: &Board| {
            let authority = board.authority().unwrap();
            let viewers = check::viewers(&authority).into_iter();
            let others = viewers.filter(|v| *v != Viewer::Truth && *v != told.map_or(Viewer::Truth, Viewer::Seat));
            others.map(|v| (v, authority.view(v), authority.story(v))).collect::<Vec<_>>()
        };
        let before = seen(&board);
        let outcome = board.act(secret, NOON).unwrap();
        prop_assert_eq!(&seen(&board), &before);
        if outcome == Outcome::Accepted {
            prop_assert_eq!(board.act(Action::Undo, NOON).unwrap(), Outcome::Accepted);
            prop_assert_eq!(&seen(&board), &before);
        }
    }
}
