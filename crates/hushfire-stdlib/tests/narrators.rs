//! Two Narrators, one who lies (ADR 0041): whom each seat asks, in front of everyone; which seats
//! are lied to; and the swap, secret or announced, seen from every seat.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::collections::BTreeMap;

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{AuthorityEpoch, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Input};
use hushfire_engine::language::store::{LIED_TO, lied_to};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::Module;
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::projection::{Projection, SeenKnown};
use hushfire_engine::rng::Seed;
use hushfire_engine::screen::check;
use hushfire_engine::screen::prompt::Answer;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::ENGLISH;
use hushfire_stdlib::narrators::{
    ASKED, ASKS, NARRATOR_1, NARRATOR_2, NARRATORS, NARRATORS_READY, Narrators, SWAPPED,
    SWAPPED_SECRETLY, TRUTHFUL,
};

const SEATS: u16 = 4;

fn n(s: &str) -> Value {
    Value::Name(Name::new(s).unwrap())
}

/// One phase with two Narrators, the first truthful, a swap told as `swap` says.
fn game(swap: &str) -> Game {
    game_with(BTreeMap::from([
        (name!("truthful"), n("narrator-1")),
        (name!("swap"), n(swap)),
    ]))
}

fn game_with(settings: BTreeMap<Name, Value>) -> Game {
    let plan = PhasePlan {
        start: PhaseId(name!("day")),
        phases: vec![Phase {
            id: PhaseId(name!("day")),
            modules: vec![ModuleUse {
                module: NARRATORS,
                settings: Value::Map(settings),
            }],
            exits: vec![Exit {
                when: Trigger::Advance,
                to: Transition::End,
            }],
        }],
    };
    let modules: Vec<Box<dyn Module>> = vec![Box::new(Narrators)];
    Game::new(plan, modules, SEATS).unwrap()
}

fn start(game: &Game) -> Authority<'_> {
    let mut a = Authority::new(game, Seed::from_u64(3), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    a
}

fn send(a: &mut Authority<'_>, actor: Actor, action: &str, args: Value) -> Result<(), String> {
    a.submit(Input::Command(Command {
        actor,
        module: NARRATORS,
        action: Name::new(action).unwrap(),
        args,
    }))
    .map(|_| ())
    .map_err(|e| format!("{e:?}"))
}

fn ask(a: &mut Authority<'_>, seat: u16, narrator: &str) -> Result<(), String> {
    send(a, Actor::Seat(SeatId(seat)), "ask", n(narrator))
}

fn swap(a: &mut Authority<'_>) -> Result<(), String> {
    send(a, Actor::Facilitator, "swap", Value::Unit)
}

/// What a viewer knows, and the module's events it saw.
fn seen(a: &Authority<'_>, viewer: Viewer) -> (Vec<SeenKnown>, Vec<Name>) {
    let (known, events) = match a.project(viewer) {
        Projection::Seat(view) => (view.known, view.events),
        Projection::Public(view) => (view.known, view.events),
        Projection::Truth(_) => panic!("not a player's view"),
    };
    let names = events
        .into_iter()
        .filter_map(|e| match e {
            PlayerEvent::Module { module, name, .. } if module == NARRATORS => Some(name),
            _ => None,
        })
        .collect();
    (known, names)
}

fn viewers() -> Vec<Viewer> {
    let mut all: Vec<Viewer> = (0..SEATS).map(|s| Viewer::Seat(SeatId(s))).collect();
    all.push(Viewer::Public);
    all
}

/// The last value a viewer knows for a fact.
fn knows(
    a: &Authority<'_>,
    viewer: Viewer,
    about: Subject,
    fact: &hushfire_engine::id::Fact,
) -> Option<Value> {
    seen(a, viewer)
        .0
        .into_iter()
        .rev()
        .find(|k| k.about == about && k.fact == *fact)
        .map(|k| k.value)
}

fn lied(a: &Authority<'_>) -> Vec<bool> {
    (0..SEATS).map(|s| lied_to(a.state(), SeatId(s))).collect()
}

#[test]
fn the_table_is_told_who_tells_the_truth_and_everyone_asks_the_first_to_begin_with() {
    let game = game("secret");
    let a = start(&game);
    for viewer in viewers() {
        assert_eq!(
            knows(&a, viewer, Subject::Game, &TRUTHFUL),
            Some(n("narrator-1"))
        );
        for seat in 0..SEATS {
            let about = Subject::Seat(SeatId(seat));
            assert_eq!(
                knows(&a, viewer, about, &ASKS),
                Some(n("narrator-1")),
                "{viewer:?}"
            );
        }
        assert_eq!(seen(&a, viewer).1, [NARRATORS_READY]);
    }
    assert_eq!(lied(&a), [false; 4]);
}

#[test]
fn a_seat_chooses_whom_to_ask_in_front_of_everyone_and_is_lied_to_by_the_liar() {
    let game = game("secret");
    let mut a = start(&game);
    ask(&mut a, 1, "narrator-2").unwrap();
    for viewer in viewers() {
        let about = Subject::Seat(SeatId(1));
        assert_eq!(knows(&a, viewer, about, &ASKS), Some(n("narrator-2")));
        assert_eq!(seen(&a, viewer).1, [NARRATORS_READY, ASKED]);
    }
    assert_eq!(lied(&a), [false, true, false, false]);
    // Whether a seat is lied to is the Narrator's to know.
    for viewer in viewers() {
        assert_eq!(
            knows(
                &a,
                viewer,
                Subject::Seat(SeatId(1)),
                &hushfire_engine::id::Fact(LIED_TO)
            ),
            None
        );
    }
    // Asking the same again changes nothing, and asking back undoes it.
    let before = seen(&a, Viewer::Public);
    ask(&mut a, 1, "narrator-2").unwrap();
    assert_eq!(seen(&a, Viewer::Public), before);
    assert!(
        ask(&mut a, 1, "narrator-3")
            .unwrap_err()
            .contains("bad-answer")
    );
    ask(&mut a, 1, "narrator-1").unwrap();
    assert_eq!(lied(&a), [false; 4]);
    // The Narrator chooses for a seat only by naming it, as at a real table.
    assert!(
        send(&mut a, Actor::Facilitator, "ask", n("narrator-2"))
            .unwrap_err()
            .contains("bad-target")
    );
    let for_seat = |seat: u16| {
        Value::Map(BTreeMap::from([
            (name!("seat"), Value::Seat(SeatId(seat))),
            (name!("narrator"), n("narrator-2")),
        ]))
    };
    send(&mut a, Actor::Facilitator, "ask", for_seat(2)).unwrap();
    assert_eq!(lied(&a), [false, false, true, false]);
    assert!(
        send(&mut a, Actor::Facilitator, "ask", for_seat(9))
            .unwrap_err()
            .contains("bad-target")
    );
}

#[test]
fn a_secret_swap_changes_who_is_lied_to_and_nothing_anyone_else_sees() {
    let game = game("secret");
    let mut a = start(&game);
    ask(&mut a, 1, "narrator-2").unwrap();
    let before: Vec<_> = viewers().into_iter().map(|v| seen(&a, v)).collect();
    assert!(swap(&mut a).is_ok());
    let after: Vec<_> = viewers().into_iter().map(|v| seen(&a, v)).collect();
    assert_eq!(before, after, "a secret swap tells nobody");
    assert_eq!(
        a.state().truth.get(Subject::Game, &TRUTHFUL),
        Some(&n("narrator-2"))
    );
    assert_eq!(lied(&a), [true, false, true, true]);
    // A seat choosing now is lied to by the new liar.
    ask(&mut a, 2, "narrator-2").unwrap();
    assert_eq!(lied(&a), [true, false, false, true]);
    // Once a game, and only the Narrator's.
    assert!(swap(&mut a).unwrap_err().contains("spent"));
    let game = self::game("secret");
    let mut b = start(&game);
    assert!(
        send(&mut b, Actor::Seat(SeatId(0)), "swap", Value::Unit)
            .unwrap_err()
            .contains("not-allowed")
    );
}

#[test]
fn an_announced_swap_tells_everyone() {
    let game = game("announced");
    let mut a = start(&game);
    swap(&mut a).unwrap();
    for viewer in viewers() {
        assert_eq!(
            knows(&a, viewer, Subject::Game, &TRUTHFUL),
            Some(n("narrator-2"))
        );
        assert_eq!(seen(&a, viewer).1, [NARRATORS_READY, SWAPPED]);
        assert!(!seen(&a, viewer).1.contains(&SWAPPED_SECRETLY));
    }
    assert_eq!(lied(&a), [true; 4]);
}

#[test]
fn each_seat_is_offered_its_choice_and_the_narrator_the_swap_until_it_is_spent() {
    let game = game("secret");
    let mut a = start(&game);
    ask(&mut a, 0, "narrator-2").unwrap();
    for seat in 0..SEATS {
        let Projection::Seat(view) = a.project(Viewer::Seat(SeatId(seat))) else {
            panic!("not a seat's view");
        };
        let offers = Narrators.prompts(&view, &Value::Unit);
        assert_eq!(offers.len(), 1);
        let chosen = if seat == 0 { NARRATOR_2 } else { NARRATOR_1 };
        assert_eq!(
            offers[0].prompt.current,
            Some(Answer::Options(vec![chosen]))
        );
    }
    let Projection::Public(public) = a.project(Viewer::Public) else {
        panic!("not the public view");
    };
    let offers = |a: &Authority<'_>| Narrators.narrator(a.state(), &public, &Value::Unit).offers;
    assert_eq!(offers(&a).len(), 1);
    swap(&mut a).unwrap();
    assert_eq!(offers(&a), Vec::new());
    // The table shows whom each seat asks, in words.
    let badges = Narrators.table(&public, &Value::Unit).badges;
    assert_eq!(badges.len(), usize::from(SEATS));
    // The table goes on believing what it was told at the start: Narrator 1 tells the truth.
    let truthful = |seat: u16| {
        badges
            .iter()
            .find(|(s, _)| *s == SeatId(seat))
            .unwrap()
            .1
            .details[&name!("truthful")]
            .clone()
    };
    assert_eq!(
        truthful(0),
        hushfire_engine::screen::text::Detail::YesNo(false)
    );
    assert_eq!(
        truthful(1),
        hushfire_engine::screen::text::Detail::YesNo(true)
    );
}

#[test]
fn settings_name_only_the_two_narrators() {
    let phase = PhaseId(name!("day"));
    let bad = Value::Map(BTreeMap::from([(name!("first"), n("narrator-3"))]));
    assert!(Narrators.check_settings(&phase, &bad).is_err());
    let unknown = Value::Map(BTreeMap::from([(name!("liars"), n("two"))]));
    assert!(Narrators.check_settings(&phase, &unknown).is_err());
    assert!(Narrators.check_settings(&phase, &Value::Unit).is_ok());
    let off = Value::Map(BTreeMap::from([(name!("in-play"), Value::Bool(false))]));
    assert!(Narrators.check_settings(&phase, &off).is_ok());
    let not_yes_or_no = Value::Map(BTreeMap::from([(name!("in-play"), n("no"))]));
    assert!(Narrators.check_settings(&phase, &not_yes_or_no).is_err());
}

#[test]
fn a_game_that_does_not_play_the_rule_sees_nothing_of_it() {
    let game = game_with(BTreeMap::from([(name!("in-play"), Value::Bool(false))]));
    let mut a = start(&game);
    assert!(
        ask(&mut a, 0, "narrator-2")
            .unwrap_err()
            .contains("not-now")
    );
    assert!(swap(&mut a).unwrap_err().contains("not-now"));
    assert_eq!(lied(&a), [false; 4]);
    for viewer in viewers() {
        assert_eq!(seen(&a, viewer), (Vec::new(), Vec::new()));
    }
    let Projection::Seat(view) = a.project(Viewer::Seat(SeatId(0))) else {
        panic!("not a seat's view");
    };
    assert_eq!(Narrators.prompts(&view, &Value::Unit), Vec::new());
}

#[test]
fn everything_every_viewer_sees_is_worded() {
    let words = check::messages(&[ENGLISH]);
    for swap_news in ["secret", "announced"] {
        let game = game(swap_news);
        let mut a = start(&game);
        ask(&mut a, 1, "narrator-2").unwrap();
        swap(&mut a).unwrap();
        assert_eq!(check::problems(&a), Vec::<String>::new());
        for viewer in check::viewers(&a) {
            for text in check::texts(&a.view(viewer), &a.story(viewer)) {
                let gaps = check::unworded(&text, &words);
                assert!(gaps.is_empty(), "{text:?}: {gaps:?}");
            }
        }
    }
}
