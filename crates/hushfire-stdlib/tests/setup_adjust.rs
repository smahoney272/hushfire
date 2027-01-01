//! Roles that offer several count changes: the draw picks one, the Narrator can change it on the
//! board, and players never learn which was picked.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use std::collections::BTreeSet;

use common::{Mode, authority, game_with, narrator, role_name, roles};
use hushfire_engine::engine::{Authority, Rejection};
use hushfire_engine::event::Event;
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::input::Input;
use hushfire_engine::module::Refusal;
use hushfire_engine::name;
use hushfire_engine::screen::message::PromptAnswer;
use hushfire_engine::screen::prompt::{Answer, Prompt, PromptKind};
use hushfire_engine::screen::text::Detail;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::setup::SETUP;
use hushfire_stdlib::setup::SetupConfig;
use hushfire_stdlib::setup::module::{ADJUSTMENT_PICKED, DEAL_PROBLEMS};

/// Five to seven players. The drifter is always in play, and adds one wanderer or takes one
/// away, from a usual count of one.
fn config() -> SetupConfig {
    serde_json::from_str(include_str!("fixtures/setup_adjust.json")).unwrap()
}

fn wanderers(a: &Authority<'_>) -> usize {
    roles(a)
        .values()
        .filter(|r| r.0.as_str() == "wanderer")
        .count()
}

fn module_events(a: &Authority<'_>, name: &Name) -> Vec<Value> {
    a.log()
        .effective()
        .iter()
        .flat_map(|b| b.outcomes.iter())
        .filter_map(|e| match e {
            Event::Module {
                module,
                name: n,
                data,
                ..
            } if module == &SETUP && n == name => Some(data.clone()),
            _ => None,
        })
        .collect()
}

fn problem_kinds(a: &Authority<'_>) -> Vec<Value> {
    module_events(a, &DEAL_PROBLEMS)
        .last()
        .unwrap()
        .as_list()
        .unwrap()
        .iter()
        .map(|p| p.get(&name!("kind")).unwrap().clone())
        .collect()
}

fn board_prompt(a: &Authority<'_>, label: &str) -> Option<Prompt> {
    a.view(Viewer::Truth)
        .narrator
        .unwrap()
        .prompts
        .into_iter()
        .find(|p| p.label.as_str() == label)
}

fn pick(a: &mut Authority<'_>, option: &str) {
    let prompt = board_prompt(a, "pick-adjustment").unwrap();
    let answer = PromptAnswer {
        prompt: prompt.id,
        for_seat: None,
        answer: Answer::Options(vec![Name::new(option).unwrap()]),
    };
    a.answer(Viewer::Truth, &answer).unwrap();
}

fn refused(a: &mut Authority<'_>, args: &[(&str, Value)], reason: &str) {
    assert_eq!(
        a.submit(narrator("adjust", args)).unwrap_err(),
        Rejection::Refused(Refusal(Name::new(reason).unwrap())),
    );
}

#[test]
fn a_random_deal_picks_one_of_the_options_and_fits_it() {
    let game = game_with(5, Mode::RandomReviewed, config());
    let mut counts = BTreeSet::new();
    for seed in 0..40 {
        let mut a = authority(&game, seed);
        a.submit(Input::Start).unwrap();
        let n = wanderers(&a);
        assert!(n == 0 || n == 2, "seed {seed}: {n} wanderers");
        assert_eq!(problem_kinds(&a), Vec::<Value>::new(), "seed {seed}");
        counts.insert(n);
    }
    assert_eq!(counts, BTreeSet::from([0, 2]), "both options get picked");
}

#[test]
fn the_board_previews_each_option_and_the_narrator_can_change_the_pick() {
    let game = game_with(5, Mode::RandomReviewed, config());
    let mut a = authority(&game, 1);
    a.submit(Input::Start).unwrap();
    let before = wanderers(&a);

    let prompt = board_prompt(&a, "pick-adjustment").unwrap();
    let PromptKind::ChooseOptions { choices, .. } = &prompt.kind else {
        panic!("expected a choice, got {:?}", prompt.kind);
    };
    let loners: Vec<Option<&Detail>> = choices
        .iter()
        .map(|c| c.wording.details.get(&name!("loner")))
        .collect();
    assert_eq!(choices.len(), 2);
    assert!(
        loners.iter().all(Option::is_some),
        "each option shows the counts it gives: {choices:?}"
    );
    let current = if before == 2 { "option-0" } else { "option-1" };
    assert_eq!(
        prompt.current,
        Some(Answer::Options(vec![Name::new(current).unwrap()]))
    );

    // Picking the other option leaves the dealt roles as they were, so the counts no longer fit.
    let other = if before == 2 { "option-1" } else { "option-0" };
    pick(&mut a, other);
    assert_eq!(wanderers(&a), before);
    assert!(problem_kinds(&a).contains(&role_name("count-mismatch")));
    assert_eq!(module_events(&a, &ADJUSTMENT_PICKED).len(), 1);

    // A re-deal draws again by the rules, picking afresh for a role that isn't fixed.
    a.submit(narrator("redeal", &[])).unwrap();
    assert_eq!(problem_kinds(&a), Vec::<Value>::new());
}

#[test]
fn a_hand_dealt_role_with_options_waits_for_a_pick() {
    let game = game_with(5, Mode::ByHand, config());
    let mut a = authority(&game, 0);
    a.submit(Input::Start).unwrap();
    for (seat, role) in [
        (0, "drifter"),
        (1, "farmer"),
        (2, "wanderer"),
        (3, "wanderer"),
        (4, "howler"),
    ] {
        a.submit(narrator(
            "assign",
            &[
                ("seat", Value::Seat(SeatId(seat))),
                ("role", role_name(role)),
            ],
        ))
        .unwrap();
    }
    assert!(problem_kinds(&a).contains(&role_name("adjustment-unpicked")));
    // "One more wanderer" makes two, which is what was dealt.
    a.submit(narrator(
        "adjust",
        &[("role", role_name("drifter")), ("option", Value::Int(0))],
    ))
    .unwrap();
    assert_eq!(problem_kinds(&a), Vec::<Value>::new());
}

#[test]
fn bad_picks_are_refused() {
    let game = game_with(6, Mode::RandomReviewed, config());
    let mut a = authority(&game, 2);
    a.submit(Input::Start).unwrap();
    let drifter = || ("role", role_name("drifter"));
    refused(
        &mut a,
        &[drifter(), ("option", Value::Int(2))],
        "bad-option",
    );
    refused(
        &mut a,
        &[drifter(), ("option", role_name("option-9"))],
        "bad-option",
    );
    refused(
        &mut a,
        &[("role", role_name("ghost")), ("option", Value::Int(0))],
        "role-not-in-play",
    );
    // The one howler is always dealt, and offers no count changes.
    refused(
        &mut a,
        &[("role", role_name("howler")), ("option", Value::Int(0))],
        "nothing-to-pick",
    );
    a.submit(narrator("reveal", &[])).unwrap();
    refused(
        &mut a,
        &[drifter(), ("option", Value::Int(0))],
        "already-revealed",
    );
}

#[test]
fn players_never_learn_the_pick() {
    let game = game_with(5, Mode::RandomReviewed, config());
    let mut a = authority(&game, 4);
    a.submit(Input::Start).unwrap();
    pick(&mut a, "option-1");
    a.submit(narrator("reveal", &[])).unwrap();
    for event in a.log().batches().iter().flat_map(|b| b.outcomes.iter()) {
        let about_picks = match event {
            Event::Module { name, .. } => name == &ADJUSTMENT_PICKED,
            Event::TruthSet { fact, .. } => fact.0.as_str() == "setup-picks",
            _ => false,
        };
        if about_picks {
            let v = event.visibility();
            assert!(v.allows(Viewer::Truth));
            assert!(!v.allows(Viewer::Public), "{event:?}");
            for seat in 0..5 {
                assert!(!v.allows(Viewer::Seat(SeatId(seat))), "{event:?}");
            }
        }
    }
    for seat in 0..5 {
        let view = a.view(Viewer::Seat(SeatId(seat)));
        let shown = format!("{view:?}");
        assert!(!shown.contains("pick-adjustment"), "seat {seat}");
        assert!(!shown.contains("adjustment-picked"), "seat {seat}");
    }
}
