//! Ready to vote: how many are needed, who sees what, and taking it back.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use hushfire_engine::engine::{Authority, Game, Rejection};
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{AuthorityEpoch, Fact, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Edit, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{Module, Refusal};
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::projection::Projection;
use hushfire_engine::rng::Seed;
use hushfire_engine::screen::message::PromptAnswer;
use hushfire_engine::screen::prompt::Answer;
use hushfire_engine::screen::view::Readiness;
use hushfire_engine::state::PhaseStatus;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::day::ready::{ENOUGH_READY, READY, Ready};

const TALK: PhaseId = PhaseId(name!("talk"));

/// A game that's one talk, ended by enough being ready.
fn game(settings: &[(Name, Value)]) -> Game {
    let plan = PhasePlan {
        start: TALK,
        phases: vec![talk(TALK, settings, Transition::End)],
    };
    Game::new(plan, vec![Box::new(Ready)], 5).unwrap()
}

/// A phase that ends once enough are ready.
fn talk(id: PhaseId, settings: &[(Name, Value)], to: Transition) -> Phase {
    Phase {
        id,
        modules: vec![ModuleUse {
            module: READY,
            settings: Value::Map(settings.iter().cloned().collect()),
        }],
        exits: vec![Exit {
            when: Trigger::Event {
                module: READY,
                name: ENOUGH_READY,
            },
            to,
        }],
    }
}

fn start(game: &Game) -> Authority<'_> {
    let mut a = Authority::new(game, Seed::from_u64(1), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    a
}

fn says(a: &mut Authority<'_>, seat: u16, action: Name) -> Result<(), Rejection> {
    let seat = SeatId(seat);
    a.submit(Input::Command(Command {
        actor: Actor::Seat(seat),
        module: READY,
        action,
        args: Value::Seat(seat),
    }))
    .map(|_| ())
}

fn ready(a: &mut Authority<'_>, seat: u16) {
    says(a, seat, name!("ready")).unwrap();
}

/// Tells the table that `seat` died.
fn dies(a: &mut Authority<'_>, seat: u16) {
    a.submit(Input::Edit {
        by: Actor::Facilitator,
        edit: Edit::Announce {
            about: Subject::Seat(SeatId(seat)),
            fact: Fact(name!("alive")),
            value: Value::Bool(false),
        },
        reason: None,
    })
    .unwrap();
}

fn refused(result: Result<(), Rejection>) -> Name {
    match result {
        Err(Rejection::Refused(Refusal(reason))) => reason,
        other => panic!("{other:?}"),
    }
}

fn shown(a: &Authority<'_>, viewer: Viewer) -> Option<Readiness> {
    a.view(viewer).table.ready
}

fn over(a: &Authority<'_>) -> bool {
    a.state().phase == PhaseStatus::Ended
}

fn needed(value: Value) -> (Name, Value) {
    (name!("needed"), value)
}

#[test]
fn everyone_sees_the_count_and_only_you_see_that_youre_in_it() {
    let game = game(&[needed(Value::Name(name!("everyone")))]);
    let mut a = start(&game);
    ready(&mut a, 2);
    for viewer in [
        Viewer::Seat(SeatId(0)),
        Viewer::Seat(SeatId(2)),
        Viewer::Public,
    ] {
        let now = shown(&a, viewer).unwrap();
        assert_eq!((now.ready, now.needed), (1, 5), "{viewer:?}");
        assert_eq!(now.seats, [], "{viewer:?}");
        let events = match a.project(viewer) {
            Projection::Seat(view) => view.events,
            Projection::Public(view) => view.events,
            Projection::Truth(_) => panic!("nobody sees the truth"),
        };
        let own = events
            .iter()
            .any(|e| matches!(e, PlayerEvent::Module { name, .. } if name.as_str() == "readied"));
        assert_eq!(own, viewer == Viewer::Seat(SeatId(2)), "{viewer:?}");
    }
}

#[test]
fn a_setting_shows_who_is_ready() {
    let game = game(&[
        needed(Value::Name(name!("everyone"))),
        (name!("names"), Value::Bool(true)),
    ]);
    let mut a = start(&game);
    ready(&mut a, 3);
    assert_eq!(shown(&a, Viewer::Public).unwrap().seats, [SeatId(3)]);
}

#[test]
fn the_phase_ends_once_enough_are_ready() {
    for (setting, enough) in [
        (Value::Name(name!("everyone")), 5),
        (Value::Name(name!("more-than-half")), 3),
        (Value::Int(2), 2),
        (Value::Int(40), 5),
    ] {
        let game = game(&[needed(setting.clone())]);
        let mut a = start(&game);
        for seat in 0..enough {
            assert!(!over(&a), "{setting:?}: over with {seat}");
            ready(&mut a, seat);
        }
        assert!(over(&a), "{setting:?}");
    }
}

#[test]
fn a_player_can_take_it_back_and_a_double_tap_counts_once() {
    let game = game(&[needed(Value::Int(3))]);
    let mut a = start(&game);
    let you = Viewer::Seat(SeatId(1));
    let button = |a: &Authority<'_>| a.view(you).you.unwrap().prompts[0].clone();
    let tap = |a: &mut Authority<'_>, prompt: &hushfire_engine::screen::prompt::Prompt| {
        let answer = PromptAnswer {
            prompt: prompt.id.clone(),
            for_seat: None,
            answer: Answer::Acknowledge,
        };
        a.answer(you, &answer).map(|_| ())
    };
    let first = button(&a);
    assert_eq!(first.wording.key.as_str(), "ready-say");
    tap(&mut a, &first).unwrap();
    assert!(tap(&mut a, &first).is_err());
    assert_eq!(shown(&a, you).unwrap().ready, 1);
    let second = button(&a);
    assert_eq!(second.wording.key.as_str(), "ready-take-back");
    tap(&mut a, &second).unwrap();
    assert_eq!(shown(&a, you).unwrap().ready, 0);
}

#[test]
fn the_dead_arent_asked_and_those_left_may_be_enough() {
    let game = game(&[needed(Value::Name(name!("everyone")))]);
    let mut a = start(&game);
    for seat in 0..4 {
        ready(&mut a, seat);
    }
    dies(&mut a, 4);
    assert!(over(&a), "the four still here are all ready");
}

#[test]
fn its_off_unless_its_turned_on() {
    let game = game(&[]);
    let mut a = start(&game);
    assert_eq!(shown(&a, Viewer::Public), None);
    assert_eq!(a.view(Viewer::Seat(SeatId(0))).you.unwrap().prompts, []);
    let refused = says(&mut a, 0, name!("ready")).unwrap_err();
    assert_eq!(refused, Rejection::Refused(Refusal(name!("not-allowed"))));
}

#[test]
fn settings_that_make_no_sense_are_refused() {
    for wrong in [Value::Int(0), Value::Name(name!("most")), Value::Bool(true)] {
        let settings = Value::Map([needed(wrong.clone())].into());
        assert!(Ready.check_settings(&TALK, &settings).is_err(), "{wrong:?}");
    }
}

#[test]
fn a_dead_player_has_no_button_and_cant_be_ready() {
    let game = game(&[needed(Value::Name(name!("everyone")))]);
    let mut a = start(&game);
    dies(&mut a, 4);
    assert_eq!(a.view(Viewer::Seat(SeatId(4))).you.unwrap().prompts, []);
    assert_eq!(
        refused(says(&mut a, 4, name!("ready"))),
        name!("not-allowed")
    );
    assert_eq!(shown(&a, Viewer::Public).unwrap().needed, 4);
}

#[test]
fn saying_it_twice_is_refused() {
    let game = game(&[needed(Value::Int(3))]);
    let mut a = start(&game);
    ready(&mut a, 0);
    assert_eq!(refused(says(&mut a, 0, name!("ready"))), name!("not-now"));
    assert_eq!(
        refused(says(&mut a, 1, name!("not-ready"))),
        name!("not-now")
    );
}

#[test]
fn nobody_starts_the_next_phase_ready() {
    let later = PhaseId(name!("later"));
    let two = [needed(Value::Int(2))];
    let plan = PhasePlan {
        start: TALK,
        phases: vec![
            talk(TALK, &two, Transition::To(later.clone())),
            talk(later.clone(), &two, Transition::End),
        ],
    };
    let game = Game::new(plan, vec![Box::new(Ready)], 5).unwrap();
    let mut a = start(&game);
    ready(&mut a, 0);
    ready(&mut a, 1);
    assert_eq!(a.state().phase.current(), Some(&later));
    assert_eq!(shown(&a, Viewer::Public).unwrap().ready, 0);
    ready(&mut a, 0);
    assert_eq!(shown(&a, Viewer::Public).unwrap().ready, 1);
}
