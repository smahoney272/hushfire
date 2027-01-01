//! A pack's abilities, run by the night order: when they run, what they change at once, and when
//! players learn about it.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod night_common;

use std::sync::Arc;

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::event::{Event, PlayerEvent};
use hushfire_engine::id::{Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::language::events::{ABILITIES, KILL_ATTEMPT};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::Module;
use hushfire_engine::name;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::night::{ALIVE, NightOrder};
use night_common::*;
use serde_json::{Value as Json, json};

const ANA: u16 = 0; // watcher
const THEO: u16 = 1; // wolf
const KOFI: u16 = 2; // villager
const ROWAN: u16 = 3; // guard
const MINA: u16 = 4; // wolf

const TABLE: [Name; 5] = [WATCHER, WOLF, VILLAGER, GUARD, WOLF];

fn night() -> Json {
    json!({ "act": { "window": "night" } })
}

fn choose_seat() -> Json {
    json!({ "pick": { "var": "seat", "from": { "players": null } } })
}

/// The usual night with these abilities changed.
fn table(changes: &Json) -> Game {
    let settings = settings("ordered", usual_steps());
    game_with(rules_with(changes), &TABLE, &TABLE, settings)
}

/// Why the usual night can't be played with these abilities.
fn refused(changes: &Json) -> String {
    let order = NightOrder::with_rules(Arc::new(rules_with(changes)));
    let settings = settings("ordered", usual_steps());
    let checked = order.check_settings(&PhaseId(name!("night")), &settings);
    checked.err().unwrap_or_default()
}

fn seat(n: u16) -> Viewer {
    Viewer::Seat(SeatId(n))
}

/// Plays a night: these choices in the guard's, the wolves' and the watcher's slots.
fn play(a: &mut Authority<'_>, choices: [Option<(u16, u16)>; 3]) {
    for (slot, choice) in (0..).zip(choices) {
        if let Some((by, target)) = choice {
            a.submit(choose(by, target)).unwrap();
        }
        a.submit(close(slot)).unwrap();
    }
}

/// Starts the next night.
fn next_night(a: &mut Authority<'_>) {
    a.submit(Input::Advance {
        by: Actor::Facilitator,
    })
    .unwrap();
}

/// The names of the events abilities raised, as this viewer saw them.
fn raised(events: &[PlayerEvent]) -> Vec<String> {
    let name = |event: &PlayerEvent| match event {
        PlayerEvent::Module { module, name, .. } if *module == ABILITIES => Some(name.to_string()),
        _ => None,
    };
    events.iter().filter_map(name).collect()
}

/// What everyone was told about who is alive, in order.
fn lives(a: &Authority<'_>) -> Vec<(u16, bool)> {
    seen(a, Viewer::Public)
        .into_iter()
        .filter_map(|event| match event {
            PlayerEvent::Announced {
                about: Subject::Seat(seat),
                fact,
                value,
            } if fact == ALIVE => Some((seat.0, value.as_bool()?)),
            _ => None,
        })
        .collect()
}

fn dead(a: &Authority<'_>, n: u16) -> bool {
    a.state().truth.get(Subject::Seat(SeatId(n)), &ALIVE) == Some(&Value::Bool(false))
}

/// How many times anything tried to kill a seat.
fn attempts(a: &Authority<'_>) -> usize {
    let outcomes = a.log().batches().iter().flat_map(|batch| &batch.outcomes);
    let attempt = |e: &&Event| matches!(e, Event::Module { name, .. } if *name == KILL_ATTEMPT);
    outcomes.filter(attempt).count()
}

#[test]
fn what_an_ability_tells_players_waits_for_its_release_point() {
    // The wolves' results come out at dawn, the guard's when its slot closes.
    let game = table(&json!({
        "wolf-kills": [night(), [{ "emit": { "event": "howl" } }]],
        "guard-protects": [night(), [
            { "emit": { "event": "whisper", "to": { "of": ["me"] } } },
        ]],
    }));
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    for (who, viewer) in [(ROWAN, seat(ROWAN)), (ANA, seat(ANA)), (THEO, seat(THEO))] {
        let whisper = raised(&last(&a, viewer)) == ["whisper"];
        assert_eq!(whisper, who == ROWAN, "only the guard hears it: {who}");
    }
    assert_eq!(raised(&last(&a, Viewer::Public)), [""; 0]);

    a.submit(close(1)).unwrap();
    for viewer in [Viewer::Public, seat(THEO), seat(MINA), seat(ANA)] {
        assert_eq!(raised(&last(&a, viewer)), [""; 0], "{viewer:?} heard it");
    }
    a.submit(close(2)).unwrap();
    for viewer in [Viewer::Public, seat(THEO), seat(MINA), seat(ANA)] {
        assert_eq!(raised(&last(&a, viewer)), ["howl"]);
    }
}

#[test]
fn nobody_sees_how_a_kill_went() {
    let game = table(&json!({}));
    let mut a = start(&game, 1);
    play(&mut a, [Some((ROWAN, KOFI)), Some((THEO, KOFI)), None]);
    assert_eq!(attempts(&a), 1);
    for viewer in [Viewer::Public, seat(THEO), seat(ROWAN), seat(KOFI)] {
        assert_eq!(raised(&seen(&a, viewer)), [""; 0]);
    }
}

#[test]
fn a_seat_brought_back_before_dawn_was_never_known_to_be_dead() {
    let game = table(&json!({
        "watcher-looks": [night(), [choose_seat(), { "become": {
            "target": { "get": "seat" }, "set": { "alive": { "lit": { "bool": true } } },
        } }]],
    }));
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(choose(THEO, KOFI)).unwrap();
    a.submit(close(1)).unwrap();
    assert!(dead(&a, KOFI));
    a.submit(choose(ANA, KOFI)).unwrap();
    a.submit(close(2)).unwrap();
    assert!(!dead(&a, KOFI));
    assert_eq!(lives(&a), []);

    // Brought back the night after, everyone hears of both.
    next_night(&mut a);
    play(&mut a, [None, Some((THEO, KOFI)), None]);
    assert_eq!(lives(&a), [(KOFI, false)]);
    next_night(&mut a);
    play(&mut a, [None, None, Some((ANA, KOFI))]);
    assert_eq!(lives(&a), [(KOFI, false), (KOFI, true)]);
}

#[test]
fn a_death_comes_with_the_fact_the_pack_reveals() {
    let Value::Map(mut settings) = settings("ordered", usual_steps()) else {
        unreachable!("settings are a map");
    };
    settings.insert(name!("reveal"), Value::Name(name!("role")));
    let game = game_with(rules(), &TABLE, &TABLE, Value::Map(settings));
    let mut a = start(&game, 1);
    play(&mut a, [None, Some((THEO, KOFI)), None]);
    let told = night_events(&last(&a, Viewer::Public));
    assert_eq!(told, ["announced alive", "announced role", "dawn"]);
}

#[test]
fn protection_until_dawn_is_gone_the_next_night() {
    let game = table(&json!({}));
    let mut a = start(&game, 1);
    play(&mut a, [Some((ROWAN, KOFI)), Some((THEO, KOFI)), None]);
    assert!(!dead(&a, KOFI));
    next_night(&mut a);
    play(&mut a, [None, Some((THEO, KOFI)), None]);
    assert!(dead(&a, KOFI));
}

#[test]
fn what_lasts_until_dusk_is_gone_when_the_night_starts() {
    let game = table(&json!({
        "guard-protects": [night(), [choose_seat(), { "mark": {
            "on": { "get": "seat" }, "kind": "protected", "until": "dusk",
        } }]],
    }));
    let mut a = start(&game, 1);
    let marks = |a: &Authority<'_>| {
        serde_json::to_string(a.state())
            .unwrap()
            .matches("protected")
            .count()
    };
    let before = marks(&a);
    play(&mut a, [Some((ROWAN, KOFI)), None, None]);
    assert!(marks(&a) > before, "it lasts through the day");
    next_night(&mut a);
    play(&mut a, [None, Some((THEO, KOFI)), None]);
    assert!(dead(&a, KOFI));
}

#[test]
fn seats_acting_together_use_the_ability_once() {
    let game = table(&json!({}));
    let mut a = start(&game, 1);
    play(&mut a, [None, Some((MINA, KOFI)), None]);
    assert_eq!(attempts(&a), 1);
}

#[test]
fn without_a_choice_only_an_ability_that_can_do_without_one_runs() {
    let mut choice = choose_seat();
    choice["pick"]["optional"] = json!(true);
    let howl = json!({ "emit": { "event": "howl" } });
    for (pick, heard) in [(choose_seat(), 0), (choice, 1)] {
        let game = table(&json!({ "wolf-kills": [night(), [pick, howl]] }));
        let mut a = start(&game, 1);
        play(&mut a, [None, None, None]);
        assert_eq!(raised(&seen(&a, Viewer::Public)).len(), heard);
    }
}

#[test]
fn a_choice_the_ability_doesnt_allow_is_taken_and_does_nothing() {
    let mut other = choose_seat();
    other["pick"]["where"] = json!({ "cmp": [{ "get": "seat" }, "ne", "me"] });
    let game = table(&json!({
        "watcher-looks": [night(), [other, { "emit": { "event": "howl" } }]],
    }));
    for (target, heard) in [(ANA, 0), (KOFI, 1)] {
        let mut a = start(&game, 1);
        play(&mut a, [None, None, Some((ANA, target))]);
        assert_eq!(raised(&seen(&a, Viewer::Public)).len(), heard);
    }
}

#[test]
fn an_ability_for_the_start_of_the_night_runs_at_its_roles_step() {
    let game = table(&json!({
        "watcher-looks": [
            { "phase": { "phase": "night", "n": "first" } },
            [{ "emit": { "event": "whisper", "to": { "of": ["me"] } } }],
        ],
    }));
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    assert_eq!(raised(&seen(&a, seat(ANA))), [""; 0]);
    a.submit(close(2)).unwrap();
    assert_eq!(raised(&seen(&a, seat(ANA))), ["whisper"]);
    next_night(&mut a);
    play(&mut a, [None, None, None]);
    assert_eq!(
        raised(&seen(&a, seat(ANA))),
        ["whisper"],
        "first night only"
    );
}

#[test]
fn abilities_a_night_cant_run_are_refused_when_its_settings_are_checked() {
    let kill = json!({ "kill": { "target": { "get": "seat" }, "cause": "wolves" } });
    let pick = |extra: Json| {
        let mut pick = choose_seat();
        pick["pick"]
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        pick
    };
    let another = json!({ "pick": { "var": "other", "from": { "players": null } } });
    for (changes, problem) in [
        (
            json!({ "wolf-kills": [night(), [choose_seat(), another, kill]] }),
            "wolf-kills asks its holder more than once",
        ),
        (
            json!({ "wolf-kills": [night(), [pick(json!({ "by": { "team": { "name": "pack" } } }))]] }),
            "wolf-kills asks someone other than its holder or the Narrator",
        ),
        (
            json!({ "wolf-marks": [night(), [choose_seat()]] }),
            "wolf-kills and wolf-marks both ask for a choice",
        ),
    ] {
        let refusal = refused(&changes);
        assert!(refusal.contains(problem), "{refusal}");
    }
    // A random choice asks nobody.
    let random = pick(json!({ "by": "rand" }));
    let kills = json!({ "wolf-kills": [night(), [random, kill]] });
    assert_eq!(refused(&kills), "");
}

/// The keys of the story lines a viewer gets.
fn story(a: &Authority<'_>, viewer: Viewer) -> Vec<String> {
    let lines = a.story(viewer).into_iter();
    lines.map(|line| line.text.key).collect()
}

#[test]
fn an_event_a_pack_raises_is_in_the_story_of_whoever_saw_it() {
    let game = table(&json!({
        "guard-protects": [night(), [
            { "emit": { "event": "whisper", "to": { "of": ["me"] } } },
        ]],
    }));
    let mut a = start(&game, 1);
    play(&mut a, [None, None, None]);
    for (viewer, heard) in [
        (seat(ROWAN), true),
        (Viewer::Truth, true),
        (seat(ANA), false),
        (Viewer::Public, false),
    ] {
        assert_eq!(story(&a, viewer).contains(&"whisper".to_owned()), heard);
    }
}

#[test]
fn the_narrator_sees_who_will_be_announced_dead() {
    let game = table(&json!({}));
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(choose(THEO, KOFI)).unwrap();
    a.submit(close(1)).unwrap();
    let waiting = a.view(Viewer::Truth).narrator.unwrap().waiting;
    let told: Vec<_> = waiting.iter().map(|w| (w.seat, &w.told.fact)).collect();
    assert_eq!(told, [(None, &ALIVE)]);
    for viewer in [Viewer::Public, seat(KOFI), seat(THEO)] {
        assert!(a.view(viewer).narrator.is_none());
    }
}

#[test]
fn only_the_narrator_sees_who_is_marked() {
    let game = table(&json!({}));
    let mut a = start(&game, 1);
    a.submit(choose(ROWAN, KOFI)).unwrap();
    a.submit(close(0)).unwrap();
    let marked: Vec<u16> = a
        .view(Viewer::Truth)
        .narrator
        .unwrap()
        .seats
        .iter()
        .filter(|s| s.facts.iter().any(|f| f.fact.0.as_str() == "protected"))
        .map(|s| s.seat.0)
        .collect();
    assert_eq!(marked, [KOFI]);
    for viewer in [Viewer::Public, seat(KOFI), seat(ROWAN), seat(THEO)] {
        let view = serde_json::to_string(&a.view(viewer)).unwrap();
        assert!(!view.contains("protected"), "{viewer:?}: {view}");
    }
}
