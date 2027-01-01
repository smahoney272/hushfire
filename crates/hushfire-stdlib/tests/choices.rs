//! Secret simultaneous choices: nobody learns another seat's choice, or whether it has chosen,
//! before the reveal, and each kind reveals only what it should.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::collections::BTreeMap;

use hushfire_engine::engine::{Authority, Game, Rejection, replay, rerun};
use hushfire_engine::event::{Event, PlayerEvent};
use hushfire_engine::id::{AuthorityEpoch, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Edit, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::projection::{Projection, PublicView, SeatView};
use hushfire_engine::rng::Seed;
use hushfire_engine::screen::check;
use hushfire_engine::screen::message::PromptAnswer;
use hushfire_engine::screen::prompt::{Answer, Prompt, PromptKind};
use hushfire_engine::screen::view::{Deadline, View};
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::choices::{CHOICE, CHOICES, COUNTDOWN_DEADLINE, COUNTDOWN_SECONDS, Choices};

const TALK: PhaseId = PhaseId(name!("talk"));
const ANA: SeatId = SeatId(0);
const BEN: SeatId = SeatId(1);
const CAI: SeatId = SeatId(2);
const DEE: SeatId = SeatId(3);

fn game() -> Game {
    let plan = PhasePlan {
        start: TALK,
        phases: vec![Phase {
            id: TALK,
            modules: vec![ModuleUse {
                module: CHOICES,
                settings: Value::Unit,
            }],
            exits: vec![Exit {
                when: Trigger::Advance,
                to: Transition::End,
            }],
        }],
    };
    Game::new(plan, vec![Box::new(Choices::default())], 4).unwrap()
}

fn started(game: &Game) -> Authority<'_> {
    let mut a = Authority::new(game, Seed::from_u64(5), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    a
}

fn command(by: Actor, action: &str, args: Value) -> Input {
    Input::Command(Command {
        actor: by,
        module: CHOICES,
        action: Name::new(action).unwrap(),
        args,
    })
}

fn narrator(action: &str, args: Value) -> Input {
    command(Actor::Facilitator, action, args)
}

fn word(word: &str) -> Value {
    Value::Name(Name::new(word).unwrap())
}

fn seats(seats: &[SeatId]) -> Value {
    Value::List(seats.iter().map(|s| Value::Seat(*s)).collect())
}

/// The Narrator starts a round of `kind` for `who`.
fn start(a: &mut Authority<'_>, kind: &str, who: &[SeatId]) {
    a.submit(narrator("pick-kind", word(kind))).unwrap();
    a.submit(narrator("start", seats(who))).unwrap();
}

fn choose(a: &mut Authority<'_>, seat: SeatId, answer: Value) {
    a.submit(command(Actor::Seat(seat), "choose", answer))
        .unwrap();
}

fn seat_prompts(a: &Authority<'_>, seat: SeatId) -> Vec<Prompt> {
    a.view(Viewer::Seat(seat)).you.unwrap().prompts
}

fn narrator_labels(a: &Authority<'_>) -> Vec<String> {
    let view = a.view(Viewer::Truth).narrator.unwrap();
    view.prompts.iter().map(|p| p.label.to_string()).collect()
}

fn keys(a: &Authority<'_>, viewer: Viewer) -> Vec<String> {
    a.story(viewer).iter().map(|l| l.text.key.clone()).collect()
}

/// Everything `viewer` is shown: their view and their story.
fn shown(a: &Authority<'_>, viewer: Viewer) -> (View, Vec<String>) {
    (a.view(viewer), keys(a, viewer))
}

/// Runs `act`, and checks it changed nothing that any of `others` is shown.
fn unseen_by(a: &mut Authority<'_>, others: &[Viewer], act: impl FnOnce(&mut Authority<'_>)) {
    let before: Vec<_> = others.iter().map(|v| shown(a, *v)).collect();
    act(a);
    for (viewer, before) in others.iter().zip(before) {
        assert_eq!(shown(a, *viewer), before, "{viewer:?} was shown something");
    }
}

/// The data of the latest event called `name` that `viewer` may see.
fn result(a: &Authority<'_>, viewer: Viewer, name: &str) -> Option<Value> {
    all(a, viewer, name).pop()
}

/// The data of every event called `name` that `viewer` may see.
fn all(a: &Authority<'_>, viewer: Viewer, name: &str) -> Vec<Value> {
    let named = |n: &Name| n.as_str() == name;
    match a.project(viewer) {
        Projection::Truth(truth) => truth
            .batches
            .iter()
            .flat_map(|b| &b.outcomes)
            .filter_map(|e| match e {
                Event::Module { name: n, data, .. } if named(n) => Some(data.clone()),
                _ => None,
            })
            .collect(),
        Projection::Seat(SeatView { events, .. })
        | Projection::Public(PublicView { events, .. }) => events
            .into_iter()
            .filter_map(|e| match e {
                PlayerEvent::Module { name: n, data, .. } if named(&n) => Some(data),
                _ => None,
            })
            .collect(),
    }
}

const PLAYERS: [Viewer; 5] = [
    Viewer::Seat(ANA),
    Viewer::Seat(BEN),
    Viewer::Seat(CAI),
    Viewer::Seat(DEE),
    Viewer::Public,
];

fn all_but(seat: SeatId) -> Vec<Viewer> {
    PLAYERS
        .into_iter()
        .filter(|v| *v != Viewer::Seat(seat))
        .collect()
}

#[test]
fn nobody_learns_a_choice_or_that_it_was_made_before_the_reveal() {
    let game = game();
    let mut a = started(&game);
    start(&mut a, "live-or-die", &[ANA, BEN, CAI]);
    // Each seat asked has a prompt of its own; Dee has none.
    for seat in [ANA, BEN, CAI] {
        let prompts = seat_prompts(&a, seat);
        assert_eq!(prompts.len(), 1, "{seat:?}");
        let prompt = &prompts[0];
        assert_eq!(prompt.label.as_str(), "live-or-die");
        assert_eq!(prompt.together, None, "never shared with others");
        assert!(prompt.can_change);
    }
    assert_eq!(seat_prompts(&a, DEE), Vec::<Prompt>::new());
    assert!(keys(&a, Viewer::Public).contains(&"choice-asked-live-or-die".to_owned()));

    // Ana chooses, then changes her mind. Nobody else is shown anything at all.
    unseen_by(&mut a, &all_but(ANA), |a| {
        choose(a, ANA, word("die"));
        choose(a, ANA, word("live"));
    });
    let ana = &seat_prompts(&a, ANA)[0];
    assert_eq!(ana.current, Some(Answer::Options(vec![name!("live")])));
    // The Narrator sees who is still to choose.
    let warnings = a.view(Viewer::Truth).narrator.unwrap().warnings;
    let waiting: Vec<&str> = warnings.iter().map(|w| w.key.as_str()).collect();
    assert_eq!(waiting, ["choice-waiting"]);

    unseen_by(&mut a, &all_but(BEN), |a| choose(a, BEN, word("live")));
    unseen_by(&mut a, &all_but(CAI), |a| choose(a, CAI, word("live")));
    let warnings = a.view(Viewer::Truth).narrator.unwrap().warnings;
    assert_eq!(warnings, Vec::new());
    assert_eq!(check::problems(&a), Vec::<String>::new());

    // Closing tells the table only that it's closed. The Narrator learns everyone chose to live.
    a.submit(narrator("close", Value::Unit)).unwrap();
    for viewer in PLAYERS {
        assert!(
            keys(&a, viewer).contains(&"choice-closed".to_owned()),
            "{viewer:?}"
        );
        assert_eq!(result(&a, viewer, "live-or-die-result"), None, "{viewer:?}");
    }
    // Even after the reveal, a seat has seen its own choices alone.
    for viewer in PLAYERS {
        let own = match viewer {
            Viewer::Seat(seat) => Some(Value::Seat(seat)),
            _ => None,
        };
        for chose in all(&a, viewer, "chose") {
            assert_eq!(chose.get(&name!("seat")), own.as_ref(), "{viewer:?}");
        }
    }
    let outcome = result(&a, Viewer::Truth, "live-or-die-result").unwrap();
    assert_eq!(outcome.get(&name!("all-live")), Some(&Value::Bool(true)));
    assert_eq!(outcome.get(&name!("die")), Some(&seats(&[])));
    for seat in [ANA, BEN, CAI] {
        assert_eq!(seat_prompts(&a, seat), Vec::<Prompt>::new(), "closed");
    }
    // Each answer stays a truth fact for abilities.
    let ana = a.state().truth.get(Subject::Seat(ANA), &CHOICE).unwrap();
    assert_eq!(ana.get(&name!("choice")), Some(&word("live")));
    assert_eq!(check::problems(&a), Vec::<String>::new());
}

#[test]
fn a_poll_is_known_only_to_the_seats_asked_and_its_result_only_to_the_narrator() {
    let game = game();
    let mut a = started(&game);
    unseen_by(&mut a, &[Viewer::Seat(DEE), Viewer::Public], |a| {
        start(a, "poll", &[ANA, BEN, CAI]);
        choose(a, ANA, word("yes"));
        choose(a, BEN, word("no"));
        a.submit(narrator("close", Value::Unit)).unwrap();
    });
    for seat in [ANA, BEN, CAI] {
        let keys = keys(&a, Viewer::Seat(seat));
        assert!(keys.contains(&"poll-asked".to_owned()), "{seat:?}");
        assert!(keys.contains(&"poll-closed".to_owned()), "{seat:?}");
        assert_eq!(result(&a, Viewer::Seat(seat), "poll-result"), None);
    }
    let outcome = result(&a, Viewer::Truth, "poll-result").unwrap();
    assert_eq!(outcome.get(&name!("joined")), Some(&seats(&[ANA])));
    assert_eq!(outcome.get(&name!("declined")), Some(&seats(&[BEN])));
    assert_eq!(outcome.get(&name!("all-joined")), Some(&Value::Bool(false)));
}

#[test]
fn a_poll_answer_is_a_yes_or_no() {
    let game = game();
    let mut a = started(&game);
    start(&mut a, "poll", &[ANA]);
    let prompt = &seat_prompts(&a, ANA)[0];
    assert_eq!(prompt.kind, PromptKind::YesNo);
    let given = PromptAnswer {
        prompt: prompt.id.clone(),
        for_seat: None,
        answer: Answer::YesNo(true),
    };
    a.answer(Viewer::Seat(ANA), &given).unwrap();
    assert_eq!(seat_prompts(&a, ANA)[0].current, Some(Answer::YesNo(true)));
}

#[test]
fn a_duel_shows_both_hands_and_the_winner_to_everyone() {
    let game = game();
    let mut a = started(&game);
    start(&mut a, "duel", &[ANA, BEN]);
    unseen_by(&mut a, &all_but(ANA), |a| choose(a, ANA, word("stone")));
    choose(&mut a, BEN, word("blade"));
    a.submit(narrator("close", Value::Unit)).unwrap();
    let hand = |seat, hand| {
        Value::Map(BTreeMap::from([
            (name!("seat"), Value::Seat(seat)),
            (name!("choice"), word(hand)),
        ]))
    };
    for viewer in PLAYERS {
        let outcome = result(&a, viewer, "duel-result").unwrap();
        assert_eq!(
            outcome.get(&name!("hands")),
            Some(&Value::List(vec![hand(ANA, "stone"), hand(BEN, "blade")]))
        );
        assert_eq!(outcome.get(&name!("winner")), Some(&Value::Seat(ANA)));
    }

    // The same hands draw. A hand nobody played is played at random, from the game's seed.
    start(&mut a, "duel", &[CAI, DEE]);
    choose(&mut a, CAI, word("net"));
    a.submit(narrator("close", Value::Unit)).unwrap();
    let outcome = result(&a, Viewer::Public, "duel-result").unwrap();
    let hands = outcome.get(&name!("hands")).unwrap().as_list().unwrap();
    assert_eq!(hands.len(), 2);
    assert!(
        keys(&a, Viewer::Public)
            .iter()
            .any(|k| k == "duel-result" || k == "duel-drawn")
    );
    // A duel is between two seats.
    a.submit(narrator("pick-kind", word("duel"))).unwrap();
    let three = narrator("start", seats(&[ANA, BEN, CAI]));
    assert_eq!(a.submit(three).unwrap_err().reason().as_str(), "bad-target");
}

#[test]
fn pointing_shows_who_pointed_at_whom_and_who_was_pointed_at_most() {
    let game = game();
    let mut a = started(&game);
    start(&mut a, "point", &[ANA, BEN, CAI, DEE]);
    let prompt = &seat_prompts(&a, ANA)[0];
    assert!(matches!(
        prompt.kind,
        PromptKind::ChooseSeats {
            least: 1,
            most: 1,
            ..
        }
    ));
    unseen_by(&mut a, &all_but(ANA), |a| choose(a, ANA, Value::Seat(DEE)));
    choose(&mut a, BEN, Value::Seat(DEE));
    choose(&mut a, CAI, Value::Seat(ANA));
    // Ben changes where he points before time is up.
    choose(&mut a, BEN, Value::Seat(CAI));
    choose(&mut a, BEN, Value::Seat(DEE));
    a.submit(narrator("close", Value::Unit)).unwrap();
    let outcome = result(&a, Viewer::Public, "pointing-result").unwrap();
    assert_eq!(outcome.get(&name!("most")), Some(&Value::Seat(DEE)));
    assert_eq!(
        outcome
            .get(&name!("points"))
            .unwrap()
            .as_list()
            .unwrap()
            .len(),
        3
    );

    // A tie is nobody.
    start(&mut a, "point", &[ANA, BEN]);
    choose(&mut a, ANA, Value::Seat(BEN));
    choose(&mut a, BEN, Value::Seat(ANA));
    a.submit(narrator("close", Value::Unit)).unwrap();
    let outcome = result(&a, Viewer::Public, "pointing-result").unwrap();
    assert_eq!(outcome.get(&name!("most")), Some(&Value::Unit));
    assert!(keys(&a, Viewer::Public).contains(&"pointing-tied".to_owned()));
    assert_eq!(check::problems(&a), Vec::<String>::new());
}

#[test]
fn the_narrator_starts_and_closes_rounds_and_can_answer_for_a_seat() {
    let game = game();
    let mut a = started(&game);
    assert_eq!(narrator_labels(&a), ["choice-kind", "advance"]);
    a.submit(narrator("pick-kind", word("live-or-die")))
        .unwrap();
    assert_eq!(
        narrator_labels(&a),
        ["choice-kind", "choice-who", "advance"]
    );
    a.submit(narrator("cancel", Value::Unit)).unwrap();
    assert_eq!(narrator_labels(&a), ["choice-kind", "advance"]);
    start(&mut a, "live-or-die", &[ANA, BEN]);
    assert_eq!(narrator_labels(&a), ["choice-close", "advance"]);

    // At a real table, the Narrator answers for a seat, from the seat's own prompt.
    let prompt = seat_prompts(&a, BEN)[0].clone();
    let given = PromptAnswer {
        prompt: prompt.id,
        for_seat: Some(BEN),
        answer: Answer::Options(vec![name!("die")]),
    };
    unseen_by(&mut a, &all_but(BEN), |a| {
        a.answer(Viewer::Truth, &given).unwrap();
    });
    assert_eq!(
        seat_prompts(&a, BEN)[0].current,
        Some(Answer::Options(vec![name!("die")]))
    );
}

#[test]
fn only_the_narrator_runs_rounds_and_only_seats_asked_answer_what_fits() {
    let game = game();
    let mut a = started(&game);
    let refused = |a: &mut Authority<'_>, input| a.submit(input).unwrap_err().reason().to_string();
    let by = |seat, action: &str, args| command(Actor::Seat(seat), action, args);
    assert_eq!(
        refused(&mut a, by(ANA, "pick-kind", word("poll"))),
        "not-allowed"
    );
    assert_eq!(
        refused(&mut a, by(ANA, "close", Value::Unit)),
        "not-allowed"
    );
    assert_eq!(refused(&mut a, narrator("start", seats(&[ANA]))), "no-kind");
    assert_eq!(
        refused(&mut a, by(ANA, "choose", word("live"))),
        "no-choice"
    );
    assert_eq!(refused(&mut a, narrator("close", Value::Unit)), "no-choice");
    assert_eq!(
        refused(&mut a, narrator("pick-kind", word("dance"))),
        "bad-answer"
    );
    start(&mut a, "live-or-die", &[ANA, BEN]);
    assert_eq!(
        refused(&mut a, by(CAI, "choose", word("live"))),
        "not-asked"
    );
    assert_eq!(
        refused(&mut a, by(ANA, "choose", word("stone"))),
        "bad-answer"
    );
    assert_eq!(
        refused(&mut a, by(ANA, "choose", Value::Seat(BEN))),
        "bad-answer"
    );
    a.submit(narrator("pick-kind", word("point"))).unwrap();
    assert_eq!(
        refused(&mut a, narrator("start", seats(&[CAI]))),
        "choice-open"
    );
}

fn fire_countdown() -> Input {
    Input::TimerFired {
        deadline: COUNTDOWN_DEADLINE,
    }
}

fn countdown(seconds: u32) -> Vec<Deadline> {
    vec![Deadline {
        id: COUNTDOWN_DEADLINE,
        seconds,
        paused: false,
    }]
}

#[test]
fn a_countdown_closes_and_reveals_the_pointing_by_itself_when_time_is_up() {
    let game = game();
    let mut a = started(&game);
    start(&mut a, "countdown", &[ANA, BEN, CAI]);

    // Everyone sees the countdown, and each seat asked points before it runs out.
    for viewer in PLAYERS.into_iter().chain([Viewer::Truth]) {
        let table = a.view(viewer).table;
        assert_eq!(table.deadlines, countdown(COUNTDOWN_SECONDS), "{viewer:?}");
    }
    let prompt = &seat_prompts(&a, ANA)[0];
    assert_eq!(prompt.deadline, Some(COUNTDOWN_DEADLINE));
    assert!(matches!(prompt.kind, PromptKind::ChooseSeats { .. }));
    assert_eq!(seat_prompts(&a, DEE), Vec::new(), "Dee isn't asked");
    unseen_by(&mut a, &all_but(ANA), |a| choose(a, ANA, Value::Seat(DEE)));
    choose(&mut a, BEN, Value::Seat(DEE));
    assert_eq!(result(&a, Viewer::Public, "pointing-result"), None);

    // Cai hasn't pointed when time runs out, and the round closes all the same.
    a.submit(fire_countdown()).unwrap();
    let outcome = result(&a, Viewer::Public, "pointing-result").unwrap();
    assert_eq!(outcome.get(&name!("most")), Some(&Value::Seat(DEE)));
    for viewer in PLAYERS {
        assert_eq!(
            result(&a, viewer, "pointing-result"),
            Some(outcome.clone()),
            "{viewer:?} sees the reveal"
        );
        assert_eq!(a.view(viewer).table.deadlines, Vec::new());
    }
    assert_eq!(seat_prompts(&a, ANA), Vec::new(), "the round is over");
    assert!(keys(&a, Viewer::Public).contains(&"choice-asked-countdown".to_owned()));
    assert_eq!(
        a.submit(fire_countdown()).unwrap_err(),
        Rejection::NoSuchDeadline,
        "it fires once"
    );
    assert_eq!(check::problems(&a), Vec::<String>::new());
}

#[test]
fn the_narrator_can_give_a_countdown_more_time_or_close_it_early() {
    let game = game();
    let mut a = started(&game);
    start(&mut a, "countdown", &[ANA, BEN]);
    let labels = narrator_labels(&a);
    assert!(
        labels.contains(&"choice-more-time".to_owned()),
        "{labels:?}"
    );
    assert!(labels.contains(&"choice-close".to_owned()), "{labels:?}");

    a.submit(narrator("more-time", Value::Unit)).unwrap();
    assert_eq!(
        a.view(Viewer::Public).table.deadlines,
        countdown(2 * COUNTDOWN_SECONDS)
    );
    choose(&mut a, ANA, Value::Seat(BEN));
    a.submit(narrator("close", Value::Unit)).unwrap();
    assert!(result(&a, Viewer::Public, "pointing-result").is_some());
    assert_eq!(a.view(Viewer::Public).table.deadlines, Vec::new());

    // The timer that was still running when the Narrator closed it changes nothing.
    let before = a.log().batches().len();
    assert_eq!(
        a.submit(fire_countdown()).unwrap_err(),
        Rejection::NoSuchDeadline
    );
    assert_eq!(a.log().batches().len(), before);
    assert_eq!(all(&a, Viewer::Public, "pointing-result").len(), 1);

    // Only a countdown that's running gets more time, and only from the Narrator.
    assert_eq!(
        a.submit(narrator("more-time", Value::Unit))
            .unwrap_err()
            .reason()
            .as_str(),
        "no-countdown"
    );
    start(&mut a, "point", &[ANA, BEN]);
    assert_eq!(a.view(Viewer::Public).table.deadlines, Vec::new());
    assert!(!narrator_labels(&a).contains(&"choice-more-time".to_owned()));
    assert_eq!(
        a.submit(command(Actor::Seat(ANA), "more-time", Value::Unit))
            .unwrap_err()
            .reason()
            .as_str(),
        "not-allowed"
    );
}

/// An answer of the kind a round takes, from a number.
fn any_answer(kind: &str, n: u8) -> Value {
    let pick = |options: &[&str]| word(options[usize::from(n) % options.len()]);
    match kind {
        "live-or-die" => pick(&["live", "die"]),
        "poll" => pick(&["yes", "no"]),
        "duel" => pick(&["stone", "blade", "net"]),
        _ => Value::Seat(SeatId(u16::from(n % 4))),
    }
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(96))]

    /// However a round goes, while it's open a seat's answer changes nothing any other seat or a
    /// spectator is shown.
    #[test]
    fn an_answer_is_seen_by_its_seat_alone_until_the_reveal(
        kind in 0_usize..5,
        asked in proptest::sample::subsequence(vec![ANA, BEN, CAI, DEE], 2..=4),
        answers in proptest::collection::vec((0_usize..4, proptest::prelude::any::<u8>()), 0..12),
    ) {
        let kind = ["live-or-die", "poll", "duel", "point", "countdown"][kind];
        let asked = if kind == "duel" { asked[..2].to_vec() } else { asked };
        let game = game();
        let mut a = started(&game);
        start(&mut a, kind, &asked);
        for (who, n) in answers {
            let seat = asked[who % asked.len()];
            unseen_by(&mut a, &all_but(seat), |a| choose(a, seat, any_answer(kind, n)));
        }
        proptest::prop_assert_eq!(check::problems(&a), Vec::<String>::new());
        // A countdown's time runs out, and the game replays as it was played.
        if kind == "countdown" {
            a.submit(Input::TimerFired { deadline: COUNTDOWN_DEADLINE }).unwrap();
            proptest::prop_assert!(result(&a, Viewer::Public, "pointing-result").is_some());
        }
        proptest::prop_assert_eq!(&replay(a.log()).unwrap(), a.state());
        let report = rerun(&game, a.log(), &Seed::from_u64(5)).unwrap();
        proptest::prop_assert_eq!(report.checked, a.log().batches().len());
    }
}

#[test]
fn a_countdown_is_longer_when_a_player_needs_extra_time() {
    let game = game();
    let mut a = started(&game);
    a.submit(Input::Edit {
        by: Actor::Facilitator,
        edit: Edit::ExtraTime {
            seat: DEE,
            percent: 50,
        },
        reason: None,
    })
    .unwrap();
    // Dee isn't even asked, and it's longer all the same.
    start(&mut a, "countdown", &[ANA, BEN]);
    assert_eq!(a.view(Viewer::Public).table.deadlines, countdown(30));
}
