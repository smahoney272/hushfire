//! The Narrator changes what's left of tonight.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod night_common;

use hushfire_engine::engine::{Authority, Rejection};
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::module::Refusal;
use hushfire_engine::name;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::night::{NIGHT_CHANGED, change_night};
use night_common::*;

const TABLE: [Name; 5] = [WATCHER, WOLF, VILLAGER, GUARD, WOLF];

fn phase(a: &Authority<'_>) -> String {
    a.state().phase.current().unwrap().to_string()
}

/// The roles awake in the open slot, how many slots there are, and which this is.
fn now(a: &Authority<'_>, viewer: Viewer) -> (Vec<Name>, u32, u32) {
    let night = a.view(viewer).table.night.unwrap();
    (night.roles, night.slot, night.slots)
}

#[test]
fn steps_still_to_come_can_swap_places_and_everyone_is_told() {
    let game = game(&TABLE, &TABLE, settings("ordered", usual_steps()));
    let mut a = start(&game, 1);
    a.submit(change_night(0, &[2, 1])).unwrap();
    for viewer in [Viewer::Public, Viewer::Seat(SeatId(2))] {
        let told: Vec<Value> = seen(&a, viewer)
            .into_iter()
            .filter_map(|event| match event {
                PlayerEvent::Module { name, data, .. } if name == NIGHT_CHANGED => Some(data),
                _ => None,
            })
            .collect();
        let next = Value::List(vec![Value::Name(WATCHER), Value::Name(WOLF)]);
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].get(&name!("next")), Some(&next));
    }
    a.submit(close(0)).unwrap();
    assert_eq!(now(&a, Viewer::Public), (vec![WATCHER], 2, 3));
    a.submit(close(1)).unwrap();
    assert_eq!(now(&a, Viewer::Public), (vec![WOLF], 3, 3));
    a.submit(close(2)).unwrap();
    assert_eq!(phase(&a), "day");
}

#[test]
fn a_skipped_step_never_opens_and_the_count_changes_at_once() {
    let game = game(&TABLE, &TABLE, settings("ordered", usual_steps()));
    let mut a = start(&game, 1);
    assert_eq!(now(&a, Viewer::Public), (vec![GUARD], 1, 3));
    a.submit(change_night(0, &[2])).unwrap();
    assert_eq!(now(&a, Viewer::Public), (vec![GUARD], 1, 2));
    a.submit(close(0)).unwrap();
    assert_eq!(now(&a, Viewer::Public), (vec![WATCHER], 2, 2));
    a.submit(close(1)).unwrap();
    assert_eq!(phase(&a), "day");
}

#[test]
fn the_rest_of_the_night_can_be_skipped_and_the_next_is_whole() {
    let game = game(&TABLE, &TABLE, settings("ordered", usual_steps()));
    let mut a = start(&game, 1);
    a.submit(change_night(0, &[])).unwrap();
    a.submit(close(0)).unwrap();
    assert_eq!(phase(&a), "day");
    a.submit(Input::Advance {
        by: Actor::Facilitator,
    })
    .unwrap();
    assert_eq!(now(&a, Viewer::Public), (vec![GUARD], 1, 3));
}

#[test]
fn what_isnt_still_to_come_cant_change() {
    let game = game(&TABLE, &TABLE, settings("ordered", usual_steps()));
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    for (slot, order, reason) in [
        (0, vec![2], name!("stale-slot")),
        (1, vec![0, 2], name!("bad-args")),
        (1, vec![1, 2], name!("bad-args")),
        (1, vec![3], name!("bad-args")),
        (1, vec![2, 2], name!("bad-args")),
        (1, vec![2], name!("no-change")),
    ] {
        let refused = a.submit(change_night(slot, &order)).unwrap_err();
        assert_eq!(refused, Rejection::Refused(Refusal(reason)), "{order:?}");
    }
}

#[test]
fn only_the_narrator_can_change_the_night() {
    let game = game(&TABLE, &TABLE, settings("ordered", usual_steps()));
    let mut a = start(&game, 1);
    for by in [Actor::Host, Actor::Seat(SeatId(0))] {
        let Input::Command(mut command) = change_night(0, &[2]) else {
            unreachable!("it's a command");
        };
        command.actor = by;
        assert_eq!(
            a.submit(Input::Command(command)),
            Err(Rejection::Refused(Refusal(name!("not-allowed"))))
        );
    }
}
