//! What a night turn may ask, and of whom: its holder, for one choice of any kind, and the
//! Narrator, for as many as the ability needs. A slot that needs the Narrator waits for them.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod night_common;

use std::sync::Arc;

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::event::{Event, PlayerEvent};
use hushfire_engine::id::{Fact, FreeTextRef, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Edit, Input};
use hushfire_engine::language::events::ABILITIES;
use hushfire_engine::layers::{Chooser, Subject};
use hushfire_engine::module::Module;
use hushfire_engine::name;
use hushfire_engine::screen::message::PromptAnswer;
use hushfire_engine::screen::prompt::{Answer, Prompt, PromptKind};
use hushfire_engine::screen::text::Detail;
use hushfire_engine::screen::written;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::night::{ALIVE, DECIDE, NIGHT_LEAST, NightOrder};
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

fn pick(var: &str, extra: &Json) -> Json {
    let mut pick = json!({ "var": var, "from": { "players": null } });
    let fields = pick.as_object_mut().unwrap();
    fields.extend(extra.as_object().unwrap().clone());
    json!({ "pick": pick })
}

fn howl() -> Json {
    json!({ "emit": { "event": "howl" } })
}

/// The usual night's settings, with the Narrator making the abilities' choices for the Narrator
/// if `narrator` is set.
fn night_settings(narrator: bool) -> Value {
    let Value::Map(mut settings) = settings("ordered", usual_steps()) else {
        unreachable!("settings are a map");
    };
    if narrator {
        settings.insert(name!("narrator-choices"), Value::Name(name!("ask")));
    }
    Value::Map(settings)
}

fn table(changes: &Json, narrator: bool) -> Game {
    game_with(
        rules_with(changes),
        &TABLE,
        &TABLE,
        night_settings(narrator),
    )
}

fn refused(changes: &Json) -> String {
    let order = NightOrder::with_rules(Arc::new(rules_with(changes)));
    let checked = order.check_settings(&PhaseId(name!("night")), &night_settings(true));
    checked.err().unwrap_or_default()
}

fn seat(n: u16) -> Viewer {
    Viewer::Seat(SeatId(n))
}

fn chooses(by: u16, target: Value) -> Input {
    command_by(Actor::Seat(SeatId(by)), name!("choose"), target)
}

fn decide(answer: Value) -> Input {
    command_by(Actor::Facilitator, DECIDE, answer)
}

fn seats(list: &[u16]) -> Value {
    Value::List(list.iter().map(|n| Value::Seat(SeatId(*n))).collect())
}

fn raised(events: &[PlayerEvent]) -> Vec<String> {
    let name = |event: &PlayerEvent| match event {
        PlayerEvent::Module { module, name, .. } if *module == ABILITIES => Some(name.to_string()),
        _ => None,
    };
    events.iter().filter_map(name).collect()
}

fn dead(a: &Authority<'_>, n: u16) -> bool {
    a.state().truth.get(Subject::Seat(SeatId(n)), &ALIVE) == Some(&Value::Bool(false))
}

/// The kind of the night prompt a seat sees.
fn prompt_kind(a: &Authority<'_>, n: u16) -> PromptKind {
    seat_prompt(a, n).unwrap().kind
}

fn seat_prompt(a: &Authority<'_>, n: u16) -> Option<Prompt> {
    let prompts = a.view(seat(n)).you.unwrap().prompts;
    prompts.into_iter().next()
}

/// A viewer answers a prompt on their screen.
fn answer(a: &mut Authority<'_>, viewer: Viewer, prompt: &Prompt, answer: Answer) {
    let answer = PromptAnswer {
        prompt: prompt.id.clone(),
        for_seat: None,
        answer,
    };
    a.answer(viewer, &answer).unwrap();
}

fn decision(a: &Authority<'_>) -> Option<Prompt> {
    let narrator = a.view(Viewer::Truth).narrator.unwrap();
    let mut prompts = narrator.prompts.into_iter();
    prompts.find(|prompt| prompt.label == DECIDE)
}

/// The kind of the Narrator's decision, if one is waiting.
fn narrator_question(a: &Authority<'_>) -> Option<PromptKind> {
    decision(a).map(|prompt| prompt.kind)
}

#[test]
fn a_turn_can_ask_its_holder_for_two_seats() {
    let two = pick("seats", &json!({ "n": 2 }));
    let game = table(&json!({ "watcher-looks": [night(), [two, howl()]] }), false);
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    let PromptKind::ChooseSeats { least, most, .. } = prompt_kind(&a, ANA) else {
        panic!("the watcher picks seats");
    };
    assert_eq!((least, most), (2, 2));
    a.submit(chooses(ANA, seats(&[KOFI, THEO]))).unwrap();
    a.submit(close(2)).unwrap();
    assert_eq!(raised(&seen(&a, Viewer::Public)), ["howl"]);
}

#[test]
fn a_turn_can_ask_its_holder_for_a_role() {
    let role = json!({ "pick": { "var": "role", "from": { "roles": { "among": "all" } } } });
    let game = table(
        &json!({ "watcher-looks": [night(), [role, howl()]] }),
        false,
    );
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    let PromptKind::ChooseOptions { choices, least, .. } = prompt_kind(&a, ANA) else {
        panic!("the watcher picks a role");
    };
    let ids: Vec<String> = choices.iter().map(|c| c.id.to_string()).collect();
    assert_eq!(ids, ["guard", "villager", "watcher", "wolf"]);
    assert_eq!(least, 1);
    a.submit(chooses(ANA, Value::Name(name!("wolf")))).unwrap();
    a.submit(close(2)).unwrap();
    assert_eq!(raised(&seen(&a, Viewer::Public)), ["howl"]);
}

#[test]
fn a_choice_outside_the_offered_options_is_refused() {
    let role = json!({ "pick": { "var": "role", "from": { "roles": { "among": "all" } } } });
    let game = table(
        &json!({ "watcher-looks": [night(), [role, howl()]] }),
        false,
    );
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    assert!(
        a.submit(chooses(ANA, Value::Name(name!("dragon"))))
            .is_err()
    );
    assert!(a.submit(chooses(ANA, Value::Seat(SeatId(KOFI)))).is_err());
}

#[test]
fn the_narrator_chooses_who_an_ability_kills() {
    let by_narrator = pick("seat", &json!({ "by": "fac" }));
    let kill = json!({ "kill": { "target": { "get": "seat" }, "cause": "wolves" } });
    let game = table(
        &json!({ "wolf-kills": [night(), [by_narrator, kill]] }),
        true,
    );

    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    // The slot waits for the Narrator.
    let Some(PromptKind::ChooseSeats { choices, .. }) = narrator_question(&a) else {
        panic!("the Narrator is asked for a seat");
    };
    assert_eq!(choices.len(), 5);
    assert!(!dead(&a, KOFI));
    let waiting = seat_prompt(&a, ANA).unwrap();
    assert_eq!(waiting.id.0, "night-1-2", "the watcher isn't woken yet");
    for viewer in [Viewer::Public, seat(THEO), seat(MINA), seat(KOFI)] {
        let view = serde_json::to_string(&a.view(viewer)).unwrap();
        assert!(!view.contains("decide"), "{viewer:?} sees the question");
    }

    a.submit(decide(Value::Seat(SeatId(KOFI)))).unwrap();
    assert_eq!(narrator_question(&a), None);
    assert!(dead(&a, KOFI));
    assert!(matches!(
        prompt_kind(&a, ANA),
        PromptKind::ChooseSeats { .. }
    ));
}

/// A game where the guard poisons the watcher, who learns whether a seat is a wolf.
fn poisoned_watcher() -> Game {
    poisoned_watcher_in(night_settings(true))
}

fn poisoned_watcher_in(settings: Value) -> Game {
    let poison =
        json!({ "mark": { "on": { "get": "seat" }, "kind": "malfunction", "until": "dawn" } });
    // The watcher learns whether a seat is a wolf.
    let wolf = json!({ "tell": {
        "to": { "of": ["me"] }, "about": { "get": "seat" }, "fact": "wolf",
        "value": { "test": { "cmp": [
            { "attr": { "of": { "get": "seat" }, "facet": "team" } }, "eq", { "name": "pack" },
        ] } },
    } });
    let changes = json!({
            "guard-protects": [night(), [pick("seat", &json!({})), poison]],
            "watcher-looks": [night(), [pick("seat", &json!({})), wolf]],
    });
    game_with(rules_with(&changes), &TABLE, &TABLE, settings)
}

#[test]
fn a_question_is_asked_before_a_night_waits_for_its_least_length() {
    let Value::Map(mut settings) = night_settings(true) else {
        unreachable!("settings are a map");
    };
    settings.insert(name!("least-seconds"), Value::Int(120));
    let game = poisoned_watcher_in(Value::Map(settings));
    let mut a = start(&game, 1);
    a.submit(chooses(ROWAN, Value::Seat(SeatId(ANA)))).unwrap();
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    a.submit(chooses(ANA, Value::Seat(SeatId(THEO)))).unwrap();
    a.submit(close(2)).unwrap();
    assert!(decision(&a).is_some());
    let least = Input::TimerFired {
        deadline: NIGHT_LEAST,
    };

    // Answered early, the night still waits, with the answer kept for when it ends.
    let night = a.state().phase.clone();
    a.submit(decide(Value::Name(name!("no")))).unwrap();
    assert!(decision(&a).is_none());
    assert_eq!(a.state().phase, night);
    let learned = |a: &Authority<'_>| {
        let events = seen(a, seat(ANA));
        events.iter().any(
            |e| matches!(e, PlayerEvent::Learned { value, .. } if *value == Value::Bool(false)),
        )
    };
    assert!(!learned(&a));
    a.submit(least).unwrap();
    assert_ne!(a.state().phase, night);
    assert!(learned(&a));
}

#[test]
fn the_narrator_picks_the_false_answer_a_malfunctioning_ability_gives() {
    let game = poisoned_watcher();
    let mut a = start(&game, 1);
    a.submit(chooses(ROWAN, Value::Seat(SeatId(ANA)))).unwrap();
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    a.submit(chooses(ANA, Value::Seat(SeatId(THEO)))).unwrap();
    a.submit(close(2)).unwrap();
    let Some(PromptKind::ChooseOptions { choices, .. }) = narrator_question(&a) else {
        panic!("the Narrator picks the false answer");
    };
    let ids: Vec<String> = choices.iter().map(|c| c.id.to_string()).collect();
    assert_eq!(ids, ["no"]);
    let wording = decision(&a).unwrap().wording;
    assert_eq!(wording.key.as_str(), "night-decide-false-info");
    let truth = wording.details.get(&name!("truth"));
    assert_eq!(
        truth,
        Some(&Detail::YesNo(true)),
        "the Narrator is shown it"
    );
    assert_eq!(decision(&a).unwrap().hints, [], "nobody has heard of it");
    assert_eq!(raised(&seen(&a, seat(ANA))), [""; 0]);

    a.submit(decide(Value::Name(name!("no")))).unwrap();
    let learned: Vec<Value> = seen(&a, seat(ANA))
        .into_iter()
        .filter_map(|e| match e {
            PlayerEvent::Learned { value, .. } => Some(value),
            _ => None,
        })
        .collect();
    assert_eq!(learned, [Value::Bool(false)]);
    let outcomes = a.log().batches().iter().flat_map(|batch| &batch.outcomes);
    let chosen: Vec<&Chooser> = outcomes
        .filter_map(|e| match e {
            Event::Told { look, .. } => Some(&look.chosen_by),
            _ => None,
        })
        .collect();
    assert_eq!(
        chosen,
        [&Chooser::Facilitator],
        "the truth records who chose it"
    );
}

#[test]
fn the_narrator_alone_sees_what_was_last_told_about_the_question() {
    let game = poisoned_watcher();
    let mut a = start(&game, 1);
    let theo = Subject::Seat(SeatId(THEO));
    a.submit(Input::Edit {
        by: Actor::Facilitator,
        edit: Edit::Announce {
            about: theo,
            fact: Fact(name!("wolf")),
            value: Value::Bool(true),
        },
        reason: None,
    })
    .unwrap();
    a.submit(chooses(ROWAN, Value::Seat(SeatId(ANA)))).unwrap();
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    a.submit(chooses(ANA, Value::Seat(SeatId(THEO)))).unwrap();
    a.submit(close(2)).unwrap();
    let hints = decision(&a).unwrap().hints;
    let keys: Vec<&str> = hints.iter().map(|hint| hint.key.as_str()).collect();
    assert_eq!(keys, ["hint-table-told"]);
    assert_eq!(
        hints[0].details.get(&name!("value")),
        Some(&Detail::YesNo(true))
    );
    for viewer in [seat(ANA), seat(ROWAN), Viewer::Public] {
        let shown = format!("{:?}{:?}", a.view(viewer), seen(&a, viewer));
        assert!(!shown.contains("hint-"), "{viewer:?}: {shown}");
        assert!(!shown.contains("earlier"), "{viewer:?}: {shown}");
    }
}

#[test]
fn a_decision_the_question_doesnt_offer_is_refused() {
    let by_narrator = pick("seat", &json!({ "by": "fac" }));
    let game = table(
        &json!({ "wolf-kills": [night(), [by_narrator, howl()]] }),
        true,
    );
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    assert!(a.submit(decide(Value::Name(name!("village")))).is_err());
    assert!(a.submit(decide(Value::Seat(SeatId(9)))).is_err());
    // Nothing is waiting once the night moves on, so a decision then is refused too.
    a.submit(decide(Value::Seat(SeatId(THEO)))).unwrap();
    assert!(a.submit(decide(Value::Seat(SeatId(THEO)))).is_err());
}

#[test]
fn without_the_narrator_its_choices_use_their_defaults() {
    let by_narrator = pick("seat", &json!({ "by": "fac" }));
    let game = table(
        &json!({ "wolf-kills": [night(), [by_narrator, howl()]] }),
        false,
    );
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    assert_eq!(narrator_question(&a), None);
    assert!(matches!(
        prompt_kind(&a, ANA),
        PromptKind::ChooseSeats { .. }
    ));
}

#[test]
fn the_slot_timer_waits_for_the_narrator_too() {
    let by_narrator = pick("seat", &json!({ "by": "fac" }));
    let game = table(
        &json!({ "wolf-kills": [night(), [by_narrator, howl()]] }),
        true,
    );
    let mut a = start(&game, 1);
    a.submit(timer(0)).unwrap();
    a.submit(timer(1)).unwrap();
    assert!(narrator_question(&a).is_some());
    a.submit(decide(Value::Seat(SeatId(KOFI)))).unwrap();
    assert_eq!(
        raised(&seen(&a, Viewer::Public)),
        [""; 0],
        "released at dawn"
    );
    a.submit(close(2)).unwrap();
    assert_eq!(raised(&seen(&a, Viewer::Public)), ["howl"]);
}

#[test]
fn a_seat_s_answer_shows_as_its_current_choice() {
    let two = pick("seats", &json!({ "n": 2 }));
    let game = table(&json!({ "watcher-looks": [night(), [two, howl()]] }), false);
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    a.submit(chooses(ANA, seats(&[KOFI, THEO]))).unwrap();
    let current = seat_prompt(&a, ANA).unwrap().current;
    let Some(Answer::Seats(mut chosen)) = current else {
        panic!("the seats chosen show");
    };
    chosen.sort();
    assert_eq!(chosen, [SeatId(THEO), SeatId(KOFI)]);
}

#[test]
fn what_a_turn_may_ask_is_checked_with_the_settings() {
    let kill = json!({ "kill": { "target": { "get": "seat" }, "cause": "wolves" } });
    let another = pick("other", &json!({}));
    for (changes, problem) in [
        (
            json!({ "wolf-kills": [night(), [pick("seat", &json!({})), another, kill]] }),
            "wolf-kills asks its holder more than once",
        ),
        (
            json!({ "wolf-kills": [night(), [pick("seat", &json!({ "by": { "team": { "name": "pack" } } }))]] }),
            "wolf-kills asks someone other than its holder or the Narrator",
        ),
        (
            json!({ "wolf-marks": [night(), [pick("seat", &json!({}))]] }),
            "wolf-kills and wolf-marks both ask for a choice",
        ),
    ] {
        let refusal = refused(&changes);
        assert!(refusal.contains(problem), "{refusal}");
    }
    for allowed in [
        json!({ "wolf-kills": [night(), [pick("seat", &json!({ "n": 2 })), kill]] }),
        json!({ "wolf-kills": [night(), [pick("seat", &json!({ "by": "fac" })), kill]] }),
        json!({ "wolf-kills": [night(), [
            pick("seat", &json!({})), pick("other", &json!({ "by": "fac" })), kill,
        ]] }),
    ] {
        assert_eq!(refused(&allowed), "", "{allowed}");
    }
}

#[test]
fn both_answer_on_their_screens() {
    let role = json!({ "pick": { "var": "role", "from": { "roles": { "among": "all" } } } });
    let poison =
        json!({ "mark": { "on": { "get": "seat" }, "kind": "malfunction", "until": "dawn" } });
    let tell = json!({ "tell": {
        "to": { "of": ["me"] }, "fact": "named", "value": { "get": "role" },
    } });
    let game = table(
        &json!({
            "guard-protects": [night(), [pick("seat", &json!({})), poison]],
            "watcher-looks": [night(), [role, tell]],
        }),
        true,
    );
    let mut a = start(&game, 1);
    let guard = seat_prompt(&a, ROWAN).unwrap();
    answer(
        &mut a,
        seat(ROWAN),
        &guard,
        Answer::Seats(vec![SeatId(ANA)]),
    );
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    let watcher = seat_prompt(&a, ANA).unwrap();
    answer(
        &mut a,
        seat(ANA),
        &watcher,
        Answer::Options(vec![name!("wolf")]),
    );
    assert_eq!(
        seat_prompt(&a, ANA).unwrap().current,
        Some(Answer::Options(vec![name!("wolf")]))
    );
    a.submit(close(2)).unwrap();
    let question = decision(&a).unwrap();
    let PromptKind::ChooseOptions { choices, .. } = &question.kind else {
        panic!("the Narrator picks a false role");
    };
    assert!(
        choices.iter().all(|c| c.id.as_str() != "wolf"),
        "only false answers"
    );
    answer(
        &mut a,
        Viewer::Truth,
        &question,
        Answer::Options(vec![name!("guard")]),
    );
    let learned: Vec<Value> = seen(&a, seat(ANA))
        .into_iter()
        .filter_map(|e| match e {
            PlayerEvent::Learned { value, .. } => Some(value),
            _ => None,
        })
        .collect();
    assert_eq!(learned, [Value::Name(name!("guard"))]);
}

/// The guard's ability with the Narrator choosing whom it kills, running once for each copy.
fn narrator_kills_per_copy() -> Json {
    let by_holder = pick("seat", &json!({}));
    let by_narrator = pick("marked", &json!({ "by": "fac" }));
    let kill = json!({ "kill": { "target": { "get": "marked" }, "cause": "wolves" } });
    json!({ "guard-protects": [night(), [by_holder, by_narrator, kill], { "on-double": "each" }] })
}

#[test]
fn the_narrator_answers_each_copy_of_a_doubled_ability_apart() {
    let game = game_granting(
        rules_with(&narrator_kills_per_copy()),
        &TABLE,
        &TABLE,
        night_settings(true),
        &[],
        &[(ROWAN, "guard-protects")],
    );
    let mut a = start(&game, 1);
    a.submit(chooses(ROWAN, Value::Seat(SeatId(ANA)))).unwrap();
    a.submit(close(0)).unwrap();
    assert!(narrator_question(&a).is_some(), "asked for the first copy");
    a.submit(decide(Value::Seat(SeatId(KOFI)))).unwrap();
    assert!(
        narrator_question(&a).is_some(),
        "the second copy is asked too, not given the first copy's answer"
    );
    a.submit(decide(Value::Seat(SeatId(THEO)))).unwrap();
    assert_eq!(narrator_question(&a), None);
    assert!(dead(&a, KOFI) && dead(&a, THEO));
}

#[test]
fn the_narrator_answers_each_turn_of_a_doubled_ability_apart() {
    let Value::Map(mut night) = night_settings(true) else {
        unreachable!("settings are a map");
    };
    let mut steps = usual_steps();
    for step in &mut steps {
        if step.get(&name!("role")) == Some(&Value::Name(GUARD)) {
            let Value::Map(fields) = step else {
                unreachable!("steps are maps");
            };
            fields.insert(name!("doubles"), Value::Name(name!("each-choice")));
        }
    }
    night.insert(name!("steps"), Value::List(steps));
    let game = game_granting(
        rules_with(&narrator_kills_per_copy()),
        &TABLE,
        &TABLE,
        Value::Map(night),
        &[],
        &[(ROWAN, "guard-protects")],
    );
    let mut a = start(&game, 1);
    for turn in [0, 1] {
        let choice = map(vec![
            ("turn", Value::Int(turn)),
            ("target", Value::Seat(SeatId(ANA))),
        ]);
        a.submit(chooses(ROWAN, choice)).unwrap();
    }
    a.submit(close(0)).unwrap();
    a.submit(decide(Value::Seat(SeatId(KOFI)))).unwrap();
    assert!(
        narrator_question(&a).is_some(),
        "the second turn is asked too, not given the first turn's answer"
    );
    a.submit(decide(Value::Seat(SeatId(THEO)))).unwrap();
    assert!(dead(&a, KOFI) && dead(&a, THEO));
}

#[test]
fn the_narrator_carries_out_a_judged_ability_and_says_when_its_done() {
    let game = table(&json!({ "wolf-kills": [night(), ["judge", howl()]] }), true);
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    let question = decision(&a).unwrap();
    // A text box for the Narrator's note, which they may leave empty.
    assert_eq!(question.kind, PromptKind::Write { most: 500 });
    assert_eq!(
        question.pass.as_ref().map(|p| p.key.as_str()),
        Some("judge-done")
    );
    assert_eq!(question.wording.key.as_str(), "night-decide-judge");
    for viewer in [
        Viewer::Public,
        seat(THEO),
        seat(MINA),
        seat(KOFI),
        seat(ANA),
    ] {
        let view = serde_json::to_string(&a.view(viewer)).unwrap();
        assert!(!view.contains("decide"), "{viewer:?} sees the question");
    }
    assert_eq!(raised(&seen(&a, Viewer::Public)), Vec::<String>::new());
    answer(&mut a, Viewer::Truth, &question, Answer::Pass);
    assert_eq!(narrator_question(&a), None);
    // What the night's abilities raise is released when it ends.
    a.submit(close(2)).unwrap();
    assert_eq!(raised(&seen(&a, Viewer::Public)), ["howl"]);
}

/// Every stored text `viewer`'s screen mentions, and its story's keys.
fn mentions(a: &Authority<'_>, viewer: Viewer) -> (Vec<FreeTextRef>, Vec<String>) {
    let story = a.story(viewer);
    let texts = written::mentioned(&a.view(viewer), &story);
    (
        texts.into_iter().collect(),
        story.into_iter().map(|line| line.text.key).collect(),
    )
}

#[test]
fn the_narrators_note_on_a_judged_ability_is_theirs_alone() {
    let game = table(&json!({ "wolf-kills": [night(), ["judge", howl()]] }), true);
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    a.submit(decide(Value::Text(FreeTextRef(5)))).unwrap();
    assert_eq!(narrator_question(&a), None, "the note says it's done");

    let (texts, story) = mentions(&a, Viewer::Truth);
    assert_eq!(texts, [FreeTextRef(5)]);
    let noted = a
        .story(Viewer::Truth)
        .into_iter()
        .find(|line| line.text.key == "judge-noted")
        .unwrap_or_else(|| panic!("no note in {story:?}"));
    assert_eq!(
        noted.text.details.get(&name!("ability")),
        Some(&Detail::Name(name!("wolf-kills")))
    );
    assert_eq!(
        noted.text.details.get(&name!("holder")),
        Some(&Detail::Seat(SeatId(THEO)))
    );
    a.submit(close(2)).unwrap();
    for viewer in [
        Viewer::Public,
        seat(ANA),
        seat(THEO),
        seat(KOFI),
        seat(ROWAN),
        seat(MINA),
    ] {
        let (texts, story) = mentions(&a, viewer);
        assert!(texts.is_empty(), "{viewer:?} is sent the note's words");
        assert!(
            !story.iter().any(|k| k.starts_with("judge-noted")),
            "{viewer:?}: {story:?}"
        );
        let events = serde_json::to_string(&seen(&a, viewer)).unwrap();
        assert!(!events.contains("judge-noted"), "{viewer:?} sees the note");
    }
}

#[test]
fn a_judged_ability_that_requires_a_note_is_done_only_with_one() {
    let required = json!({ "judge": { "note": "required" } });
    let game = table(
        &json!({ "wolf-kills": [night(), [required, howl()]] }),
        true,
    );
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    let question = decision(&a).unwrap();
    assert_eq!(question.kind, PromptKind::Write { most: 500 });
    assert_eq!(question.pass, None, "it can't be left without a note");
    let refused = a.submit(decide(Value::Unit)).unwrap_err();
    assert_eq!(refused.reason().as_str(), "note-needed");
    assert!(narrator_question(&a).is_some());
    a.submit(decide(Value::Text(FreeTextRef(8)))).unwrap();
    assert_eq!(narrator_question(&a), None);
    assert_eq!(mentions(&a, Viewer::Truth).0, [FreeTextRef(8)]);
}

#[test]
fn only_a_judged_ability_takes_written_words_at_night() {
    let narrated = json!({ "wolf-kills": [night(), [pick("t", &json!({ "by": "fac" })), howl()]] });
    let game = table(&narrated, true);
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    let refused = a.submit(decide(Value::Text(FreeTextRef(1)))).unwrap_err();
    assert_eq!(refused.reason().as_str(), "bad-answer");
}

#[test]
fn a_judged_ability_needs_a_night_that_asks_the_narrator() {
    let judged = json!({ "wolf-kills": [night(), ["judge", howl()]] });
    let order = NightOrder::with_rules(Arc::new(rules_with(&judged)));
    let night = PhaseId(name!("night"));
    let refusal = order
        .check_settings(&night, &night_settings(false))
        .unwrap_err();
    assert!(
        refusal.contains("wolf-kills is carried out by the Narrator"),
        "{refusal}"
    );
    assert_eq!(order.check_settings(&night, &night_settings(true)), Ok(()));
}

/// The game's own rule: the Narrator picks a player, who's told an omen.
fn omen() -> Json {
    let tell = json!({ "tell": {
        "to": { "of": [{ "get": "seat" }] }, "fact": "omen", "value": { "lit": { "bool": true } },
    } });
    json!({ "game-omen": [night(), [pick("seat", &json!({})), tell]] })
}

/// The usual night, running the game's omen as its last slot closes.
fn with_rules(narrator: bool, rules: &[&str]) -> Value {
    let Value::Map(mut settings) = night_settings(narrator) else {
        unreachable!("settings are a map");
    };
    let rules = rules.iter().map(|r| Value::Name(Name::new(*r).unwrap()));
    settings.insert(name!("rules"), Value::List(rules.collect()));
    Value::Map(settings)
}

fn told_omen(a: &Authority<'_>, n: u16) -> bool {
    seen(a, seat(n))
        .into_iter()
        .any(|e| matches!(e, PlayerEvent::Learned { fact, .. } if fact.0.as_str() == "omen"))
}

#[test]
fn the_night_runs_the_games_own_rule_as_its_last_slot_closes() {
    let game = game_with(
        rules_with(&omen()),
        &TABLE,
        &TABLE,
        with_rules(true, &["game-omen"]),
    );
    let mut a = start(&game, 1);
    a.submit(close(0)).unwrap();
    a.submit(close(1)).unwrap();
    assert_eq!(decision(&a), None, "it waits for the last slot");
    a.submit(close(2)).unwrap();
    let question = decision(&a).unwrap();
    assert!(matches!(question.kind, PromptKind::ChooseSeats { .. }));
    assert_eq!(question.wording.key.as_str(), "night-decide-game");
    for viewer in [
        Viewer::Public,
        seat(THEO),
        seat(MINA),
        seat(KOFI),
        seat(ANA),
    ] {
        let view = serde_json::to_string(&a.view(viewer)).unwrap();
        assert!(!view.contains("decide"), "{viewer:?} sees the question");
    }
    answer(
        &mut a,
        Viewer::Truth,
        &question,
        Answer::Seats(vec![SeatId(KOFI)]),
    );
    assert!(told_omen(&a, KOFI));
    assert!(!told_omen(&a, ANA));
    assert_eq!(a.state().phase.current().map(|p| p.0.as_str()), Some("day"));
}

#[test]
fn the_rules_a_night_runs_are_the_games_own_and_take_turns_at_night() {
    let order = NightOrder::with_rules(Arc::new(rules_with(&omen())));
    let night = PhaseId(name!("night"));
    assert_eq!(
        order.check_settings(&night, &with_rules(true, &["game-omen"])),
        Ok(())
    );
    let refusal = |rules: &[&str]| {
        order
            .check_settings(&night, &with_rules(true, rules))
            .unwrap_err()
    };
    assert!(refusal(&["watcher-looks"]).contains("watcher-looks isn't one of the game's own"));
    assert!(refusal(&["ghost"]).contains("there's no ability ghost"));
    let at_dawn = json!({ "game-omen": [json!({ "phase": { "phase": "night" } }), []] });
    let order = NightOrder::with_rules(Arc::new(rules_with(&at_dawn)));
    let refusal = order
        .check_settings(&night, &with_rules(true, &["game-omen"]))
        .unwrap_err();
    assert!(
        refusal.contains("game-omen can't take a turn at night"),
        "{refusal}"
    );
}

#[test]
fn a_rule_the_night_runs_counts_as_a_turn_when_a_pack_is_checked() {
    let rules = rules_with(&omen());
    let game = game_with(
        rules_with(&omen()),
        &TABLE,
        &TABLE,
        with_rules(true, &["game-omen"]),
    );
    let problems = hushfire_stdlib::abilities::problems(game.plan(), &rules);
    let found: Vec<_> = problems
        .iter()
        .filter(|(id, _)| id.as_str() == "game-omen")
        .collect();
    assert_eq!(found, Vec::<&(Name, String)>::new());
    // Unlisted, it would never run.
    let game = game_with(rules_with(&omen()), &TABLE, &TABLE, with_rules(true, &[]));
    let problems = hushfire_stdlib::abilities::problems(game.plan(), &rules);
    assert!(problems.iter().any(|(id, _)| id.as_str() == "game-omen"));
}
