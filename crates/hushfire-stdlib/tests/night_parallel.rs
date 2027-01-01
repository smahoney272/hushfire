//! Roles that choose at the same time, where that changes nothing
//! ([ADR 0078](../../../docs/adr/0078-choosing-at-the-same-time.md)).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod night_common;

use hushfire_engine::engine::{Authority, Game, Rejection};
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::module::Refusal;
use hushfire_engine::name;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::night::{PACE_CHANGED, RECORD, set_pace};
use night_common::*;
use proptest::prelude::*;
use serde_json::{Value as Json, json};

const TABLE: [Name; 5] = [WATCHER, WOLF, VILLAGER, GUARD, WOLF];

fn night() -> Json {
    json!({ "act": { "window": "night" } })
}

fn pick(extra: &Json) -> Json {
    let mut pick = json!({ "var": "seat", "from": { "players": null } });
    let fields = pick.as_object_mut().unwrap();
    fields.extend(extra.as_object().unwrap().clone());
    json!({ "pick": pick })
}

fn mark(kind: &str) -> Json {
    json!({ "mark": { "on": { "get": "seat" }, "kind": kind, "until": "dawn" } })
}

fn is_alive() -> Json {
    json!({ "cmp": [{ "attr": { "of": { "get": "seat" }, "facet": "alive" } }, "eq", { "lit": { "bool": true } }] })
}

fn tell(to: &Json, fact: &str, value: &Json) -> Json {
    json!({ "tell": { "to": to, "about": { "get": "seat" }, "fact": fact, "value": value } })
}

/// The usual night, with these entries for its steps and `parallel` set.
fn parallel(on: bool, wolves: &[(&str, Value)]) -> Value {
    let mut steps = usual_steps();
    let Value::Map(wolf) = &mut steps[1] else {
        unreachable!("steps are maps");
    };
    for (key, value) in wolves {
        wolf.insert(Name::new(*key).unwrap(), value.clone());
    }
    let Value::Map(mut all) = settings("ordered", steps) else {
        unreachable!("settings are a map");
    };
    all.insert(name!("parallel"), Value::Bool(on));
    Value::Map(all)
}

/// The roles in each of tonight's slots, playing the night through.
fn slots(game: &Game) -> Vec<Vec<Name>> {
    let mut a = start(game, 1);
    let mut slots = Vec::new();
    while let Some(night) = a.view(Viewer::Public).table.night {
        slots.push(night.roles);
        let at = i64::try_from(slots.len() - 1).unwrap();
        a.submit(close(at)).unwrap();
    }
    slots
}

fn slots_with(changes: &Json, wolves: &[(&str, Value)]) -> usize {
    let game = game_with(rules_with(changes), &TABLE, &TABLE, parallel(true, wolves));
    slots(&game).len()
}

#[test]
fn a_night_whose_steps_cant_affect_each_other_has_one_slot() {
    let ordered = game(&TABLE, &TABLE, parallel(false, &[]));
    assert_eq!(slots(&ordered), [vec![GUARD], vec![WOLF], vec![WATCHER]]);
    let together = game(&TABLE, &TABLE, parallel(true, &[]));
    assert_eq!(slots(&together), [vec![GUARD, WOLF, WATCHER]]);
}

#[test]
fn a_step_that_could_change_what_comes_after_keeps_its_own_slot() {
    let become_wolf = json!({ "become": {
        "target": { "get": "seat" }, "set": { "role": { "name": "wolf" } },
    } });
    let kill = json!({ "kill": { "target": { "get": "seat" }, "cause": "wolves" } });
    let kinds = [
        (
            "changes a role",
            json!({ "guard-protects": [night(), [pick(&json!({})), become_wolf]] }),
        ),
        (
            "tells someone else",
            json!({ "guard-protects": [night(), [
            pick(&json!({})),
            tell(&json!({ "of": [{ "get": "seat" }] }), "guarded", &json!({ "lit": { "bool": true } })),
        ]] }),
        ),
        (
            "raises an event",
            json!({ "guard-protects": [night(), [
            pick(&json!({})), json!({ "emit": { "event": "howl" } }),
        ]] }),
        ),
        (
            "asks another seat",
            json!({ "guard-protects": [night(), [pick(&json!({})), {
            "pick": { "var": "yes", "from": { "of": [{ "name": "yes" }, { "name": "no" }] },
                      "by": { "seat": { "get": "seat" } } },
        }]] }),
        ),
    ];
    for (why, changes) in kinds {
        assert_eq!(slots_with(&changes, &[]), 2, "{why}");
    }
    // The wolves' own deaths come out at dawn, but a hidden one is never told.
    let hidden = json!({ "wolf-kills": [night(), [pick(&json!({})), {
        "kill": { "target": { "get": "seat" }, "cause": "wolves", "hidden": true },
    }]] });
    assert_eq!(slots_with(&hidden, &[]), 2);
    // A death told as the wolves' slot closes would leave its seat out of the next.
    let at_once = [("release", Value::Name(name!("slot-end")))];
    assert_eq!(slots_with(&json!({}), &at_once), 2);
    // One that reacts by killing could be set off by the guard, whose slot tells deaths at once.
    let revenge = json!({ "villager-avenges": [
        { "event": { "event": "death" } },
        [{ "each": { "var": "seat", "set": { "of": ["me"] }, "body": [kill] } }],
    ] });
    assert_eq!(slots_with(&revenge, &[]), 2);
}

#[test]
fn nothing_shares_a_slot_where_roles_or_copies_can_change_hands() {
    let turns = json!({ "become": {
        "target": "me", "set": { "role": { "name": "wolf" } },
    } });
    let copy = json!({ "grant": { "target": "me", "ability": { "name": "guard-protects" } } });
    for (id, trigger, step) in [
        (
            "villager-turns",
            json!({ "event": { "event": "death" } }),
            turns,
        ),
        (
            "villager-learns",
            json!({ "act": { "window": "day" } }),
            copy,
        ),
    ] {
        assert_eq!(
            slots_with(&json!({ id: [trigger, [step]] }), &[]),
            3,
            "{id}"
        );
    }
}

#[test]
fn a_step_whose_question_could_change_keeps_its_own_slot() {
    for (why, extra) in [
        ("two seats", json!({ "n": 2 })),
        (
            "a list worked out in play",
            json!({ "from": { "roles": {} } }),
        ),
    ] {
        let looks = json!({ "watcher-looks": [night(), [pick(&extra)]] });
        assert_eq!(slots_with(&looks, &[]), 2, "{why}");
    }
    let later = json!({ "watcher-looks": [night(), [
        { "if": { "cond": { "cmp": [{ "int": 1 }, "eq", { "int": 1 }] }, "then": [pick(&json!({}))] } },
    ]] });
    assert_eq!(slots_with(&later, &[]), 2, "asked after a condition");
    let holds = json!({ "cmp": [{ "int": 1 }, "eq", { "int": 1 }] });
    let guarded = json!({ "watcher-looks": [night(), [pick(&json!({}))], null, {}, holds] });
    assert_eq!(
        slots_with(&guarded, &[]),
        2,
        "asked only if something holds"
    );
    let stops = [("killed-earlier", Value::Name(name!("stops")))];
    assert_eq!(slots_with(&json!({}), &stops), 2, "the dead aren't asked");
    let first = [("priority", Value::Int(-1))];
    assert_eq!(
        slots_with(&json!({}), &first),
        2,
        "it would go before the guard"
    );
}

#[test]
fn the_narrator_can_change_the_pace_from_the_next_night() {
    let game = game(&TABLE, &TABLE, parallel(false, &[]));
    let mut a = start(&game, 1);
    let shown = |a: &Authority<'_>| {
        let narrator = a.view(Viewer::Truth).narrator.unwrap();
        narrator.night.unwrap().parallel
    };
    assert_eq!(shown(&a), Some(false));
    for by in [Actor::Host, Actor::Seat(SeatId(0))] {
        let Input::Command(mut command) = set_pace(true) else {
            unreachable!("it's a command");
        };
        command.actor = by;
        let refused = a.submit(Input::Command(command)).unwrap_err();
        assert_eq!(refused, Rejection::Refused(Refusal(name!("not-allowed"))));
    }
    a.submit(set_pace(true)).unwrap();
    assert_eq!(shown(&a), Some(true));
    let again = a.submit(set_pace(true)).unwrap_err();
    assert_eq!(again, Rejection::Refused(Refusal(name!("no-change"))));
    let told = |event: &PlayerEvent| matches!(event, PlayerEvent::Module { name, .. } if *name == PACE_CHANGED);
    assert!(seen(&a, Viewer::Seat(SeatId(2))).iter().any(told));

    assert_eq!(a.view(Viewer::Public).table.night.unwrap().slots, 3);
    for slot in 0..3 {
        a.submit(close(slot)).unwrap();
    }
    for _ in 0..2 {
        a.submit(Input::Advance {
            by: Actor::Facilitator,
        })
        .unwrap();
        assert_eq!(a.view(Viewer::Public).table.night.unwrap().slots, 1);
        a.submit(close(0)).unwrap();
    }
}

#[test]
fn a_night_with_nothing_to_join_offers_no_choice_of_pace() {
    let looks = json!({ "watcher-looks": [night(), [pick(&json!({ "n": 2 }))]],
                        "wolf-kills": [night(), [pick(&json!({ "n": 2 }))]] });
    let game = game_with(rules_with(&looks), &TABLE, &TABLE, parallel(true, &[]));
    let a = start(&game, 1);
    let narrator = a.view(Viewer::Truth).narrator.unwrap();
    assert_eq!(narrator.night.unwrap().parallel, None);
}

/// Abilities to try in each step, safe or not.
fn abilities() -> impl Strategy<Value = Json> {
    let kill = json!({ "kill": { "target": { "get": "seat" }, "cause": "wolves" } });
    let me = json!({ "of": ["me"] });
    let team = json!({ "attr": { "of": { "get": "seat" }, "facet": "team" } });
    let alive = json!({ "attr": { "of": { "get": "seat" }, "facet": "alive", "lens": "true" } });
    let wolf = json!({ "become": {
        "target": { "get": "seat" }, "set": { "role": { "name": "wolf" } },
    } });
    let turn = |body: Json| json!([night(), [pick(&json!({})), body]]);
    let once =
        |body: Json| json!([night(), [pick(&json!({})), body], null, { "limit": { "uses": 1 } }]);
    let guards = prop::sample::select(vec![
        turn(mark("protected")),
        turn(mark("malfunction")),
        turn(tell(&me, "team", &team)),
        turn(wolf),
        once(mark("protected")),
    ]);
    let wolves = prop::sample::select(vec![
        turn(kill.clone()),
        turn(mark("malfunction")),
        turn(json!({ "if": { "cond": is_alive(), "then": [kill.clone()] } })),
        once(kill),
    ]);
    let watchers = prop::sample::select(vec![
        turn(tell(&me, "team", &team)),
        turn(tell(&me, "alive", &alive)),
        turn(json!({ "if": { "cond": is_alive(), "then": [tell(&me, "team", &team)] } })),
    ]);
    (guards, wolves, watchers).prop_map(|(guard, wolf, watcher)| {
        json!({ "guard-protects": guard, "wolf-kills": wolf, "watcher-looks": watcher })
    })
}

/// Plays two nights, where each seat picks the same whenever it's asked, and says how it came out:
/// the truth, but for the module's own record, and what each seat learned.
fn outcome(game: &Game, picks: &[[u16; 6]; 2]) -> (String, Vec<Vec<PlayerEvent>>) {
    let mut a = start(game, 1);
    for (night, picks) in picks.iter().enumerate() {
        if night > 0 {
            a.submit(Input::Advance {
                by: Actor::Facilitator,
            })
            .unwrap();
        }
        let mut slot = 0;
        while a.view(Viewer::Public).table.night.is_some() {
            for (seat, target) in (0_u16..).zip(picks) {
                // Refused for a seat that isn't awake.
                let _ = a.submit(choose(seat, *target));
            }
            a.submit(close(slot)).unwrap();
            slot += 1;
        }
    }
    let mut truth = a.state().truth.clone();
    truth.game.remove(&RECORD);
    let learned = (0..6)
        .map(|seat| {
            let events = seen(&a, Viewer::Seat(SeatId(seat))).into_iter();
            events
                .filter(|e| {
                    matches!(
                        e,
                        PlayerEvent::Learned { .. } | PlayerEvent::Announced { .. }
                    )
                })
                .collect()
        })
        .collect();
    (format!("{truth:?}"), learned)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 200, ..ProptestConfig::default() })]

    #[test]
    fn choosing_at_the_same_time_comes_out_as_one_at_a_time_does(
        changes in abilities(),
        roles in prop::collection::vec(
            prop::sample::select(vec![WATCHER, GUARD, WOLF, VILLAGER]), 6),
        picks in prop::array::uniform2(prop::array::uniform6(0_u16..6)),
        at_once in any::<bool>(),
    ) {
        let release = if at_once { name!("slot-end") } else { name!("dawn") };
        let wolves = [("release", Value::Name(release))];
        let play = |on| {
            let rules = rules_with(&changes);
            let game = game_with(rules, &roles, &roles, parallel(on, &wolves));
            outcome(&game, &picks)
        };
        prop_assert_eq!(play(false), play(true));
    }
}
