//! Player states that stop abilities, at night (ADR 0083): someone in one is still woken, so nobody
//! can tell from the night whose ability was stopped.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod night_common;

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::input::{Actor, Edit, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::states;
use night_common::*;

const ANA: u16 = 0; // watcher
const THEO: u16 = 1; // wolf
const KOFI: u16 = 2; // villager
const ROWAN: u16 = 3; // guard
const MINA: u16 = 4; // wolf

const TABLE: [Name; 5] = [WATCHER, WOLF, VILLAGER, GUARD, WOLF];

fn seat(n: u16) -> Viewer {
    Viewer::Seat(SeatId(n))
}

fn table() -> Game {
    game_with(rules(), &TABLE, &TABLE, settings("ordered", usual_steps()))
}

/// The Narrator jails someone, or lets them out.
fn jail(a: &mut Authority<'_>, n: u16, on: bool) {
    a.submit(Input::Edit {
        by: Actor::Facilitator,
        edit: Edit::Announce {
            about: Subject::Seat(SeatId(n)),
            fact: states::fact(&name!("jailed")).unwrap(),
            value: Value::Bool(on),
        },
        reason: None,
    })
    .unwrap();
}

/// A night where the guard sleeps through, the wolves choose and the watcher looks.
fn night(a: &mut Authority<'_>, wolf: u16, victim: u16) {
    a.submit(close(0)).unwrap();
    a.submit(choose(wolf, victim)).unwrap();
    a.submit(close(1)).unwrap();
    a.submit(choose(ANA, THEO)).unwrap();
    a.submit(close(2)).unwrap();
}

fn learned_teams(a: &Authority<'_>, n: u16) -> usize {
    let told = night_events(&seen(a, seat(n)));
    told.iter().filter(|e| *e == "learned team").count()
}

fn told_dead(a: &Authority<'_>, n: u16) -> bool {
    seen(a, Viewer::Public).iter().any(|e| {
        matches!(e, PlayerEvent::Announced { about, fact, value }
            if *about == Subject::Seat(SeatId(n))
                && fact.0.as_str() == "alive"
                && *value == Value::Bool(false))
    })
}

#[test]
fn someone_jailed_is_woken_as_before_and_their_ability_does_nothing() {
    let game = table();
    let mut a = start(&game, 1);
    jail(&mut a, ANA, true);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    // In their own role's turn, not only as someone the night has no turn for.
    let woken = last(&a, seat(ANA)).into_iter().find_map(|e| match e {
        PlayerEvent::Module { name, data, .. } if name.as_str() == "woken" => {
            data.get(&name!("role")).cloned()
        }
        _ => None,
    });
    assert_eq!(woken, Some(Value::Name(WATCHER)));
    a.submit(choose(ANA, THEO)).unwrap();
    a.submit(close(2)).unwrap();
    assert_eq!(learned_teams(&a, ANA), 0);
    a.submit(Input::Advance {
        by: Actor::Facilitator,
    })
    .unwrap();
    jail(&mut a, ANA, false);
    night(&mut a, THEO, KOFI);
    assert_eq!(learned_teams(&a, ANA), 1);
}

/// Jailing the watcher and jailing the villager look the same to everyone else.
#[test]
fn nobody_else_can_tell_whether_a_jailed_player_had_an_ability() {
    let game = table();
    let nights = [ANA, KOFI].map(|jailed| {
        let mut a = start(&game, 1);
        jail(&mut a, jailed, true);
        night(&mut a, THEO, ROWAN);
        [Viewer::Public, seat(THEO), seat(ROWAN), seat(MINA)]
            .map(|viewer| night_events(&seen(&a, viewer)))
    });
    assert_eq!(nights[0], nights[1]);
}

#[test]
fn the_rest_of_a_group_acts_without_its_jailed_member() {
    let game = table();
    // Either wolf's choice still counts, as the group's, whichever of them is jailed.
    for (jailed, chooser) in [(THEO, MINA), (MINA, THEO), (THEO, THEO)] {
        let mut a = start(&game, 1);
        jail(&mut a, jailed, true);
        a.submit(close(0)).unwrap();
        a.submit(choose(chooser, KOFI)).unwrap();
        a.submit(close(1)).unwrap();
        a.submit(close(2)).unwrap();
        assert!(told_dead(&a, KOFI), "{jailed} jailed, {chooser} chose");
    }
    let mut a = start(&game, 1);
    jail(&mut a, THEO, true);
    jail(&mut a, MINA, true);
    a.submit(close(0)).unwrap();
    a.submit(choose(THEO, KOFI)).unwrap();
    a.submit(close(1)).unwrap();
    a.submit(close(2)).unwrap();
    assert!(!told_dead(&a, KOFI), "there was no wolf left to act");
}
