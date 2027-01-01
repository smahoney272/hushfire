//! The Narrator's records: claims, the madness ledger, statement verdicts and the secret word.
//! Who sees each record, and that only the Narrator makes them.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::collections::BTreeMap;

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::id::{AuthorityEpoch, Fact, FreeTextRef, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Edit, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::rng::Seed;
use hushfire_engine::screen::check;
use hushfire_engine::screen::message::PromptAnswer;
use hushfire_engine::screen::prompt::{Answer, Prompt, PromptKind};
use hushfire_engine::screen::view::Line;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::day::clock::DAY_NUMBER;
use hushfire_stdlib::records::claims::{CLAIMED, CLAIMS, Claims};
use hushfire_stdlib::records::madness::{MAD_ABOUT, MADNESS, MADNESS_VERDICT, Madness};
use hushfire_stdlib::records::secret_word::{SAID, SECRET_WORD, SecretWord, WORD};
use hushfire_stdlib::records::statements::{STATEMENT_VERDICT, STATEMENTS, Statements};
use hushfire_stdlib::setup::ROLE_LIST;

const TALK: PhaseId = PhaseId(name!("talk"));
const ANA: SeatId = SeatId(0);
const BEN: SeatId = SeatId(1);
const CAI: SeatId = SeatId(2);

fn game() -> Game {
    let modules = [CLAIMS, MADNESS, STATEMENTS, SECRET_WORD];
    let plan = PhasePlan {
        start: TALK,
        phases: vec![Phase {
            id: TALK,
            modules: modules
                .into_iter()
                .map(|module| ModuleUse {
                    module,
                    settings: Value::Unit,
                })
                .collect(),
            exits: vec![Exit {
                when: Trigger::Advance,
                to: Transition::End,
            }],
        }],
    };
    let tools: Vec<Box<dyn hushfire_engine::module::Module>> = vec![
        Box::new(Claims),
        Box::new(Madness),
        Box::new(Statements),
        Box::new(SecretWord),
    ];
    Game::new(plan, tools, 3).unwrap()
}

fn edit(edit: Edit) -> Input {
    Input::Edit {
        by: Actor::Facilitator,
        edit,
        reason: None,
    }
}

/// A game under way on day `day`, with these roles told to everyone.
fn started(game: &Game, day: i64) -> Authority<'_> {
    let mut a = Authority::new(game, Seed::from_u64(3), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    let roles = ["seer", "wolf", "farmer"].map(|r| Value::Name(Name::new(r).unwrap()));
    a.submit(edit(Edit::Announce {
        about: Subject::Game,
        fact: ROLE_LIST,
        value: Value::List(roles.to_vec()),
    }))
    .unwrap();
    set_day(&mut a, day);
    a
}

fn set_day(a: &mut Authority<'_>, day: i64) {
    a.submit(edit(Edit::Truth {
        subject: Subject::Game,
        fact: DAY_NUMBER,
        value: Value::Int(day),
    }))
    .unwrap();
}

fn command(module: ModuleId, by: Actor, action: &str, args: Value) -> Input {
    Input::Command(Command {
        actor: by,
        module,
        action: Name::new(action).unwrap(),
        args,
    })
}

fn narrator(module: ModuleId, action: &str, args: Value) -> Input {
    command(module, Actor::Facilitator, action, args)
}

fn yes_no(yes: bool) -> Value {
    Value::Name(if yes { name!("yes") } else { name!("no") })
}

fn prompts(a: &Authority<'_>) -> Vec<Prompt> {
    a.view(Viewer::Truth).narrator.unwrap().prompts
}

fn prompt(a: &Authority<'_>, label: &str) -> Prompt {
    let all = prompts(a);
    let found = all.iter().find(|p| p.label.as_str() == label);
    found
        .unwrap_or_else(|| panic!("no {label} in {all:?}"))
        .clone()
}

fn labels(a: &Authority<'_>) -> Vec<String> {
    prompts(a).iter().map(|p| p.label.to_string()).collect()
}

fn answer(a: &mut Authority<'_>, label: &str, answer: Answer) {
    let given = PromptAnswer {
        prompt: prompt(a, label).id,
        for_seat: None,
        answer,
    };
    a.answer(Viewer::Truth, &given).unwrap();
}

fn truth(a: &Authority<'_>, about: Subject, fact: &Fact) -> Value {
    a.state()
        .truth
        .get(about, fact)
        .cloned()
        .unwrap_or(Value::Unit)
}

/// The story lines each viewer gained while `act` ran, by their keys.
fn new_lines(
    a: &mut Authority<'_>,
    act: impl FnOnce(&mut Authority<'_>),
) -> Vec<(Viewer, Vec<String>)> {
    let viewers = check::viewers(a);
    let before: Vec<usize> = viewers.iter().map(|v| a.story(*v).len()).collect();
    act(a);
    viewers
        .into_iter()
        .zip(before)
        .map(|(viewer, before)| {
            let story: Vec<Line> = a.story(viewer);
            let keys = story.get(before..).unwrap_or_default().iter();
            (viewer, keys.map(|l| l.text.key.clone()).collect())
        })
        .collect()
}

/// Only the Narrator gained `key`; nobody else gained anything.
fn narrator_alone(lines: &[(Viewer, Vec<String>)], key: &str) {
    for (viewer, keys) in lines {
        if *viewer == Viewer::Truth {
            assert_eq!(keys, &[key.to_owned()], "{viewer:?}");
        } else {
            assert!(keys.is_empty(), "{viewer:?} saw {keys:?}");
        }
    }
}

#[test]
fn only_the_narrator_is_offered_the_records() {
    let game = game();
    let a = started(&game, 1);
    assert_eq!(
        labels(&a),
        [
            "claim-who",
            "mad-who",
            "statement-who",
            "secret-word",
            "advance"
        ]
    );
    for seat in [ANA, BEN, CAI] {
        let you = a.view(Viewer::Seat(seat)).you.unwrap();
        assert_eq!(you.prompts, Vec::<Prompt>::new(), "{seat:?}");
    }
    assert!(a.view(Viewer::Public).narrator.is_none());
    assert_eq!(check::problems(&a), Vec::<String>::new());
}

#[test]
fn a_claim_is_public_and_kept_as_a_history() {
    let game = game();
    let mut a = started(&game, 1);
    answer(&mut a, "claim-who", Answer::Seats(vec![BEN]));
    let role = prompt(&a, "claim-role");
    let PromptKind::ChooseOptions { choices, .. } = &role.kind else {
        panic!("{role:?}");
    };
    let ids: Vec<&str> = choices.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["seer", "wolf", "farmer"]);
    assert_eq!(
        prompt(&a, "claim-who").current,
        Some(Answer::Seats(vec![BEN]))
    );

    let lines = new_lines(&mut a, |a| {
        answer(a, "claim-role", Answer::Options(vec![name!("seer")]));
    });
    // Said aloud, so everyone sees it, spectators too.
    for (viewer, keys) in &lines {
        assert_eq!(keys, &["claimed".to_owned()], "{viewer:?}");
    }
    assert!(!labels(&a).contains(&"claim-role".to_owned()));
    answer(&mut a, "claim-who", Answer::Seats(vec![BEN]));
    answer(&mut a, "claim-role", Answer::Options(vec![name!("farmer")]));
    assert_eq!(
        truth(&a, Subject::Seat(BEN), &CLAIMED),
        Value::List(vec![
            Value::Name(name!("seer")),
            Value::Name(name!("farmer"))
        ])
    );
    // The history is the Narrator's to read beside the seat; the pick isn't.
    let ben = &a.view(Viewer::Truth).narrator.unwrap().seats[1];
    let facts: Vec<&str> = ben.facts.iter().map(|f| f.fact.as_str()).collect();
    assert_eq!(facts, ["claimed"]);
    assert_eq!(check::problems(&a), Vec::<String>::new());
}

#[test]
fn passing_on_a_claim_records_nothing() {
    let game = game();
    let mut a = started(&game, 1);
    answer(&mut a, "claim-who", Answer::Seats(vec![CAI]));
    let lines = new_lines(&mut a, |a| answer(a, "claim-role", Answer::Pass));
    assert!(lines.iter().all(|(_, keys)| keys.is_empty()));
    assert!(!labels(&a).contains(&"claim-role".to_owned()));
    assert_eq!(truth(&a, Subject::Seat(CAI), &CLAIMED), Value::Unit);
}

#[test]
fn the_madness_ledger_and_its_verdicts_are_the_narrators_alone() {
    let game = game();
    let mut a = started(&game, 1);
    answer(&mut a, "mad-who", Answer::Seats(vec![ANA]));
    let about = prompt(&a, "mad-about");
    assert_eq!(about.kind, PromptKind::Write { most: 200 });
    let lines = new_lines(&mut a, |a| {
        a.submit(narrator(MADNESS, "mad", Value::Text(FreeTextRef(4))))
            .unwrap();
    });
    narrator_alone(&lines, "madness-noted");
    assert_eq!(
        truth(&a, Subject::Seat(ANA), &MAD_ABOUT),
        Value::Text(FreeTextRef(4))
    );

    // Each day, the Narrator is asked whether Ana broke it, and can change the answer that day.
    let verdict = prompt(&a, "madness-verdict");
    assert_eq!(
        (verdict.kind.clone(), verdict.current.clone()),
        (PromptKind::YesNo, None)
    );
    let lines = new_lines(&mut a, |a| {
        answer(a, "madness-verdict", Answer::YesNo(true));
    });
    narrator_alone(&lines, "madness-judged");
    assert_eq!(
        prompt(&a, "madness-verdict").current,
        Some(Answer::YesNo(true))
    );
    answer(&mut a, "madness-verdict", Answer::YesNo(false));
    let day = |day, broke| {
        Value::Map(BTreeMap::from([
            (name!("day"), Value::Int(day)),
            (name!("broke"), Value::Bool(broke)),
        ]))
    };
    assert_eq!(
        truth(&a, Subject::Seat(ANA), &MADNESS_VERDICT),
        day(1, false)
    );
    set_day(&mut a, 2);
    assert_eq!(prompt(&a, "madness-verdict").current, None, "a new day");

    // Picking Ana again shows what she must keep up, and passing takes her out of the ledger.
    answer(&mut a, "mad-who", Answer::Seats(vec![ANA]));
    let about = prompt(&a, "mad-about");
    assert_eq!(about.current, Some(Answer::Written("4".to_owned())));
    let lines = new_lines(&mut a, |a| answer(a, "mad-about", Answer::Pass));
    narrator_alone(&lines, "madness-ended");
    assert_eq!(truth(&a, Subject::Seat(ANA), &MAD_ABOUT), Value::Unit);
    assert!(!labels(&a).contains(&"madness-verdict".to_owned()));
    // Nobody else in the ledger can be judged.
    let judge = narrator(
        MADNESS,
        "verdict",
        Value::Map(BTreeMap::from([
            (name!("seat"), Value::Seat(BEN)),
            (name!("broke"), yes_no(true)),
        ])),
    );
    assert_eq!(a.submit(judge).unwrap_err().reason().as_str(), "bad-target");
    assert_eq!(check::problems(&a), Vec::<String>::new());
}

#[test]
fn a_statement_verdict_is_the_narrators_alone() {
    let game = game();
    let mut a = started(&game, 3);
    answer(&mut a, "statement-who", Answer::Seats(vec![CAI]));
    assert_eq!(prompt(&a, "statement-true").kind, PromptKind::YesNo);
    let lines = new_lines(&mut a, |a| answer(a, "statement-true", Answer::YesNo(true)));
    narrator_alone(&lines, "statement-judged");
    assert_eq!(
        truth(&a, Subject::Seat(CAI), &STATEMENT_VERDICT),
        Value::Map(BTreeMap::from([
            (name!("day"), Value::Int(3)),
            (name!("true"), Value::Bool(true)),
        ]))
    );
    assert!(!labels(&a).contains(&"statement-true".to_owned()));
}

#[test]
fn the_secret_word_and_its_count_are_the_narrators_alone() {
    let game = game();
    let mut a = started(&game, 1);
    assert!(
        !labels(&a).contains(&"secret-word-said".to_owned()),
        "no word yet"
    );
    let said = |seat| narrator(SECRET_WORD, "said", Value::Seat(seat));
    assert_eq!(
        a.submit(said(ANA)).unwrap_err().reason().as_str(),
        "no-secret-word"
    );

    let lines = new_lines(&mut a, |a| {
        a.submit(narrator(SECRET_WORD, "set", Value::Text(FreeTextRef(8))))
            .unwrap();
    });
    narrator_alone(&lines, "secret-word-set");
    assert_eq!(
        prompt(&a, "secret-word").current,
        Some(Answer::Written("8".to_owned()))
    );
    let lines = new_lines(&mut a, |a| {
        answer(a, "secret-word-said", Answer::Seats(vec![BEN]));
    });
    narrator_alone(&lines, "secret-word-spoken");
    answer(&mut a, "secret-word-said", Answer::Seats(vec![CAI]));
    let count = |day, count, seats: &[SeatId]| {
        Value::Map(BTreeMap::from([
            (name!("day"), Value::Int(day)),
            (name!("count"), Value::Int(count)),
            (
                name!("seats"),
                Value::List(seats.iter().map(|s| Value::Seat(*s)).collect()),
            ),
        ]))
    };
    assert_eq!(truth(&a, Subject::Game, &SAID), count(1, 2, &[BEN, CAI]));
    assert_eq!(truth(&a, Subject::Game, &WORD), Value::Text(FreeTextRef(8)));

    // The count is for each day.
    set_day(&mut a, 2);
    a.submit(said(ANA)).unwrap();
    assert_eq!(truth(&a, Subject::Game, &SAID), count(2, 1, &[ANA]));
    // A new word starts the count again.
    a.submit(narrator(SECRET_WORD, "set", Value::Text(FreeTextRef(9))))
        .unwrap();
    assert_eq!(truth(&a, Subject::Game, &SAID), Value::Unit);
    assert_eq!(check::problems(&a), Vec::<String>::new());
}

#[test]
fn only_the_narrator_records_and_only_what_fits() {
    let game = game();
    let mut a = started(&game, 1);
    let refused = |a: &mut Authority<'_>, input| a.submit(input).unwrap_err().reason().to_string();
    let by_ana = |module, action: &str, args| command(module, Actor::Seat(ANA), action, args);
    for (module, action, args) in [
        (CLAIMS, "pick", Value::Seat(ANA)),
        (MADNESS, "pick", Value::Seat(ANA)),
        (STATEMENTS, "pick", Value::Seat(ANA)),
        (SECRET_WORD, "set", Value::Text(FreeTextRef(1))),
    ] {
        assert_eq!(refused(&mut a, by_ana(module, action, args)), "not-allowed");
    }
    // Nothing is recorded about nobody.
    assert_eq!(
        refused(
            &mut a,
            narrator(CLAIMS, "claim", Value::Name(name!("seer")))
        ),
        "nobody-picked"
    );
    assert_eq!(
        refused(&mut a, narrator(STATEMENTS, "judge", yes_no(true))),
        "nobody-picked"
    );
    assert_eq!(
        refused(&mut a, narrator(CLAIMS, "pick", Value::Seat(SeatId(9)))),
        "bad-target"
    );
    a.submit(narrator(CLAIMS, "pick", Value::Seat(ANA)))
        .unwrap();
    assert_eq!(
        refused(
            &mut a,
            narrator(CLAIMS, "claim", Value::Name(name!("dragon")))
        ),
        "bad-answer"
    );
    a.submit(narrator(MADNESS, "pick", Value::Seat(ANA)))
        .unwrap();
    assert_eq!(
        refused(&mut a, narrator(MADNESS, "mad", Value::Name(name!("seer")))),
        "bad-answer"
    );
}

#[test]
fn claims_wait_until_the_roles_are_told() {
    let game = game();
    let mut a = Authority::new(&game, Seed::from_u64(3), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    assert!(!labels(&a).contains(&"claim-who".to_owned()));
}
