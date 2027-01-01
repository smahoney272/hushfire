//! A module sets deadlines and hears its own timers fire
//! ([ADR 0030](../../../docs/adr/0030-module-timers.md)).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use hushfire_engine::deadline::{DeadlineChange, DeadlineError, SetDeadline};
use hushfire_engine::engine::{Authority, Fault, Game, Rejection, replay, rerun};
use hushfire_engine::event::{Event, PlayerEvent};
use hushfire_engine::id::{AuthorityEpoch, DeadlineId, ModuleId, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Edit, Input};
use hushfire_engine::module::{EventDecl, Module, ModuleContext, Refusal};
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::projection::Projection;
use hushfire_engine::rng::{DetRng, Seed};
use hushfire_engine::screen::view::Deadline;
use hushfire_engine::state::ApplyError;
use hushfire_engine::timing::{Adjustable, TimeUp, Timing};
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Viewer, Visibility, VisibilityClass};
use proptest::prelude::*;

const COUNTDOWN: ModuleId = ModuleId(name!("countdown"));
const OTHER: ModuleId = ModuleId(name!("other"));
/// The countdown's own deadline.
const COUNT: DeadlineId = DeadlineId(name!("count"));
/// The deadline the first phase's exit waits for.
const PHASE_TIMER: DeadlineId = DeadlineId(name!("phase-timer"));
const SEATS: u16 = 3;

/// Counts down when told to, and rings when its timer fires.
#[derive(Debug)]
struct Countdown;

impl Module for Countdown {
    fn id(&self) -> ModuleId {
        COUNTDOWN
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![EventDecl::new(name!("rang"), VisibilityClass::Public)]
    }

    fn handle(
        &self,
        _: &ModuleContext<'_>,
        command: &Command,
        _: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let change = match command.action.as_str() {
            "start" => DeadlineChange::Set { seconds: 30 },
            "pause" => DeadlineChange::Paused,
            "resume" => DeadlineChange::Resumed,
            "extend" => DeadlineChange::Extended { seconds: 10 },
            "stop" => DeadlineChange::Ended,
            // Sets a deadline in another module's name.
            "forge" => {
                return Ok(vec![Event::Deadline {
                    module: OTHER,
                    deadline: COUNT,
                    change: DeadlineChange::Set { seconds: 5 },
                }]);
            }
            _ => return Err(Refusal(name!("unknown-action"))),
        };
        Ok(vec![Event::Deadline {
            module: COUNTDOWN,
            deadline: COUNT,
            change,
        }])
    }

    fn on_deadline(
        &self,
        _: &ModuleContext<'_>,
        deadline: &DeadlineId,
        _: &mut DetRng,
    ) -> Vec<Event> {
        vec![Event::Module {
            module: COUNTDOWN,
            name: name!("rang"),
            data: Value::Name(deadline.0.clone()),
            visibility: Visibility::Public,
        }]
    }
}

/// Sets the countdown's deadline, or one of its own, in its own name.
#[derive(Debug)]
struct Other;

impl Module for Other {
    fn id(&self) -> ModuleId {
        OTHER
    }

    fn events(&self) -> Vec<EventDecl> {
        Vec::new()
    }

    fn handle(
        &self,
        _: &ModuleContext<'_>,
        command: &Command,
        _: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let deadline = match command.action.as_str() {
            "take" => COUNT,
            "own" => DeadlineId(name!("own")),
            _ => return Err(Refusal(name!("unknown-action"))),
        };
        Ok(vec![Event::Deadline {
            module: OTHER,
            deadline,
            change: DeadlineChange::Set { seconds: 60 },
        }])
    }
}

/// Two phases: the first runs both modules and ends on its own deadline or when advanced, the
/// second runs the countdown alone.
fn game() -> Game {
    let used = |module| ModuleUse {
        module,
        settings: Value::Unit,
    };
    let plan = PhasePlan {
        start: PhaseId(name!("first")),
        phases: vec![
            Phase {
                id: PhaseId(name!("first")),
                modules: vec![used(COUNTDOWN), used(OTHER)],
                exits: vec![
                    Exit {
                        when: Trigger::Deadline(PHASE_TIMER),
                        to: Transition::To(PhaseId(name!("second"))),
                    },
                    Exit {
                        when: Trigger::Advance,
                        to: Transition::To(PhaseId(name!("second"))),
                    },
                ],
            },
            Phase {
                id: PhaseId(name!("second")),
                modules: vec![used(COUNTDOWN)],
                exits: vec![Exit {
                    when: Trigger::Advance,
                    to: Transition::End,
                }],
            },
        ],
    };
    Game::new(plan, vec![Box::new(Countdown), Box::new(Other)], SEATS).unwrap()
}

fn command(module: ModuleId, action: &str) -> Input {
    Input::Command(Command {
        actor: Actor::Facilitator,
        module,
        action: hushfire_engine::id::Name::new(action).unwrap(),
        args: Value::Unit,
    })
}

fn fired(deadline: DeadlineId) -> Input {
    Input::TimerFired { deadline }
}

fn started(game: &Game) -> Authority<'_> {
    let mut a = Authority::new(game, Seed::from_u64(7), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    a
}

fn outcomes(a: &mut Authority<'_>, input: Input) -> Result<Vec<Event>, Rejection> {
    a.submit(input).map(|batch| batch.outcomes.clone())
}

fn count(change: DeadlineChange) -> Event {
    Event::Deadline {
        module: COUNTDOWN,
        deadline: COUNT,
        change,
    }
}

/// The game with the countdown's timer in the first phase one the Narrator can change.
fn adjustable() -> Game {
    let timer = Adjustable {
        module: COUNTDOWN,
        least: 10,
        most: 90,
        usual: 30,
    };
    game().with_timers([(PhaseId(name!("first")), timer)].into(), [].into())
}

/// Asks for time to run out in the first phase without anything happening.
fn wait(by: Actor) -> Input {
    let timing = Timing {
        seconds: Some(30),
        then: TimeUp::Wait,
    };
    Input::Edit {
        by,
        edit: Edit::Timers([(PhaseId(name!("first")), timing)].into()),
        reason: None,
    }
}

#[test]
fn only_a_narrator_changes_timers() {
    let game = adjustable();
    let mut a = started(&game);
    for by in [Actor::Host, Actor::Seat(SeatId(0))] {
        assert_eq!(outcomes(&mut a, wait(by)), Err(Rejection::NotAllowed));
    }
    assert!(outcomes(&mut a, wait(Actor::Facilitator)).is_ok());
}

#[test]
fn only_the_timer_that_was_changed_waits_and_not_while_its_paused() {
    let game = adjustable();
    let mut a = started(&game);
    a.submit(wait(Actor::Facilitator)).unwrap();
    a.submit(command(COUNTDOWN, "start")).unwrap();
    a.submit(command(OTHER, "own")).unwrap();
    let own = DeadlineId(name!("own"));
    let ended = Event::Deadline {
        module: OTHER,
        deadline: own.clone(),
        change: DeadlineChange::Ended,
    };
    assert_eq!(outcomes(&mut a, fired(own)), Ok(vec![ended]));

    a.submit(command(COUNTDOWN, "pause")).unwrap();
    assert!(outcomes(&mut a, fired(COUNT)).is_err());
    a.submit(command(COUNTDOWN, "resume")).unwrap();
    let ran_out = count(DeadlineChange::RanOut);
    assert_eq!(outcomes(&mut a, fired(COUNT)), Ok(vec![ran_out]));
}

#[test]
fn a_module_hears_its_own_timer_when_it_fires() {
    let game = game();
    let mut a = started(&game);
    a.submit(command(COUNTDOWN, "start")).unwrap();
    assert_eq!(
        a.state().deadlines.get(&COUNT),
        Some(&SetDeadline {
            module: COUNTDOWN,
            seconds: 30,
            paused: false,
        })
    );

    let rang = Event::Module {
        module: COUNTDOWN,
        name: name!("rang"),
        data: Value::Name(name!("count")),
        visibility: Visibility::Public,
    };
    assert_eq!(
        outcomes(&mut a, fired(COUNT)).unwrap(),
        vec![count(DeadlineChange::Ended), rang],
        "the deadline ends, then its module acts"
    );
    assert!(a.state().deadlines.is_empty());
    assert_eq!(a.state().phase.current(), Some(&PhaseId(name!("first"))));
    assert_eq!(
        outcomes(&mut a, fired(COUNT)),
        Err(Rejection::NoSuchDeadline),
        "it fires once"
    );
}

/// With another module in the phase or without.
#[test]
fn a_modules_timer_fires_where_its_the_only_module() {
    let game = game();
    let mut a = started(&game);
    a.submit(Input::Advance {
        by: Actor::Facilitator,
    })
    .unwrap();
    a.submit(command(COUNTDOWN, "start")).unwrap();
    let batch = outcomes(&mut a, fired(COUNT)).unwrap();
    assert_eq!(batch.first(), Some(&count(DeadlineChange::Ended)));
    assert_eq!(batch.len(), 2);
}

#[test]
fn a_timer_that_isnt_running_is_refused() {
    let game = game();
    let mut a = started(&game);
    assert_eq!(
        outcomes(&mut a, fired(COUNT)),
        Err(Rejection::NoSuchDeadline),
        "never set"
    );
    a.submit(command(COUNTDOWN, "start")).unwrap();
    a.submit(command(COUNTDOWN, "pause")).unwrap();
    assert_eq!(
        outcomes(&mut a, fired(COUNT)),
        Err(Rejection::NoSuchDeadline),
        "paused"
    );
    a.submit(command(COUNTDOWN, "resume")).unwrap();
    a.submit(command(COUNTDOWN, "stop")).unwrap();
    assert_eq!(
        outcomes(&mut a, fired(COUNT)),
        Err(Rejection::NoSuchDeadline),
        "ended by its module, so a late timer changes nothing"
    );
    assert_eq!(Rejection::NoSuchDeadline.reason(), name!("not-now"));
}

#[test]
fn a_phase_exit_on_a_deadline_comes_first() {
    let game = game();
    let mut a = started(&game);
    a.submit(command(COUNTDOWN, "start")).unwrap();
    a.submit(fired(PHASE_TIMER)).unwrap();
    assert_eq!(a.state().phase.current(), Some(&PhaseId(name!("second"))));
    assert!(
        a.state().deadlines.is_empty(),
        "entering a phase ends every deadline"
    );
    assert_eq!(
        outcomes(&mut a, fired(COUNT)),
        Err(Rejection::NoSuchDeadline)
    );
}

#[test]
fn a_module_changes_only_its_own_deadlines() {
    let game = game();
    let mut a = started(&game);
    assert!(
        matches!(
            outcomes(&mut a, command(COUNTDOWN, "forge")),
            Err(Rejection::Fault(Fault::ForeignEvent { .. }))
        ),
        "a deadline in another module's name"
    );
    a.submit(command(COUNTDOWN, "start")).unwrap();
    assert_eq!(
        outcomes(&mut a, command(OTHER, "take")),
        Err(Rejection::Fault(Fault::Apply(ApplyError::Deadline(
            DeadlineError::NotYours(COUNT)
        )))),
        "a deadline another module set"
    );
    a.submit(command(COUNTDOWN, "stop")).unwrap();
    assert_eq!(
        outcomes(&mut a, command(COUNTDOWN, "pause")),
        Err(Rejection::Fault(Fault::Apply(ApplyError::Deadline(
            DeadlineError::NotSet(COUNT)
        )))),
        "a deadline that isn't set"
    );
    a.submit(command(OTHER, "own")).unwrap();
    assert_eq!(a.state().deadlines.len(), 1);
}

#[test]
fn every_viewer_sees_a_deadline_and_the_table_lists_it() {
    let game = game();
    let mut a = started(&game);
    for action in ["start", "extend", "pause"] {
        a.submit(command(COUNTDOWN, action)).unwrap();
    }
    let listed = vec![Deadline {
        id: COUNT,
        seconds: 40,
        paused: true,
    }];
    let viewers = (0..SEATS)
        .map(|s| Viewer::Seat(SeatId(s)))
        .chain([Viewer::Public, Viewer::Truth]);
    for viewer in viewers {
        assert_eq!(a.view(viewer).table.deadlines, listed, "{viewer:?}");
        let events = match a.project(viewer) {
            Projection::Seat(view) => view.events,
            Projection::Public(view) => view.events,
            Projection::Truth(_) => continue,
        };
        let seen: Vec<_> = events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::Deadline { .. }))
            .collect();
        assert_eq!(seen.len(), 3, "{viewer:?} sees every change");
    }
    for event in a.log().batches().iter().flat_map(|b| &b.outcomes) {
        if matches!(event, Event::Deadline { .. }) {
            assert_eq!(event.visibility(), Visibility::Public);
        }
    }

    // Pausing and extending are news, setting it isn't: the table shows the deadline itself.
    let story: Vec<String> = a
        .story(Viewer::Public)
        .iter()
        .map(|line| line.text.key.clone())
        .filter(|key| key.starts_with("deadline"))
        .collect();
    assert_eq!(story, ["deadline-extended", "deadline-paused"]);

    a.submit(command(COUNTDOWN, "resume")).unwrap();
    a.submit(fired(COUNT)).unwrap();
    assert_eq!(a.view(Viewer::Public).table.deadlines, Vec::new());
}

#[test]
fn entering_a_phase_ends_every_deadline() {
    let game = game();
    let mut a = started(&game);
    a.submit(command(COUNTDOWN, "start")).unwrap();
    a.submit(command(OTHER, "own")).unwrap();
    a.submit(Input::Advance {
        by: Actor::Facilitator,
    })
    .unwrap();
    assert!(a.state().deadlines.is_empty());
    assert_eq!(a.view(Viewer::Public).table.deadlines, Vec::new());
}

#[test]
fn a_paused_game_takes_only_corrections_and_says_so_to_everyone() {
    let game = game();
    let mut a = started(&game);
    let policy = Actor::Policy(name!("narrator-away"));
    let pause = |by| Input::Pause { by };
    let resume = |by| Input::Resume { by };
    a.submit(command(COUNTDOWN, "start")).unwrap();
    for player in [pause, resume] {
        let refused = outcomes(&mut a, player(Actor::Seat(SeatId(0))));
        assert_eq!(refused, Err(Rejection::NotAllowed));
    }
    let not = outcomes(&mut a, resume(Actor::Facilitator));
    assert_eq!(not, Err(Rejection::NotPaused));
    let why = name!("narrator-away");
    assert_eq!(
        outcomes(&mut a, pause(policy)).unwrap(),
        vec![Event::Paused { why: why.clone() }]
    );
    let advance = Input::Advance {
        by: Actor::Facilitator,
    };
    let refused = [
        command(COUNTDOWN, "stop"),
        fired(COUNT),
        fired(PHASE_TIMER),
        advance,
    ];
    for input in refused.into_iter().chain([pause(Actor::Facilitator)]) {
        assert_eq!(outcomes(&mut a, input), Err(Rejection::Paused));
    }
    a.submit(Input::Edit {
        by: Actor::Facilitator,
        edit: Edit::Leave { seat: SeatId(2) },
        reason: None,
    })
    .unwrap();

    let viewers = [Viewer::Seat(SeatId(0)), Viewer::Public, Viewer::Truth];
    for viewer in viewers {
        let table = a.view(viewer).table;
        assert_eq!(table.paused, Some(why.clone()), "{viewer:?}");
        assert!(table.deadlines[0].paused, "{viewer:?}");
    }
    a.submit(resume(Actor::Facilitator)).unwrap();
    for viewer in viewers {
        let table = a.view(viewer).table;
        assert_eq!(table.paused, None, "{viewer:?}");
        assert!(!table.deadlines[0].paused, "{viewer:?}");
        let story = a.story(viewer);
        let keys: Vec<_> = story.iter().map(|line| line.text.key.as_str()).collect();
        assert!(keys.contains(&"game-paused-narrator-away"), "{keys:?}");
        assert!(keys.contains(&"game-resumed"), "{keys:?}");
    }
    a.submit(fired(COUNT)).unwrap();
}

#[derive(Debug, Clone)]
enum Step {
    Command(&'static str),
    Other(&'static str),
    Fire(bool),
    Advance,
    Pause,
    Resume,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        4 => prop::sample::select(vec!["start", "pause", "resume", "extend", "stop"])
            .prop_map(Step::Command),
        1 => prop::sample::select(vec!["take", "own"]).prop_map(Step::Other),
        3 => any::<bool>().prop_map(Step::Fire),
        1 => Just(Step::Advance),
        1 => Just(Step::Pause),
        1 => Just(Step::Resume),
    ]
}

proptest! {
    /// Replaying a game whose modules' timers fired gives the state live play reached, a re-run
    /// gives the same outcomes, and every viewer's table agrees on the deadlines.
    #[test]
    fn replay_with_fired_timers_equals_live_play(steps in prop::collection::vec(step(), 0..40)) {
        let game = game();
        let mut a = started(&game);
        for step in steps {
            let input = match step {
                Step::Command(action) => command(COUNTDOWN, action),
                Step::Other(action) => command(OTHER, action),
                Step::Fire(own) => fired(if own { COUNT } else { PHASE_TIMER }),
                Step::Advance => Input::Advance { by: Actor::Facilitator },
                Step::Pause => Input::Pause { by: Actor::Facilitator },
                Step::Resume => Input::Resume { by: Actor::Facilitator },
            };
            // Refusals and faults log nothing.
            let _ = a.submit(input);
        }
        prop_assert_eq!(&replay(a.log()).unwrap(), a.state());
        let report = rerun(&game, a.log(), &Seed::from_u64(7)).unwrap();
        prop_assert_eq!(report.checked, a.log().batches().len());

        let table = a.view(Viewer::Truth).table.deadlines;
        let expected: Vec<Deadline> = a
            .state()
            .deadlines
            .iter()
            .map(|(id, set)| Deadline {
                id: id.clone(),
                seconds: set.seconds,
                paused: set.paused || a.state().paused.is_some(),
            })
            .collect();
        prop_assert_eq!(&table, &expected);
        for viewer in (0..SEATS).map(|s| Viewer::Seat(SeatId(s))).chain([Viewer::Public]) {
            prop_assert_eq!(&a.view(viewer).table.deadlines, &table);
        }
    }
}
