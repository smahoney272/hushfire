//! Borrowed abilities and first nights (ADR 0024): a seat's granted, copied or stolen abilities
//! wake and act like its own, and a role gained mid-game gets a first night of its own.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod night_common;

use std::sync::Arc;

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{Fact, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::Module;
use hushfire_engine::name;
use hushfire_engine::projection::Projection;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::night::{CHOOSE, MODULE, NightOrder};
use night_common::*;
use serde_json::{Value as Json, json};

const ANA: u16 = 0; // watcher
const THEO: u16 = 1; // wolf
const KOFI: u16 = 2; // villager
const ROWAN: u16 = 3; // guard
const MINA: u16 = 4; // wolf

const TABLE: [Name; 5] = [WATCHER, WOLF, VILLAGER, GUARD, WOLF];

fn seat(n: u16) -> Viewer {
    Viewer::Seat(SeatId(n))
}

fn night() -> Json {
    json!({ "act": { "window": "night" } })
}

/// The usual night, with these settings added to the step for `role`.
fn steps_with(role: &Name, extra: Vec<(&str, Value)>) -> Vec<Value> {
    let mut steps = usual_steps();
    let at = steps
        .iter()
        .position(|s| s.get(&name!("role")) == Some(&Value::Name(role.clone())))
        .unwrap();
    let Value::Map(mut map) = steps.remove(at) else {
        unreachable!("steps are maps");
    };
    for (key, value) in extra {
        map.insert(Name::new(key).unwrap(), value);
    }
    steps.insert(at, Value::Map(map));
    steps
}

/// A game on the usual table where seats hold these borrowed copies.
fn borrowing(changes: &Json, steps: Vec<Value>, grants: &[(u16, &str)]) -> Game {
    let night = settings("ordered", steps);
    game_granting(rules_with(changes), &TABLE, &TABLE, night, &[], grants)
}

/// What each `woken` event in this viewer's last batch says.
fn wakes(a: &Authority<'_>, n: u16) -> Vec<Value> {
    last(a, seat(n))
        .into_iter()
        .filter_map(|event| match event {
            PlayerEvent::Module {
                module, name, data, ..
            } if module == MODULE && name.as_str() == "woken" => Some(data),
            _ => None,
        })
        .collect()
}

/// The roles a seat was woken for in the last batch, padded wakes left out.
fn woken_for(a: &Authority<'_>, n: u16) -> Vec<String> {
    wakes(a, n)
        .iter()
        .filter_map(|data| data.get(&name!("role"))?.as_name().map(ToString::to_string))
        .collect()
}

fn with(data: &Value) -> Vec<u16> {
    let list = data.get(&name!("with")).and_then(Value::as_list);
    list.unwrap_or_default()
        .iter()
        .filter_map(|s| Some(s.as_seat()?.0))
        .collect()
}

/// Seat `by` chooses `target` for its turn `turn` in the open slot.
fn choose_turn(by: u16, turn: i64, target: u16) -> Input {
    command_by(
        Actor::Seat(SeatId(by)),
        CHOOSE,
        map(vec![
            ("turn", Value::Int(turn)),
            ("target", Value::Seat(SeatId(target))),
        ]),
    )
}

/// What a seat has learned about another's team.
fn learned_team(a: &Authority<'_>, n: u16, about: u16) -> Option<Value> {
    let Projection::Seat(view) = a.project(seat(n)) else {
        unreachable!("a seat's projection");
    };
    view.events.into_iter().rev().find_map(|event| match event {
        PlayerEvent::Learned {
            about: Subject::Seat(s),
            fact,
            value,
            ..
        } if s == SeatId(about) && fact == TEAM => Some(value),
        _ => None,
    })
}

fn next_night(a: &mut Authority<'_>) {
    a.submit(Input::Advance {
        by: Actor::Facilitator,
    })
    .unwrap();
}

#[test]
fn a_borrowed_ability_wakes_where_its_role_does() {
    let game = borrowing(&json!({}), usual_steps(), &[(KOFI, "watcher-looks")]);
    let mut a = start(&game, 1);
    assert_eq!(
        woken_for(&a, KOFI),
        [""; 0],
        "the guard's slot isn't Kofi's"
    );
    a.submit(close(0)).unwrap();
    assert_eq!(woken_for(&a, KOFI), [""; 0], "nor the wolves'");
    a.submit(close(1)).unwrap();
    assert_eq!(woken_for(&a, KOFI), ["watcher"]);
    assert_eq!(woken_for(&a, ANA), ["watcher"]);
    a.submit(choose(KOFI, THEO)).unwrap();
    a.submit(close(2)).unwrap();
    assert_eq!(
        learned_team(&a, KOFI, THEO),
        Some(Value::Name(name!("pack")))
    );
}

#[test]
fn a_borrowed_ability_can_wake_with_its_holders_own_role() {
    let steps = steps_with(
        &WATCHER,
        vec![("borrowed", Value::Name(name!("with-holder")))],
    );
    let game = borrowing(
        &json!({}),
        steps,
        &[(ROWAN, "watcher-looks"), (KOFI, "watcher-looks")],
    );
    let mut a = start(&game, 1);
    // The guard holds a role with a step tonight, so its copy wakes there, as a second turn.
    assert_eq!(woken_for(&a, ROWAN), ["guard", "watcher"]);
    let second = &wakes(&a, ROWAN)[1];
    assert_eq!(second.get(&name!("turn")), Some(&Value::Int(1)));
    a.submit(choose(ROWAN, KOFI)).unwrap();
    a.submit(choose_turn(ROWAN, 1, MINA)).unwrap();
    a.submit(close(0)).unwrap();
    assert_eq!(
        learned_team(&a, ROWAN, MINA),
        Some(Value::Name(name!("pack")))
    );
    a.submit(close(1)).unwrap();
    // The villager has no step of its own, so its copy wakes where the watcher's does.
    assert_eq!(woken_for(&a, ROWAN), [""; 0]);
    assert_eq!(woken_for(&a, KOFI), ["watcher"]);
}

#[test]
fn the_narrator_can_choose_for_a_seats_second_turn() {
    let steps = steps_with(
        &WATCHER,
        vec![("borrowed", Value::Name(name!("with-holder")))],
    );
    let game = borrowing(&json!({}), steps, &[(ROWAN, "watcher-looks")]);
    let mut a = start(&game, 1);
    let by_narrator = command_by(
        Actor::Facilitator,
        CHOOSE,
        map(vec![
            ("seat", Value::Seat(SeatId(ROWAN))),
            (
                "target",
                map(vec![
                    ("turn", Value::Int(1)),
                    ("target", Value::Seat(SeatId(THEO))),
                ]),
            ),
        ]),
    );
    a.submit(by_narrator).unwrap();
    a.submit(close(0)).unwrap();
    assert_eq!(
        learned_team(&a, ROWAN, THEO),
        Some(Value::Name(name!("pack")))
    );
}

#[test]
fn a_seat_can_only_choose_for_turns_it_has() {
    let game = borrowing(&json!({}), usual_steps(), &[]);
    let mut a = start(&game, 1);
    assert!(a.submit(choose_turn(ROWAN, 1, KOFI)).is_err());
    a.submit(choose_turn(ROWAN, 0, KOFI)).unwrap();
}

#[test]
fn a_borrower_wakes_alone_in_a_step_taken_together() {
    let game = borrowing(&json!({}), usual_steps(), &[(KOFI, "wolf-kills")]);
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    assert_eq!(woken_for(&a, KOFI), ["wolf"]);
    assert_eq!(
        with(&wakes(&a, KOFI)[0]),
        [0_u16; 0],
        "Kofi isn't shown the pack"
    );
    for wolf in [THEO, MINA] {
        assert_eq!(with(&wakes(&a, wolf)[0]), [THEO, MINA], "nor the pack Kofi");
    }
    // The pack doesn't see Kofi's choice, nor Kofi theirs.
    a.submit(choose(KOFI, ANA)).unwrap();
    assert_eq!(night_events(&last(&a, seat(THEO))), [""; 0]);
    a.submit(choose(THEO, ROWAN)).unwrap();
    assert_eq!(night_events(&last(&a, seat(KOFI))), [""; 0]);
    a.submit(close(1)).unwrap();
    a.submit(close(2)).unwrap();
    for victim in [ANA, ROWAN] {
        let alive = a
            .state()
            .truth
            .get(Subject::Seat(SeatId(victim)), &ALIVE_FACT);
        assert_eq!(alive, Some(&Value::Bool(false)), "seat {victim} died");
    }
}

const ALIVE_FACT: Fact = Fact(name!("alive"));

#[test]
fn a_borrower_can_join_the_group_instead() {
    let steps = steps_with(&WOLF, vec![("borrowers", Value::Name(name!("join")))]);
    let game = borrowing(&json!({}), steps, &[(KOFI, "wolf-kills")]);
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    assert_eq!(with(&wakes(&a, KOFI)[0]), [THEO, KOFI, MINA]);
    assert_eq!(with(&wakes(&a, THEO)[0]), [THEO, KOFI, MINA]);
    a.submit(choose(KOFI, ANA)).unwrap();
    let seen_by_theo = night_events(&last(&a, seat(THEO)));
    assert_eq!(seen_by_theo, ["choice-made"], "the group shares one choice");
}

/// The guard's ability, which tells its holder each time it runs, and runs once per copy.
fn doubled() -> Json {
    json!({ "guard-protects": [
        night(),
        [
            { "pick": { "var": "seat", "from": { "players": null } } },
            { "emit": { "event": "whisper", "to": { "of": ["me"] } } },
        ],
        { "on-double": "each" },
    ] })
}

fn whispers(a: &Authority<'_>, n: u16) -> usize {
    let events = last(a, seat(n));
    let whisper = |e: &&PlayerEvent| matches!(e, PlayerEvent::Module { name, .. } if name.as_str() == "whisper");
    events.iter().filter(whisper).count()
}

#[test]
fn a_doubled_ability_takes_one_choice_and_runs_for_each_copy() {
    let game = borrowing(&doubled(), usual_steps(), &[(ROWAN, "guard-protects")]);
    let mut a = start(&game, 1);
    assert_eq!(woken_for(&a, ROWAN), ["guard"]);
    a.submit(choose(ROWAN, KOFI)).unwrap();
    a.submit(close(0)).unwrap();
    assert_eq!(whispers(&a, ROWAN), 2);
}

#[test]
fn a_doubled_ability_can_take_a_choice_for_each_copy() {
    let steps = steps_with(&GUARD, vec![("doubles", Value::Name(name!("each-choice")))]);
    let game = borrowing(&doubled(), steps, &[(ROWAN, "guard-protects")]);
    let mut a = start(&game, 1);
    assert_eq!(woken_for(&a, ROWAN), ["guard", "guard"]);
    a.submit(choose(ROWAN, KOFI)).unwrap();
    a.submit(close(0)).unwrap();
    assert_eq!(whispers(&a, ROWAN), 1, "the second copy had no choice");
}

/// The guard's ability makes its target a watcher, and the watcher looks on the first night only.
fn recruiting() -> Json {
    json!({ "guard-protects": [night(), [
        { "pick": { "var": "seat", "from": { "players": null } } },
        { "become": { "target": { "get": "seat" }, "set": { "role": { "name": "watcher" } } } },
    ]] })
}

fn first_night_watcher(extra: Vec<(&str, Value)>) -> Vec<Value> {
    let mut extra = extra;
    extra.push(("nights", Value::Name(name!("first"))));
    steps_with(&WATCHER, extra)
}

#[test]
fn a_role_gained_mid_game_gets_a_first_night_of_its_own() {
    let game = borrowing(&recruiting(), first_night_watcher(vec![]), &[]);
    let mut a = start(&game, 1);
    play_night(&mut a, 3);
    next_night(&mut a);
    // Night 2: the guard recruits Kofi, and the watcher's step still has its slot.
    a.submit(choose(ROWAN, KOFI)).unwrap();
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    assert_eq!(woken_for(&a, KOFI), ["watcher"]);
    assert_eq!(woken_for(&a, ANA), [""; 0], "Ana had her first night");
    a.submit(choose(KOFI, THEO)).unwrap();
    a.submit(close(2)).unwrap();
    assert_eq!(
        learned_team(&a, KOFI, THEO),
        Some(Value::Name(name!("pack")))
    );
    let owed = a
        .state()
        .truth
        .get(Subject::Seat(SeatId(KOFI)), &FIRST_NIGHTS);
    assert!(owed.is_none_or(|v| v.as_list().unwrap_or_default().is_empty()));
    // Night 3: nobody is owed a first night, so nobody wakes in it.
    next_night(&mut a);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    assert_eq!(woken_for(&a, KOFI), [""; 0]);
}

/// The guard lends the watcher's look to the seat it picks, with `on-enter` as given.
fn lending(on_enter: Option<&str>) -> Json {
    let mut grant = json!({ "target": { "get": "seat" }, "ability": { "name": "watcher-looks" } });
    if let Some(on_enter) = on_enter {
        grant["on-enter"] = json!(on_enter);
    }
    json!({ "guard-protects": [night(), [
        { "pick": { "var": "seat", "from": { "players": null } } },
        { "grant": grant },
    ]] })
}

/// Whether a seat's granted copies are owed a first night.
fn copies_owed(a: &Authority<'_>, n: u16) -> Vec<bool> {
    let copies = a.state().truth.get(Subject::Seat(SeatId(n)), &GRANTED);
    let copies = copies.and_then(Value::as_list).unwrap_or_default();
    let owed = |c: &Value| c.get(&name!("first-night")) == Some(&Value::Bool(true));
    copies.iter().map(owed).collect()
}

const GRANTED: Fact = Fact(name!("granted"));

#[test]
fn a_first_night_ability_granted_mid_game_gets_its_first_night() {
    let game = borrowing(&lending(None), first_night_watcher(vec![]), &[]);
    let mut a = start(&game, 1);
    play_night(&mut a, 3);
    next_night(&mut a);
    // Night 2: the guard lends Kofi the watcher's look, and the watcher's step keeps its slot.
    a.submit(choose(ROWAN, KOFI)).unwrap();
    a.submit(close(0)).unwrap();
    assert_eq!(copies_owed(&a, KOFI), [true]);
    a.submit(close(1)).unwrap();
    assert_eq!(woken_for(&a, KOFI), ["watcher"]);
    assert_eq!(woken_for(&a, ANA), [""; 0], "Ana had her first night");
    a.submit(choose(KOFI, THEO)).unwrap();
    a.submit(close(2)).unwrap();
    assert_eq!(
        learned_team(&a, KOFI, THEO),
        Some(Value::Name(name!("pack")))
    );
    assert_eq!(copies_owed(&a, KOFI), [false]);
    // Night 3: the copy has had its first night, so Kofi doesn't wake for it again.
    next_night(&mut a);
    play_night(&mut a, 2);
    assert_eq!(woken_for(&a, KOFI), [""; 0]);
}

#[test]
fn a_late_grant_can_skip_its_first_night() {
    let game = borrowing(&lending(Some("skip")), first_night_watcher(vec![]), &[]);
    let mut a = start(&game, 1);
    play_night(&mut a, 3);
    next_night(&mut a);
    a.submit(choose(ROWAN, KOFI)).unwrap();
    play_night(&mut a, 2);
    assert_eq!(copies_owed(&a, KOFI), [false]);
    let opened = slot_roles(&seen(&a, Viewer::Public));
    assert_eq!(
        opened.len(),
        3 + 2,
        "no pack grant owes a first night, so no later slot"
    );
}

const FIRST_NIGHTS: Fact = Fact(name!("first-nights"));

/// Closes the first `slots` slots with nobody choosing.
fn play_night(a: &mut Authority<'_>, slots: i64) {
    for slot in 0..slots {
        a.submit(close(slot)).unwrap();
    }
}

#[test]
fn a_first_night_step_keeps_no_later_slot_when_no_role_can_arrive() {
    let game = borrowing(&json!({}), first_night_watcher(vec![]), &[]);
    let mut a = start(&game, 1);
    play_night(&mut a, 3);
    next_night(&mut a);
    let opened = slot_roles(&seen(&a, Viewer::Public));
    assert_eq!(opened.last().unwrap(), &["guard"]);
    play_night(&mut a, 2);
    let opened = slot_roles(&seen(&a, Viewer::Public));
    assert_eq!(opened.len(), 3 + 2, "two slots on the second night");
}

#[test]
fn a_first_night_step_can_leave_newcomers_out() {
    let steps = first_night_watcher(vec![("newcomers", Value::Name(name!("skip")))]);
    let game = borrowing(&recruiting(), steps, &[]);
    let mut a = start(&game, 1);
    play_night(&mut a, 3);
    next_night(&mut a);
    a.submit(choose(ROWAN, KOFI)).unwrap();
    play_night(&mut a, 2);
    let opened = slot_roles(&seen(&a, Viewer::Public));
    assert_eq!(opened.len(), 3 + 2, "no slot for newcomers");
}

#[test]
fn a_newcomer_in_an_every_night_step_runs_its_first_night_abilities() {
    // The watcher looks only on the first night, by its trigger, in a step every night.
    let changes = json!({
        "guard-protects": recruiting()["guard-protects"],
        "watcher-looks": [
            { "phase": { "phase": "night", "n": "first" } },
            [
                { "pick": { "var": "seat", "from": { "players": null } } },
                { "tell": {
                    "to": { "of": ["me"] }, "about": { "get": "seat" }, "fact": "team",
                    "value": { "attr": { "of": { "get": "seat" }, "facet": "team" } },
                } },
            ],
        ],
    });
    let game = borrowing(&changes, usual_steps(), &[]);
    let mut a = start(&game, 1);
    play_night(&mut a, 3);
    next_night(&mut a);
    a.submit(choose(ROWAN, KOFI)).unwrap();
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    a.submit(choose(KOFI, MINA)).unwrap();
    a.submit(choose(ANA, THEO)).unwrap();
    a.submit(close(2)).unwrap();
    assert_eq!(
        learned_team(&a, KOFI, MINA),
        Some(Value::Name(name!("pack")))
    );
    assert_eq!(
        learned_team(&a, ANA, THEO),
        None,
        "Ana's first night is past"
    );
}

#[test]
fn the_new_step_settings_are_checked() {
    let order = NightOrder::with_rules(Arc::new(rules()));
    let phase = PhaseId(name!("night"));
    for (key, value) in [
        ("borrowed", "here"),
        ("borrowed", "with-holder"),
        ("borrowers", "alone"),
        ("borrowers", "join"),
        ("doubles", "one-choice"),
        ("doubles", "each-choice"),
        ("newcomers", "wake"),
        ("newcomers", "skip"),
    ] {
        let steps = steps_with(&GUARD, vec![(key, Value::Name(Name::new(value).unwrap()))]);
        let checked = order.check_settings(&phase, &settings("ordered", steps));
        assert_eq!(checked, Ok(()), "{key}: {value}");
    }
    let steps = steps_with(&GUARD, vec![("borrowed", Value::Name(name!("anywhere")))]);
    assert!(
        order
            .check_settings(&phase, &settings("ordered", steps))
            .is_err()
    );
}

#[test]
fn a_seat_with_two_turns_gets_a_prompt_for_each() {
    use hushfire_engine::screen::message::PromptAnswer;
    use hushfire_engine::screen::prompt::Answer;

    let steps = steps_with(
        &WATCHER,
        vec![("borrowed", Value::Name(name!("with-holder")))],
    );
    let game = borrowing(&json!({}), steps, &[(ROWAN, "watcher-looks")]);
    let mut a = start(&game, 1);
    let prompts = a.view(seat(ROWAN)).you.unwrap().prompts;
    let ids: Vec<&str> = prompts.iter().map(|p| p.id.0.as_str()).collect();
    assert_eq!(ids.len(), 2);
    assert!(
        ids[0].ends_with("night-1-1") && ids[1].ends_with("night-1-1-1"),
        "{ids:?}"
    );
    let second = PromptAnswer {
        prompt: prompts[1].id.clone(),
        for_seat: None,
        answer: Answer::Seats(vec![SeatId(MINA)]),
    };
    a.answer(seat(ROWAN), &second).unwrap();
    let prompts = a.view(seat(ROWAN)).you.unwrap().prompts;
    assert_eq!(prompts[0].current, None, "the first turn is still open");
    assert!(prompts[1].current.is_some());
    // The Narrator sees both turns, each with the role it uses and its own choice.
    let narrator = a.view(Viewer::Truth).narrator.unwrap();
    let awake = narrator.night.unwrap().awake;
    let rowan: Vec<_> = awake.iter().filter(|w| w.seat == SeatId(ROWAN)).collect();
    let roles: Vec<_> = rowan.iter().map(|w| w.role.clone()).collect();
    assert_eq!(roles, [Some(GUARD), Some(WATCHER)]);
    assert!(rowan[0].chose.is_none() && rowan[1].chose.is_some());
    a.submit(close(0)).unwrap();
    assert_eq!(
        learned_team(&a, ROWAN, MINA),
        Some(Value::Name(name!("pack")))
    );
}

#[test]
fn the_narrator_sees_each_turn_with_the_role_it_uses() {
    let game = borrowing(&json!({}), usual_steps(), &[(KOFI, "wolf-kills")]);
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    let narrator = a.view(Viewer::Truth).narrator.unwrap();
    let awake = narrator.night.unwrap().awake;
    let kofi = awake.iter().find(|w| w.seat == SeatId(KOFI)).unwrap();
    assert_eq!(kofi.role, Some(WOLF));
}
