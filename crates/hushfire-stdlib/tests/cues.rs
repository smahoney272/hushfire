//! Cues: a moment of the plan that's over at once, and that everyone may know has come.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use hushfire_engine::engine::{Authority, Game, replay, rerun};
use hushfire_engine::event::Event;
use hushfire_engine::id::{AuthorityEpoch, Name, PhaseId, SeatId};
use hushfire_engine::input::Input;
use hushfire_engine::module::{Module, Unattended};
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::rng::Seed;
use hushfire_engine::state::PhaseStatus;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::cues::{CUE_DONE, CUE_GIVEN, CUES, Cues};

const DRAW: PhaseId = PhaseId(name!("draw"));

fn cue(name: Name) -> Value {
    Value::Map([(name!("cue"), Value::Name(name))].into())
}

/// One phase that gives a cue, and then the game is over.
fn game() -> Game {
    let plan = PhasePlan {
        start: DRAW,
        phases: vec![Phase {
            id: DRAW,
            modules: vec![ModuleUse {
                module: CUES,
                settings: cue(name!("draw-a-word")),
            }],
            exits: vec![Exit {
                when: Trigger::Event {
                    module: CUES,
                    name: CUE_DONE,
                },
                to: Transition::End,
            }],
        }],
    };
    let cues = Cues::default();
    plan.check_settings(&[&cues as &dyn Module]).unwrap();
    Game::new(plan, vec![Box::new(cues)], 3).unwrap()
}

fn seen(a: &Authority<'_>, viewer: Viewer) -> Vec<(Name, Value)> {
    let ours = |event: Event| match event {
        Event::Module {
            module, name, data, ..
        } if module == CUES => Some((name, data)),
        _ => None,
    };
    let history = a.log().history().into_iter();
    history
        .filter_map(|e| e.project(viewer).is_some().then_some(e))
        .filter_map(ours)
        .collect()
}

#[test]
fn a_cue_is_given_and_done_at_once_and_everyone_sees_it() {
    let game = game();
    let mut a = Authority::new(&game, Seed::from_u64(1), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    assert_eq!(a.state().phase, PhaseStatus::Ended);
    let both = [CUE_GIVEN, CUE_DONE].map(|name| (name, cue(name!("draw-a-word"))));
    for viewer in [Viewer::Public, Viewer::Seat(SeatId(0))] {
        assert_eq!(seen(&a, viewer), both, "{viewer:?}");
    }
    // It isn't a line in the story.
    let told = |key: &str| a.story(Viewer::Public).iter().any(|l| l.text.key == *key);
    assert!(!told(CUE_GIVEN.as_str()) && !told(CUE_DONE.as_str()));
    assert_eq!(&replay(a.log()).unwrap(), a.state());
    let report = rerun(&game, a.log(), &Seed::from_u64(1)).unwrap();
    assert_eq!(report.checked, a.log().effective().len());
}

#[test]
fn a_cue_needs_its_name_and_nothing_else() {
    let check = |settings: &Value| Cues::default().check_settings(&DRAW, settings);
    assert!(check(&cue(name!("draw-a-word"))).is_ok());
    assert!(check(&Value::Unit).unwrap_err().contains("cue"));
    let more = Value::Map(
        [
            (name!("cue"), Value::Name(name!("draw-a-word"))),
            (name!("seconds"), Value::Int(5)),
        ]
        .into(),
    );
    assert!(check(&more).is_err());
}

#[test]
fn nobody_is_waited_for() {
    let ends = Cues::default().unattended(&cue(name!("draw-a-word")));
    assert_eq!(ends, Unattended::Ends(vec![CUE_DONE]));
}
