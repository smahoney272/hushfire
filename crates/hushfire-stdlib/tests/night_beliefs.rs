//! A seat that believes it holds a role it doesn't: it wakes when that role does, and the role's
//! ability malfunctions, so what it learns is false and what it does has no effect.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod night_common;

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::projection::Projection;
use hushfire_engine::screen::prompt::PromptKind;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::night::{ALIVE, DECIDE};
use hushfire_stdlib::setup::BELIEVES;
use night_common::*;
use serde_json::{Value as Json, json};

const ANA: u16 = 0; // watcher
const THEO: u16 = 1; // wolf
const KOFI: u16 = 2; // villager, who believes otherwise
const ROWAN: u16 = 3; // guard

const TABLE: [Name; 5] = [WATCHER, WOLF, VILLAGER, GUARD, WOLF];

fn seat(n: u16) -> Viewer {
    Viewer::Seat(SeatId(n))
}

/// The watcher learns whether a seat is a wolf.
fn watcher_asks_about_wolves() -> Json {
    json!({ "watcher-looks": [
        { "act": { "window": "night" } },
        [
            { "pick": { "var": "seat", "from": { "players": null } } },
            { "tell": {
                "to": { "of": ["me"] }, "about": { "get": "seat" }, "fact": "wolf",
                "value": { "test": { "cmp": [
                    { "attr": { "of": { "get": "seat" }, "facet": "team" } }, "eq", { "name": "pack" },
                ] } },
            } },
        ],
    ] })
}

/// The usual night, where Kofi believes they hold `role`, and the Narrator picks false answers.
fn table(believes: &Name, changes: &Json) -> Game {
    let Value::Map(mut night) = settings("ordered", usual_steps()) else {
        unreachable!("settings are a map");
    };
    night.insert(name!("narrator-choices"), Value::Name(name!("ask")));
    game_believing(
        rules_with(changes),
        &TABLE,
        &TABLE,
        Value::Map(night),
        &[(KOFI, believes.clone())],
    )
}

fn decide(answer: Value) -> Input {
    command_by(Actor::Facilitator, DECIDE, answer)
}

fn woken_as(a: &Authority<'_>, n: u16) -> Vec<String> {
    seen(a, seat(n))
        .into_iter()
        .filter_map(|e| match e {
            PlayerEvent::Module { name, data, .. } if name.as_str() == "woken" => {
                data.get(&name!("role"))?.as_name().map(ToString::to_string)
            }
            _ => None,
        })
        .collect()
}

fn learned(a: &Authority<'_>, n: u16) -> Vec<Value> {
    seen(a, seat(n))
        .into_iter()
        .filter_map(|e| match e {
            PlayerEvent::Learned { value, .. } => Some(value),
            _ => None,
        })
        .collect()
}

#[test]
fn a_seat_wakes_as_the_role_it_believes_it_holds() {
    let game = table(&WATCHER, &watcher_asks_about_wolves());
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    assert_eq!(woken_as(&a, KOFI), ["watcher"]);
    assert_eq!(woken_as(&a, ANA), ["watcher"]);
    let prompts = a.view(seat(KOFI)).you.unwrap().prompts;
    assert!(matches!(
        prompts.first().map(|p| &p.kind),
        Some(PromptKind::ChooseSeats { .. })
    ));
}

#[test]
fn what_it_learns_is_false() {
    let game = table(&WATCHER, &watcher_asks_about_wolves());
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    a.submit(choose(ANA, THEO)).unwrap();
    a.submit(choose(KOFI, THEO)).unwrap();
    a.submit(close(2)).unwrap();
    // The Narrator picks the false answer for Kofi only; the real watcher learns the truth.
    a.submit(decide(Value::Name(name!("no")))).unwrap();
    assert_eq!(learned(&a, ANA), [Value::Bool(true)]);
    assert_eq!(learned(&a, KOFI), [Value::Bool(false)]);
}

#[test]
fn what_it_does_has_no_effect() {
    let game = table(&GUARD, &json!({}));
    let mut a = start(&game, 1);
    assert_eq!(woken_as(&a, KOFI), ["guard"]);
    a.submit(choose(ROWAN, ROWAN)).unwrap();
    a.submit(choose(KOFI, ANA)).unwrap();
    a.submit(close(0)).unwrap();
    a.submit(choose(THEO, ANA)).unwrap();
    a.submit(close(1)).unwrap();
    a.submit(close(2)).unwrap();
    assert_eq!(
        a.state().truth.get(Subject::Seat(SeatId(ANA)), &ALIVE),
        Some(&Value::Bool(false)),
        "Kofi's protection did nothing"
    );
}

#[test]
fn nobody_sees_the_belief() {
    let game = table(&WATCHER, &watcher_asks_about_wolves());
    let a = start(&game, 1);
    assert_eq!(
        a.state().truth.get(Subject::Seat(SeatId(KOFI)), &BELIEVES),
        Some(&Value::Name(WATCHER))
    );
    for n in 0..5 {
        let Projection::Seat(view) = a.project(seat(n)) else {
            panic!("a seat view");
        };
        assert!(view.known.iter().all(|k| k.fact != BELIEVES), "seat {n}");
    }
}
