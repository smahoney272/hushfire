//! Night slots that close by themselves, so a night needs nobody to run it.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod night_common;

use std::sync::Arc;

use hushfire_engine::deadline::DeadlineChange;
use hushfire_engine::engine::{Authority, Game, Rejection};
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Edit, Input};
use hushfire_engine::module::Module;
use hushfire_engine::name;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::night::{ALIVE, NIGHT_TIMER, NightOrder};
use night_common::*;
use serde_json::json;

const ANA: u16 = 0; // watcher
const THEO: u16 = 1; // wolf
const KOFI: u16 = 2; // villager
const ROWAN: u16 = 3; // guard

const TABLE: [Name; 5] = [WATCHER, WOLF, VILLAGER, GUARD, WOLF];

/// The usual night, with these settings too.
fn timed(extra: &[(&str, Value)]) -> Value {
    let Value::Map(mut all) = settings("ordered", usual_steps()) else {
        unreachable!("settings are a map");
    };
    all.insert(name!("seconds"), Value::Int(40));
    all.extend(
        extra
            .iter()
            .map(|(k, v)| (Name::new(*k).unwrap(), v.clone())),
    );
    Value::Map(all)
}

fn time_up(a: &mut Authority<'_>) {
    a.submit(Input::TimerFired {
        deadline: NIGHT_TIMER,
    })
    .unwrap();
}

/// Each timer started, as `viewer` sees it, in seconds.
fn started(a: &Authority<'_>, viewer: Viewer) -> Vec<u32> {
    let events = seen(a, viewer).into_iter();
    events
        .filter_map(|event| match event {
            PlayerEvent::Deadline {
                change: DeadlineChange::Set { seconds },
                ..
            } => Some(seconds),
            _ => None,
        })
        .collect()
}

#[test]
fn a_timed_night_reaches_dawn_by_itself_and_takes_the_choices_made() {
    let game = game(&TABLE, &TABLE, timed(&[]));
    let mut a = start(&game, 1);
    time_up(&mut a);
    a.submit(choose(THEO, KOFI)).unwrap();
    assert!(
        a.state()
            .phase
            .current()
            .is_some_and(|p| p.0 == name!("night"))
    );
    time_up(&mut a);
    a.submit(choose(ANA, THEO)).unwrap();
    time_up(&mut a);
    assert_eq!(a.state().phase.current(), Some(&PhaseId(name!("day"))));
    assert!(a.state().deadlines.is_empty());
    let dead = a
        .state()
        .truth
        .get(hushfire_engine::layers::Subject::Seat(SeatId(KOFI)), &ALIVE);
    assert_eq!(dead, Some(&Value::Bool(false)));
}

#[test]
fn every_slot_is_open_as_long_whoever_wakes_and_whatever_they_do() {
    // Nobody has the guard's or the watcher's role in the second game.
    let empty = [VILLAGER, WOLF, VILLAGER, VILLAGER, WOLF];
    for (table, chosen) in [(&TABLE, false), (&TABLE, true), (&empty, false)] {
        let game = game(table, &TABLE, timed(&[]));
        let mut a = start(&game, 1);
        for _ in 0..3 {
            if chosen {
                let _ = a.submit(choose(ROWAN, ANA));
            }
            time_up(&mut a);
        }
        for viewer in [Viewer::Public, Viewer::Seat(SeatId(KOFI))] {
            assert_eq!(started(&a, viewer), [40, 40, 40]);
        }
    }
}

#[test]
fn the_narrator_can_close_a_timed_slot_sooner_and_the_next_has_its_full_time() {
    let game = game(&TABLE, &TABLE, timed(&[]));
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    assert_eq!(started(&a, Viewer::Public), [40, 40]);
    assert_eq!(a.state().deadlines[&NIGHT_TIMER].seconds, 40);
}

#[test]
fn a_planning_slot_has_no_timer() {
    let game = game(&TABLE, &TABLE, timed(&[("planning", Value::Bool(true))]));
    let mut a = start(&game, 1);
    assert!(a.state().deadlines.is_empty());
    a.submit(close(0)).unwrap();
    assert!(a.state().deadlines.contains_key(&NIGHT_TIMER));
}

#[test]
fn settings_that_a_timed_night_cant_keep_are_refused() {
    let night = PhaseId(name!("night"));
    let order = NightOrder::with_rules(Arc::new(rules()));
    assert_eq!(order.check_settings(&night, &timed(&[])), Ok(()));
    for seconds in [0, -1, 30 * 24 * 60 * 60 + 1] {
        let wrong = timed(&[("seconds", Value::Int(seconds))]);
        let refused = order.check_settings(&night, &wrong).unwrap_err();
        assert!(refused.contains("from 1 to"), "{refused}");
    }

    // Waiting for another player's answer would show everyone that someone was asked.
    let asks = json!({ "guard-protects": [{ "act": { "window": "night" } }, [
        { "pick": { "var": "seat", "from": { "players": null } } },
        { "pick": { "var": "yes", "from": { "of": [{ "name": "yes" }, { "name": "no" }] },
                    "by": { "seat": { "get": "seat" } } } },
    ]] });
    let order = NightOrder::with_rules(Arc::new(rules_with(&asks)));
    let refused = order.check_settings(&night, &timed(&[])).unwrap_err();
    assert!(refused.contains("asks another player"), "{refused}");
    let untimed = settings("ordered", usual_steps());
    assert_eq!(order.check_settings(&night, &untimed), Ok(()));
    let _: Game = game_with(rules_with(&asks), &TABLE, &TABLE, untimed);
}

#[test]
fn only_the_narrator_or_host_can_give_a_player_extra_time() {
    let game = game(&TABLE, &TABLE, timed(&[]));
    let mut a = start(&game, 1);
    let give = |by: Actor| Input::Edit {
        by,
        edit: Edit::ExtraTime {
            seat: SeatId(ANA),
            percent: 100,
        },
        reason: None,
    };
    for by in [
        Actor::Seat(SeatId(ANA)),
        Actor::Policy(name!("night-timer")),
    ] {
        assert_eq!(a.submit(give(by)), Err(Rejection::NotAllowed));
    }
    for by in [Actor::Host, Actor::Facilitator] {
        a.submit(give(by)).unwrap();
    }
    time_up(&mut a);
    assert_eq!(started(&a, Viewer::Public), [40, 80]);
    // Giving what they have already says nothing.
    let told = PlayerEvent::ExtraTimeSet { percent: 100 };
    let heard = seen(&a, Viewer::Seat(SeatId(ANA)));
    assert_eq!(heard.iter().filter(|e| **e == told).count(), 1);
}
