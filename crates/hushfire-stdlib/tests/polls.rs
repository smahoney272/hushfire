//! Polls: who's asked, what wins, and who can't see what until it's counted.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use hushfire_engine::engine::{Authority, Game, replay, rerun};
use hushfire_engine::id::{AuthorityEpoch, Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Edit, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{Module, Unattended};
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::rng::Seed;
use hushfire_engine::screen::check;
use hushfire_engine::screen::message::PromptAnswer;
use hushfire_engine::screen::prompt::Answer;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::ENGLISH;
use hushfire_stdlib::missions::leader::{LEADER_CHOSEN, LEADER_MODULE, Leader};
use hushfire_stdlib::polls::{HEARD, POLL_TIMER, POLLS, Polls};
use proptest::prelude::*;
use serde_json::{Value as Json, json};

const LEAD: PhaseId = PhaseId(name!("lead"));
const ASK: PhaseId = PhaseId(name!("ask"));
const WORDS: &str = "phase-lead = Lead\nphase-ask = Ask\nquestion-stay = Do we stay?\nanswer-stay = Stay\nanswer-go = Go\nanswer-hide = Hide\n";

/// Settings as a pack writes them.
fn value(json: &Json) -> Value {
    match json {
        Json::Null => Value::Unit,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => Value::Int(n.as_i64().unwrap()),
        Json::String(s) => word(s),
        Json::Array(items) => Value::List(items.iter().map(value).collect()),
        Json::Object(entries) => Value::Map(
            entries
                .iter()
                .map(|(k, v)| (Name::new(k.as_str()).unwrap(), value(v)))
                .collect(),
        ),
    }
}

fn word(word: &str) -> Value {
    Value::Name(Name::new(word).unwrap())
}

/// Someone leads, a poll is held, and round again until the Narrator ends it.
fn game(settings: &Json) -> Game {
    let on = |module: ModuleId, name: Name, to: PhaseId| Exit {
        when: Trigger::Event { module, name },
        to: Transition::To(to),
    };
    let phase = |id, module, settings, exits| Phase {
        id,
        modules: vec![ModuleUse { module, settings }],
        exits,
    };
    let plan = PhasePlan {
        start: LEAD,
        phases: vec![
            phase(
                LEAD,
                LEADER_MODULE,
                Value::Unit,
                vec![on(LEADER_MODULE, LEADER_CHOSEN, ASK)],
            ),
            phase(
                ASK,
                POLLS,
                value(settings),
                HEARD
                    .map(|name| on(POLLS, name, LEAD))
                    .into_iter()
                    .chain([Exit {
                        when: Trigger::Advance,
                        to: Transition::End,
                    }])
                    .collect(),
            ),
        ],
    };
    let modules: Vec<Box<dyn Module>> = vec![Box::new(Leader), Box::new(Polls::default())];
    let all: Vec<&dyn Module> = modules.iter().map(AsRef::as_ref).collect();
    plan.check_settings(&all).unwrap();
    Game::new(plan, modules, 5).unwrap()
}

/// A question with three answers, and more settings.
fn asks(more: &Json) -> Json {
    let mut settings =
        json!({ "question": "stay", "answers": ["stay", "go", "hide"], "seconds": 30 });
    let more = more.as_object().unwrap().clone();
    settings.as_object_mut().unwrap().extend(more);
    settings
}

fn started(game: &Game) -> Authority<'_> {
    let mut a = Authority::new(game, Seed::from_u64(7), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    a
}

fn sends(a: &mut Authority<'_>, actor: Actor, action: Name, args: Value) -> Result<(), String> {
    let command = Command {
        actor,
        module: POLLS,
        action,
        args,
    };
    let sent = a.submit(Input::Command(command));
    sent.map(|_| ()).map_err(|e| e.reason().to_string())
}

fn answers(a: &mut Authority<'_>, given: &[(u16, &str)]) {
    for (n, answer) in given {
        sends(a, Actor::Seat(SeatId(*n)), name!("answer"), word(answer)).unwrap();
    }
}

fn out_of_time(a: &mut Authority<'_>) {
    let deadline = POLL_TIMER;
    a.submit(Input::TimerFired { deadline }).unwrap();
}

fn asked(a: &Authority<'_>) -> Vec<u16> {
    let prompts = |n: u16| a.view(Viewer::Seat(SeatId(n))).you.unwrap().prompts;
    let is_asked = |n: &u16| {
        prompts(*n)
            .iter()
            .any(|p| p.label == name!("poll-question"))
    };
    (0..5).filter(is_asked).collect()
}

/// The polls' own lines in the public story, without the ones that open one.
fn told(a: &Authority<'_>) -> Vec<String> {
    let story = a.story(Viewer::Public).into_iter();
    let keys = story.map(|line| line.text.key);
    keys.filter(|k| k.starts_with("poll-") && k != "poll-opened")
        .collect()
}

#[test]
fn the_answer_given_most_wins_once_everyone_has_answered() {
    let game = game(&asks(&json!({})));
    let mut a = started(&game);
    assert_eq!(asked(&a), [0, 1, 2, 3, 4]);
    answers(&mut a, &[(0, "go"), (1, "go"), (2, "stay"), (3, "hide")]);
    assert_eq!(told(&a), Vec::<String>::new());
    answers(&mut a, &[(4, "stay")]);
    assert_eq!(told(&a), ["poll-ballots", "poll-undecided"], "two each");
    answers(
        &mut a,
        &[(0, "go"), (1, "go"), (2, "stay"), (3, "hide"), (4, "go")],
    );
    assert_eq!(told(&a)[2..], ["poll-ballots", "poll-decided"]);
}

#[test]
fn a_poll_can_need_more_than_half_of_everyone_asked() {
    let settings = json!({ "needed": "more-than-half", "passes": "go", "ballots": "secret" });
    let game = game(&asks(&settings));
    let mut a = started(&game);
    answers(&mut a, &[(0, "go"), (1, "go")]);
    out_of_time(&mut a);
    assert_eq!(told(&a), ["poll-failed"], "two of five, with three silent");
    answers(&mut a, &[(0, "go"), (1, "go"), (2, "go")]);
    out_of_time(&mut a);
    assert_eq!(told(&a), ["poll-failed", "poll-passed"]);
    let five = [(0, "stay"), (1, "stay"), (2, "stay"), (3, "go"), (4, "go")];
    answers(&mut a, &five);
    assert_eq!(told(&a)[2..], ["poll-failed"], "another answer won");
}

#[test]
fn a_poll_can_be_for_the_leader_alone() {
    let game = game(&asks(&json!({ "who": "leader" })));
    let mut a = started(&game);
    let asked = asked(&a);
    assert_eq!(asked.len(), 1);
    let other = Actor::Seat(SeatId((asked[0] + 1) % 5));
    let refused = sends(&mut a, other, name!("answer"), word("go"));
    assert_eq!(refused, Err("not-allowed".to_owned()));
    answers(&mut a, &[(asked[0], "go")]);
    assert_eq!(told(&a), ["poll-ballots", "poll-decided"]);
}

#[test]
fn a_poll_for_a_team_that_was_never_chosen_ends_at_once() {
    let settings = asks(&json!({ "who": "team" }));
    let team = Polls::default();
    assert_eq!(
        team.unattended(&value(&settings)),
        Unattended::Ends(vec![name!("poll-decided"), name!("poll-undecided")])
    );
    // Asking nobody again and again would go round forever, so this plan has one poll.
    let plan = PhasePlan {
        start: ASK,
        phases: vec![Phase {
            id: ASK,
            modules: vec![ModuleUse {
                module: POLLS,
                settings: value(&settings),
            }],
            exits: vec![Exit {
                when: Trigger::Event {
                    module: POLLS,
                    name: name!("poll-undecided"),
                },
                to: Transition::End,
            }],
        }],
    };
    let game = Game::new(plan, vec![Box::new(team)], 5).unwrap();
    assert_eq!(told(&started(&game)), ["poll-undecided"]);
}

#[test]
fn nobody_learns_who_has_answered_or_what_until_its_counted() {
    let game = game(&asks(&json!({})));
    let mut a = started(&game);
    let seats = [0, 1, 3, 4].map(|n| Viewer::Seat(SeatId(n)));
    let others: Vec<Viewer> = seats.into_iter().chain([Viewer::Public]).collect();
    let shown = |a: &Authority<'_>| -> Vec<_> {
        let each = others.iter();
        each.map(|v| (a.view(*v), a.project(*v), a.story(*v).len()))
            .collect()
    };
    let before = shown(&a);
    answers(&mut a, &[(2, "go"), (2, "hide")]);
    assert_eq!(shown(&a), before);
    let prompt = a.view(Viewer::Seat(SeatId(2))).you.unwrap().prompts.pop();
    let given = Answer::Options(vec![name!("hide")]);
    assert_eq!(prompt.unwrap().current, Some(given));
}

#[test]
fn a_secret_poll_never_says_who_answered_what() {
    let game = game(&asks(&json!({ "ballots": "secret" })));
    let one = [(0, "go"), (1, "stay"), (2, "go"), (3, "hide"), (4, "go")];
    let other = [(0, "stay"), (1, "go"), (2, "go"), (3, "hide"), (4, "go")];
    let [one, other] = [one, other].map(|given| {
        let mut a = started(&game);
        answers(&mut a, &given);
        a
    });
    for viewer in [2, 3, 4].map(|n| Viewer::Seat(SeatId(n))) {
        assert_eq!(one.project(viewer), other.project(viewer));
    }
    assert_eq!(one.project(Viewer::Public), other.project(Viewer::Public));
}

#[test]
fn someone_who_dies_isnt_waited_for_or_counted() {
    let game = game(&asks(&json!({})));
    let mut a = started(&game);
    answers(&mut a, &[(0, "go"), (1, "stay"), (2, "stay"), (3, "go")]);
    let dies = Edit::Announce {
        about: Subject::Seat(SeatId(4)),
        fact: Fact(name!("alive")),
        value: Value::Bool(false),
    };
    a.submit(Input::Edit {
        by: Actor::Facilitator,
        edit: dies,
        reason: None,
    })
    .unwrap();
    assert_eq!(told(&a), ["poll-ballots", "poll-undecided"]);
    assert_eq!(asked(&a), [0, 1, 2, 3], "the next poll");
}

#[test]
fn the_narrator_can_answer_for_someone_and_count_early() {
    let game = game(&asks(&json!({})));
    let mut a = started(&game);
    let for_ben = Value::Map(
        [
            (name!("seat"), Value::Seat(SeatId(1))),
            (name!("answer"), word("hide")),
        ]
        .into(),
    );
    sends(&mut a, Actor::Facilitator, name!("answer"), for_ben).unwrap();
    let by_player = sends(&mut a, Actor::Seat(SeatId(0)), name!("close"), Value::Unit);
    assert!(by_player.is_err());
    sends(&mut a, Actor::Facilitator, name!("close"), Value::Unit).unwrap();
    assert_eq!(told(&a), ["poll-ballots", "poll-decided"]);
}

#[test]
fn settings_that_cant_work_are_refused() {
    let nine: Vec<String> = (0..9).map(|n| format!("a{n}")).collect();
    let refused = [
        json!({}),
        json!({ "question": "stay" }),
        json!({ "answers": ["stay", "go"] }),
        json!({ "question": "stay", "answers": ["stay"] }),
        json!({ "question": "stay", "answers": ["stay", "stay"] }),
        json!({ "question": "stay", "answers": nine }),
        json!({ "question": "stay", "answers": ["stay", "go"], "passes": "hide" }),
        json!({ "question": "stay", "answers": ["stay", "go"], "who": "nobody" }),
        json!({ "question": "stay", "answers": ["stay", "go"], "other": 1 }),
    ];
    for settings in refused {
        let checked = Polls::default().check_settings(&ASK, &value(&settings));
        assert!(checked.is_err(), "{settings}");
    }
}

/// Lets time run out, or gives one of the answers anyone could give now.
fn step(a: &mut Authority<'_>, pick: usize) {
    if pick.is_multiple_of(6)
        && let Some(deadline) = a.state().deadlines.keys().next().cloned()
    {
        a.submit(Input::TimerFired { deadline }).unwrap();
        return;
    }
    let mut open: Vec<(Viewer, PromptAnswer)> = check::open_answers(a);
    let ends = |id: &str| id.starts_with("declare-") || id.starts_with("advance");
    open.retain(|(_, answer)| !ends(&answer.prompt.0));
    if !open.is_empty() {
        let (by, answer) = open[pick % open.len()].clone();
        a.answer(by, &answer).unwrap();
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// However it's played, every prompt can be answered, everything shown is worded, and the log
    /// replays and runs again the same.
    #[test]
    fn games_hold_together_however_they_are_played(
        seed: u64,
        secret: bool,
        passes: bool,
        picks in prop::collection::vec(any::<usize>(), 1..50),
    ) {
        let ballots = if secret { "secret" } else { "shown" };
        let mut settings = asks(&json!({ "ballots": ballots }));
        if passes {
            settings["passes"] = json!("go");
        }
        let game = game(&settings);
        let words = check::messages(&[ENGLISH, WORDS]);
        let mut a = Authority::new(&game, Seed::from_u64(seed), AuthorityEpoch(0), None);
        a.submit(Input::Start).unwrap();
        for pick in picks {
            prop_assert_eq!(check::problems(&a), Vec::<String>::new());
            step(&mut a, pick);
        }
        for viewer in check::viewers(&a) {
            for text in check::texts(&a.view(viewer), &a.story(viewer)) {
                let gaps = check::unworded(&text, &words);
                prop_assert!(gaps.is_empty(), "{:?}: {:?}", text, gaps);
            }
        }
        prop_assert_eq!(&replay(a.log()).unwrap(), a.state());
        let report = rerun(&game, a.log(), &Seed::from_u64(seed)).unwrap();
        prop_assert_eq!(report.checked, a.log().effective().len());
    }
}
