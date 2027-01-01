//! Player states that stop abilities (ADR 0083): every kind of ability, and only the seat's own.

use serde_json::json;

use crate::event::Event;
use crate::id::{Fact, Name, SeatId};
use crate::layers::Subject;
use crate::value::Value;

use super::super::run::{Fire, LangError};
use super::super::store;
use super::{Table, role, rules, seat};

const WARDEN: u16 = 0;
const VICTIM: u16 = 1;

/// The warden is tough, turns away howls from anyone, answers a bell and rings it.
fn table() -> Table {
    let mark = |kind: &str| json!([{ "mark": { "on": "me", "kind": kind } }]);
    let def = json!({
        "roles": {
            "warden": role("good", "folk", &["tough", "hush", "answer", "rest", "ring"]),
            "villager": role("good", "folk", &["ring"]),
        },
        "abilities": [
            { "ability": { "id": "tough", "trigger": { "static": {
                "query": "defence", "value": { "int": 2 },
            } } } },
            { "ability": { "id": "hush", "trigger": { "intercept": { "event": "howl" } },
                "body": ["cancel"] } },
            { "ability": { "id": "answer", "trigger": { "event": { "event": "bell" } },
                "body": mark("answered") } },
            { "ability": { "id": "rest", "trigger": { "act": { "window": "any" } },
                "body": mark("rested"), "options": { "flags": { "dead-ok": true } } } },
            { "ability": { "id": "ring", "trigger": { "act": { "window": "any" } },
                "body": [{ "emit": { "event": "howl" } }, { "emit": { "event": "bell" } }] } },
        ],
        "decls": {
            "events": { "howl": "public", "bell": "public" },
            "states": {
                "jailed": { "withholds": ["abilities"] },
                "hoarse": { "withholds": ["write"] },
            },
        },
    });
    let mut t = Table::new(rules(def), &["warden", "villager"]);
    t.enter("day");
    t
}

fn told(t: &mut Table, about: u16, state: &str, on: bool) {
    let fact = store::player_state(&Name::new(state).unwrap()).unwrap();
    t.happen(vec![Event::Announced {
        about: Subject::Seat(SeatId(about)),
        fact,
        value: Value::Bool(on),
    }]);
}

fn howls(t: &Table) -> usize {
    t.raised(&Name::new("howl").unwrap()).len()
}

/// Whether each kind of the warden's abilities works: static, intercept, event and act.
fn works(mut t: Table) -> [bool; 4] {
    let tough = t.query("defence", vec![seat(WARDEN)]) == Value::Int(2);
    let before = howls(&t);
    t.act(VICTIM, "ring").unwrap();
    let hushed = howls(&t) == before;
    let answered = t.has_marker(WARDEN, "answered");
    let rested = match t.act(WARDEN, "rest") {
        Ok(_) => true,
        Err(LangError::NotUsable(_)) => false,
        Err(other) => panic!("{other}"),
    };
    assert_eq!(rested, t.has_marker(WARDEN, "rested"));
    [tough, hushed, answered, rested]
}

#[test]
fn a_state_stops_every_kind_of_ability() {
    assert_eq!(works(table()), [true; 4]);
    let mut t = table();
    told(&mut t, WARDEN, "jailed", true);
    assert_eq!(works(t), [false; 4]);
}

#[test]
fn only_a_state_that_says_so_stops_them_and_only_for_its_own_seat() {
    let mut t = table();
    told(&mut t, WARDEN, "hoarse", true);
    assert_eq!(works(t), [true; 4]);
    let mut t = table();
    told(&mut t, VICTIM, "jailed", true);
    assert!(matches!(
        t.act(VICTIM, "ring"),
        Err(LangError::NotUsable(_))
    ));
    t.act(WARDEN, "ring").unwrap();
}

#[test]
fn the_last_word_the_table_had_decides() {
    let mut t = table();
    told(&mut t, WARDEN, "jailed", true);
    told(&mut t, WARDEN, "jailed", false);
    assert_eq!(works(t), [true; 4]);
    // The truth alone, which nobody was told, stops nothing.
    let mut t = table();
    let Fact(fact) = store::player_state(&Name::new("jailed").unwrap()).unwrap();
    t.set(
        Subject::Seat(SeatId(WARDEN)),
        fact.as_str(),
        Value::Bool(true),
    );
    assert_eq!(works(t), [true; 4]);
}

/// A host may run an ability of someone dead who doesn't know it yet. A state still stops it.
#[test]
fn a_host_cant_run_a_stopped_ability_for_the_dead() {
    let mut t = table();
    told(&mut t, WARDEN, "jailed", true);
    let fire = Fire::Act {
        seat: SeatId(WARDEN),
        ability: Name::new("rest").unwrap(),
        even_if_dead: true,
    };
    assert!(matches!(t.fire(fire), Err(LangError::NotUsable(_))));
}
