//! What a host module relies on: taking turns, and knowing what an ability needs.

use std::collections::BTreeSet;

use serde_json::json;

use super::super::ast::Until;
use super::super::survey;
use super::*;
use crate::visibility::Visibility;

/// `watch` can be used at night, `dream` runs when the first night starts, and `doze` has nothing
/// to do with turns.
fn table() -> Table {
    let choose = json!({ "pick": { "var": "t", "from": { "players": null }, "default": "first" } });
    let mark =
        |kind: &str| json!({ "mark": { "on": { "get": "t" }, "kind": kind, "until": "dawn" } });
    let rules = rules(json!({
        "roles": { "owl": role("good", "folk", &["watch", "dream", "doze"]) },
        "abilities": [
            { "ability": { "id": "watch", "trigger": { "act": { "window": "night" } },
                "body": [choose, mark("watched")] } },
            { "ability": { "id": "dream",
                "trigger": { "phase": { "phase": "night", "n": "first" } },
                "body": [choose, mark("dreamt")] } },
            { "ability": { "id": "doze", "trigger": { "event": { "event": "death" } },
                "body": [] } },
        ],
    }));
    Table::new(rules, &["owl", "owl"])
}

/// Enters a phase without firing anything, as a host that runs its own turns does.
fn enter(t: &mut Table, phase: &str) {
    let id = PhaseId::new(phase).unwrap();
    *t.counters.entry(id.0.clone()).or_default() += 1;
    t.commit(vec![Event::PhaseEntered {
        phase: id,
        entry: PhaseEntry::Next,
    }]);
}

fn turn(t: &mut Table, ability: &str, even_if_dead: bool) -> Result<Done, LangError> {
    t.fire(Fire::Turn {
        seat: SeatId(0),
        ability: Name::new(ability).unwrap(),
        even_if_dead,
        copy: 0,
        first: false,
    })
}

/// A turn with one of the seat's copies, maybe as its first night.
fn turn_with(t: &mut Table, ability: &str, copy: usize, first: bool) -> Result<Done, LangError> {
    t.fire(Fire::Turn {
        seat: SeatId(0),
        ability: Name::new(ability).unwrap(),
        even_if_dead: false,
        copy,
        first,
    })
}

#[test]
fn a_turn_runs_an_ability_the_seat_can_use_in_this_phase() {
    let mut t = table();
    enter(&mut t, "night");
    t.answer([seat(1)]);
    turn(&mut t, "watch", false).unwrap();
    assert!(t.has_marker(1, "watched"));
}

#[test]
fn a_turn_in_another_phase_does_nothing() {
    let mut t = table();
    enter(&mut t, "day");
    for ability in ["watch", "dream"] {
        assert_eq!(turn(&mut t, ability, false).unwrap().events, []);
    }
}

#[test]
fn a_turn_keeps_to_the_nights_an_ability_runs_on() {
    let mut t = table();
    enter(&mut t, "night");
    t.answer([seat(1)]);
    assert_ne!(turn(&mut t, "dream", false).unwrap().events, []);
    enter(&mut t, "night");
    assert_eq!(turn(&mut t, "dream", false).unwrap().events, []);
}

#[test]
fn a_turn_can_be_a_seats_own_first_night_on_a_later_night() {
    let mut t = table();
    enter(&mut t, "night");
    enter(&mut t, "night");
    t.answer([seat(1)]);
    assert_ne!(turn_with(&mut t, "dream", 0, true).unwrap().events, []);
    assert!(t.has_marker(1, "dreamt"));
}

#[test]
fn a_seats_own_first_night_keeps_what_runs_on_later_nights() {
    let rules = rules(json!({
        "roles": { "owl": role("good", "folk", &["roost"]) },
        "abilities": [
            { "ability": { "id": "roost",
                "trigger": { "phase": { "phase": "night", "n": "not-first" } },
                "body": [{ "mark": { "on": "me", "kind": "roosted", "until": "dawn" } }] } },
        ],
    }));
    let mut t = Table::new(rules, &["owl"]);
    enter(&mut t, "night");
    enter(&mut t, "night");
    turn_with(&mut t, "roost", 0, true).unwrap();
    assert!(t.has_marker(0, "roosted"));
}

#[test]
fn a_survey_finds_the_roles_a_seat_can_be_owed_a_first_night_as() {
    let rules = rules(json!({
        "roles": { "owl": role("good", "folk", &["named", "worked-out", "skipped", "swapped", "swapped-quietly"]) },
        "abilities": [
            { "ability": { "id": "named", "trigger": { "act": { "window": "any" } },
                "body": [{ "become": { "target": "me", "set": { "role": { "name": "lark" } } } }] } },
            { "ability": { "id": "worked-out", "trigger": { "act": { "window": "any" } },
                "body": [{ "become": { "target": "me",
                    "set": { "role": { "attr": { "facet": "role", "of": "me" } } } } }] } },
            { "ability": { "id": "skipped", "trigger": { "act": { "window": "any" } },
                "body": [{ "become": { "target": "me", "set": { "role": { "name": "wren" } },
                    "on-enter": "skip" } }] } },
            { "ability": { "id": "swapped", "trigger": { "act": { "window": "any" } },
                "body": [{ "swap": { "a": "me", "b": { "lit": { "seat": 0 } }, "facets": ["role"],
                    "on-enter": "night" } }] } },
            { "ability": { "id": "swapped-quietly", "trigger": { "act": { "window": "any" } },
                "body": [{ "swap": { "a": "me", "b": { "lit": { "seat": 0 } },
                    "facets": ["role"] } }] } },
        ],
    }));
    let needs = |id: &str| survey::needs(rules.ability(&Name::new(id).unwrap()).unwrap());
    let lark = Name::new("lark").unwrap();
    assert_eq!(
        needs("named").enters,
        survey::Enters::Named(BTreeSet::from([lark.clone()]))
    );
    assert!(needs("worked-out").enters.includes(&lark));
    assert_eq!(needs("worked-out").enters, survey::Enters::Any);
    assert!(!needs("skipped").enters.includes(&lark));
    assert_eq!(needs("swapped").enters, survey::Enters::Any);
    assert!(!needs("swapped-quietly").enters.includes(&lark));
}

#[test]
fn a_turn_runs_the_copy_the_host_names() {
    let rules = rules(json!({
        "roles": {
            "owl": role("good", "folk", &["hoot"]),
            "lender": role("good", "folk", &["lend"]),
        },
        "abilities": [
            { "ability": { "id": "hoot", "trigger": { "act": { "window": "night" } },
                "signature": { "on-double": "each" },
                "body": [{ "mark": { "on": "src", "kind": "hooted", "until": "dawn" } }] } },
            { "ability": { "id": "lend", "trigger": { "phase": { "phase": "setup" } },
                "body": [{ "grant": { "target": { "lit": { "seat": 0 } }, "ability": { "name": "hoot" } } }] } },
        ],
    }));
    let mut t = Table::new(rules, &["owl", "lender"]);
    t.enter("setup");
    enter(&mut t, "night");
    assert!(!t.has_marker(1, "hooted"));
    turn_with(&mut t, "hoot", 1, false).unwrap();
    assert!(
        t.has_marker(1, "hooted"),
        "the second copy came from the lender"
    );
    assert!(!t.has_marker(0, "hooted"));
    assert_eq!(
        turn_with(&mut t, "hoot", 2, false),
        Err(LangError::NotUsable(Name::new("hoot").unwrap()))
    );
}

#[test]
fn a_host_can_list_what_a_seat_holds_and_how() {
    use super::super::run::{Held, Origin};
    let rules = rules(json!({
        "roles": {
            "owl": role("good", "folk", &["hoot"]),
            "lender": role("good", "folk", &["lend"]),
            "lark": role("good", "folk", &["sing"]),
        },
        "abilities": [
            { "ability": { "id": "hoot", "trigger": { "act": { "window": "night" } } } },
            { "ability": { "id": "sing", "trigger": { "act": { "window": "night" } } } },
            { "ability": { "id": "call", "trigger": { "act": { "window": "night" } } } },
            { "ability": { "id": "lend", "trigger": { "phase": { "phase": "setup" } },
                "body": [{ "grant": { "target": { "lit": { "seat": 0 } }, "ability": { "name": "call" } } }] } },
        ],
    }));
    let mut t = Table::new(rules, &["owl", "lender"]);
    t.set(Subject::Seat(SeatId(0)), "believes", name("lark"));
    t.enter("setup");
    let held = |ability: &str, origin| Held {
        ability: Name::new(ability).unwrap(),
        origin,
        owed: false,
    };
    assert_eq!(
        run::held(&t.rules, &t.state, SeatId(0)),
        [
            held("hoot", Origin::Role),
            held("sing", Origin::Believed),
            held("call", Origin::Granted),
        ]
    );
    assert_eq!(
        run::held(&t.rules, &t.state, SeatId(1)),
        [held("lend", Origin::Role)]
    );
}

#[test]
fn a_dead_seat_gets_a_turn_only_if_the_host_says_so() {
    let mut t = table();
    enter(&mut t, "night");
    t.set(Subject::Seat(SeatId(0)), "alive", Value::Bool(false));
    assert_eq!(turn(&mut t, "watch", false).unwrap().events, []);
    t.answer([seat(1)]);
    turn(&mut t, "watch", true).unwrap();
    assert!(t.has_marker(1, "watched"));
}

#[test]
fn a_dead_seat_activates_an_ability_only_if_the_host_says_so() {
    let mut t = table();
    enter(&mut t, "night");
    t.set(Subject::Seat(SeatId(0)), "alive", Value::Bool(false));
    let act = |t: &mut Table, even_if_dead| {
        t.fire(Fire::Act {
            seat: SeatId(0),
            ability: Name::new("watch").unwrap(),
            even_if_dead,
        })
    };
    assert!(matches!(act(&mut t, false), Err(LangError::NotUsable(_))));
    t.answer([seat(1)]);
    act(&mut t, true).unwrap();
    assert!(t.has_marker(1, "watched"));
}

#[test]
fn abilities_that_wait_for_something_else_take_no_turns() {
    let mut t = table();
    enter(&mut t, "night");
    let doze = Name::new("doze").unwrap();
    assert_eq!(
        turn(&mut t, "doze", false),
        Err(LangError::NotUsable(doze.clone()))
    );
    t.rules.roles.clear();
    assert_eq!(
        turn(&mut t, "watch", false),
        Err(LangError::NotUsable(Name::new("watch").unwrap()))
    );
}

#[test]
fn a_survey_finds_what_an_ability_needs_however_deep() {
    let rules = rules(json!({
        "roles": { "owl": role("good", "folk", &["busy"]) },
        "abilities": [
            { "ability": { "id": "busy", "trigger": { "act": { "window": "any" } },
                "signature": { "targets": [{ "var": "a", "from": { "players": null } }] },
                "body": [{ "if": { "cond": "true", "then": [
                    { "pick": { "var": "b", "from": { "players": null }, "by": "rand" } },
                    { "mark": { "kind": "busy", "until": "dusk" } },
                    { "after": { "when": { "next": { "phase": "day" } }, "body": [
                        { "win": { "who": { "players": null } } }
                    ] } },
                ] } }, { "use": { "ability": "idle", "actor": "me" } }] } },
            { "ability": { "id": "idle", "trigger": { "act": { "window": "any" } } } },
        ],
    }));
    let busy = Name::new("busy").unwrap();
    let idle = Name::new("idle").unwrap();
    let needs = survey::needs(rules.ability(&busy).unwrap());
    let picked: Vec<&str> = needs.picks.iter().map(|p| p.var.as_str()).collect();
    assert_eq!(picked, ["a", "b"]);
    assert_eq!(needs.ends, [Until::Dusk]);
    assert!(needs.later && needs.wins && !needs.calls);
    assert!(needs.uses.contains(&idle));
    assert_eq!(
        survey::needs(rules.ability(&idle).unwrap()),
        survey::Needs::default()
    );
}

#[test]
fn the_versions_of_an_ability_include_what_overrides_make_of_it() {
    let rules = rules(json!({
        "roles": { "owl": role("good", "folk", &["hoot"]) },
        "abilities": [{ "ability": { "id": "hoot", "trigger": { "act": { "window": "any" } } } }],
        "overrides": [{ "ability": "hoot", "when": "true",
            "patch": { "body": [{ "mark": { "kind": "loud" } }] } }],
    }));
    let versions = rules.versions(&Name::new("hoot").unwrap());
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0].body, []);
    assert_eq!(versions[1].body.len(), 1);
    assert_eq!(rules.versions(&Name::new("growl").unwrap()), []);
}

/// A giver that grants seat 0 a copy of `dream`, the owl's first-night ability, when it acts at
/// night, with `on-enter` as given.
fn granting(on_enter: Option<&str>) -> Table {
    let mut grant = json!({ "target": { "lit": { "seat": 0 } }, "ability": { "name": "dream" } });
    if let Some(on_enter) = on_enter {
        grant["on-enter"] = json!(on_enter);
    }
    let rules = rules(json!({
        "roles": {
            "villager": role("good", "folk", &[]),
            "giver": role("good", "folk", &["give"]),
            "owl": role("good", "folk", &["dream"]),
        },
        "abilities": [
            { "ability": { "id": "dream",
                "trigger": { "phase": { "phase": "night", "n": "first" } },
                "body": [{ "mark": { "on": "me", "kind": "dreamt", "until": "game" } }] } },
            { "ability": { "id": "give", "trigger": { "act": { "window": "any" } },
                "body": [{ "grant": grant }] } },
        ],
    }));
    Table::new(rules, &["villager", "giver"])
}

fn owed(t: &Table) -> Vec<bool> {
    let held = run::held(&t.rules, &t.state, SeatId(0));
    held.iter().map(|h| h.owed).collect()
}

#[test]
fn a_first_night_ability_granted_later_is_owed_its_first_night_by_default() {
    let mut t = granting(None);
    enter(&mut t, "night");
    enter(&mut t, "day");
    t.act(1, "give").unwrap();
    assert_eq!(owed(&t), [true]);
    assert!(!t.has_marker(0, "dreamt"), "it waits for a night turn");
    enter(&mut t, "night");
    turn(&mut t, "dream", false).unwrap();
    assert!(t.has_marker(0, "dreamt"));
}

#[test]
fn a_first_night_ability_granted_before_the_first_night_owes_nothing() {
    let mut t = granting(None);
    t.act(1, "give").unwrap();
    assert_eq!(owed(&t), [false]);
    enter(&mut t, "night");
    turn(&mut t, "dream", false).unwrap();
    assert!(t.has_marker(0, "dreamt"), "the first night runs it anyway");
}

#[test]
fn a_late_grant_can_skip_its_first_night_or_apply_it_at_once() {
    let mut skipped = granting(Some("skip"));
    enter(&mut skipped, "night");
    enter(&mut skipped, "day");
    skipped.act(1, "give").unwrap();
    assert_eq!(owed(&skipped), [false]);
    enter(&mut skipped, "night");
    turn(&mut skipped, "dream", false).unwrap();
    assert!(!skipped.has_marker(0, "dreamt"));

    let mut applied = granting(Some("apply"));
    enter(&mut applied, "night");
    enter(&mut applied, "day");
    applied.act(1, "give").unwrap();
    assert_eq!(owed(&applied), [false]);
    assert!(applied.has_marker(0, "dreamt"), "it ran when granted");
}

#[test]
fn a_survey_finds_the_abilities_a_grant_can_owe_a_first_night() {
    let rules = rules(json!({
        "roles": { "owl": role("good", "folk", &["named", "listed", "worked-out", "skipped"]) },
        "abilities": [
            { "ability": { "id": "named", "trigger": { "act": { "window": "any" } },
                "body": [{ "grant": { "target": "me", "ability": { "name": "hoot" } } }] } },
            { "ability": { "id": "listed", "trigger": { "act": { "window": "any" } },
                "body": [{ "grant": { "target": "me",
                    "ability": { "lit": { "list": [{ "name": "hoot" }, { "name": "call" }] } } } }] } },
            { "ability": { "id": "worked-out", "trigger": { "act": { "window": "any" } },
                "body": [
                    { "pick": { "var": "a", "from": { "of": [{ "name": "hoot" }, { "name": "call" }] },
                        "default": "first" } },
                    { "grant": { "target": "me", "ability": { "get": "a" } } }] } },
            { "ability": { "id": "hoot", "trigger": { "act": { "window": "night" } } } },
            { "ability": { "id": "call", "trigger": { "act": { "window": "night" } } } },
            { "ability": { "id": "skipped", "trigger": { "act": { "window": "any" } },
                "body": [{ "grant": { "target": "me", "ability": { "name": "hoot" },
                    "on-enter": "skip" } }] } },
        ],
    }));
    let needs = |id: &str| survey::needs(rules.ability(&Name::new(id).unwrap()).unwrap());
    let named = |names: &[&str]| {
        let names = names.iter().map(|n| Name::new(*n).unwrap());
        survey::Enters::Named(names.collect())
    };
    assert_eq!(needs("named").grants, named(&["hoot"]));
    assert_eq!(needs("listed").grants, named(&["call", "hoot"]));
    assert_eq!(needs("worked-out").grants, survey::Enters::Any);
    assert_eq!(needs("skipped").grants, named(&[]));
}

/// An owl whose `last-word` marks the seat it names, when it learns it died. `dead-ok` lets
/// it act at all, and the filter keeps it to its own death.
fn last_word(dead_ok: bool) -> Table {
    let mine = json!({ "cmp": [{ "field": { "of": "event", "field": "victim" } }, "eq", "me"] });
    let choose = json!({ "pick": { "var": "t", "from": { "players": null }, "default": "first" } });
    let mark = json!({ "mark": { "on": { "get": "t" }, "kind": "named", "until": "dawn" } });
    let rules = rules(json!({
        "roles": {
            "owl": role("good", "folk", &["last-word"]),
            "mouse": role("good", "folk", &[]),
        },
        "abilities": [{ "ability": {
            "id": "last-word",
            "trigger": { "event": { "event": "death-told", "filter": mine } },
            "body": [choose, mark],
            "options": { "flags": { "dead-ok": dead_ok } },
        } }],
    }));
    Table::new(rules, &["owl", "mouse"])
}

#[test]
fn an_ability_hears_its_holder_being_told_it_died() {
    let mut t = last_word(true);
    t.set(Subject::Seat(SeatId(0)), "alive", Value::Bool(false));
    t.answer([seat(1)]);
    t.happen(vec![events::death_told(SeatId(0))]);
    assert!(t.has_marker(1, "named"));
}

#[test]
fn a_death_told_is_only_the_victims_and_needs_dead_ok() {
    let mut other = last_word(true);
    other.set(Subject::Seat(SeatId(1)), "alive", Value::Bool(false));
    other.happen(vec![events::death_told(SeatId(1))]);
    assert!(!other.has_marker(1, "named") && !other.has_marker(0, "named"));

    let mut not_dead_ok = last_word(false);
    not_dead_ok.set(Subject::Seat(SeatId(0)), "alive", Value::Bool(false));
    not_dead_ok.happen(vec![events::death_told(SeatId(0))]);
    assert!(!not_dead_ok.has_marker(1, "named"));
}

#[test]
fn nobody_but_the_truth_sees_a_death_told() {
    let told = events::death_told(SeatId(0));
    assert_eq!(told.visibility(), Visibility::TruthOnly);
    for viewer in [
        Viewer::Public,
        Viewer::Seat(SeatId(0)),
        Viewer::Seat(SeatId(1)),
    ] {
        assert_eq!(told.project(viewer), None, "{viewer:?} saw it");
    }
}
