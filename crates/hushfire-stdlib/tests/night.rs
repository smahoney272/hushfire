//! The night order, played through the engine.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod night_common;

use hushfire_engine::engine::{Rejection, replay, rerun};
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::SeatId;
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::Refusal;
use hushfire_engine::name;
use hushfire_engine::rng::Seed;
use hushfire_engine::state::PhaseStatus;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::night::{ALIVE, CHOOSE};
use night_common::*;

const ANA: u16 = 0; // watcher
const THEO: u16 = 1; // wolf
const KOFI: u16 = 2; // villager
const ROWAN: u16 = 3; // guard
const MINA: u16 = 4; // wolf

fn table() -> Vec<hushfire_engine::id::Name> {
    vec![WATCHER, WOLF, VILLAGER, GUARD, WOLF]
}

fn ordered_game() -> hushfire_engine::engine::Game {
    game(&table(), &table(), settings("ordered", usual_steps()))
}

fn seat(n: u16) -> Viewer {
    Viewer::Seat(SeatId(n))
}

fn refusal(reason: &str) -> Rejection {
    Rejection::Refused(Refusal(hushfire_engine::id::Name::new(reason).unwrap()))
}

#[test]
fn an_ordered_night_opens_a_slot_for_each_step_in_the_packs_order() {
    let game = ordered_game();
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    a.submit(close(2)).unwrap();
    assert_eq!(
        slot_roles(&seen(&a, Viewer::Public)),
        vec![vec!["guard"], vec!["wolf"], vec!["watcher"]]
    );
    assert!(night_events(&seen(&a, Viewer::Public)).contains(&"dawn".to_owned()));
    assert_eq!(
        a.state().phase.current().map(ToString::to_string),
        Some("day".to_owned())
    );
}

#[test]
fn a_listed_role_nobody_holds_still_gets_its_slot() {
    // The guard is on the role list but wasn't dealt.
    let roles = vec![WATCHER, WOLF, VILLAGER, VILLAGER];
    let list = vec![WATCHER, WOLF, VILLAGER, GUARD];
    let game = game(&roles, &list, settings("ordered", usual_steps()));
    let a = start(&game, 1);
    assert_eq!(slot_roles(&seen(&a, Viewer::Public)), vec![vec!["guard"]]);
    // With padding, every living seat is woken in the empty slot all the same.
    for n in 0..4 {
        assert_eq!(
            night_events(&last(&a, seat(n))),
            vec!["announced role-list", "slot-opened", "woken"]
        );
    }
}

#[test]
fn a_role_off_the_list_gets_no_slot() {
    let roles = vec![WATCHER, WOLF, VILLAGER];
    let game = game(&roles, &roles, settings("ordered", usual_steps()));
    let a = start(&game, 1);
    let mut a = a;
    a.submit(close(0)).unwrap();
    assert_eq!(
        slot_roles(&seen(&a, Viewer::Public)),
        vec![vec!["wolf"], vec!["watcher"]]
    );
}

#[test]
fn only_the_seats_holding_a_role_are_woken_for_it_and_wolves_see_each_other() {
    let game = ordered_game();
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap(); // guard's slot ends; wolves wake
    let woken = |n: u16| -> Value {
        last(&a, seat(n))
            .into_iter()
            .find_map(|e| match e {
                PlayerEvent::Module { name, data, .. } if name.as_str() == "woken" => Some(data),
                _ => None,
            })
            .unwrap()
    };
    let pack = Value::List(vec![Value::Seat(SeatId(THEO)), Value::Seat(SeatId(MINA))]);
    assert_eq!(woken(THEO).get(&name!("with")), Some(&pack));
    assert_eq!(woken(MINA).get(&name!("role")), Some(&Value::Name(WOLF)));
    // Everyone else gets a padded wake that names no role and nobody.
    for n in [ANA, KOFI, ROWAN] {
        assert_eq!(woken(n).get(&name!("role")), Some(&Value::Unit));
        assert_eq!(woken(n).get(&name!("with")), Some(&Value::List(vec![])));
    }
    // And the public view has no wakes at all.
    assert!(!night_events(&seen(&a, Viewer::Public)).contains(&"woken".to_owned()));
}

#[test]
fn a_result_waits_for_its_slot_to_close() {
    let game = ordered_game();
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap(); // the watcher's slot opens
    a.submit(choose(ANA, THEO)).unwrap();
    // The choice is echoed, and nothing more.
    assert_eq!(night_events(&last(&a, seat(ANA))), vec!["choice-made"]);
    a.submit(close(2)).unwrap();
    let learned: Vec<_> = last(&a, seat(ANA))
        .into_iter()
        .filter_map(|e| match e {
            PlayerEvent::Learned { about, value, .. } => Some((about, value)),
            _ => None,
        })
        .collect();
    assert_eq!(
        learned,
        vec![(Subject::Seat(SeatId(THEO)), Value::Name(name!("pack")))]
    );
}

#[test]
fn a_choice_can_change_until_the_slot_closes_and_the_last_one_counts() {
    let game = ordered_game();
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    a.submit(choose(ANA, THEO)).unwrap();
    a.submit(choose(ANA, KOFI)).unwrap();
    a.submit(close(2)).unwrap();
    let about: Vec<_> = last(&a, seat(ANA))
        .into_iter()
        .filter_map(|e| match e {
            PlayerEvent::Learned { about, .. } => Some(about),
            _ => None,
        })
        .collect();
    assert_eq!(about, vec![Subject::Seat(SeatId(KOFI))]);
}

#[test]
fn the_guard_resolves_first_so_its_protection_stops_the_wolves() {
    let game = ordered_game();
    let mut a = start(&game, 1);
    a.submit(choose(ROWAN, KOFI)).unwrap();
    a.submit(close(0)).unwrap();
    a.submit(choose(THEO, KOFI)).unwrap();
    a.submit(close(1)).unwrap();
    a.submit(close(2)).unwrap();
    assert_eq!(
        a.state().truth.get(Subject::Seat(SeatId(KOFI)), &ALIVE),
        None
    );
    assert!(
        !night_events(&seen(&a, Viewer::Public)).contains(&"announced alive".to_owned()),
        "nobody died"
    );
}

#[test]
fn a_kill_takes_effect_at_once_but_is_announced_only_at_dawn() {
    let game = ordered_game();
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(choose(MINA, KOFI)).unwrap();
    a.submit(close(1)).unwrap();
    // Dead in the truth...
    assert_eq!(
        a.state().truth.get(Subject::Seat(SeatId(KOFI)), &ALIVE),
        Some(&Value::Bool(false))
    );
    // ...but nobody has been told, Kofi included.
    for viewer in [Viewer::Public, seat(KOFI), seat(ANA)] {
        assert!(!night_events(&seen(&a, viewer)).contains(&"announced alive".to_owned()));
    }
    a.submit(close(2)).unwrap();
    assert!(night_events(&last(&a, Viewer::Public)).contains(&"announced alive".to_owned()));
}

#[test]
fn a_seat_killed_earlier_tonight_can_still_be_chosen_and_still_wakes() {
    let game = ordered_game();
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(choose(THEO, ANA)).unwrap(); // the wolves kill the watcher
    a.submit(close(1)).unwrap();
    // The watcher still wakes: not waking would tell them they died.
    let wakes = night_events(&last(&a, seat(ANA)));
    assert_eq!(wakes, vec!["slot-opened", "woken"]);
    // Refusing a dead target would reveal the death before dawn, so it's allowed.
    a.submit(choose(ANA, KOFI)).unwrap();
}

/// What the watcher was told by the end of a night when the wolves killed `victim`.
fn watcher_learns(game: &hushfire_engine::engine::Game, victim: u16) -> usize {
    let mut a = start(game, 1);
    a.submit(close(0)).unwrap();
    a.submit(choose(THEO, victim)).unwrap();
    a.submit(close(1)).unwrap();
    // Killed or not, they still wake and choose.
    a.submit(choose(ANA, MINA)).unwrap();
    a.submit(close(2)).unwrap();
    let told = night_events(&seen(&a, seat(ANA)));
    told.iter().filter(|e| **e == "learned team").count()
}

#[test]
fn the_pack_says_whether_a_seat_killed_earlier_tonight_still_gets_its_result() {
    assert_eq!(
        watcher_learns(&ordered_game(), ANA),
        1,
        "by default it does"
    );
    let mut steps = usual_steps();
    steps[2] = step(
        &WATCHER,
        vec![("killed-earlier", Value::Name(name!("stops")))],
    );
    let quiet = game(&table(), &table(), settings("ordered", steps));
    assert_eq!(watcher_learns(&quiet, ANA), 0);
    assert_eq!(
        watcher_learns(&quiet, KOFI),
        1,
        "a living watcher's step runs"
    );
}

#[test]
fn wolves_see_each_others_choices_and_nobody_else_does() {
    let game = ordered_game();
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(choose(THEO, KOFI)).unwrap();
    assert_eq!(night_events(&last(&a, seat(MINA))), vec!["choice-made"]);
    assert_eq!(night_events(&last(&a, seat(THEO))), vec!["choice-made"]);
    for viewer in [seat(ANA), seat(KOFI), seat(ROWAN), Viewer::Public] {
        assert_eq!(last(&a, viewer), vec![]);
    }
}

#[test]
fn a_padded_seats_choice_is_echoed_to_it_alone_and_does_nothing() {
    let game = ordered_game();
    let mut a = start(&game, 1);
    // The guard's slot: only Rowan's choice counts. Everyone else was woken too, so refusing them
    // would leave their prompt unanswerable.
    for n in [ANA, THEO, KOFI, MINA] {
        let truth = a.state().truth.clone();
        a.submit(choose(n, KOFI)).unwrap();
        assert_eq!(a.state().truth, truth, "nothing comes of it");
        assert_eq!(night_events(&last(&a, seat(n))), vec!["choice-made"]);
        for other in [ANA, THEO, KOFI, MINA, ROWAN]
            .into_iter()
            .filter(|o| *o != n)
        {
            assert_eq!(last(&a, seat(other)), vec![]);
        }
        assert_eq!(last(&a, Viewer::Public), vec![]);
    }
    a.submit(choose(ROWAN, KOFI)).unwrap();
}

#[test]
fn without_padding_a_seat_that_wasnt_woken_cant_choose() {
    let mut night = settings("ordered", usual_steps());
    let Value::Map(fields) = &mut night else {
        panic!("settings are a map");
    };
    fields.insert(name!("pad"), Value::Bool(false));
    let roles = [WATCHER, WOLF, GUARD];
    let game = game(&roles, &roles, night);
    let mut a = start(&game, 1);
    assert_eq!(a.submit(choose(1, 0)).unwrap_err(), refusal("not-woken"));
}

#[test]
fn a_narrators_answer_is_held_until_the_release_point() {
    let game = ordered_game();
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    // The watcher's slot is open; the Narrator decides Ana's answer by hand.
    a.submit(tell(ANA, KOFI, &TEAM, Value::Name(name!("pack"))))
        .unwrap();
    assert!(
        last(&a, seat(ANA)).is_empty(),
        "told before the slot closed"
    );
    a.submit(close(2)).unwrap();
    assert!(last(&a, seat(ANA)).contains(&PlayerEvent::Learned {
        about: Subject::Seat(SeatId(KOFI)),
        fact: TEAM,
        value: Value::Name(name!("pack")),
    }));
}

#[test]
fn only_the_narrator_or_the_slot_timer_closes_a_slot_and_only_the_open_one() {
    let game = ordered_game();
    let mut a = start(&game, 1);
    let by_seat = command_by(
        Actor::Seat(SeatId(ANA)),
        hushfire_stdlib::night::CLOSE_SLOT,
        Value::Int(0),
    );
    assert_eq!(a.submit(by_seat).unwrap_err(), refusal("not-allowed"));
    let by_host = command_by(
        Actor::Host,
        hushfire_stdlib::night::CLOSE_SLOT,
        Value::Int(0),
    );
    assert_eq!(a.submit(by_host).unwrap_err(), refusal("not-allowed"));
    let by_other_policy = command_by(
        Actor::Policy(name!("random-among-allowed")),
        hushfire_stdlib::night::CLOSE_SLOT,
        Value::Int(0),
    );
    assert_eq!(
        a.submit(by_other_policy).unwrap_err(),
        refusal("not-allowed")
    );
    assert_eq!(a.submit(close(1)).unwrap_err(), refusal("stale-slot"));
    a.submit(timer(0)).unwrap();
    // A timer that fires after the Narrator closed its slot by hand changes nothing.
    assert_eq!(a.submit(timer(0)).unwrap_err(), refusal("stale-slot"));
}

#[test]
fn players_cant_tell_and_unknown_actions_are_refused() {
    let game = ordered_game();
    let mut a = start(&game, 1);
    let told = command_by(
        Actor::Seat(SeatId(ANA)),
        hushfire_stdlib::night::TELL,
        Value::Unit,
    );
    assert_eq!(a.submit(told).unwrap_err(), refusal("not-allowed"));
    let odd = command_by(Actor::Seat(SeatId(ANA)), name!("dance"), Value::Unit);
    assert_eq!(a.submit(odd).unwrap_err(), refusal("unknown-action"));
    let bad = command_by(Actor::Seat(SeatId(ROWAN)), CHOOSE, Value::Seat(SeatId(99)));
    assert_eq!(a.submit(bad).unwrap_err(), refusal("bad-target"));
}

#[test]
fn the_narrator_can_enter_a_choice_for_a_seat() {
    let game = ordered_game();
    let mut a = start(&game, 1);
    let for_rowan = command_by(
        Actor::Facilitator,
        CHOOSE,
        map(vec![
            ("seat", Value::Seat(SeatId(ROWAN))),
            ("target", Value::Seat(SeatId(KOFI))),
        ]),
    );
    a.submit(for_rowan).unwrap();
    assert_eq!(night_events(&last(&a, seat(ROWAN))), vec!["choice-made"]);
    a.submit(close(0)).unwrap();
    // The choice counted: the guard's protection holds.
    a.submit(choose(THEO, KOFI)).unwrap();
    a.submit(close(1)).unwrap();
    let alive = a.state().truth.get(Subject::Seat(SeatId(KOFI)), &ALIVE);
    assert_eq!(alive, None);
}

#[test]
fn a_simultaneous_night_wakes_everyone_at_once_and_resolves_by_priority() {
    // The wolves are listed first, but the guard's tier resolves before theirs.
    let steps = vec![
        step(
            &WOLF,
            vec![
                ("acts", Value::Name(name!("together"))),
                ("priority", Value::Int(2)),
            ],
        ),
        step(&GUARD, vec![("priority", Value::Int(1))]),
        step(&WATCHER, vec![("priority", Value::Int(3))]),
    ];
    let game = game(&table(), &table(), settings("simultaneous", steps));
    let mut a = start(&game, 1);
    assert_eq!(
        slot_roles(&seen(&a, Viewer::Public)),
        vec![vec!["wolf", "guard", "watcher"]]
    );
    a.submit(choose(THEO, ANA)).unwrap();
    a.submit(choose(ROWAN, ANA)).unwrap();
    a.submit(choose(ANA, MINA)).unwrap();
    // Nothing is released before the slot closes, not even the watcher's answer.
    for n in 0..5 {
        assert!(
            !seen(&a, seat(n))
                .iter()
                .any(|e| matches!(e, PlayerEvent::Learned { .. })),
            "seat {n} learned something early"
        );
    }
    a.submit(close(0)).unwrap();
    assert_eq!(
        a.state().truth.get(Subject::Seat(SeatId(ANA)), &ALIVE),
        None
    );
    let ana = last(&a, seat(ANA));
    assert!(ana.contains(&PlayerEvent::Learned {
        about: Subject::Seat(SeatId(MINA)),
        fact: TEAM,
        value: Value::Name(name!("pack")),
    }));
    assert!(night_events(&ana).contains(&"dawn".to_owned()));
}

#[test]
fn steps_can_wake_together_inside_an_ordered_night() {
    let steps = vec![
        step(&GUARD, vec![]),
        step(&WATCHER, vec![("with-previous", Value::Bool(true))]),
        step(&WOLF, vec![("acts", Value::Name(name!("together")))]),
    ];
    let game = game(&table(), &table(), settings("ordered", steps));
    let a = start(&game, 1);
    assert_eq!(
        slot_roles(&seen(&a, Viewer::Public)),
        vec![vec!["guard", "watcher"]]
    );
}

#[test]
fn an_empty_choice_falls_back_to_a_random_seat_when_the_pack_says_so() {
    let steps = vec![step(
        &WOLF,
        vec![
            ("acts", Value::Name(name!("together"))),
            ("default", Value::Name(name!("random"))),
        ],
    )];
    let game = game(&table(), &table(), settings("ordered", steps));
    let mut a = start(&game, 7);
    a.submit(timer(0)).unwrap();
    let dead: Vec<u16> = (0..5)
        .filter(|n| {
            a.state().truth.get(Subject::Seat(SeatId(*n)), &ALIVE) == Some(&Value::Bool(false))
        })
        .collect();
    assert_eq!(dead.len(), 1, "exactly one seat dies");
    assert!(
        ![THEO, MINA].contains(&dead[0]),
        "the wolves never pick themselves"
    );
}

#[test]
fn the_first_night_can_differ_and_the_night_count_goes_on_across_days() {
    let steps = vec![
        step(&WATCHER, vec![("nights", Value::Name(name!("first")))]),
        step(&GUARD, vec![("nights", Value::Name(name!("later")))]),
    ];
    let game = game(&table(), &table(), settings("ordered", steps));
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(Input::Advance {
        by: Actor::Facilitator,
    })
    .unwrap();
    let opened: Vec<(i64, Vec<String>)> = seen(&a, Viewer::Public)
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::Module { name, data, .. } if name.as_str() == "slot-opened" => Some((
                data.get(&name!("night")).unwrap().as_int().unwrap(),
                data.get(&name!("roles"))
                    .unwrap()
                    .as_list()
                    .unwrap()
                    .iter()
                    .map(|r| r.as_name().unwrap().to_string())
                    .collect(),
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        opened,
        vec![
            (1, vec!["watcher".to_owned()]),
            (2, vec!["guard".to_owned()])
        ]
    );
}

#[test]
fn a_night_with_nothing_to_do_ends_at_once() {
    let game = game(&table(), &table(), settings("ordered", vec![]));
    let a = start(&game, 1);
    assert_eq!(
        a.state().phase.current().map(ToString::to_string),
        Some("day".to_owned())
    );
}

#[test]
fn a_planning_slot_opens_the_night_and_wakes_nobody() {
    let night = map(vec![
        ("planning", Value::Bool(true)),
        ("steps", Value::List(usual_steps())),
    ]);
    let game = game(&table(), &table(), night);
    let mut a = start(&game, 1);
    for n in 0..5 {
        assert_eq!(
            night_events(&last(&a, seat(n))),
            vec!["announced role-list", "slot-opened"]
        );
    }
    // The Narrator prepares an answer during planning, released when planning ends.
    a.submit(tell(ANA, THEO, &TEAM, Value::Name(name!("pack"))))
        .unwrap();
    a.submit(close(0)).unwrap();
    assert!(night_events(&last(&a, seat(ANA))).contains(&"learned team".to_owned()));
}

#[test]
fn bad_settings_end_the_night_rather_than_the_game() {
    let game = game(&table(), &table(), Value::Int(3));
    let a = start(&game, 1);
    assert_eq!(
        a.state().phase.current().map(ToString::to_string),
        Some("day".to_owned())
    );
}

#[test]
fn a_night_replays_and_reruns_to_the_same_outcomes() {
    let game = ordered_game();
    let mut a = start(&game, 3);
    a.submit(choose(ROWAN, ANA)).unwrap();
    a.submit(close(0)).unwrap();
    a.submit(choose(MINA, KOFI)).unwrap();
    a.submit(timer(1)).unwrap();
    a.submit(choose(ANA, MINA)).unwrap();
    a.submit(close(2)).unwrap();
    assert_eq!(&replay(a.log()).unwrap(), a.state());
    let report = rerun(&game, a.log(), &Seed::from_u64(3)).unwrap();
    assert_eq!(report.checked, a.log().effective().len());
    assert!(matches!(a.state().phase, PhaseStatus::In { .. }));
}

#[test]
fn the_night_record_is_seen_only_by_truth_viewers() {
    let game = ordered_game();
    let mut a = start(&game, 1);
    a.submit(choose(ROWAN, KOFI)).unwrap();
    for viewer in [Viewer::Public, seat(ROWAN), seat(KOFI)] {
        let json = serde_json::to_string(&a.project(viewer)).unwrap();
        assert!(!json.contains("\"choices\""), "record leaked: {json}");
        assert!(!json.contains("\"held\""), "record leaked: {json}");
    }
}

/// Who sees what, batch by batch, through one ordered night. Each night order event appears only
/// where its visibility allows.
#[test]
fn who_sees_what_through_a_night() {
    let game = ordered_game();
    let mut a = start(&game, 1);
    let steps: Vec<(&str, Input)> = vec![
        ("rowan guards kofi", choose(ROWAN, KOFI)),
        ("guard slot closes", close(0)),
        ("theo picks ana", choose(THEO, ANA)),
        ("wolf slot closes", timer(1)),
        (
            "narrator answers ana",
            tell(ANA, MINA, &TEAM, Value::Name(name!("village"))),
        ),
        ("ana checks mina", choose(ANA, MINA)),
        ("watcher slot closes", close(2)),
    ];
    let viewers = [
        ("public", Viewer::Public),
        ("ana watcher", seat(ANA)),
        ("theo wolf", seat(THEO)),
        ("kofi villager", seat(KOFI)),
        ("rowan guard", seat(ROWAN)),
        ("mina wolf", seat(MINA)),
    ];
    let mut table = Vec::new();
    for (label, input) in steps {
        a.submit(input).unwrap();
        let row: Vec<String> = viewers
            .iter()
            .map(|(who, viewer)| format!("{who}: {}", night_events(&last(&a, *viewer)).join(", ")))
            .collect();
        table.push((label, row));
    }
    insta::assert_debug_snapshot!(table);
}

#[test]
fn a_drop_in_role_the_table_was_told_gets_its_slot_from_the_next_night() {
    // The guard is a drop-in role: off the role list, so its step is left out at first.
    let roles = vec![WATCHER, WOLF, VILLAGER, GUARD];
    let list = vec![WATCHER, WOLF, VILLAGER];
    let game = game(&roles, &list, settings("ordered", usual_steps()));
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    // By day, the Narrator gives seat 3 the guard as a drop-in role, and the table is told.
    a.submit(Input::Edit {
        by: Actor::Facilitator,
        edit: hushfire_engine::input::Edit::Announce {
            about: Subject::Seat(SeatId(3)),
            fact: hushfire_stdlib::setup::DROP_IN_ROLE,
            value: Value::Name(GUARD),
        },
        reason: None,
    })
    .unwrap();
    a.submit(Input::Advance {
        by: Actor::Facilitator,
    })
    .unwrap();
    // The first night had no guard; the second opens with it.
    let slots = slot_roles(&seen(&a, Viewer::Public));
    assert_eq!(slots, vec![vec!["wolf"], vec!["watcher"], vec!["guard"]]);
    assert!(
        night_events(&last(&a, seat(3))).contains(&"woken".to_owned()),
        "the guard wakes"
    );
}
