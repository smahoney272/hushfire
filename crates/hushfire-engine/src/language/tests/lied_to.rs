//! A seat lied to ([ADR 0041](../../../../../docs/adr/0041-two-narrators-as-a-game-rule.md)): what
//! its abilities learn is false, and everything else they do works.

use serde_json::json;

use super::*;
use crate::language::store::{LIED_TO, lied_to};

/// The seer learns whether a seat is evil, and marks it.
fn table() -> Table {
    let pick = json!({ "pick": { "var": "t", "from": { "players": null }, "default": "first" } });
    let rules = rules(json!({
        "roles": {
            "wolf": role("evil", "folk", &[]),
            "seer": role("good", "folk", &["see"]),
        },
        "abilities": [
            { "ability": { "id": "see", "trigger": { "act": { "window": "night" } },
                "body": [pick, { "tell": { "to": { "of": ["me"] }, "about": { "get": "t" },
                    "fact": "evil", "value": { "test": { "is": { "of": { "get": "t" }, "facet": "team",
                        "value": { "name": "evil" } } } } } },
                    { "mark": { "on": { "get": "t" }, "kind": "watched", "until": "dawn" } }] } },
        ],
    }));
    Table::new(rules, &["wolf", "seer"])
}

const WOLF: u16 = 0;
const SEER: u16 = 1;

#[test]
fn a_seat_lied_to_learns_something_false_and_its_ability_still_works() {
    let mut t = table();
    t.set(
        Subject::Seat(SeatId(SEER)),
        LIED_TO.as_str(),
        Value::Bool(true),
    );
    assert!(lied_to(&t.state, SeatId(SEER)));
    t.enter("night");
    // The Narrator gives the false answer, the only one there is.
    t.answer([seat(WOLF), Value::Bool(false)]);
    t.act(SEER, "see").unwrap();
    assert_eq!(t.learned_fact(SEER, "evil"), [Value::Bool(false)]);
    assert!(
        t.has_marker(WOLF, "watched"),
        "only what it learns is false"
    );
    check_declared_visibility(&t);
}

#[test]
fn a_seat_not_lied_to_learns_the_truth() {
    let mut t = table();
    t.set(
        Subject::Seat(SeatId(SEER)),
        LIED_TO.as_str(),
        Value::Bool(false),
    );
    assert!(!lied_to(&t.state, SeatId(SEER)));
    t.enter("night");
    t.answer([seat(WOLF)]);
    t.act(SEER, "see").unwrap();
    assert_eq!(t.learned_fact(SEER, "evil"), [Value::Bool(true)]);
}
