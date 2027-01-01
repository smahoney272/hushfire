//! The dead at night (E8, ADR 0040): a seat whose death is public wakes only for a step whose
//! ability works while dead, and abilities hear when the table is told of a death.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod night_common;

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::event::{Event, PlayerEvent};
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::language::events::{ABILITIES, DEATH_TOLD};
use hushfire_engine::visibility::Viewer;
use night_common::*;
use serde_json::{Value as Json, json};

const ANA: u16 = 0; // watcher
const THEO: u16 = 1; // wolf
const KOFI: u16 = 2; // villager
const ROWAN: u16 = 3; // guard
const MINA: u16 = 4; // wolf

const TABLE: [hushfire_engine::id::Name; 5] = [WATCHER, WOLF, VILLAGER, GUARD, WOLF];

fn seat(n: u16) -> Viewer {
    Viewer::Seat(hushfire_engine::id::SeatId(n))
}

/// The watcher's look, which works while the watcher is dead if `dead_ok`.
fn looks(dead_ok: bool) -> Json {
    let choose = json!({ "pick": { "var": "seat", "from": { "players": null } } });
    let tell = json!({ "tell": {
        "to": { "of": ["me"] }, "about": { "get": "seat" }, "fact": "team",
        "value": { "attr": { "of": { "get": "seat" }, "facet": "team" } },
    } });
    let night = json!({ "act": { "window": "night" } });
    json!([night, [choose, tell], null, { "flags": { "dead-ok": dead_ok } }])
}

/// The usual night, with these abilities changed.
fn table(changes: &Json) -> Game {
    game_with(
        rules_with(changes),
        &TABLE,
        &TABLE,
        settings("ordered", usual_steps()),
    )
}

/// The wolves kill the watcher on the first night, which everyone is told at dawn, and the next
/// night starts.
fn watcher_killed(a: &mut Authority<'_>) {
    a.submit(close(0)).unwrap();
    a.submit(choose(THEO, ANA)).unwrap();
    a.submit(close(1)).unwrap();
    a.submit(close(2)).unwrap();
    a.submit(Input::Advance {
        by: Actor::Facilitator,
    })
    .unwrap();
}

/// How many times `seat` learned a team.
fn learned_teams(a: &Authority<'_>, n: u16) -> usize {
    let told = night_events(&seen(a, seat(n)));
    told.iter().filter(|e| *e == "learned team").count()
}

/// How many `death-told` events the log holds.
fn deaths_told(a: &Authority<'_>) -> usize {
    let outcomes = a.log().batches().iter().flat_map(|batch| &batch.outcomes);
    let told = |e: &&Event| matches!(e, Event::Module { module, name, .. } if *module == ABILITIES && *name == DEATH_TOLD);
    outcomes.filter(told).count()
}

#[test]
fn a_dead_seat_wakes_for_a_step_whose_ability_works_while_dead() {
    let game = table(&json!({ "watcher-looks": looks(true) }));
    let mut a = start(&game, 1);
    watcher_killed(&mut a);
    // Everyone knows it's dead, so it isn't padded in the other steps.
    assert_eq!(night_events(&last(&a, seat(ANA))), ["slot-opened"]);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    assert_eq!(night_events(&last(&a, seat(ANA))), ["slot-opened", "woken"]);
    a.submit(choose(ANA, KOFI)).unwrap();
    a.submit(close(2)).unwrap();
    assert_eq!(learned_teams(&a, ANA), 1);
}

#[test]
fn a_dead_seat_without_one_stays_asleep() {
    let game = table(&json!({ "watcher-looks": looks(false) }));
    let mut a = start(&game, 1);
    watcher_killed(&mut a);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    assert_eq!(night_events(&last(&a, seat(ANA))), ["slot-opened"]);
    assert!(
        a.submit(choose(ANA, KOFI)).is_err(),
        "it isn't awake to choose"
    );
    a.submit(close(2)).unwrap();
    assert_eq!(learned_teams(&a, ANA), 0);
}

#[test]
fn a_dead_seat_woken_for_one_ability_uses_only_that_one() {
    // The watcher also holds a second night ability that doesn't work while dead.
    let mark = json!({ "mark": { "on": { "get": "seat" }, "kind": "watched", "until": "dawn" } });
    let pick = json!({ "pick": { "var": "seat", "from": { "players": null } } });
    let game = table(&json!({
        "watcher-looks": looks(true),
        "watcher-marks": [{ "act": { "window": "night" } }, [pick, mark]],
    }));
    let mut a = start(&game, 1);
    watcher_killed(&mut a);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    a.submit(choose(ANA, KOFI)).unwrap();
    a.submit(close(2)).unwrap();
    let markers = a.state().truth.get(
        hushfire_engine::layers::Subject::Seat(hushfire_engine::id::SeatId(KOFI)),
        &hushfire_engine::id::Fact(hushfire_engine::name!("markers")),
    );
    assert!(
        markers.is_none_or(|m| m.as_list().is_none_or(<[_]>::is_empty)),
        "the mark needs a living watcher"
    );
}

/// The watcher howls when it learns it died: an ability that hears `death-told`.
fn last_howl() -> Json {
    let mine = json!({ "cmp": [{ "field": { "of": "event", "field": "victim" } }, "eq", "me"] });
    json!([
        { "event": { "event": "death-told", "filter": mine } },
        [{ "emit": { "event": "howl" } }],
        null,
        { "flags": { "dead-ok": true } },
    ])
}

fn howls(events: &[PlayerEvent]) -> usize {
    let howl = |e: &&PlayerEvent| {
        matches!(e, PlayerEvent::Module { module, name, .. }
            if *module == ABILITIES && name.as_str() == "howl")
    };
    events.iter().filter(howl).count()
}

#[test]
fn a_death_is_told_when_its_released_not_when_it_happens() {
    let game = table(&json!({ "watcher-howls": last_howl() }));
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(choose(THEO, ANA)).unwrap();
    a.submit(close(1)).unwrap();
    assert_eq!(deaths_told(&a), 0, "the wolves' kill waits for dawn");
    assert_eq!(howls(&seen(&a, Viewer::Public)), 0);
    a.submit(close(2)).unwrap();
    assert_eq!(deaths_told(&a), 1);
    // What the ability did comes out with the death.
    let dawn = last(&a, Viewer::Public);
    assert_eq!(howls(&dawn), 1);
    assert!(night_events(&dawn).contains(&"announced alive".to_owned()));
}

#[test]
fn nobody_at_the_table_sees_a_death_told() {
    let game = table(&json!({ "watcher-howls": last_howl() }));
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(choose(THEO, ANA)).unwrap();
    a.submit(close(1)).unwrap();
    a.submit(close(2)).unwrap();
    for viewer in [
        Viewer::Public,
        seat(ANA),
        seat(THEO),
        seat(KOFI),
        seat(ROWAN),
        seat(MINA),
    ] {
        let told = seen(&a, viewer)
            .into_iter()
            .any(|e| matches!(e, PlayerEvent::Module { name, .. } if name == DEATH_TOLD));
        assert!(!told, "{viewer:?} saw it");
    }
}

#[test]
fn a_death_undone_before_dawn_is_never_told() {
    let bring_back = json!([
        { "act": { "window": "night" } },
        [
            { "pick": { "var": "seat", "from": { "players": null } } },
            { "become": {
                "target": { "get": "seat" }, "set": { "alive": { "lit": { "bool": true } } },
            } },
        ],
    ]);
    let game = table(&json!({ "watcher-looks": bring_back }));
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(choose(THEO, KOFI)).unwrap();
    a.submit(close(1)).unwrap();
    a.submit(choose(ANA, KOFI)).unwrap();
    a.submit(close(2)).unwrap();
    assert_eq!(deaths_told(&a), 0);
}

/// The wolves' kill, hidden from the table: its victim is told if `victim` is `told`.
fn hidden_kills(victim: &str) -> Json {
    let choose = json!({ "pick": { "var": "seat", "from": { "players": null } } });
    let kill = json!({ "kill": {
        "target": { "get": "seat" }, "cause": "wolves", "hidden": true, "victim": victim,
    } });
    json!([{ "act": { "window": "night" } }, [choose, kill]])
}

/// Whether `viewer` knows `n` is dead.
fn known_dead(a: &Authority<'_>, viewer: Viewer, n: u16) -> bool {
    let known = match a.project(viewer) {
        hushfire_engine::projection::Projection::Seat(v) => v.known,
        hushfire_engine::projection::Projection::Public(v) => v.known,
        hushfire_engine::projection::Projection::Truth(_) => panic!("not a player's view"),
    };
    known.iter().any(|k| {
        k.about == hushfire_engine::layers::Subject::Seat(hushfire_engine::id::SeatId(n))
            && k.fact.0.as_str() == "alive"
            && k.value == hushfire_engine::value::Value::Bool(false)
    })
}

#[test]
fn a_hidden_kill_is_never_told_at_dawn_and_its_victim_wakes_as_before() {
    let game = table(&json!({ "wolf-kills": hidden_kills("not-told") }));
    let mut a = start(&game, 1);
    watcher_killed(&mut a);
    for v in [seat(ANA), seat(THEO), seat(KOFI), Viewer::Public] {
        assert!(!known_dead(&a, v, ANA), "{v:?} was told");
    }
    assert_eq!(deaths_told(&a), 0);
    // The next night it's woken and padded like a living seat, and still gets a result.
    assert_eq!(night_events(&last(&a, seat(ANA))), ["slot-opened", "woken"]);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    a.submit(choose(ANA, KOFI)).unwrap();
    a.submit(close(2)).unwrap();
    assert_eq!(
        learned_teams(&a, ANA),
        1,
        "a result comes, which may be false"
    );
}

#[test]
fn a_hidden_victim_told_learns_it_alone_and_its_ability_does_nothing() {
    let game = table(&json!({ "wolf-kills": hidden_kills("told") }));
    let mut a = start(&game, 1);
    watcher_killed(&mut a);
    assert!(known_dead(&a, seat(ANA), ANA));
    for v in [seat(THEO), seat(KOFI), Viewer::Public] {
        assert!(!known_dead(&a, v, ANA), "{v:?} was told");
    }
    // Still woken, so nobody sees it skipped, but its look does nothing.
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    assert_eq!(night_events(&last(&a, seat(ANA))), ["slot-opened", "woken"]);
    a.submit(choose(ANA, KOFI)).unwrap();
    a.submit(close(2)).unwrap();
    assert_eq!(learned_teams(&a, ANA), 0);
}
