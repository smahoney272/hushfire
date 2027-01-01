//! Corrections ([engine section 6](../../../docs/design/engine.md#6-correcting-mistakes)): the
//! Narrator goes back to a mistake, enters the right input there, and the engine replays what came
//! after. It says what players were told that's now different, and asks twice before undoing a
//! death or the end of the game.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use hushfire_engine::engine::{Authority, Correction, HardToUndo, Rejection, Told, replay, rerun};
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{AuthorityEpoch, BatchIndex, SeatId};
use hushfire_engine::input::{Actor, Edit, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::rng::Seed;
use hushfire_engine::screen::ALIVE;
use hushfire_engine::state::PhaseStatus;
use hushfire_engine::toy;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;

const SEATS: u16 = 5;

fn holder(authority: &Authority<'_>) -> SeatId {
    (0..SEATS)
        .map(SeatId)
        .find(|s| {
            authority
                .state()
                .truth
                .get(Subject::Seat(*s), &toy::HOLDS_TOKEN)
                == Some(&Value::Bool(true))
        })
        .unwrap()
}

/// The seats that don't hold the token, in order.
fn others(authority: &Authority<'_>) -> Vec<SeatId> {
    let holder = holder(authority);
    (0..SEATS).map(SeatId).filter(|s| *s != holder).collect()
}

fn correction(to: u64, inputs: Vec<Input>, confirmed: bool) -> Correction {
    Correction {
        by: Actor::Facilitator,
        to: BatchIndex(to),
        inputs,
        confirmed,
    }
}

/// The public event of `by` accusing `target`.
fn accused(by: SeatId, target: SeatId) -> PlayerEvent {
    let data = [
        (name!("by"), Value::Seat(by)),
        (name!("target"), Value::Seat(target)),
    ];
    PlayerEvent::Module {
        module: toy::SEARCH_MODULE,
        name: name!("accused"),
        data: Value::Map(data.into_iter().collect()),
    }
}

fn started(game: &hushfire_engine::engine::Game) -> Authority<'_> {
    let mut authority = Authority::new(game, Seed::from_u64(11), AuthorityEpoch(0), None);
    authority.submit(Input::Start).unwrap();
    authority
}

#[test]
fn a_correction_replays_what_came_after_and_says_what_players_were_told_differently() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = started(&game);
    let [a, b, c, d] = others(&authority)[..] else {
        panic!("four seats without the token")
    };
    // Batch 1 was entered for the wrong seat: `a` accused `c`, not `b`.
    authority.submit(toy::accuse(a, b)).unwrap();
    authority.submit(toy::accuse(c, d)).unwrap();

    let corrected = authority
        .correct(correction(1, vec![toy::accuse(a, c)], false))
        .unwrap();

    assert_eq!(corrected.left_out, Vec::<Input>::new());
    let changed = Told {
        withdrawn: vec![accused(a, b)],
        added: vec![accused(a, c)],
    };
    let viewers: Vec<Viewer> = (0..SEATS)
        .map(|s| Viewer::Seat(SeatId(s)))
        .chain([Viewer::Public])
        .collect();
    for viewer in &viewers {
        assert_eq!(corrected.told.get(viewer), Some(&changed), "{viewer:?}");
    }
    assert_eq!(corrected.told.len(), viewers.len());
    // The later accusation is played again, after the right one.
    let log = authority.log();
    let effective: Vec<&Input> = log.effective().iter().map(|b| &b.input).collect();
    let rewind = Input::Rewind {
        by: Actor::Facilitator,
        to: BatchIndex(1),
    };
    assert_eq!(
        effective,
        [
            &Input::Start,
            &rewind,
            &toy::accuse(a, c),
            &toy::accuse(c, d)
        ]
    );
    assert_eq!(&replay(log).unwrap(), authority.state());
    rerun(&game, log, &Seed::from_u64(11)).unwrap();
}

#[test]
fn a_later_input_that_no_longer_fits_is_left_out() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = started(&game);
    let holder = holder(&authority);
    let [a, b, c, _] = others(&authority)[..] else {
        panic!("four seats without the token")
    };
    authority.submit(toy::accuse(a, b)).unwrap();
    authority.submit(toy::accuse(c, b)).unwrap();

    // `a` had in fact found the token, which ends the game: `c` never got to accuse anyone.
    let corrected = authority
        .correct(correction(1, vec![toy::accuse(a, holder)], false))
        .unwrap();

    assert_eq!(corrected.left_out, vec![toy::accuse(c, b)]);
    assert_eq!(authority.state().phase, PhaseStatus::Ended);
    let told = corrected.told.get(&Viewer::Public).unwrap();
    assert!(told.withdrawn.contains(&accused(c, b)));
    assert!(told.added.contains(&PlayerEvent::Announced {
        about: Subject::Seat(holder),
        fact: toy::HOLDS_TOKEN,
        value: Value::Bool(true),
    }));
}

#[test]
fn undoing_the_end_of_the_game_asks_twice() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = started(&game);
    let holder = holder(&authority);
    let [a, b, ..] = others(&authority)[..] else {
        panic!("four seats without the token")
    };
    authority.submit(toy::accuse(a, holder)).unwrap();
    assert_eq!(authority.hard_to_undo(BatchIndex(1)), vec![HardToUndo::End]);

    let undo = || correction(1, vec![toy::accuse(a, b)], false);
    assert_eq!(authority.correct(undo()), Err(Rejection::NeedsConfirmation));
    assert_eq!(authority.log().batches().len(), 2, "nothing is logged");
    assert_eq!(authority.state().phase, PhaseStatus::Ended);

    let confirmed = Correction {
        confirmed: true,
        ..undo()
    };
    authority.correct(confirmed).unwrap();
    assert_ne!(authority.state().phase, PhaseStatus::Ended);
}

#[test]
fn undoing_a_death_asks_twice() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = started(&game);
    let [a, b, ..] = others(&authority)[..] else {
        panic!("four seats without the token")
    };
    authority.submit(toy::accuse(a, b)).unwrap();
    let death = Input::Edit {
        by: Actor::Facilitator,
        edit: Edit::Truth {
            subject: Subject::Seat(b),
            fact: ALIVE,
            value: Value::Bool(false),
        },
        reason: None,
    };
    authority.submit(death).unwrap();
    // Nobody dies when something else about them stops being so.
    let lost = Input::Edit {
        by: Actor::Facilitator,
        edit: Edit::Truth {
            subject: Subject::Seat(a),
            fact: toy::HOLDS_TOKEN,
            value: Value::Bool(false),
        },
        reason: None,
    };
    authority.submit(lost).unwrap();

    assert_eq!(
        authority.hard_to_undo(BatchIndex(1)),
        vec![HardToUndo::Death(b)]
    );
    assert_eq!(authority.hard_to_undo(BatchIndex(3)), Vec::new());
    assert_eq!(
        authority.correct(correction(1, Vec::new(), false)),
        Err(Rejection::NeedsConfirmation)
    );
}

#[test]
fn a_correction_that_is_refused_changes_nothing() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = started(&game);
    let [a, b, ..] = others(&authority)[..] else {
        panic!("four seats without the token")
    };
    authority.submit(toy::accuse(a, b)).unwrap();
    let before = authority.log().clone();

    // Nobody may accuse themselves.
    let wrong = correction(1, vec![toy::accuse(a, a)], false);
    assert!(matches!(
        authority.correct(wrong),
        Err(Rejection::Refused(_))
    ));
    assert_eq!(authority.log(), &before);

    // Only the Narrator, or a policy acting for a moderator, may correct.
    for by in [Actor::Seat(a), Actor::Host] {
        let by_them = Correction {
            by,
            ..correction(1, Vec::new(), false)
        };
        assert_eq!(authority.correct(by_them), Err(Rejection::NotAllowed));
    }
    assert_eq!(authority.log(), &before);
}

#[test]
fn a_correction_that_changes_nothing_players_saw_lists_nothing() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = started(&game);
    let [a, b, ..] = others(&authority)[..] else {
        panic!("four seats without the token")
    };
    authority.submit(toy::accuse(a, b)).unwrap();
    let corrected = authority
        .correct(correction(1, vec![toy::accuse(a, b)], false))
        .unwrap();
    assert_eq!(corrected.told.len(), 0);
    assert_eq!(corrected.left_out, Vec::<Input>::new());
}

#[test]
fn an_earlier_correction_after_the_mistake_isnt_played_again() {
    let game = toy::game(SEATS).unwrap();
    let mut authority = started(&game);
    let [a, b, c, d] = others(&authority)[..] else {
        panic!("four seats without the token")
    };
    authority.submit(toy::accuse(a, b)).unwrap();
    authority.submit(toy::accuse(c, d)).unwrap();
    // A first correction, of batch 2.
    authority
        .correct(correction(2, vec![toy::accuse(c, b)], false))
        .unwrap();

    // Then one of batch 1: what stands after it is played again, but not the first correction.
    let corrected = authority
        .correct(correction(1, vec![toy::accuse(a, c)], false))
        .unwrap();

    assert_eq!(corrected.left_out, Vec::<Input>::new());
    let effective: Vec<&Input> = authority
        .log()
        .effective()
        .iter()
        .map(|b| &b.input)
        .collect();
    let rewind = Input::Rewind {
        by: Actor::Facilitator,
        to: BatchIndex(1),
    };
    assert_eq!(
        effective,
        [
            &Input::Start,
            &rewind,
            &toy::accuse(a, c),
            &toy::accuse(c, b)
        ]
    );
}
