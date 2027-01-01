//! Engine promises for the day modules, checked on generated games with generated vote settings:
//! determinism, replay equals live play, inputs agree with outcomes, nobody sees a ballot they
//! shouldn't (`docs/design/engine.md#testing`), and a death the table wasn't told of changes
//! nothing anyone is offered or refused (ADR 0040).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod support;

use hushfire_engine::engine::{Authority, Game, replay, rerun};
use hushfire_engine::event::Event;
use hushfire_engine::id::{AuthorityEpoch, BatchIndex};
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::name;
use hushfire_engine::projection::Projection;
use hushfire_engine::rng::Seed;
use hushfire_engine::screen::check;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Viewer, Visibility};
use hushfire_stdlib::ENGLISH;
use hushfire_stdlib::day::clock;
use hushfire_stdlib::day::vote::{
    BALLOT_CAST, BALLOT_RECORDED, Ballot, VOTE_CLOSED, VoteSettings, close, execute, nominate,
    resolve, vote, vote_for,
};
use proptest::prelude::*;
use support::{DAY_TIMER, VOTING, game, map, n, seat, set_truth, teams};

/// Vote settings that parse: every combination but the two that conflict.
fn settings() -> impl Strategy<Value = Value> {
    (
        prop::bool::ANY,
        prop::bool::ANY,
        0..3_usize,
        0..4_usize,
        prop::bool::ANY,
        prop::bool::ANY,
        prop::bool::ANY,
        prop::bool::ANY,
        0..3_usize,
        1..3_i64,
    )
        .prop_map(
            |(choose, round, ballots, needed, random, end_of_day, skip, change, dead, limit)| {
                let needed = match needed {
                    0 => n("plurality"),
                    1 => n("more-than-half"),
                    2 => n("at-least-half"),
                    _ => Value::Int(2),
                };
                map(&[
                    ("kind", n(if choose { "choose" } else { "nominate" })),
                    ("order", n(if round { "round" } else { "together" })),
                    (
                        "ballots",
                        n(["open", "hidden-until-close", "secret"][ballots]),
                    ),
                    ("needed", needed),
                    ("ties", n(if random { "random" } else { "no-one" })),
                    (
                        "resolve",
                        n(if end_of_day && !choose {
                            "end-of-day"
                        } else {
                            "at-once"
                        }),
                    ),
                    ("skip", Value::Bool(skip)),
                    ("change-votes", Value::Bool(change && !round)),
                    ("dead-votes", n(["none", "once", "full"][dead])),
                    ("nominations-per-seat", Value::Int(limit)),
                    ("nominations-per-nominee", Value::Int(limit)),
                    ("reveal", n("role")),
                ])
            },
        )
}

#[derive(Debug, Clone)]
enum Step {
    Nominate(u16, u16),
    Vote(u16, u8),
    VoteFor(u16, u8),
    Close,
    Resolve,
    Execute(u16),
    Advance,
    Timer,
    Pause,
    Rewind(u64),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        4 => (0..7_u16, 0..7_u16).prop_map(|(a, b)| Step::Nominate(a, b)),
        10 => (0..7_u16, 0..10_u8).prop_map(|(a, b)| Step::Vote(a, b)),
        2 => (0..7_u16, 0..10_u8).prop_map(|(a, b)| Step::VoteFor(a, b)),
        1 => Just(Step::Close),
        1 => Just(Step::Resolve),
        1 => (0..7_u16).prop_map(Step::Execute),
        2 => Just(Step::Advance),
        1 => Just(Step::Timer),
        1 => Just(Step::Pause),
        1 => (0..30_u64).prop_map(Step::Rewind),
    ]
}

fn ballot(b: u8) -> Ballot {
    match b {
        0..=2 => Ballot::Yes,
        3..=5 => Ballot::No,
        6 => Ballot::Skip,
        _ => Ballot::For(seat(u16::from(b) - 7)),
    }
}

fn input(step: &Step) -> Input {
    match step {
        Step::Nominate(a, b) => nominate(seat(*a), seat(*b)),
        Step::Vote(a, b) => vote(seat(*a), ballot(*b)),
        Step::VoteFor(a, b) => vote_for(seat(*a), ballot(*b)),
        Step::Close => close(Actor::Policy(name!("vote-timer"))),
        Step::Resolve => resolve(Actor::Facilitator),
        Step::Execute(a) => execute(seat(*a)),
        Step::Advance => Input::Advance {
            by: Actor::Facilitator,
        },
        Step::Timer => Input::TimerFired {
            deadline: DAY_TIMER,
        },
        Step::Pause => clock::command(Actor::Host, name!("pause")),
        Step::Rewind(to) => Input::Rewind {
            by: Actor::Facilitator,
            to: BatchIndex(*to),
        },
    }
}

const SEATS: usize = 7;

fn play<'g>(game: &'g Game, seed: u64, steps: &[Step]) -> Authority<'g> {
    let mut authority = Authority::new(game, Seed::from_u64(seed), AuthorityEpoch(0), None);
    authority.submit(Input::Start).unwrap();
    for s in steps {
        let _ = authority.submit(input(s));
    }
    authority
}

fn events<'a>(authority: &'a Authority<'_>) -> impl Iterator<Item = &'a Event> {
    authority
        .log()
        .effective()
        .into_iter()
        .flat_map(|b| b.outcomes.iter())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// Every generated combination of settings parses.
    #[test]
    fn generated_settings_are_valid(s in settings()) {
        prop_assert!(VoteSettings::parse(&s).is_ok());
    }

    /// The same game, log and seed always give the same result.
    #[test]
    fn determinism(s in settings(), seed: u64, steps in prop::collection::vec(step(), 0..40)) {
        let game = game(&teams(SEATS), s);
        let a = play(&game, seed, &steps);
        let b = play(&game, seed, &steps);
        prop_assert_eq!(a.log(), b.log());
        prop_assert_eq!(a.state(), b.state());
    }

    /// Rebuilding from the log matches live play, and re-running the inputs gives the outcomes.
    #[test]
    fn replay_and_rerun_agree_with_live_play(
        s in settings(),
        seed: u64,
        steps in prop::collection::vec(step(), 0..40),
    ) {
        let game = game(&teams(SEATS), s);
        let authority = play(&game, seed, &steps);
        prop_assert_eq!(&replay(authority.log()).unwrap(), authority.state());
        let report = rerun(&game, authority.log(), &Seed::from_u64(seed)).unwrap();
        prop_assert_eq!(report.checked, authority.log().effective().len());
    }

    /// Hidden and secret ballots reach only their voter before the close, and secret ones never
    /// reach anyone else. Seats see exactly the events their visibility allows.
    #[test]
    fn nobody_sees_a_ballot_they_should_not(
        s in settings(),
        seed: u64,
        steps in prop::collection::vec(step(), 0..40),
    ) {
        let parsed = VoteSettings::parse(&s).unwrap();
        let game = game(&teams(SEATS), s);
        let authority = play(&game, seed, &steps);

        for event in events(&authority) {
            if let Event::Module { name, data, visibility, .. } = event {
                if *name == BALLOT_RECORDED {
                    prop_assert!(matches!(visibility, Visibility::Seats(s) if s.len() == 1));
                }
                if *name == BALLOT_CAST {
                    prop_assert_eq!(parsed.ballots, hushfire_stdlib::day::vote::Ballots::Open);
                }
                if *name == VOTE_CLOSED
                    && parsed.ballots == hushfire_stdlib::day::vote::Ballots::Secret
                {
                    prop_assert_eq!(data.get(&name!("ballots")), None);
                }
            }
        }

        for viewer in (0..7).map(|i| Viewer::Seat(seat(i))) {
            let Projection::Seat(view) = authority.project(viewer) else {
                return Err(TestCaseError::fail("seat viewer got another view"));
            };
            let allowed = events(&authority)
                .filter(|e| e.visibility().allows(viewer))
                .count();
            prop_assert_eq!(view.events.len(), allowed);
        }
    }
}

/// Plays `steps` in the voting phase of two games that differ only in `hidden`'s death, which is
/// true in the second and never told. Each step is accepted or refused the same way in both, and
/// every seat and the public see the same, for as long as both are voting: a vote decides from
/// who is shown alive, not from the truth (ADR 0040). The end check counts the truth, so the
/// games may part once voting ends.
fn twins_agree(vote: &Value, seed: u64, hidden: u16, steps: &[Step]) -> Result<(), TestCaseError> {
    let game = game(&teams(SEATS), vote.clone());
    let start = |fact: &str, value: Value| {
        let mut a = Authority::new(&game, Seed::from_u64(seed), AuthorityEpoch(0), None);
        a.submit(Input::Start).unwrap();
        a.submit(Input::Advance {
            by: Actor::Facilitator,
        })
        .unwrap();
        // The same kind of batch in both, so rewinds reach the same places.
        a.submit(set_truth(hidden, fact, value)).unwrap();
        a
    };
    let mut living = start("unrelated", Value::Bool(false));
    let mut dead = start("alive", Value::Bool(false));
    let voting = |a: &Authority<'_>| a.state().phase.current() == Some(&VOTING);
    for step in steps {
        let outcome = |a: &mut Authority<'_>| {
            a.submit(input(step))
                .map(|_| ())
                .map_err(|e| format!("{e:?}"))
        };
        prop_assert_eq!(outcome(&mut living), outcome(&mut dead), "{:?}", step);
        // Once voting ends, the end check may count the hidden death.
        if !voting(&living) || !voting(&dead) {
            break;
        }
        let viewers = (0..7)
            .map(|i| Viewer::Seat(seat(i)))
            .chain([Viewer::Public]);
        for viewer in viewers {
            prop_assert_eq!(
                living.project(viewer),
                dead.project(viewer),
                "{:?} after {:?}",
                viewer,
                step
            );
            prop_assert_eq!(
                living.view(viewer),
                dead.view(viewer),
                "{:?} after {:?}",
                viewer,
                step
            );
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// A seat dead in the truth but shown alive nominates, is nominated, votes and is counted
    /// among the living exactly as a living seat is, whatever the voting rules.
    #[test]
    fn a_death_nobody_was_told_of_changes_nothing_in_a_vote(
        s in settings(),
        seed: u64,
        hidden in 0..7_u16,
        steps in prop::collection::vec(step(), 0..40),
    ) {
        twins_agree(&s, seed, hidden, &steps)?;
    }
}

/// What a pack would word: this test game's teams, which are also its roles, and its dealer.
const PACK_WORDING: &str = "
team-village = The village
team-pack = The pack
role-village = Villager
role-pack = Wolf
dealt = The teams are dealt.
";

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Whatever the voting rules, every prompt offered can be answered, nobody's table differs,
    /// and everything shown is worded.
    #[test]
    fn screens_hold_for_every_kind_of_vote(
        vote in settings(),
        seed: u64,
        picks in prop::collection::vec(any::<usize>(), 1..60),
    ) {
        let game = game(&teams(SEATS), vote);
        let words = check::messages(&[PACK_WORDING, ENGLISH]);
        let mut a = Authority::new(&game, Seed::from_u64(seed), AuthorityEpoch(0), None);
        for pick in picks {
            prop_assert_eq!(check::problems(&a), Vec::<String>::new());
            for viewer in check::viewers(&a) {
                for text in check::texts(&a.view(viewer), &a.story(viewer)) {
                    let gaps = check::unworded(&text, &words);
                    prop_assert!(gaps.is_empty(), "{:?}: {:?}", text, gaps);
                }
            }
            let mut open = check::open_answers(&a);
            // Declaring a winner ends most games early.
            open.retain(|(_, answer)| !answer.prompt.0.starts_with("declare-"));
            let Some(at) = pick.checked_rem(open.len()) else { break };
            let (by, answer) = open.swap_remove(at);
            a.answer(by, &answer).unwrap();
        }
    }
}
