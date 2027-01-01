//! Coins: actions that cost some, and actions that bring some in.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use std::collections::BTreeMap;

use hushfire_engine::engine::{Authority, Game, replay, rerun};
use hushfire_engine::id::{AuthorityEpoch, Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Edit, Input};
use hushfire_engine::language::store;
use hushfire_engine::layers::Subject;
use hushfire_engine::module::Module;
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::rng::Seed;
use hushfire_engine::screen::check;
use hushfire_engine::screen::message::PromptAnswer;
use hushfire_engine::screen::prompt::PromptKind;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::ENGLISH;
use hushfire_stdlib::bluffs::{
    ACTION_STOOD, ACTION_STOPPED, BLUFF_TIMER, BLUFFS, Bluffs, COINS, TURN_PASSED,
};
use hushfire_stdlib::missions::leader::{LEADER_CHOSEN, LEADER_MODULE, Leader};
use proptest::prelude::*;
use serde_json::{Value as Json, json};

const LEAD: PhaseId = PhaseId(name!("lead"));
const TURN: PhaseId = PhaseId(name!("turn"));

/// Ana is the steward, Ben the thief, Cai the guard, and Dee a steward too.
const ROLES: [&str; 4] = ["steward", "thief", "guard", "steward"];

fn settings() -> Json {
    json!({ "seconds": 30, "coins": { "start": 2 }, "actions": [
        { "action": "beg", "gains": 1 },
        { "action": "tax", "claims": "steward", "gains": 3 },
        { "action": "rob", "claims": "thief", "target": true, "takes": 2,
          "blocked-by": ["thief", "guard"] },
        { "action": "poison", "claims": "guard", "target": true, "costs": 2,
          "blocked-by": ["steward"] },
        { "action": "oust", "target": true, "costs": 7, "forced-at": 10 },
    ] })
}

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

/// Turns go round the table until the Narrator ends the game.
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
    let first = value(&json!({ "first": "first-seat" }));
    let plan = PhasePlan {
        start: LEAD,
        phases: vec![
            phase(
                LEAD,
                LEADER_MODULE,
                first,
                vec![on(LEADER_MODULE, LEADER_CHOSEN, TURN)],
            ),
            phase(
                TURN,
                BLUFFS,
                value(settings),
                vec![
                    on(BLUFFS, ACTION_STOOD, LEAD),
                    on(BLUFFS, ACTION_STOPPED, LEAD),
                    on(BLUFFS, TURN_PASSED, LEAD),
                    Exit {
                        when: Trigger::Advance,
                        to: Transition::End,
                    },
                ],
            ),
        ],
    };
    let modules: Vec<Box<dyn Module>> = vec![Box::new(Leader), Box::new(Bluffs::default())];
    let all: Vec<&dyn Module> = modules.iter().map(AsRef::as_ref).collect();
    plan.check_settings(&all).unwrap();
    Game::new(plan, modules, 4).unwrap()
}

/// Ana's turn, with everyone's role set.
fn started(game: &Game) -> Authority<'_> {
    let mut a = Authority::new(game, Seed::from_u64(7), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    for (n, role) in (0..).zip(ROLES) {
        truth(&mut a, n, name!("role"), word(role));
    }
    a
}

fn edit(edit: Edit) -> Input {
    Input::Edit {
        by: Actor::Facilitator,
        edit,
        reason: None,
    }
}

fn truth(a: &mut Authority<'_>, seat: u16, fact: Name, value: Value) {
    a.submit(edit(Edit::Truth {
        subject: Subject::Seat(SeatId(seat)),
        fact: Fact(fact),
        value,
    }))
    .unwrap();
}

/// The Narrator gives a player this many coins, and the turn passes round to them.
fn turn_with(game: &Game, seat: u16, coins: i64) -> Authority<'_> {
    let mut a = started(game);
    truth(
        &mut a,
        seat,
        name!("vars"),
        value(&json!({ "coins": coins })),
    );
    for _ in 0..seat {
        out_of_time(&mut a);
    }
    a
}

fn try_to(a: &mut Authority<'_>, n: u16, action: &str, args: Value) -> Result<(), String> {
    let input = Input::Command(Command {
        actor: Actor::Seat(SeatId(n)),
        module: BLUFFS,
        action: Name::new(action).unwrap(),
        args,
    });
    let done = a.submit(input).map(|_| ());
    done.map_err(|e| e.reason().to_string())
}

fn does(a: &mut Authority<'_>, n: u16, action: &str, args: Value) {
    try_to(a, n, action, args).unwrap();
}

fn aims(a: &mut Authority<'_>, n: u16, action: &str, at: u16) {
    does(a, n, "choose", word(action));
    does(a, n, "aim", Value::Seat(SeatId(at)));
}

fn out_of_time(a: &mut Authority<'_>) {
    let deadline = BLUFF_TIMER;
    a.submit(Input::TimerFired { deadline }).unwrap();
}

fn coins(a: &Authority<'_>) -> Vec<i64> {
    let held = |n| store::player_var(a.state(), SeatId(n), &COINS);
    (0..4).map(|n| held(n).as_int().unwrap()).collect()
}

/// How many coins the table shows each player has.
fn shown(a: &Authority<'_>) -> Vec<i64> {
    let seats = a.view(Viewer::Public).table.seats;
    let badge = |seat: &hushfire_engine::screen::view::Seat| {
        let badge = seat.badges.iter().find(|b| b.key == "coins-held");
        let count = serde_json::to_value(&badge.unwrap().details).unwrap();
        count["count"]["number"].as_i64().unwrap()
    };
    seats.iter().map(badge).collect()
}

/// What a player is offered to do.
fn offered(a: &Authority<'_>, n: u16) -> Vec<String> {
    let prompt = a.view(Viewer::Seat(SeatId(n))).you.unwrap().prompts.pop();
    match prompt.unwrap().kind {
        PromptKind::ChooseOptions { choices, .. } => {
            choices.iter().map(|c| c.id.to_string()).collect()
        }
        _ => Vec::new(),
    }
}

fn keys(a: &Authority<'_>) -> Vec<String> {
    let story = a.story(Viewer::Public);
    story.iter().map(|line| line.text.key.clone()).collect()
}

#[test]
fn everyone_starts_with_some_and_sees_how_many_each_has() {
    let game = game(&settings());
    let mut a = started(&game);
    assert_eq!((coins(&a), shown(&a)), (vec![2; 4], vec![2; 4]));
    does(&mut a, 0, "choose", word("beg"));
    assert_eq!((coins(&a), shown(&a)), (vec![3, 2, 2, 2], vec![3, 2, 2, 2]));
    assert!(keys(&a).contains(&"coins-gained".to_owned()));
}

#[test]
fn coins_come_only_from_an_action_that_goes_ahead() {
    let game = game(&settings());
    let mut a = started(&game);
    does(&mut a, 0, "choose", word("tax"));
    assert_eq!(coins(&a), [2; 4], "not until nobody can challenge it");
    out_of_time(&mut a);
    assert_eq!(coins(&a), [5, 2, 2, 2]);
    // Ben isn't the steward.
    does(&mut a, 1, "choose", word("tax"));
    does(&mut a, 0, "challenge", word("yes"));
    assert_eq!(coins(&a), [5, 2, 2, 2]);
}

#[test]
fn robbing_takes_no_more_than_there_is() {
    let game = game(&settings());
    let mut a = started(&game);
    truth(&mut a, 3, name!("vars"), value(&json!({ "coins": 1 })));
    aims(&mut a, 0, "rob", 3);
    out_of_time(&mut a);
    out_of_time(&mut a);
    assert_eq!((coins(&a), shown(&a)), (vec![3, 2, 2, 0], vec![3, 2, 2, 0]));
}

#[test]
fn an_action_is_paid_for_when_its_taken_and_a_block_doesnt_give_it_back() {
    let game = game(&settings());
    let mut a = turn_with(&game, 2, 4);
    aims(&mut a, 2, "poison", 0);
    assert_eq!((coins(&a), shown(&a)), (vec![2; 4], vec![2; 4]));
    out_of_time(&mut a);
    does(&mut a, 0, "block", word("steward"));
    out_of_time(&mut a);
    assert_eq!(coins(&a), [2; 4]);
}

#[test]
fn a_claim_caught_as_false_gives_the_price_back() {
    let game = game(&settings());
    let mut a = started(&game);
    aims(&mut a, 0, "poison", 1);
    assert_eq!(coins(&a), [0, 2, 2, 2]);
    does(&mut a, 3, "challenge", word("yes"));
    assert_eq!((coins(&a), shown(&a)), (vec![2; 4], vec![2; 4]));
    assert!(keys(&a).contains(&"coins-returned".to_owned()));
}

#[test]
fn only_what_a_player_can_pay_for_is_offered() {
    let game = game(&settings());
    let mut a = turn_with(&game, 1, 1);
    assert_eq!(offered(&a, 1), ["beg", "tax", "rob"]);
    let refused = try_to(&mut a, 1, "choose", word("poison"));
    assert_eq!(refused, Err("bad-answer".to_owned()));
    let a = turn_with(&game, 1, 7);
    assert_eq!(offered(&a, 1).len(), 5);
}

#[test]
fn someone_with_enough_has_only_the_forced_action() {
    let game = game(&settings());
    let mut a = turn_with(&game, 1, 10);
    assert_eq!(offered(&a, 1), ["oust"]);
    aims(&mut a, 1, "oust", 0);
    assert_eq!(coins(&a), [2, 3, 2, 2]);
}

#[test]
fn a_game_without_coins_shows_none() {
    let plain = json!({ "seconds": 30, "actions": [{ "action": "beg" }] });
    let game = game(&plain);
    let a = started(&game);
    let seats = a.view(Viewer::Public).table.seats;
    let badges = seats.iter().flat_map(|seat| &seat.badges);
    assert!(badges.into_iter().all(|b| b.key != "coins-held"));
}

#[test]
fn settings_with_a_mistake_are_refused_in_words() {
    let wrong = |mut settings: Json, action: Json| {
        settings["actions"] = json!([action]);
        let parsed = Bluffs::default().check_settings(&TURN, &value(&settings));
        parsed.unwrap_err()
    };
    let coins = json!({ "coins": { "start": 2 } });
    assert_eq!(
        wrong(json!({}), json!({ "action": "beg", "gains": 1 })),
        "gains needs coins to be set too"
    );
    assert_eq!(
        wrong(coins.clone(), json!({ "action": "rob", "takes": 1 })),
        "takes needs target to be set too"
    );
    assert_eq!(
        wrong(coins.clone(), json!({ "action": "oust", "forced-at": 9 })),
        "forced-at needs costs to be set too"
    );
    assert_eq!(
        wrong(
            coins,
            json!({ "action": "oust", "costs": 7, "forced-at": 6 })
        ),
        "forced-at must be at least what the action costs"
    );
}

/// What a pack would word.
const PACK_WORDING: &str = "
action-beg = Beg
action-tax = Collect taxes
action-rob = Rob
action-poison = Poison
action-oust = Oust
claim-steward = the Steward
claim-thief = the Thief
claim-guard = the Guard
";

/// Plays the game by picking among every answer anyone could give, with a timer now and then.
fn step(a: &mut Authority<'_>, pick: usize) {
    if pick.is_multiple_of(5) {
        return out_of_time(a);
    }
    let mut open: Vec<(Viewer, PromptAnswer)> = check::open_answers(a);
    let ends = |id: &str| id.starts_with("declare-") || id.starts_with("advance");
    open.retain(|(_, answer)| !ends(&answer.prompt.0));
    let (by, answer) = open[pick % open.len()].clone();
    a.answer(by, &answer).unwrap();
}

/// What moved coins in or out of the game, by the end of it.
fn moved(a: &Authority<'_>) -> i64 {
    let mut total = 0;
    let signs = BTreeMap::from([
        ("coins-paid", -1),
        ("coins-returned", 1),
        ("coins-gained", 1),
    ]);
    for line in a.story(Viewer::Public) {
        if let Some(sign) = signs.get(line.text.key.as_str()) {
            let details = serde_json::to_value(&line.text.details).unwrap();
            total += sign * details["count"]["number"].as_i64().unwrap();
        }
    }
    total
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// However it's played, nobody owes coins, the table shows what each player has, every coin is
    /// accounted for, everything shown is worded, and the log replays and runs again the same.
    #[test]
    fn coins_add_up_however_they_are_spent(
        seed: u64,
        picks in prop::collection::vec(any::<usize>(), 1..60),
    ) {
        let game = game(&settings());
        let words = check::messages(&[PACK_WORDING, ENGLISH]);
        let mut a = Authority::new(&game, Seed::from_u64(seed), AuthorityEpoch(0), None);
        a.submit(Input::Start).unwrap();
        for pick in picks {
            step(&mut a, pick);
            prop_assert_eq!(check::problems(&a), Vec::<String>::new());
            prop_assert!(coins(&a).iter().all(|n| *n >= 0));
            prop_assert_eq!(coins(&a), shown(&a));
        }
        for viewer in check::viewers(&a) {
            for text in check::texts(&a.view(viewer), &a.story(viewer)) {
                let gaps = check::unworded(&text, &words);
                prop_assert!(gaps.is_empty(), "{:?}: {:?}", text, gaps);
            }
        }
        prop_assert_eq!(coins(&a).iter().sum::<i64>(), 8 + moved(&a));
        prop_assert_eq!(&replay(a.log()).unwrap(), a.state());
        let report = rerun(&game, a.log(), &Seed::from_u64(seed)).unwrap();
        prop_assert_eq!(report.checked, a.log().effective().len());
    }
}
