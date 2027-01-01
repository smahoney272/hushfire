//! Engine promises, checked on generated games (`docs/design/engine.md#testing`).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use hushfire_engine::engine::{Authority, Correction, replay, rerun};
use hushfire_engine::event::{Event, PhaseEntry};
use hushfire_engine::id::{
    AuthorityEpoch, BatchIndex, EngineVersion, Fact, ModuleId, PhaseId, SeatId, ViewStep,
};
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::layers::{Chooser, Known, Look, Subject};
use hushfire_engine::log::{Batch, GameLog};
use hushfire_engine::name;
use hushfire_engine::projection::{Projection, SeenKnown, project};
use hushfire_engine::rng::Seed;
use hushfire_engine::state::GameState;
use hushfire_engine::toy;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_engine::visibility::Visibility;
use proptest::prelude::*;

#[derive(Debug, Clone)]
enum Step {
    Accuse(u16, u16),
    Advance,
    Timer,
    Rewind(u64),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        6 => (0..8_u16, 0..8_u16).prop_map(|(a, b)| Step::Accuse(a, b)),
        1 => Just(Step::Advance),
        1 => Just(Step::Timer),
        1 => (0..20_u64).prop_map(Step::Rewind),
    ]
}

fn input(step: &Step) -> Input {
    match step {
        Step::Accuse(a, b) => toy::accuse(SeatId(*a), SeatId(*b)),
        Step::Advance => Input::Advance {
            by: Actor::Facilitator,
        },
        Step::Timer => Input::TimerFired {
            deadline: toy::SEARCH_TIMER,
        },
        Step::Rewind(to) => Input::Rewind {
            by: Actor::Facilitator,
            to: BatchIndex(*to),
        },
    }
}

/// Plays a generated game, ignoring rejected inputs as an authority would.
fn play<'g>(game: &'g hushfire_engine::engine::Game, seed: u64, steps: &[Step]) -> Authority<'g> {
    let mut authority = Authority::new(game, Seed::from_u64(seed), AuthorityEpoch(0), None);
    authority.submit(Input::Start).unwrap();
    for s in steps {
        let _ = authority.submit(input(s));
    }
    authority
}

/// What a view says is known, without when.
fn seen(known: &[SeenKnown]) -> Vec<(Subject, Fact, Value)> {
    known
        .iter()
        .map(|k| (k.about, k.fact.clone(), k.value.clone()))
        .collect()
}

/// What the knowledge layer holds, without when.
fn facts(known: &[Known]) -> Vec<(Subject, Fact, Value)> {
    known
        .iter()
        .map(|k| (k.about, k.fact.clone(), k.value.clone()))
        .collect()
}

const SEATS: u16 = 4;

/// Events of every visibility, for games built straight from outcomes.
fn event() -> impl Strategy<Value = Event> {
    let seat = || (0..SEATS).prop_map(SeatId);
    prop_oneof![
        (seat(), seat(), 0..3_i64).prop_map(|(seat, about, v)| Event::Told {
            seat,
            about: Subject::Seat(about),
            fact: Fact(name!("seen")),
            look: Look {
                truth: Value::Int(v),
                shown: Value::Int(v),
                chosen_by: Chooser::Truth,
            },
        }),
        (seat(), 0..3_i64).prop_map(|(seat, v)| Event::Module {
            module: ModuleId(name!("watch")),
            name: name!("noticed"),
            data: Value::Int(v),
            visibility: Visibility::seat(seat),
        }),
        (0..3_i64).prop_map(|v| Event::TruthSet {
            subject: Subject::Game,
            fact: Fact(name!("secret")),
            value: Value::Int(v),
        }),
        (0..3_i64).prop_map(|v| Event::Announced {
            about: Subject::Game,
            fact: Fact(name!("news")),
            value: Value::Int(v),
        }),
        prop_oneof![Just("day"), Just("night")].prop_map(|p| Event::PhaseEntered {
            phase: PhaseId::new(p).unwrap(),
            entry: PhaseEntry::Next,
        }),
    ]
}

/// A log and state with these batches of outcomes, numbered from 0.
fn build(batches: &[Vec<Event>]) -> (GameLog, GameState) {
    let mut log = GameLog::new(SEATS, None);
    let mut state = GameState::new(SEATS);
    for (i, outcomes) in batches.iter().enumerate() {
        let index = BatchIndex(i as u64);
        for e in outcomes {
            state.apply(e, index).unwrap();
        }
        log.push(Batch {
            index,
            authority: AuthorityEpoch(0),
            engine: EngineVersion::current(),
            input: Input::Advance {
                by: Actor::Facilitator,
            },
            outcomes: outcomes.clone(),
        })
        .unwrap();
    }
    (log, state)
}

/// Each viewer's own count of what they've seen says when they learned something, and skips what they couldn't see.
#[test]
fn what_someone_learned_is_placed_among_the_steps_they_saw() {
    let news = |v| Event::Announced {
        about: Subject::Game,
        fact: Fact(name!("news")),
        value: Value::Int(v),
    };
    let told = Event::Told {
        seat: SeatId(0),
        about: Subject::Seat(SeatId(1)),
        fact: Fact(name!("seen")),
        look: Look {
            truth: Value::Int(1),
            shown: Value::Int(1),
            chosen_by: Chooser::Truth,
        },
    };
    let secret = Event::TruthSet {
        subject: Subject::Game,
        fact: Fact(name!("secret")),
        value: Value::Int(1),
    };
    let batches = [
        vec![news(0)],
        vec![secret.clone()],
        vec![news(1)],
        vec![secret],
        vec![told],
    ];
    let (log, state) = build(&batches);
    let Projection::Seat(view) = project(&log, &state, Viewer::Seat(SeatId(0))) else {
        panic!("the seat is in the game");
    };
    let learned = view.known.iter().find(|k| k.fact == Fact(name!("seen")));
    assert_eq!(learned.unwrap().step, ViewStep(2));
}

/// Every player's and the public's events, each written out, in a stable order.
fn told(authority: &Authority<'_>, viewer: Viewer) -> Vec<String> {
    let events = match authority.project(viewer) {
        Projection::Seat(v) => v.events,
        Projection::Public(v) => v.events,
        Projection::Truth(_) => Vec::new(),
    };
    let mut written: Vec<String> = events.iter().map(|e| format!("{e:?}")).collect();
    written.sort();
    written
}

/// What every player and the public see: the phase, what they know, and what they were told.
fn every_view(authority: &Authority<'_>, seats: u16) -> Vec<String> {
    (0..seats)
        .map(|s| Viewer::Seat(SeatId(s)))
        .chain([Viewer::Public])
        .map(|viewer| match authority.project(viewer) {
            Projection::Seat(v) => format!("{:?} {:?} {:?}", v.phase, seen(&v.known), v.events),
            Projection::Public(v) => format!("{:?} {:?} {:?}", v.phase, seen(&v.known), v.events),
            Projection::Truth(_) => String::new(),
        })
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// Correcting a mistaken input away, with every later input played again, leaves every player
    /// seeing what they would have seen had the mistake never been made.
    #[test]
    fn a_correction_matches_the_game_played_right(
        seats in 3..8_u16,
        seed: u64,
        steps in prop::collection::vec(step(), 0..24),
        wrong in (0..8_u16, 0..8_u16),
        at in 0..24_usize,
    ) {
        let game = toy::game(seats).unwrap();
        let steps: Vec<Step> = steps.into_iter().filter(|s| !matches!(s, Step::Rewind(_))).collect();
        let at = at.min(steps.len());
        let mut authority = Authority::new(&game, Seed::from_u64(seed), AuthorityEpoch(0), None);
        authority.submit(Input::Start).unwrap();
        for s in &steps[..at] {
            let _ = authority.submit(input(s));
        }
        let mistake = toy::accuse(SeatId(wrong.0 % seats), SeatId(wrong.1 % seats));
        let Ok(to) = authority.submit(mistake).map(|batch| batch.index) else {
            return Ok(());
        };
        // The later inputs the game accepted, as the Narrator entered them.
        let mut later = Vec::new();
        for s in &steps[at..] {
            if authority.submit(input(s)).is_ok() {
                later.push(s.clone());
            }
        }
        let viewers: Vec<Viewer> =
            (0..seats).map(|s| Viewer::Seat(SeatId(s))).chain([Viewer::Public]).collect();
        let before: Vec<Vec<String>> = viewers.iter().map(|v| told(&authority, *v)).collect();
        let undo = Correction { by: Actor::Facilitator, to, inputs: Vec::new(), confirmed: true };
        let corrected = authority.correct(undo).unwrap();

        // The list of what changed is complete: what each viewer saw, less what was withdrawn,
        // plus what was added, is what they see now.
        for (viewer, mut seen_before) in viewers.iter().zip(before) {
            if let Some(changed) = corrected.told.get(viewer) {
                for event in &changed.withdrawn {
                    let gone = format!("{event:?}");
                    let i = seen_before.iter().position(|e| *e == gone).unwrap();
                    seen_before.remove(i);
                }
                seen_before.extend(changed.added.iter().map(|e| format!("{e:?}")));
                seen_before.sort();
            }
            prop_assert_eq!(seen_before, told(&authority, *viewer));
        }

        let right: Vec<Step> = steps[..at].iter().cloned().chain(later).collect();
        let played_right = play(&game, seed, &right);
        prop_assert_eq!(every_view(&authority, seats), every_view(&played_right, seats));
        prop_assert_eq!(&replay(authority.log()).unwrap(), authority.state());
        rerun(&game, authority.log(), &Seed::from_u64(seed)).unwrap();
    }

    /// The same game, log and seed always give the same result.
    #[test]
    fn determinism(seats in 2..8_u16, seed: u64, steps in prop::collection::vec(step(), 0..30)) {
        let game = toy::game(seats).unwrap();
        let a = play(&game, seed, &steps);
        let b = play(&game, seed, &steps);
        prop_assert_eq!(a.log(), b.log());
        prop_assert_eq!(a.state(), b.state());
    }

    /// Rebuilding from the log matches the state built step by step, including after storage.
    #[test]
    fn replay_equals_live_play(seats in 2..8_u16, seed: u64, steps in prop::collection::vec(step(), 0..30)) {
        let game = toy::game(seats).unwrap();
        let authority = play(&game, seed, &steps);
        prop_assert_eq!(&replay(authority.log()).unwrap(), authority.state());
        let stored = serde_json::to_string(authority.log()).unwrap();
        let loaded = serde_json::from_str(&stored).unwrap();
        prop_assert_eq!(&replay(&loaded).unwrap(), authority.state());
    }

    /// Re-running the log's inputs gives exactly the recorded outcomes.
    #[test]
    fn inputs_agree_with_outcomes(seats in 2..8_u16, seed: u64, steps in prop::collection::vec(step(), 0..30)) {
        let game = toy::game(seats).unwrap();
        let authority = play(&game, seed, &steps);
        let report = rerun(&game, authority.log(), &Seed::from_u64(seed)).unwrap();
        prop_assert_eq!(report.checked, authority.log().effective().len());
    }

    /// No seat or public view includes anything its visibility doesn't allow: no truth, no other
    /// seat's private knowledge, and nothing the public view lacks beyond the seat's own.
    #[test]
    fn projections_hold_only_what_the_viewer_may_see(seats in 2..8_u16, seed: u64, steps in prop::collection::vec(step(), 0..30)) {
        let game = toy::game(seats).unwrap();
        let authority = play(&game, seed, &steps);
        let state = authority.state();

        let Projection::Public(public) = authority.project(Viewer::Public) else {
            return Err(TestCaseError::fail("public viewer got another view"));
        };
        prop_assert_eq!(seen(&public.known), facts(&state.knowledge.public));

        for seat in state.seats.iter().copied() {
            let Projection::Seat(view) = authority.project(Viewer::Seat(seat)) else {
                return Err(TestCaseError::fail("seat viewer got another view"));
            };
            prop_assert_eq!(seen(&view.known), facts(&state.knowledge.for_seat(seat)));

            // Every event the seat sees is one its visibility allows.
            let allowed = authority
                .log()
                .effective()
                .iter()
                .flat_map(|b| b.outcomes.iter())
                .filter(|e| e.visibility().allows(Viewer::Seat(seat)))
                .count();
            prop_assert_eq!(view.events.len(), allowed);

            // Everything public is in every seat's view.
            for event in &public.events {
                prop_assert!(view.events.contains(event));
            }

            // Before the token is found, only its holder's view mentions it.
            let found = state.knowledge.public.iter().any(|k| k.fact == toy::HOLDS_TOKEN);
            let holds = state.truth.get(
                hushfire_engine::layers::Subject::Seat(seat),
                &toy::HOLDS_TOKEN,
            ) == Some(&hushfire_engine::value::Value::Bool(true));
            let json = serde_json::to_string(&view).unwrap();
            if !found && !holds {
                prop_assert!(!json.contains("holds-token"), "{} saw the token: {}", seat, json);
            }
        }
    }

    /// Non-interference: a viewer's projection is the same whether or not the game also had
    /// batches that viewer couldn't see. Nothing in it, such as when something was learned, lets
    /// a player count hidden night actions, other seats' private results or corrections.
    #[test]
    fn batches_a_viewer_cannot_see_leave_its_view_unchanged(batches in prop::collection::vec(prop::collection::vec(event(), 0..4), 0..12)) {
        let (log, state) = build(&batches);
        let mut viewers = vec![Viewer::Public];
        viewers.extend((0..SEATS).map(|s| Viewer::Seat(SeatId(s))));
        for viewer in viewers {
            let seen: Vec<_> = batches
                .iter()
                .filter(|b| b.iter().any(|e| e.project(viewer).is_some()))
                .cloned()
                .collect();
            let (seen_log, seen_state) = build(&seen);
            prop_assert_eq!(
                project(&log, &state, viewer),
                project(&seen_log, &seen_state, viewer),
                "{:?}'s view changed with batches it couldn't see",
                viewer
            );
        }
    }

    /// Logs never contain the seed, so it can't leak through a log backup or a truth view.
    #[test]
    fn the_seed_never_reaches_a_log_or_projection(seed: u64, steps in prop::collection::vec(step(), 0..20)) {
        let game = toy::game(4).unwrap();
        let authority = play(&game, seed, &steps);
        let words: Vec<String> = Seed::from_u64(seed)
            .to_bytes()
            .as_chunks::<8>()
            .0
            .iter()
            .map(|c| u64::from_le_bytes(*c).to_string())
            .collect();
        let mut texts = vec![serde_json::to_string(authority.log()).unwrap()];
        for viewer in [Viewer::Public, Viewer::Truth, Viewer::Seat(SeatId(0))] {
            texts.push(serde_json::to_string(&authority.project(viewer)).unwrap());
        }
        for text in &texts {
            for word in &words {
                prop_assert!(!text.contains(word.as_str()));
            }
        }
    }
}
