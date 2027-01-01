//! The toy game played end to end: replay, re-run, rewinds and who sees what.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use hushfire_engine::engine::{Authority, Rejection, replay, rerun};
use hushfire_engine::event::Event;
use hushfire_engine::id::{AuthorityEpoch, BatchIndex, EngineVersion, SeatId};
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::log::GameLog;
use hushfire_engine::name;
use hushfire_engine::projection::Projection;
use hushfire_engine::rng::Seed;
use hushfire_engine::state::PhaseStatus;
use hushfire_engine::toy;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;

const SEATS: u16 = 4;

fn holder(authority: &Authority<'_>) -> SeatId {
    let state = authority.state();
    *state
        .seats
        .iter()
        .find(|s| {
            state.truth.get(Subject::Seat(**s), &toy::HOLDS_TOKEN) == Some(&Value::Bool(true))
        })
        .unwrap()
}

/// A seat other than `not`.
fn other(not: SeatId, skip: u16) -> SeatId {
    (0..SEATS)
        .map(SeatId)
        .filter(|s| *s != not)
        .nth(usize::from(skip))
        .unwrap()
}

#[test]
fn a_whole_game_replays_and_reruns() {
    let game = toy::game(SEATS).unwrap();
    let seed = Seed::from_u64(2026);
    let mut authority = Authority::new(&game, seed.clone(), AuthorityEpoch(0), None);
    authority.submit(Input::Start).unwrap();
    let holder = holder(&authority);
    let (a, b) = (other(holder, 0), other(holder, 1));

    authority.submit(toy::accuse(a, b)).unwrap();
    authority
        .submit(Input::Advance {
            by: Actor::Facilitator,
        })
        .unwrap();
    assert_eq!(
        authority.submit(toy::accuse(a, holder)),
        Err(Rejection::ModuleNotRunning(toy::SEARCH_MODULE)),
        "nobody can accuse during the pause"
    );
    authority
        .submit(Input::Advance { by: Actor::Host })
        .unwrap();
    authority.submit(toy::accuse(b, holder)).unwrap();
    assert_eq!(authority.state().phase, PhaseStatus::Ended);
    assert!(authority.seed_after_end().is_some());

    let log = authority.log();
    assert_eq!(&replay(log).unwrap(), authority.state());
    let report = rerun(&game, log, &seed).unwrap();
    assert_eq!(report.checked, log.batches().len());

    // The log survives storage.
    let json = serde_json::to_string(log).unwrap();
    let loaded: GameLog = serde_json::from_str(&json).unwrap();
    assert_eq!(&replay(&loaded).unwrap(), authority.state());
}

#[test]
fn rejected_inputs_are_not_logged() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = Authority::new(&game, Seed::from_u64(1), AuthorityEpoch(0), None);
    assert_eq!(
        authority.submit(toy::accuse(SeatId(0), SeatId(1))),
        Err(Rejection::NotStarted)
    );
    authority.submit(Input::Start).unwrap();
    let before = authority.log().batches().len();
    for input in [
        Input::Start,
        toy::accuse(SeatId(0), SeatId(0)),
        toy::accuse(SeatId(0), SeatId(9)),
        toy::accuse(SeatId(9), SeatId(0)),
        Input::Advance {
            by: Actor::Seat(SeatId(0)),
        },
        Input::TimerFired {
            deadline: hushfire_engine::id::DeadlineId(name!("other-timer")),
        },
    ] {
        assert!(
            authority.submit(input.clone()).is_err(),
            "{input:?} was accepted"
        );
    }
    assert_eq!(authority.log().batches().len(), before);
}

#[test]
fn the_seed_is_withheld_until_the_end() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = Authority::new(&game, Seed::from_u64(1), AuthorityEpoch(0), None);
    authority.submit(Input::Start).unwrap();
    assert!(authority.seed_after_end().is_none());
    authority
        .submit(Input::TimerFired {
            deadline: toy::SEARCH_TIMER,
        })
        .unwrap();
    assert_eq!(authority.seed_after_end(), Some(&Seed::from_u64(1)));
}

#[test]
fn only_the_narrator_or_a_policy_can_rewind_and_the_log_says_who() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = Authority::new(&game, Seed::from_u64(5), AuthorityEpoch(0), None);
    authority.submit(Input::Start).unwrap();
    let rewind = |by| Input::Rewind {
        by,
        to: BatchIndex(0),
    };
    for by in [Actor::Seat(SeatId(0)), Actor::Host] {
        assert_eq!(
            authority.submit(rewind(by)).unwrap_err(),
            Rejection::NotAllowed
        );
    }
    assert_eq!(authority.log().batches().len(), 1);
    let input = rewind(Actor::Policy(name!("moderator")));
    assert_eq!(authority.submit(input.clone()).unwrap().input, input);
}

#[test]
fn a_rewind_keeps_the_old_steps_and_replays_without_them() {
    let game = toy::game(SEATS).unwrap();
    let seed = Seed::from_u64(77);
    let mut authority = Authority::new(&game, seed.clone(), AuthorityEpoch(0), None);
    authority.submit(Input::Start).unwrap();
    let holder = holder(&authority);
    let (a, b) = (other(holder, 0), other(holder, 1));
    authority.submit(toy::accuse(a, holder)).unwrap();
    assert_eq!(authority.state().phase, PhaseStatus::Ended);

    // The accusation was entered for the wrong seat. Rewind it and enter the right one.
    authority
        .submit(Input::Rewind {
            by: Actor::Facilitator,
            to: BatchIndex(1),
        })
        .unwrap();
    assert_eq!(
        authority.state().phase.current().unwrap().as_str(),
        "search"
    );
    authority.submit(toy::accuse(a, b)).unwrap();

    let log = authority.log();
    assert_eq!(log.batches().len(), 4, "nothing is deleted");
    assert_eq!(
        log.replaced().into_iter().collect::<Vec<_>>(),
        vec![BatchIndex(1)]
    );
    assert_eq!(&replay(log).unwrap(), authority.state());
    rerun(&game, log, &seed).unwrap();

    // Players see the game as it now stands, and aren't told about the correction.
    let Projection::Seat(view) = authority.project(Viewer::Seat(a)) else {
        panic!("expected a seat view");
    };
    assert!(
        view.known
            .iter()
            .all(|k| k.fact != toy::HOLDS_TOKEN || k.about == Subject::Seat(a))
    );
    let Projection::Truth(truth) = authority.project(Viewer::Truth) else {
        panic!("expected the truth view");
    };
    assert!(
        truth
            .batches
            .iter()
            .any(|b| b.outcomes.contains(&Event::Rewound { to: BatchIndex(1) }))
    );
}

#[test]
fn a_resumed_authority_carries_on_and_a_replaced_one_cannot_write() {
    let game = toy::game(SEATS).unwrap();
    let seed = Seed::from_u64(5);
    let mut first = Authority::new(&game, seed.clone(), AuthorityEpoch(0), None);
    first.submit(Input::Start).unwrap();
    let log = first.log().clone();

    let mut second =
        Authority::resume(&game, seed.clone(), AuthorityEpoch(1), log.clone()).unwrap();
    second.submit(toy::accuse(SeatId(0), SeatId(1))).unwrap();

    let mut stale =
        Authority::resume(&game, seed, AuthorityEpoch(0), second.log().clone()).unwrap();
    assert!(matches!(
        stale.submit(toy::accuse(SeatId(1), SeatId(2))),
        Err(Rejection::Log(_))
    ));
}

/// What each viewer sees after the deal and one wrong accusation, pinned as snapshots.
#[test]
fn projections_after_the_deal() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = Authority::new(&game, Seed::from_u64(2026), AuthorityEpoch(0), None);
    authority.submit(Input::Start).unwrap();
    let holder = holder(&authority);
    let other = other(holder, 0);
    authority.submit(toy::accuse(holder, other)).unwrap();

    insta::assert_json_snapshot!("holder", authority.project(Viewer::Seat(holder)));
    insta::assert_json_snapshot!("other-seat", authority.project(Viewer::Seat(other)));
    insta::assert_json_snapshot!("public", authority.project(Viewer::Public));
    let mut truth = authority.project(Viewer::Truth);
    if let Projection::Truth(view) = &mut truth {
        for batch in &mut view.batches {
            batch.engine = EngineVersion("[engine]".to_owned());
        }
    }
    insta::assert_json_snapshot!("truth", truth);
}

#[test]
fn only_the_holder_learns_who_holds_the_token() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = Authority::new(&game, Seed::from_u64(9), AuthorityEpoch(0), None);
    authority.submit(Input::Start).unwrap();
    let holder = holder(&authority);
    for seat in (0..SEATS).map(SeatId) {
        let json = serde_json::to_string(&authority.project(Viewer::Seat(seat))).unwrap();
        assert_eq!(
            json.contains("holds-token"),
            seat == holder,
            "{seat} view: {json}"
        );
    }
    let public = serde_json::to_string(&authority.project(Viewer::Public)).unwrap();
    assert!(!public.contains("holds-token"));
    let truth = serde_json::to_string(&authority.project(Viewer::Truth)).unwrap();
    assert!(truth.contains("holds-token"));
}

/// Someone asking for a seat nobody has ever held is told no more than everyone is.
#[test]
fn a_seat_that_was_never_in_the_game_gets_the_public_view() {
    let game = toy::game(SEATS).unwrap();
    assert_eq!(game.seat_count(), SEATS);
    let mut authority = Authority::new(&game, Seed::from_u64(9), AuthorityEpoch(0), None);
    authority.submit(Input::Start).unwrap();
    let nobody = Viewer::Seat(SeatId(SEATS));
    assert_eq!(authority.project(nobody), authority.project(Viewer::Public));
    assert_eq!(authority.view(nobody), authority.view(Viewer::Public));
    assert!(matches!(
        authority.project(Viewer::Seat(SeatId(0))),
        Projection::Seat(_)
    ));
}

#[test]
fn a_rerun_checks_only_what_this_version_of_the_engine_decided() {
    let game = toy::game(SEATS).unwrap();
    let seed = Seed::from_u64(3);
    let mut authority = Authority::new(&game, seed.clone(), AuthorityEpoch(0), None);
    authority.submit(Input::Start).unwrap();
    let holder = holder(&authority);
    let (a, b) = (other(holder, 0), other(holder, 1));
    authority.submit(toy::accuse(a, b)).unwrap();
    authority.submit(toy::accuse(b, a)).unwrap();

    let mut older = GameLog::new(SEATS, None);
    for (at, batch) in authority.log().batches().iter().enumerate() {
        let mut batch = batch.clone();
        if at < 2 {
            batch.engine = EngineVersion("0.0.0-older".to_owned());
        }
        older.push(batch).unwrap();
    }
    let report = rerun(&game, &older, &seed).unwrap();
    assert_eq!((report.checked, report.skipped), (1, 2));
}

#[test]
fn a_logs_history_is_what_still_stands_in_order() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = Authority::new(&game, Seed::from_u64(3), AuthorityEpoch(0), None);
    authority.submit(Input::Start).unwrap();
    let holder = holder(&authority);
    let (a, b) = (other(holder, 0), other(holder, 1));
    authority.submit(toy::accuse(a, b)).unwrap();
    let to = BatchIndex(1);
    let by = Actor::Facilitator;
    authority.submit(Input::Rewind { by, to }).unwrap();
    authority.submit(toy::accuse(b, a)).unwrap();

    let batches = authority.log().batches();
    let standing = [&batches[0], &batches[2], &batches[3]];
    let expected: Vec<Event> = standing.iter().flat_map(|b| b.outcomes.clone()).collect();
    assert_eq!(authority.log().history(), expected);
}
