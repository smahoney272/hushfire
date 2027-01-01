//! Hidden deaths ([ADR 0040](../../../../../docs/adr/0040-shown-alive-and-hidden-deaths.md)): a
//! kill the table isn't told of, what its victim knows, and revealing it.

use serde_json::json;

use super::*;
use crate::language::ast::Victim;
use crate::language::events::EXECUTION;
use crate::language::store::{HIDDEN_DEATH, hidden_death};

/// The stalker kills in secret, telling its victim if `told`. The seer learns a seat's team, the
/// watcher marks a seat, and the crier reveals hidden deaths, of one seat or all of them.
fn table(told: bool) -> Table {
    let mut kill = json!({ "target": { "get": "t" }, "cause": "stalked", "hidden": true });
    if told {
        kill["victim"] = json!("told");
    }
    let pick = json!({ "pick": { "var": "t", "from": { "players": null }, "default": "first" } });
    let rules = rules(json!({
        "roles": {
            "stalker": role("evil", "folk", &["stalk"]),
            "seer": role("good", "folk", &["see", "watch"]),
            "crier": role("good", "folk", &["cry-one", "cry-all"]),
        },
        "abilities": [
            { "ability": { "id": "stalk", "trigger": { "act": { "window": "night" } },
                "body": [pick, { "kill": kill }] } },
            { "ability": { "id": "see", "trigger": { "act": { "window": "night" } },
                "options": { "flags": { "on-malf": "run" } },
                "body": [pick, { "tell": { "to": { "of": ["me"] }, "about": { "get": "t" },
                    "fact": "team", "value": { "attr": { "of": { "get": "t" }, "facet": "team" } } } }] } },
            { "ability": { "id": "watch", "trigger": { "act": { "window": "night" } },
                "body": [pick, { "mark": { "on": { "get": "t" }, "kind": "watched", "until": "dawn" } }] } },
            { "ability": { "id": "cry-one", "trigger": { "act": { "window": "day" } },
                "body": [pick, { "reveal-deaths": { "of": { "of": [{ "get": "t" }] } } }] } },
            { "ability": { "id": "cry-all", "trigger": { "act": { "window": "day" } },
                "body": [{ "reveal-deaths": {} }] } },
        ],
    }));
    Table::new(rules, &["stalker", "seer", "crier"])
}

const STALKER: u16 = 0;
const SEER: u16 = 1;
const CRIER: u16 = 2;

/// The stalker kills the seer in secret at night.
fn stalked(told: bool) -> Table {
    let mut t = table(told);
    t.enter("night");
    t.answer([seat(SEER)]);
    t.act(STALKER, "stalk").unwrap();
    t
}

#[test]
fn a_hidden_kill_is_true_and_marked_hidden_and_nobody_is_told() {
    let t = stalked(false);
    assert!(!t.alive(SEER));
    assert_eq!(hidden_death(&t.state, SeatId(SEER)), Some(Victim::NotTold));
    assert_eq!(
        t.fact(Subject::Seat(SeatId(SEER)), HIDDEN_DEATH.as_str()),
        Value::Map(
            [
                (Name::new("cause").unwrap(), name("stalked")),
                (Name::new("victim").unwrap(), name("not-told")),
            ]
            .into()
        )
    );
    assert_eq!(
        t.raised(&events::DEATH).len(),
        1,
        "the rules hear the death"
    );
    for s in [STALKER, SEER, CRIER] {
        assert_eq!(t.learned(s), [], "seat {s} was told something");
    }
    check_declared_visibility(&t);
}

#[test]
fn a_victim_told_learns_privately_that_it_died() {
    let t = stalked(true);
    assert_eq!(hidden_death(&t.state, SeatId(SEER)), Some(Victim::Told));
    assert_eq!(t.learned_fact(SEER, "alive"), [Value::Bool(false)]);
    for s in [STALKER, CRIER] {
        assert_eq!(t.learned(s), [], "seat {s} was told something");
    }
}

#[test]
fn a_victim_not_told_still_acts_and_its_abilities_malfunction() {
    let mut t = stalked(false);
    // Its look runs, though no host said it may act dead, and the result can be false.
    t.answer([seat(STALKER)]);
    t.act(SEER, "see").unwrap();
    assert_eq!(t.learned_fact(SEER, "team").len(), 1);
    // A malfunctioning ability changes nothing in the game.
    t.answer([seat(CRIER)]);
    t.act(SEER, "watch").unwrap();
    assert!(!t.has_marker(CRIER, "watched"));
}

#[test]
fn a_victim_told_acts_as_the_dead_do_even_when_the_host_would_wake_it() {
    let mut t = stalked(true);
    let act = |t: &mut Table| {
        t.fire(Fire::Act {
            seat: SeatId(SEER),
            ability: Name::new("see").unwrap(),
            even_if_dead: true,
        })
    };
    assert!(matches!(act(&mut t), Err(LangError::NotUsable(_))));
    assert_eq!(t.learned_fact(SEER, "team"), [] as [Value; 0]);
}

#[test]
fn revealing_one_seat_clears_its_hidden_death_alone() {
    let mut t = table(false);
    t.set(Subject::Seat(SeatId(STALKER)), "alive", Value::Bool(false));
    t.set(
        Subject::Seat(SeatId(STALKER)),
        "hidden-death",
        Value::Map([(Name::new("victim").unwrap(), name("not-told"))].into()),
    );
    t.enter("night");
    t.answer([seat(SEER)]);
    // The dead stalker can't act, so kill the seer by hand too.
    t.set(Subject::Seat(SeatId(SEER)), "alive", Value::Bool(false));
    t.set(
        Subject::Seat(SeatId(SEER)),
        "hidden-death",
        Value::Map([(Name::new("victim").unwrap(), name("told"))].into()),
    );
    t.enter("day");
    t.answer([seat(SEER)]);
    t.act(CRIER, "cry-one").unwrap();
    assert_eq!(hidden_death(&t.state, SeatId(SEER)), None);
    assert_eq!(
        hidden_death(&t.state, SeatId(STALKER)),
        Some(Victim::NotTold)
    );
    t.act(CRIER, "cry-all").unwrap();
    assert_eq!(hidden_death(&t.state, SeatId(STALKER)), None);
    assert!(
        !t.alive(STALKER) && !t.alive(SEER),
        "revealing doesn't undo a death"
    );
}

#[test]
fn putting_a_hidden_dead_seat_to_death_reveals_it_and_keeps_the_first_death() {
    let mut t = stalked(false);
    t.enter("day");
    t.fire(Fire::Death {
        victim: SeatId(SEER),
        cause: EXECUTION,
    })
    .unwrap();
    assert_eq!(hidden_death(&t.state, SeatId(SEER)), None);
    assert_eq!(t.raised(&events::DEATH).len(), 1, "no second death");
}
