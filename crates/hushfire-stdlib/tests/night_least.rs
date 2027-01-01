//! The least length of a night, which hides how long the Narrator's decisions took.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod night_common;

use hushfire_engine::engine::{Authority, Rejection};
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{DeadlineId, Name, SeatId};
use hushfire_engine::input::Input;
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::night::{ALIVE, NIGHT_LEAST, NIGHT_TIMER};
use night_common::*;

const ANA: u16 = 0; // watcher
const THEO: u16 = 1; // wolf
const KOFI: u16 = 2; // villager
const ROWAN: u16 = 3; // guard

const TABLE: [Name; 5] = [WATCHER, WOLF, VILLAGER, GUARD, WOLF];

/// The usual night, at least two minutes long, with these settings too.
fn lasting(extra: &[(Name, Value)]) -> Value {
    let Value::Map(mut all) = settings("ordered", usual_steps()) else {
        unreachable!("settings are a map");
    };
    all.insert(name!("least-seconds"), Value::Int(120));
    all.extend(extra.iter().cloned());
    Value::Map(all)
}

fn fire(a: &mut Authority<'_>, deadline: DeadlineId) {
    a.submit(Input::TimerFired { deadline }).unwrap();
}

fn phase(a: &Authority<'_>) -> String {
    a.state().phase.current().unwrap().to_string()
}

fn is_alive(a: &Authority<'_>, seat: u16) -> bool {
    let alive = a.state().truth.get(Subject::Seat(SeatId(seat)), &ALIVE);
    alive != Some(&Value::Bool(false))
}

/// The wording of the Narrator's one button for the night, and its id.
fn button(a: &Authority<'_>) -> (String, String) {
    let prompts = a.view(Viewer::Truth).narrator.unwrap().prompts;
    let prompt = &prompts[0];
    (prompt.wording.key.clone(), prompt.id.0.clone())
}

#[test]
fn a_night_thats_ready_early_waits_and_shows_nothing() {
    let game = game(&TABLE, &TABLE, lasting(&[]));
    let mut a = start(&game, 1);
    assert_eq!(a.state().deadlines[&NIGHT_LEAST].seconds, 120);
    a.submit(close(0)).unwrap();
    a.submit(choose(THEO, KOFI)).unwrap();
    a.submit(close(1)).unwrap();
    a.submit(choose(ANA, THEO)).unwrap();

    let viewers = || {
        (0..5)
            .map(|s| Viewer::Seat(SeatId(s)))
            .chain([Viewer::Public])
    };
    let screens = |a: &Authority<'_>| -> Vec<_> {
        viewers()
            .map(|v| (seen(a, v), format!("{:?}", a.view(v))))
            .collect()
    };
    let before = screens(&a);
    a.submit(close(2)).unwrap();
    assert_eq!(phase(&a), "night");
    assert_eq!(screens(&a), before, "nobody can tell that it's ready");

    fire(&mut a, NIGHT_LEAST);
    assert_eq!(phase(&a), "day");
    assert!(!is_alive(&a, KOFI));
    assert!(a.state().deadlines.is_empty());
}

#[test]
fn a_night_that_takes_longer_ends_when_the_narrator_ends_it() {
    let game = game(&TABLE, &TABLE, lasting(&[]));
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    fire(&mut a, NIGHT_LEAST);
    assert_eq!(phase(&a), "night");
    a.submit(close(1)).unwrap();
    a.submit(close(2)).unwrap();
    assert_eq!(phase(&a), "day");
}

#[test]
fn the_narrator_can_end_a_ready_night_at_once_with_a_different_button() {
    let game = game(&TABLE, &TABLE, lasting(&[]));
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    let (ends, first) = button(&a);
    assert_eq!(ends, "end-night");
    a.submit(close(2)).unwrap();
    let (now, second) = button(&a);
    assert_eq!(now, "end-night-now");
    assert_ne!(first, second, "a double tap doesn't cut the night short");
    a.submit(close(2)).unwrap();
    assert_eq!(phase(&a), "day");
    assert!(a.state().deadlines.is_empty());
    assert_eq!(
        a.submit(Input::TimerFired {
            deadline: NIGHT_LEAST
        }),
        Err(Rejection::NoSuchDeadline)
    );
}

#[test]
fn a_player_can_still_change_their_mind_while_a_ready_night_waits() {
    let game = game(&TABLE, &TABLE, lasting(&[]));
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    a.submit(choose(ANA, KOFI)).unwrap();
    a.submit(close(2)).unwrap();
    a.submit(choose(ANA, THEO)).unwrap();
    fire(&mut a, NIGHT_LEAST);
    assert_eq!(phase(&a), "day");
    let looked_at: Vec<Subject> = seen(&a, Viewer::Seat(SeatId(ANA)))
        .into_iter()
        .filter_map(|event| match event {
            PlayerEvent::Learned { about, .. } => Some(about),
            _ => None,
        })
        .collect();
    assert!(
        looked_at.contains(&Subject::Seat(SeatId(THEO))),
        "{looked_at:?}"
    );
    assert!(
        !looked_at.contains(&Subject::Seat(SeatId(KOFI))),
        "{looked_at:?}"
    );
}

#[test]
fn a_timed_night_waits_too_and_the_planning_step_counts() {
    let game = game(
        &TABLE,
        &TABLE,
        lasting(&[
            (name!("seconds"), Value::Int(10)),
            (name!("planning"), Value::Bool(true)),
        ]),
    );
    let mut a = start(&game, 1);
    assert_eq!(a.state().deadlines[&NIGHT_LEAST].seconds, 120);
    a.submit(close(0)).unwrap();
    for _ in 0..3 {
        fire(&mut a, NIGHT_TIMER);
    }
    assert_eq!(phase(&a), "night");
    fire(&mut a, NIGHT_LEAST);
    assert_eq!(phase(&a), "day");
}

#[test]
fn a_timed_night_with_time_left_isnt_cut_short_by_its_least_length() {
    let game = game(
        &TABLE,
        &TABLE,
        lasting(&[(name!("seconds"), Value::Int(60))]),
    );
    let mut a = start(&game, 1);
    a.submit(choose(ROWAN, ANA)).unwrap();
    fire(&mut a, NIGHT_LEAST);
    assert_eq!(
        a.state().deadlines.keys().collect::<Vec<_>>(),
        [&NIGHT_TIMER]
    );
    assert_eq!(phase(&a), "night");
}

#[test]
fn the_least_length_has_to_be_a_real_length() {
    use hushfire_stdlib::night::{NightSettings, SettingsError};
    for seconds in [0, -1, 30 * 24 * 60 * 60 + 1] {
        let wrong = lasting(&[(name!("least-seconds"), Value::Int(seconds))]);
        assert_eq!(
            NightSettings::parse(&wrong),
            Err(SettingsError::Seconds(name!("least-seconds")))
        );
    }
}
