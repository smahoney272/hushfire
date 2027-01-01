//! A night turn that asks another seat, such as for its consent (X2, ADR 0039): the slot waits
//! for that seat's answer on its own screen, or the Narrator's for it, and only that seat and the
//! Narrator learn it was asked.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod night_common;

use std::sync::Arc;

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::language::events::ABILITIES;
use hushfire_engine::module::Module;
use hushfire_engine::name;
use hushfire_engine::screen::message::PromptAnswer;
use hushfire_engine::screen::prompt::{Answer, Prompt, PromptKind};
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::night::{
    ANSWER, DECIDE, MODULE, NIGHT_ANSWERED, NIGHT_ASK_WITHDRAWN, NIGHT_ASKED, NightOrder,
};
use night_common::*;
use serde_json::{Value as Json, json};

const ANA: u16 = 0; // watcher
const THEO: u16 = 1; // wolf
const KOFI: u16 = 2; // villager
const ROWAN: u16 = 3; // guard
const MINA: u16 = 4; // wolf

const TABLE: [Name; 5] = [WATCHER, WOLF, VILLAGER, GUARD, WOLF];

/// The guard asks the seat it chooses whether it agrees, and howls if it does. The slot is
/// released at its end.
fn agrees() -> Json {
    json!({ "guard-protects": [{ "act": { "window": "night" } }, [
        { "pick": { "var": "seat", "from": { "players": null } } },
        { "pick": { "var": "yes", "from": { "of": [{ "name": "yes" }, { "name": "no" }] },
                    "by": { "seat": { "get": "seat" } } } },
        { "if": { "cond": { "cmp": [{ "get": "yes" }, "eq", { "name": "yes" }] },
                  "then": [{ "emit": { "event": "howl" } }] } },
    ]] })
}

fn table(narrator: bool) -> Game {
    let Value::Map(mut settings) = settings("ordered", usual_steps()) else {
        unreachable!("settings are a map");
    };
    if narrator {
        settings.insert(name!("narrator-choices"), Value::Name(name!("ask")));
    }
    game_with(rules_with(&agrees()), &TABLE, &TABLE, Value::Map(settings))
}

fn seat(n: u16) -> Viewer {
    Viewer::Seat(SeatId(n))
}

fn chooses(by: u16, target: u16) -> Input {
    command_by(
        Actor::Seat(SeatId(by)),
        name!("choose"),
        Value::Seat(SeatId(target)),
    )
}

fn answers(by: u16, answer: &str) -> Input {
    command_by(
        Actor::Seat(SeatId(by)),
        ANSWER,
        Value::Name(Name::new(answer).unwrap()),
    )
}

fn decides(answer: &str) -> Input {
    command_by(
        Actor::Facilitator,
        DECIDE,
        Value::Name(Name::new(answer).unwrap()),
    )
}

fn named(a: &Authority<'_>, viewer: Viewer, name: &Name) -> Vec<Value> {
    seen(a, viewer)
        .into_iter()
        .filter_map(|e| match e {
            PlayerEvent::Module {
                module,
                name: n,
                data,
            } if module == MODULE && n == *name => Some(data),
            _ => None,
        })
        .collect()
}

fn howls(a: &Authority<'_>, viewer: Viewer) -> usize {
    seen(a, viewer)
        .iter()
        .filter(|e| {
            matches!(e, PlayerEvent::Module { module, name, .. }
            if *module == ABILITIES && name.as_str() == "howl")
        })
        .count()
}

fn prompts(a: &Authority<'_>, n: u16) -> Vec<Prompt> {
    a.view(seat(n)).you.unwrap().prompts
}

fn asked_prompt(a: &Authority<'_>, n: u16) -> Option<Prompt> {
    prompts(a, n)
        .into_iter()
        .find(|p| p.label.as_str() == NIGHT_ASKED.as_str())
}

/// Everyone but the Narrator, and the seat asked.
fn others() -> [Viewer; 5] {
    [
        Viewer::Public,
        seat(ANA),
        seat(THEO),
        seat(ROWAN),
        seat(MINA),
    ]
}

/// The guard chooses Kofi and the slot closes: Kofi is asked.
fn asked(game: &Game) -> Authority<'_> {
    let mut a = start(game, 1);
    a.submit(chooses(ROWAN, KOFI)).unwrap();
    a.submit(close(0)).unwrap();
    a
}

#[test]
fn the_slot_waits_and_only_the_seat_asked_learns_it_was() {
    let game = table(true);
    let a = asked(&game);
    let to_kofi = named(&a, seat(KOFI), &NIGHT_ASKED);
    assert_eq!(to_kofi.len(), 1);
    let data = &to_kofi[0];
    assert_eq!(data.get(&name!("seat")), Some(&Value::Seat(SeatId(KOFI))));
    assert_eq!(data.get(&name!("by")), Some(&Value::Seat(SeatId(ROWAN))));
    assert_eq!(
        data.get(&name!("ability")),
        Some(&Value::Name(name!("guard-protects")))
    );
    for viewer in others() {
        assert_eq!(named(&a, viewer, &NIGHT_ASKED), [], "{viewer:?}");
        let view = serde_json::to_string(&a.view(viewer)).unwrap();
        assert!(
            !view.contains("night-asked"),
            "{viewer:?} sees the question"
        );
    }
    // The slot waits: the wolves aren't woken yet, and nothing came of the guard's turn.
    assert_eq!(howls(&a, Viewer::Public), 0);
    assert_eq!(named(&a, Viewer::Public, &name!("slot-opened")).len(), 1);
    // Kofi answers on their own screen, with yes or no.
    let prompt = asked_prompt(&a, KOFI).unwrap();
    let PromptKind::ChooseOptions { choices, .. } = &prompt.kind else {
        panic!("Kofi chooses yes or no");
    };
    let ids: Vec<&str> = choices.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["no", "yes"], "in canonical order");
    for other in [ANA, THEO, ROWAN, MINA] {
        assert!(asked_prompt(&a, other).is_none(), "seat {other} is asked");
    }
    // The Narrator can answer for Kofi.
    let narrator = a.view(Viewer::Truth).narrator.unwrap();
    assert!(narrator.prompts.iter().any(|p| p.label == DECIDE));
}

#[test]
fn the_seat_asked_answers_and_the_slot_goes_on() {
    let game = table(true);
    let mut a = asked(&game);
    let refusal = a.submit(answers(ANA, "yes")).unwrap_err();
    assert!(format!("{refusal:?}").contains("not-asked"), "{refusal:?}");
    a.submit(answers(KOFI, "yes")).unwrap();
    // Released at the slot's end, as before.
    assert_eq!(howls(&a, Viewer::Public), 1);
    let answered = named(&a, seat(KOFI), &NIGHT_ANSWERED);
    assert_eq!(
        answered,
        [map(vec![
            ("seat", Value::Seat(SeatId(KOFI))),
            ("answer", Value::Name(name!("yes"))),
        ])]
    );
    for viewer in others() {
        assert_eq!(named(&a, viewer, &NIGHT_ANSWERED), [], "{viewer:?}");
    }
    assert!(asked_prompt(&a, KOFI).is_none(), "answered");
    let refusal = a.submit(answers(KOFI, "yes")).unwrap_err();
    assert!(format!("{refusal:?}").contains("not-asked"), "{refusal:?}");
}

#[test]
fn a_seat_that_says_no_leaves_the_ability_to_do_nothing() {
    let game = table(true);
    let mut a = asked(&game);
    a.submit(answers(KOFI, "no")).unwrap();
    assert_eq!(howls(&a, Viewer::Public), 0);
    // The slot went on all the same: the next one is open.
    a.submit(close(1)).unwrap();
}

#[test]
fn the_narrator_can_answer_for_the_seat_asked() {
    let game = table(true);
    let mut a = asked(&game);
    a.submit(decides("yes")).unwrap();
    assert_eq!(howls(&a, Viewer::Public), 1);
    // Kofi's screen stops asking, and shows the answer given for them.
    assert_eq!(named(&a, seat(KOFI), &NIGHT_ANSWERED).len(), 1);
    assert!(asked_prompt(&a, KOFI).is_none());
}

#[test]
fn an_answer_the_question_doesnt_offer_is_refused() {
    let game = table(true);
    let mut a = asked(&game);
    let refusal = a.submit(answers(KOFI, "maybe")).unwrap_err();
    assert!(format!("{refusal:?}").contains("bad-answer"), "{refusal:?}");
}

#[test]
fn a_seat_is_asked_on_its_screen_without_a_narrator_too() {
    let game = table(false);
    let mut a = asked(&game);
    assert!(asked_prompt(&a, KOFI).is_some());
    let prompt = asked_prompt(&a, KOFI).unwrap();
    a.answer(
        seat(KOFI),
        &PromptAnswer {
            prompt: prompt.id.clone(),
            for_seat: None,
            answer: Answer::Options(vec![name!("yes")]),
        },
    )
    .unwrap();
    assert_eq!(howls(&a, Viewer::Public), 1);
}

#[test]
fn the_chooser_changing_their_mind_withdraws_the_question() {
    let game = table(true);
    let mut a = asked(&game);
    a.submit(chooses(ROWAN, ANA)).unwrap();
    assert_eq!(
        named(&a, seat(KOFI), &NIGHT_ASK_WITHDRAWN),
        [map(vec![("seat", Value::Seat(SeatId(KOFI)))])]
    );
    for viewer in [Viewer::Public, seat(ANA), seat(ROWAN)] {
        assert_eq!(named(&a, viewer, &NIGHT_ASK_WITHDRAWN), [], "{viewer:?}");
    }
    assert!(asked_prompt(&a, KOFI).is_none());
    let refusal = a.submit(answers(KOFI, "yes")).unwrap_err();
    assert!(format!("{refusal:?}").contains("not-asked"), "{refusal:?}");
    // Closing again asks Ana instead.
    a.submit(close(0)).unwrap();
    assert_eq!(named(&a, seat(ANA), &NIGHT_ASKED).len(), 1);
    a.submit(answers(ANA, "yes")).unwrap();
    assert_eq!(howls(&a, Viewer::Public), 1);
}

#[test]
fn closing_again_while_waiting_doesnt_ask_twice() {
    let game = table(true);
    let mut a = asked(&game);
    a.submit(timer(0)).unwrap();
    assert_eq!(named(&a, seat(KOFI), &NIGHT_ASKED).len(), 1);
    a.submit(answers(KOFI, "yes")).unwrap();
    assert_eq!(howls(&a, Viewer::Public), 1);
}

#[test]
fn a_turn_may_ask_another_seat_but_not_a_team() {
    let check = |ability: Json| {
        let order = NightOrder::with_rules(Arc::new(rules_with(&ability)));
        let settings = settings("ordered", usual_steps());
        order.check_settings(&PhaseId(name!("night")), &settings)
    };
    assert_eq!(check(agrees()), Ok(()));
    let team = json!({ "guard-protects": [{ "act": { "window": "night" } }, [
        { "pick": { "var": "seat", "from": { "players": null } } },
        { "pick": { "var": "yes", "from": { "of": [{ "name": "yes" }, { "name": "no" }] },
                    "by": { "team": { "name": "pack" } } } },
    ]] });
    let refusal = check(team).unwrap_err();
    assert!(
        refusal.contains("guard-protects asks someone other than its holder or the Narrator"),
        "{refusal}"
    );
}
