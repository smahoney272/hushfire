//! Preparing the night, and how its deaths are told
//! ([ADR 0185](../../../docs/adr/0185-preparing-the-night.md)).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod night_common;

use hushfire_engine::engine::{Authority, Game, replay};
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::name;
use hushfire_engine::screen::message::PromptAnswer;
use hushfire_engine::screen::prompt::{Answer, Prompt};
use hushfire_engine::screen::view::{DeathNews, NightAutomation};
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::night::{CLOSE_SLOT, DECIDE, HOLD_DEATHS, PREPARE, set_night, untold_death};
use night_common::*;
use serde_json::{Value as Json, json};

const ANA: u16 = 0; // watcher
const KOFI: u16 = 2; // villager
const TABLE: [Name; 5] = [WATCHER, WOLF, VILLAGER, GUARD, WOLF];

/// The Narrator chooses whom the watcher marks, among the living, and no player chooses anything.
fn narrator_marks() -> Json {
    let alive = json!({ "is": { "of": "it", "facet": "alive", "value": { "lit": { "bool": true } }, "lens": "true" } });
    let who = json!({ "pick": { "var": "seat", "from": { "players": alive }, "by": "fac" } });
    let mark = json!({ "mark": { "on": { "get": "seat" }, "kind": "seen", "until": "dawn" } });
    json!({ "watcher-looks": [{ "act": { "window": "night" } }, [who, mark]] })
}

fn planned(changes: &Json) -> Game {
    table(changes, &[("planning", Value::Bool(true))])
}

fn table(changes: &Json, more: &[(&str, Value)]) -> Game {
    let Value::Map(mut night) = settings("ordered", usual_steps()) else {
        unreachable!("settings are a map");
    };
    night.insert(name!("narrator-choices"), Value::Name(name!("ask")));
    for (key, value) in more {
        night.insert(Name::new(*key).unwrap(), value.clone());
    }
    game_with(rules_with(changes), &TABLE, &TABLE, Value::Map(night))
}

fn prompts(a: &Authority<'_>, label: &Name) -> Vec<Prompt> {
    let narrator = a.view(Viewer::Truth).narrator.unwrap();
    let prompts = narrator.prompts.into_iter();
    prompts.filter(|prompt| prompt.label == *label).collect()
}

fn answer(a: &mut Authority<'_>, prompt: &Prompt, answer: Answer) {
    let prompt = prompt.id.clone();
    let given = PromptAnswer {
        prompt,
        for_seat: None,
        answer,
    };
    a.answer(Viewer::Truth, &given).unwrap();
}

fn press(a: &mut Authority<'_>, label: &Name) {
    let prompt = prompts(a, label).remove(0);
    answer(a, &prompt, Answer::Acknowledge);
}

fn wolves_kill(a: &mut Authority<'_>, seat: u16) {
    let wolf = Actor::Seat(SeatId(1));
    a.submit(command_by(wolf, name!("choose"), Value::Seat(SeatId(seat))))
        .unwrap();
}

/// Closes every slot that's left, up to the last.
fn to_the_last(a: &mut Authority<'_>, kill: Option<u16>) {
    loop {
        let night = a.view(Viewer::Truth).table.night.unwrap();
        if night.roles.contains(&WOLF)
            && let Some(seat) = kill
        {
            wolves_kill(a, seat);
        }
        if night.slot == night.slots {
            return;
        }
        press(a, &CLOSE_SLOT);
    }
}

fn automation(a: &Authority<'_>) -> Option<NightAutomation> {
    let night = a.view(Viewer::Truth).narrator.unwrap().night?;
    night.automation
}

fn thought_alive(a: &Authority<'_>, viewer: Viewer, seat: u16) -> bool {
    let seats = a.view(viewer).table.seats;
    seats.iter().any(|s| s.seat == SeatId(seat) && s.alive)
}

/// The Narrator ends the day, and night falls.
fn day_over() -> Input {
    Input::Advance {
        by: Actor::Facilitator,
    }
}

fn ended(a: &Authority<'_>) -> bool {
    a.view(Viewer::Public).table.night.is_none()
}

/// Everything players have been sent.
fn heard(a: &Authority<'_>) -> Vec<PlayerEvent> {
    let viewers = (0..5).map(|n| Viewer::Seat(SeatId(n)));
    let heard = viewers.flat_map(|viewer| last(a, viewer));
    heard.collect()
}

#[test]
fn deaths_can_wait_for_the_narrator_to_look_them_over() {
    let game = table(&json!({}), &[("deaths", Value::Name(name!("checked")))]);
    let mut a = start(&game, 1);
    to_the_last(&mut a, Some(KOFI));
    press(&mut a, &CLOSE_SLOT);
    assert!(!ended(&a), "the Narrator hasn't seen whose death it is");
    assert!(thought_alive(&a, Viewer::Public, KOFI));
    let closing = prompts(&a, &CLOSE_SLOT).remove(0);
    assert_eq!(closing.wording.key, "end-night-deaths");
    press(&mut a, &CLOSE_SLOT);
    assert!(ended(&a) && !thought_alive(&a, Viewer::Public, KOFI));
}

#[test]
fn a_night_in_which_nobody_dies_waits_for_nothing() {
    let game = table(&json!({}), &[("deaths", Value::Name(name!("checked")))]);
    let mut a = start(&game, 1);
    to_the_last(&mut a, None);
    press(&mut a, &CLOSE_SLOT);
    assert!(ended(&a));
}

#[test]
fn a_death_held_back_is_known_only_to_the_narrator() {
    for by_hand in [false, true] {
        let deaths = if by_hand { "by-hand" } else { "checked" };
        let deaths = Value::Name(Name::new(deaths).unwrap());
        let game = table(&json!({}), &[("deaths", deaths)]);
        let mut a = start(&game, 1);
        to_the_last(&mut a, Some(KOFI));
        press(&mut a, &CLOSE_SLOT);
        if !by_hand {
            press(&mut a, &HOLD_DEATHS);
        }
        assert!(ended(&a));
        let everyone = (0..5).map(|n| Viewer::Seat(SeatId(n)));
        for viewer in everyone.chain([Viewer::Public]) {
            assert!(thought_alive(&a, viewer, KOFI), "{viewer:?} can't know yet");
        }
        assert!(untold_death(a.state(), SeatId(KOFI)));
        assert!(!untold_death(a.state(), SeatId(ANA)));
        assert_eq!(&replay(a.log()).unwrap(), a.state());
    }
}

#[test]
fn the_narrator_changes_how_nights_run_and_players_arent_told() {
    let game = table(&json!({}), &[]);
    let mut a = start(&game, 1);
    let as_set = NightAutomation {
        plans: false,
        deaths: DeathNews::Told,
    };
    assert_eq!(automation(&a), Some(as_set));
    let before = heard(&a);
    a.submit(set_night(Some(true), Some(DeathNews::ByHand)))
        .unwrap();
    let now = NightAutomation {
        plans: true,
        deaths: DeathNews::ByHand,
    };
    assert_eq!(automation(&a), Some(now));
    assert!(
        heard(&a).is_empty() || heard(&a) == before,
        "nothing about it reaches a player"
    );
    assert!(a.submit(set_night(Some(true), None)).is_err());
    let Input::Command(mut command) = set_night(Some(false), None) else {
        unreachable!("it's a command");
    };
    command.actor = Actor::Seat(SeatId(ANA));
    assert!(a.submit(Input::Command(command)).is_err());
    to_the_last(&mut a, Some(KOFI));
    press(&mut a, &CLOSE_SLOT);
    // This night's deaths are already told by hand.
    assert!(ended(&a) && thought_alive(&a, Viewer::Public, KOFI));
}

#[test]
fn an_answer_prepared_before_anyone_wakes_is_used_when_its_turn_comes() {
    let game = planned(&narrator_marks());
    let mut a = start(&game, 1);
    let ready = prompts(&a, &PREPARE);
    assert_eq!(ready.len(), 1);
    assert_eq!(ready[0].current, None);
    answer(&mut a, &ready[0], Answer::Seats(vec![SeatId(ANA)]));
    // They can change their mind until they begin the night, and it's still the same question.
    let again = prompts(&a, &PREPARE).remove(0);
    assert_eq!(again.id, ready[0].id);
    assert_eq!(again.current, Some(Answer::Seats(vec![SeatId(ANA)])));
    answer(&mut a, &again, Answer::Seats(vec![SeatId(KOFI)]));
    let heard = heard(&a);
    let nothing = heard
        .iter()
        .all(|event| !format!("{event:?}").contains("prepare"));
    assert!(nothing, "players hear nothing of it");

    to_the_last(&mut a, None);
    assert_eq!(prompts(&a, &PREPARE), [], "it's too late to prepare");
    press(&mut a, &CLOSE_SLOT);
    assert!(ended(&a), "the Narrator isn't asked again");
    assert_eq!(&replay(a.log()).unwrap(), a.state());
}

#[test]
fn a_question_that_has_changed_is_asked_again_when_its_turn_comes() {
    let game = planned(&narrator_marks());
    let mut a = start(&game, 1);
    let ready = prompts(&a, &PREPARE).remove(0);
    answer(&mut a, &ready, Answer::Seats(vec![SeatId(KOFI)]));
    // Kofi dies first, so there's one fewer to choose from.
    to_the_last(&mut a, Some(KOFI));
    press(&mut a, &CLOSE_SLOT);
    assert!(!ended(&a));
    assert_eq!(prompts(&a, &DECIDE).len(), 1);
}

#[test]
fn what_starts_with_a_players_choice_isnt_prepared() {
    let game = planned(&json!({}));
    let a = start(&game, 1);
    assert_eq!(prompts(&a, &PREPARE), []);
}

#[test]
fn a_night_the_narrator_asked_to_prepare_opens_with_that_step() {
    let game = table(&narrator_marks(), &[]);
    let mut a = start(&game, 1);
    a.submit(set_night(Some(true), None)).unwrap();
    to_the_last(&mut a, None);
    press(&mut a, &CLOSE_SLOT);
    let decide = prompts(&a, &DECIDE).remove(0);
    answer(&mut a, &decide, Answer::Seats(vec![SeatId(KOFI)]));
    assert!(ended(&a));
    a.submit(day_over()).unwrap();
    let night = a.view(Viewer::Public).table.night.unwrap();
    assert!(night.planning);
}
