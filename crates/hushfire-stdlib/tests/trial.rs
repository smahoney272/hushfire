//! Trials: the defence, the judgement and what comes of it. Mostly, who can't see what.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use hushfire_engine::engine::{Authority, Game, replay, rerun};
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{AuthorityEpoch, Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Edit, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{Module, Unattended};
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::projection::Projection;
use hushfire_engine::rng::Seed;
use hushfire_engine::screen::check;
use hushfire_engine::screen::message::PromptAnswer;
use hushfire_engine::screen::prompt::Answer;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::ENGLISH;
use hushfire_stdlib::day::trial::{ACQUITTED, CONVICTED, TRIAL, TRIAL_DROPPED, TRIAL_TIMER, Trial};
use hushfire_stdlib::day::vote::{CHOSEN, NONE_CHOSEN, VOTE, Vote};
use proptest::prelude::*;
use serde_json::{Value as Json, json};

const DAY: PhaseId = PhaseId(name!("day"));
const COURT: PhaseId = PhaseId(name!("court"));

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

/// Votes and trials take turns until the Narrator ends the game.
fn game(settings: &Json) -> Game {
    let on = |module: ModuleId, name: Name, to: PhaseId| Exit {
        when: Trigger::Event { module, name },
        to: Transition::To(to),
    };
    let ends = || Exit {
        when: Trigger::Advance,
        to: Transition::End,
    };
    let phase = |id, module, settings: &Json, exits| Phase {
        id,
        modules: vec![ModuleUse {
            module,
            settings: value(settings),
        }],
        exits,
    };
    let vote = json!({ "outcome": "announce", "seconds": 60 });
    let plan = PhasePlan {
        start: DAY,
        phases: vec![
            phase(
                DAY,
                VOTE,
                &vote,
                vec![
                    on(VOTE, CHOSEN, COURT),
                    on(VOTE, NONE_CHOSEN, COURT),
                    ends(),
                ],
            ),
            phase(
                COURT,
                TRIAL,
                settings,
                vec![
                    on(TRIAL, CONVICTED, DAY),
                    on(TRIAL, ACQUITTED, DAY),
                    on(TRIAL, TRIAL_DROPPED, DAY),
                    ends(),
                ],
            ),
        ],
    };
    let modules: Vec<Box<dyn Module>> = vec![Box::new(Vote::default()), Box::new(Trial::default())];
    let all: Vec<&dyn Module> = modules.iter().map(AsRef::as_ref).collect();
    plan.check_settings(&all).unwrap();
    Game::new(plan, modules, 5).unwrap()
}

fn timed() -> Json {
    json!({ "defence": 20, "seconds": 30 })
}

fn by(actor: Actor, module: ModuleId, action: &str, args: Value) -> Input {
    Input::Command(Command {
        actor,
        module,
        action: Name::new(action).unwrap(),
        args,
    })
}

/// Everyone votes for Ben, seat 1, who is put on trial.
fn on_trial(game: &Game) -> Authority<'_> {
    let mut a = Authority::new(game, Seed::from_u64(7), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    accuse(&mut a);
    a
}

fn accuse(a: &mut Authority<'_>) {
    let ben = Value::Seat(SeatId(1));
    a.submit(by(Actor::Facilitator, VOTE, "execute", ben))
        .unwrap();
}

fn does(a: &mut Authority<'_>, n: u16, action: &str, args: Value) {
    a.submit(by(Actor::Seat(SeatId(n)), TRIAL, action, args))
        .unwrap();
}

fn refused(a: &mut Authority<'_>, n: u16, action: &str, args: Value) -> String {
    let input = by(Actor::Seat(SeatId(n)), TRIAL, action, args);
    a.submit(input).unwrap_err().reason().to_string()
}

fn judge(a: &mut Authority<'_>, verdicts: &[(u16, &str)]) {
    for (n, verdict) in verdicts {
        does(a, *n, "judge", word(verdict));
    }
}

fn out_of_time(a: &mut Authority<'_>) {
    let deadline = TRIAL_TIMER;
    a.submit(Input::TimerFired { deadline }).unwrap();
}

fn edit(edit: Edit) -> Input {
    Input::Edit {
        by: Actor::Facilitator,
        edit,
        reason: None,
    }
}

fn dies(a: &mut Authority<'_>, seat: u16) {
    a.submit(edit(Edit::Announce {
        about: Subject::Seat(SeatId(seat)),
        fact: Fact(name!("alive")),
        value: Value::Bool(false),
    }))
    .unwrap();
}

fn waits_for(a: &Authority<'_>) -> Vec<(u16, String)> {
    let asked = |n| a.view(Viewer::Seat(SeatId(n))).you.unwrap().prompts;
    (0..5)
        .flat_map(|n| asked(n).into_iter().map(move |p| (n, p.label.to_string())))
        .filter(|(_, label)| ["rest-defence", "judge-accused"].contains(&label.as_str()))
        .collect()
}

fn judging(who: &[u16]) -> Vec<(u16, String)> {
    who.iter()
        .map(|n| (*n, "judge-accused".to_owned()))
        .collect()
}

fn viewers() -> Vec<Viewer> {
    let seats = (0..5).map(|n| Viewer::Seat(SeatId(n)));
    seats.chain([Viewer::Public]).collect()
}

fn alive(a: &Authority<'_>, n: u16) -> bool {
    a.view(Viewer::Public).table.seats[usize::from(n)].alive
}

fn keys(a: &Authority<'_>) -> Vec<String> {
    let story = a.story(Viewer::Public);
    story.iter().map(|line| line.text.key.clone()).collect()
}

fn counted(a: &Authority<'_>, viewer: Viewer) -> Value {
    let events = match a.project(viewer) {
        Projection::Seat(view) => view.events,
        Projection::Public(view) => view.events,
        Projection::Truth(_) => Vec::new(),
    };
    let last = events.into_iter().rev().find_map(|e| match e {
        PlayerEvent::Module { name, data, .. } if name.as_str() == "trial-counted" => Some(data),
        _ => None,
    });
    last.unwrap()
}

#[test]
fn the_accused_defends_themselves_and_then_everyone_else_judges() {
    let game = game(&timed());
    let mut a = on_trial(&game);
    assert_eq!(waits_for(&a), [(1, "rest-defence".to_owned())]);
    let ben = &a.view(Viewer::Public).table.seats[1];
    assert!(ben.badges.iter().any(|badge| badge.key == "on-trial"));
    assert_eq!(refused(&mut a, 0, "rest", Value::Unit), "not-allowed");
    assert_eq!(refused(&mut a, 0, "judge", word("guilty")), "not-now");
    does(&mut a, 1, "rest", Value::Unit);
    assert_eq!(waits_for(&a), judging(&[0, 2, 3, 4]));
    assert_eq!(refused(&mut a, 1, "judge", word("innocent")), "not-allowed");
    assert_eq!(refused(&mut a, 0, "judge", word("maybe")), "bad-answer");
    assert_eq!(refused(&mut a, 0, "close", Value::Unit), "not-allowed");
}

#[test]
fn more_guilty_than_innocent_puts_them_to_death() {
    let game = game(&timed());
    let mut a = on_trial(&game);
    does(&mut a, 1, "rest", Value::Unit);
    let verdicts = [
        (0, "guilty"),
        (2, "guilty"),
        (3, "innocent"),
        (4, "abstain"),
    ];
    judge(&mut a, &verdicts);
    assert!(!alive(&a, 1));
    let count = counted(&a, Viewer::Public);
    let given = |key: Name| count.get(&key).and_then(Value::as_int).unwrap();
    let each = [name!("guilty"), name!("innocent"), name!("abstain")].map(given);
    assert_eq!(each, [2, 1, 1]);
    assert!(keys(&a).contains(&"convicted".to_owned()));
}

#[test]
fn as_many_innocent_as_guilty_lets_them_go_and_the_day_goes_on() {
    let game = game(&timed());
    let mut a = on_trial(&game);
    does(&mut a, 1, "rest", Value::Unit);
    let verdicts = [
        (0, "guilty"),
        (2, "guilty"),
        (3, "innocent"),
        (4, "innocent"),
    ];
    judge(&mut a, &verdicts);
    assert!(alive(&a, 1));
    assert!(keys(&a).contains(&"acquitted".to_owned()));
    // The vote is open again, and can choose the same player.
    accuse(&mut a);
    assert_eq!(waits_for(&a), [(1, "rest-defence".to_owned())]);
}

#[test]
fn nobody_learns_who_has_judged_or_how_until_its_counted() {
    let game = game(&timed());
    let mut a = on_trial(&game);
    does(&mut a, 1, "rest", Value::Unit);
    let others = viewers()
        .into_iter()
        .filter(|v| *v != Viewer::Seat(SeatId(2)));
    let others: Vec<Viewer> = others.collect();
    let shown = |a: &Authority<'_>| -> Vec<_> {
        let each = others
            .iter()
            .map(|v| (a.view(*v), a.project(*v), a.story(*v).len()));
        each.collect()
    };
    let before = shown(&a);
    judge(&mut a, &[(2, "guilty")]);
    judge(&mut a, &[(2, "innocent")]);
    assert_eq!(shown(&a), before);
    let prompt = a.view(Viewer::Seat(SeatId(2))).you.unwrap().prompts.pop();
    let chose = Answer::Options(vec![name!("innocent")]);
    assert_eq!(prompt.unwrap().current, Some(chose));
}

#[test]
fn secret_ballots_are_never_shown() {
    let secret = json!({ "defence": 20, "seconds": 30, "ballots": "secret" });
    let verdicts = [
        (0, "guilty"),
        (2, "innocent"),
        (3, "innocent"),
        (4, "abstain"),
    ];
    let swapped = [
        (0, "innocent"),
        (2, "innocent"),
        (3, "guilty"),
        (4, "abstain"),
    ];
    let game = game(&secret);
    let [one, other] = [verdicts, swapped].map(|verdicts| {
        let mut a = on_trial(&game);
        does(&mut a, 1, "rest", Value::Unit);
        judge(&mut a, &verdicts);
        a
    });
    for n in [1, 2, 4] {
        let viewer = Viewer::Seat(SeatId(n));
        assert_eq!(one.project(viewer), other.project(viewer));
    }
    assert_eq!(one.project(Viewer::Public), other.project(Viewer::Public));
}

#[test]
fn out_of_time_the_trial_goes_on_and_silence_is_abstaining() {
    let game = game(&timed());
    let mut a = on_trial(&game);
    out_of_time(&mut a);
    assert_eq!(waits_for(&a), judging(&[0, 2, 3, 4]));
    judge(&mut a, &[(3, "guilty")]);
    out_of_time(&mut a);
    assert!(!alive(&a, 1), "one guilty and three who said nothing");
    let abstained = counted(&a, Viewer::Public).get(&name!("abstain")).cloned();
    assert_eq!(abstained, Some(Value::Int(3)));
}

#[test]
fn a_trial_is_dropped_if_the_accused_goes_and_waits_for_nobody_who_has() {
    let game = game(&timed());
    let mut a = on_trial(&game);
    dies(&mut a, 1);
    assert_eq!(waits_for(&a), []);
    assert!(keys(&a).contains(&"trial-dropped".to_owned()));

    let mut a = on_trial(&game);
    does(&mut a, 1, "rest", Value::Unit);
    judge(&mut a, &[(0, "guilty"), (2, "guilty"), (3, "guilty")]);
    dies(&mut a, 4);
    assert!(!alive(&a, 1));
}

#[test]
fn a_vote_that_chose_nobody_has_nobody_to_try() {
    let game = game(&timed());
    let mut a = on_trial(&game);
    out_of_time(&mut a);
    out_of_time(&mut a);
    a.submit(by(Actor::Facilitator, VOTE, "resolve", Value::Unit))
        .unwrap();
    assert_eq!(waits_for(&a), [], "Ben isn't tried again");
}

#[test]
fn announcing_a_verdict_kills_nobody() {
    let game = game(&json!({ "outcome": "announce" }));
    let mut a = on_trial(&game);
    does(&mut a, 1, "rest", Value::Unit);
    judge(&mut a, &[0, 2, 3, 4].map(|n| (n, "guilty")));
    assert!(alive(&a, 1));
}

#[test]
fn settings_with_a_mistake_are_refused_in_words() {
    let check = |settings: Json| Trial::default().check_settings(&COURT, &value(&settings));
    let reveal = check(json!({ "outcome": "announce", "reveal": "role" }));
    let left_out = "reveal must be left out when nobody is executed";
    assert_eq!(reveal.unwrap_err(), left_out);
    assert!(check(json!({ "ballots": "open" })).is_err());
    let ends = |settings: Json| Trial::default().unattended(&value(&settings));
    let all = vec![CONVICTED, ACQUITTED, TRIAL_DROPPED];
    assert_eq!(ends(timed()), Unattended::Ends(all));
    assert_eq!(ends(json!({ "seconds": 30 })), Unattended::Waits);
}

/// Plays the game by picking among every answer anyone could give, with a timer now and then.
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
        picks in prop::collection::vec(any::<usize>(), 1..60),
    ) {
        let ballots = if secret { "secret" } else { "shown" };
        let game = game(&json!({ "defence": 20, "seconds": 30, "ballots": ballots }));
        let words = check::messages(&[ENGLISH]);
        let mut a = Authority::new(&game, Seed::from_u64(seed), AuthorityEpoch(0), None);
        a.submit(Input::Start).unwrap();
        accuse(&mut a);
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
