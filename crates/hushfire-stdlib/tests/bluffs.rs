//! Claims and challenges: taking an action, letting it pass, challenging and blocking it. Mostly,
//! who can't see what.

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
use hushfire_engine::projection::{Projection, PublicView, SeatView};
use hushfire_engine::rng::Seed;
use hushfire_engine::screen::check;
use hushfire_engine::screen::message::PromptAnswer;
use hushfire_engine::screen::prompt::{Answer, Prompt};
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::ENGLISH;
use hushfire_stdlib::bluffs::{
    ACTION_STOOD, ACTION_STOPPED, BLUFF_TIMER, BLUFFS, Bluffs, TURN_PASSED, problems,
};
use hushfire_stdlib::missions::leader::{LEADER_CHOSEN, LEADER_MODULE, Leader};
use proptest::prelude::*;
use serde_json::{Value as Json, json};

const LEAD: PhaseId = PhaseId(name!("lead"));
const TURN: PhaseId = PhaseId(name!("turn"));

/// Ana is the steward, Ben the thief, Cai the guard, and Dee a steward too.
const ROLES: [&str; 4] = ["steward", "thief", "guard", "steward"];

fn settings() -> Json {
    json!({ "actions": [
        { "action": "beg" },
        { "action": "tax", "claims": "steward" },
        { "action": "rob", "claims": "thief", "target": true, "blocked-by": ["thief", "guard"] },
        { "action": "gather", "blocked-by": ["steward"] },
        { "action": "shove", "target": true },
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

/// Turns go round the table until the Narrator ends the game.
fn plan(settings: &Json) -> PhasePlan {
    let on = |module: ModuleId, name: Name, to: PhaseId| Exit {
        when: Trigger::Event { module, name },
        to: Transition::To(to),
    };
    PhasePlan {
        start: LEAD,
        phases: vec![
            Phase {
                id: LEAD,
                modules: vec![ModuleUse {
                    module: LEADER_MODULE,
                    settings: value(&json!({ "first": "first-seat" })),
                }],
                exits: vec![on(LEADER_MODULE, LEADER_CHOSEN, TURN)],
            },
            Phase {
                id: TURN,
                modules: vec![ModuleUse {
                    module: BLUFFS,
                    settings: value(settings),
                }],
                exits: vec![
                    on(BLUFFS, ACTION_STOOD, LEAD),
                    on(BLUFFS, ACTION_STOPPED, LEAD),
                    on(BLUFFS, TURN_PASSED, LEAD),
                    Exit {
                        when: Trigger::Advance,
                        to: Transition::End,
                    },
                ],
            },
        ],
    }
}

fn game(settings: &Json) -> Game {
    let modules: Vec<Box<dyn Module>> = vec![Box::new(Leader), Box::new(Bluffs::default())];
    let plan = plan(settings);
    let all: Vec<&dyn Module> = modules.iter().map(AsRef::as_ref).collect();
    plan.check_settings(&all).unwrap();
    Game::new(plan, modules, 4).unwrap()
}

/// Ana's turn, with everyone's role set.
fn started(game: &Game) -> Authority<'_> {
    let mut a = Authority::new(game, Seed::from_u64(7), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    for (n, role) in (0..).zip(ROLES) {
        truth(&mut a, n, "role", word(role));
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

fn truth(a: &mut Authority<'_>, seat: u16, fact: &str, value: Value) {
    a.submit(edit(Edit::Truth {
        subject: Subject::Seat(SeatId(seat)),
        fact: Fact(Name::new(fact).unwrap()),
        value,
    }))
    .unwrap();
}

fn dies(a: &mut Authority<'_>, seat: u16) {
    a.submit(edit(Edit::Announce {
        about: Subject::Seat(SeatId(seat)),
        fact: Fact(name!("alive")),
        value: Value::Bool(false),
    }))
    .unwrap();
}

fn leaves(a: &mut Authority<'_>, seat: u16) {
    a.submit(edit(Edit::Leave { seat: SeatId(seat) })).unwrap();
}

fn word(word: &str) -> Value {
    Value::Name(Name::new(word).unwrap())
}

fn by(actor: Actor, action: &str, args: Value) -> Input {
    Input::Command(Command {
        actor,
        module: BLUFFS,
        action: Name::new(action).unwrap(),
        args,
    })
}

/// A player sends a command.
fn does(a: &mut Authority<'_>, n: u16, action: &str, args: Value) {
    a.submit(by(Actor::Seat(SeatId(n)), action, args)).unwrap();
}

fn refused(a: &mut Authority<'_>, n: u16, action: &str, args: Value) -> String {
    let input = by(Actor::Seat(SeatId(n)), action, args);
    a.submit(input).unwrap_err().reason().to_string()
}

fn pass(a: &mut Authority<'_>, seats: &[u16]) {
    for n in seats {
        does(a, *n, "let-pass", Value::Unit);
    }
}

fn out_of_time(a: &mut Authority<'_>) {
    let deadline = BLUFF_TIMER;
    a.submit(Input::TimerFired { deadline }).unwrap();
}

fn asked(a: &Authority<'_>, n: u16) -> Vec<Prompt> {
    a.view(Viewer::Seat(SeatId(n))).you.unwrap().prompts
}

/// Who has a question to answer, and which.
fn waits_for(a: &Authority<'_>) -> Vec<(u16, String)> {
    (0..4)
        .flat_map(|n| {
            asked(a, n)
                .into_iter()
                .map(move |p| (n, p.label.to_string()))
        })
        .collect()
}

fn waiting(who: &[u16], label: &str) -> Vec<(u16, String)> {
    who.iter().map(|n| (*n, label.to_owned())).collect()
}

fn viewers() -> Vec<Viewer> {
    let seats = (0..4).map(|n| Viewer::Seat(SeatId(n)));
    seats.chain([Viewer::Public]).collect()
}

fn keys(a: &Authority<'_>) -> Vec<String> {
    let story = a.story(Viewer::Public);
    story.iter().map(|line| line.text.key.clone()).collect()
}

/// What the table was told after `from`, without phases starting and whose turn it is.
fn told(a: &Authority<'_>, from: usize) -> Vec<String> {
    let whose = ["leader-chosen", "turn-opened"];
    let keys = keys(a).into_iter().skip(from);
    keys.filter(|key| !whose.contains(&key.as_str()) && !key.starts_with("phase-began-"))
        .collect()
}

/// The data of the last event called `name` that `viewer` may see.
fn last(a: &Authority<'_>, viewer: Viewer, name: &str) -> Option<Value> {
    let events = match a.project(viewer) {
        Projection::Seat(SeatView { events, .. })
        | Projection::Public(PublicView { events, .. }) => events,
        Projection::Truth(_) => Vec::new(),
    };
    events.into_iter().rev().find_map(|e| match e {
        PlayerEvent::Module { name: n, data, .. } if n.as_str() == name => Some(data),
        _ => None,
    })
}

fn get(data: &Value, key: &str) -> Option<Value> {
    data.get(&Name::new(key).unwrap()).cloned()
}

fn lost(a: &Authority<'_>) -> Option<u16> {
    let data = last(a, Viewer::Public, "challenge-lost")?;
    get(&data, "seat")?.as_seat().map(|seat| seat.0)
}

/// Runs `act`, and checks that it changed nothing anyone but `seat` is shown or sent.
fn seen_only_by(a: &mut Authority<'_>, n: u16, act: impl FnOnce(&mut Authority<'_>)) {
    let mut others = viewers();
    others.retain(|v| *v != Viewer::Seat(SeatId(n)));
    let shown = |a: &Authority<'_>, v| (a.view(v), a.story(v).len(), a.project(v));
    let before: Vec<_> = others.iter().map(|v| shown(a, *v)).collect();
    act(a);
    for (viewer, before) in others.iter().zip(before) {
        assert_eq!(shown(a, *viewer), before, "{viewer:?} was shown something");
    }
}

// Taking an action ----------------------------------------------------------------------------

#[test]
fn an_action_that_claims_nothing_goes_straight_ahead() {
    let game = game(&settings());
    let mut a = started(&game);
    assert_eq!(waits_for(&a), waiting(&[0], "choose-action"));
    let from = keys(&a).len();
    does(&mut a, 0, "choose", word("beg"));
    assert_eq!(told(&a, from), ["action-taken", "action-stood"]);
    assert_eq!(waits_for(&a), waiting(&[1], "choose-action"), "Ben's turn");
}

#[test]
fn only_the_player_whose_turn_it_is_acts_and_only_as_the_pack_says() {
    let game = game(&settings());
    let mut a = started(&game);
    assert_eq!(refused(&mut a, 1, "choose", word("beg")), "not-allowed");
    assert_eq!(refused(&mut a, 0, "choose", word("fly")), "bad-answer");
    assert_eq!(refused(&mut a, 0, "aim", Value::Seat(SeatId(1))), "not-now");
    assert_eq!(refused(&mut a, 0, "challenge", word("yes")), "not-now");
    assert_eq!(refused(&mut a, 0, "close", Value::Unit), "not-allowed");
    does(&mut a, 0, "choose", word("shove"));
    let own = Value::Seat(SeatId(0));
    assert_eq!(refused(&mut a, 0, "aim", own), "bad-target");
}

#[test]
fn nobody_sees_an_action_being_aimed_and_it_can_be_put_back() {
    let game = game(&settings());
    let mut a = started(&game);
    seen_only_by(&mut a, 0, |a| does(a, 0, "choose", word("rob")));
    assert_eq!(waits_for(&a), waiting(&[0], "aim-action"));
    seen_only_by(&mut a, 0, |a| does(a, 0, "back", Value::Unit));
    assert_eq!(waits_for(&a), waiting(&[0], "choose-action"));
    does(&mut a, 0, "choose", word("rob"));
    does(&mut a, 0, "aim", Value::Seat(SeatId(2)));
    let taken = last(&a, Viewer::Public, "action-taken").unwrap();
    assert_eq!(get(&taken, "target"), Some(Value::Seat(SeatId(2))));
    assert_eq!(get(&taken, "claim"), Some(word("thief")));
}

// Challenging ---------------------------------------------------------------------------------

#[test]
fn a_claim_nobody_challenges_stands_and_nobody_learns_if_it_was_true() {
    let game = game(&settings());
    // Ana is told to be the guard in one game, so her claim is false there.
    let [honest, lying] = ["steward", "guard"].map(|role| {
        let mut a = started(&game);
        truth(&mut a, 0, "role", word(role));
        does(&mut a, 0, "choose", word("tax"));
        assert_eq!(waits_for(&a), waiting(&[1, 2, 3], "challenge-claim"));
        pass(&mut a, &[1, 2, 3]);
        assert_eq!(waits_for(&a), waiting(&[1], "choose-action"));
        a
    });
    for viewer in viewers() {
        assert_eq!(honest.view(viewer), lying.view(viewer));
        assert_eq!(honest.project(viewer), lying.project(viewer));
    }
    assert_eq!(keys(&honest).last().unwrap(), "turn-opened");
    assert!(keys(&honest).contains(&"action-stood".to_owned()));
}

#[test]
fn nobody_learns_who_let_it_pass_until_everyone_has() {
    let game = game(&settings());
    let mut a = started(&game);
    does(&mut a, 0, "choose", word("tax"));
    seen_only_by(&mut a, 2, |a| pass(a, &[2]));
    let prompt = asked(&a, 2).pop().unwrap();
    assert_eq!(prompt.current, Some(Answer::YesNo(false)));
    // They can still change their mind.
    does(&mut a, 2, "challenge", word("yes"));
    assert_eq!(lost(&a), Some(2));
}

#[test]
fn a_false_claim_that_is_challenged_stops_the_action() {
    let game = game(&settings());
    let mut a = started(&game);
    truth(&mut a, 0, "role", word("guard"));
    let from = keys(&a).len();
    does(&mut a, 0, "choose", word("tax"));
    does(&mut a, 2, "challenge", word("yes"));
    assert_eq!(
        told(&a, from),
        [
            "action-taken-claiming",
            "claim-challenged",
            "claim-disproved",
            "action-stopped",
        ]
    );
    assert_eq!(lost(&a), Some(0));
}

#[test]
fn a_true_claim_costs_the_challenger_and_the_action_goes_on() {
    let game = game(&settings());
    let mut a = started(&game);
    let from = keys(&a).len();
    does(&mut a, 0, "choose", word("tax"));
    does(&mut a, 2, "challenge", word("yes"));
    assert_eq!(told(&a, from)[2..], ["claim-proved", "action-stood"]);
    assert_eq!(lost(&a), Some(2));
}

#[test]
fn only_whoever_is_asked_can_challenge_and_only_once_it_is_claimed() {
    let game = game(&settings());
    let mut a = started(&game);
    does(&mut a, 0, "choose", word("tax"));
    assert_eq!(refused(&mut a, 0, "challenge", word("yes")), "not-allowed");
    assert_eq!(refused(&mut a, 1, "challenge", word("maybe")), "bad-answer");
    assert_eq!(refused(&mut a, 1, "block", word("guard")), "not-now");
}

#[test]
fn a_card_in_a_zone_can_be_the_proof() {
    let mut cards = settings();
    cards["proof"] = json!({ "zone": "hand" });
    let game = game(&cards);
    for (hand, loser) in [(json!(["guard", "steward"]), 1), (json!(["guard"]), 0)] {
        let mut a = started(&game);
        truth(&mut a, 0, "zones", value(&json!({ "hand": hand })));
        does(&mut a, 0, "choose", word("tax"));
        does(&mut a, 1, "challenge", word("yes"));
        assert_eq!(lost(&a), Some(loser));
    }
}

// Blocking ------------------------------------------------------------------------------------

/// Ana robs Cai, and nobody challenges it.
fn robbing(game: &Game) -> Authority<'_> {
    let mut a = started(game);
    does(&mut a, 0, "choose", word("rob"));
    does(&mut a, 0, "aim", Value::Seat(SeatId(2)));
    pass(&mut a, &[1, 2, 3]);
    a
}

#[test]
fn a_target_can_block_and_an_unchallenged_block_stops_the_action() {
    let game = game(&settings());
    let mut a = robbing(&game);
    assert_eq!(waits_for(&a), waiting(&[2], "block-action"), "only Cai");
    assert_eq!(refused(&mut a, 1, "block", word("guard")), "not-allowed");
    assert_eq!(refused(&mut a, 2, "block", word("steward")), "bad-answer");
    does(&mut a, 2, "block", word("thief"));
    assert_eq!(waits_for(&a), waiting(&[0, 1, 3], "challenge-claim"));
    let from = keys(&a).len();
    pass(&mut a, &[0, 1, 3]);
    assert_eq!(told(&a, from), ["action-stopped"]);
}

#[test]
fn a_challenged_block_stands_or_falls_on_its_claim() {
    let game = game(&settings());
    // Cai is the guard, and isn't the thief.
    for (claim, end, loser) in [("guard", "action-stopped", 0), ("thief", "action-stood", 2)] {
        let mut a = robbing(&game);
        does(&mut a, 2, "block", word(claim));
        does(&mut a, 0, "challenge", word("yes"));
        assert_eq!(lost(&a), Some(loser), "{claim}");
        assert!(keys(&a).contains(&end.to_owned()), "{claim}");
    }
}

#[test]
fn a_target_who_lets_it_happen_ends_the_turn() {
    let game = game(&settings());
    let mut a = robbing(&game);
    let from = keys(&a).len();
    pass(&mut a, &[2]);
    assert_eq!(told(&a, from), ["action-stood"]);
}

#[test]
fn an_action_without_a_target_can_be_blocked_by_anyone() {
    let game = game(&settings());
    let mut a = started(&game);
    does(&mut a, 0, "choose", word("gather"));
    assert_eq!(waits_for(&a), waiting(&[1, 2, 3], "block-action"));
    seen_only_by(&mut a, 1, |a| pass(a, &[1]));
    does(&mut a, 3, "block", word("steward"));
    pass(&mut a, &[0, 1, 2]);
    assert!(keys(&a).contains(&"action-stopped".to_owned()));
}

// Time, and people who go ---------------------------------------------------------------------

fn timed() -> Json {
    let mut timed = settings();
    timed["seconds"] = json!(30);
    timed
}

#[test]
fn out_of_time_a_turn_passes_and_whoever_hasnt_answered_lets_it_happen() {
    let game = game(&timed());
    let mut a = started(&game);
    let from = keys(&a).len();
    out_of_time(&mut a);
    assert_eq!(told(&a, from), ["turn-passed"]);
    let from = keys(&a).len();
    does(&mut a, 1, "choose", word("rob"));
    does(&mut a, 1, "aim", Value::Seat(SeatId(2)));
    out_of_time(&mut a);
    assert_eq!(waits_for(&a), waiting(&[2], "block-action"));
    does(&mut a, 2, "block", word("guard"));
    out_of_time(&mut a);
    assert_eq!(told(&a, from).last().unwrap(), "action-stopped");
}

#[test]
fn the_narrator_can_go_on_without_an_answer_or_give_one() {
    let game = game(&settings());
    let mut a = started(&game);
    let answer = |seat, answer| {
        let args = [
            (name!("seat"), Value::Seat(SeatId(seat))),
            (name!("answer"), answer),
        ];
        Value::Map(args.into())
    };
    let choose = by(Actor::Facilitator, "choose", answer(0, word("tax")));
    a.submit(choose).unwrap();
    let from = keys(&a).len();
    a.submit(by(Actor::Facilitator, "close", Value::Unit))
        .unwrap();
    assert_eq!(told(&a, from), ["action-stood"]);
}

#[test]
fn nobody_waits_for_someone_who_died_or_left() {
    let game = game(&settings());
    for goes in [dies, leaves] {
        let mut a = started(&game);
        does(&mut a, 0, "choose", word("tax"));
        pass(&mut a, &[1, 2]);
        let from = keys(&a).len();
        goes(&mut a, 3);
        assert_eq!(told(&a, from).last().unwrap(), "action-stood");
    }
}

#[test]
fn what_someone_claimed_goes_with_them() {
    let game = game(&settings());
    for goes in [dies, leaves] {
        let mut a = started(&game);
        goes(&mut a, 0);
        assert!(keys(&a).contains(&"turn-passed".to_owned()));
        let mut a = started(&game);
        does(&mut a, 0, "choose", word("tax"));
        goes(&mut a, 0);
        assert!(keys(&a).contains(&"action-stopped".to_owned()));
        let mut a = robbing(&game);
        does(&mut a, 2, "block", word("guard"));
        goes(&mut a, 2);
        assert!(keys(&a).contains(&"action-stood".to_owned()));
    }
}

// Settings and games without a Narrator -------------------------------------------------------

#[test]
fn settings_with_a_mistake_are_refused_in_words() {
    let wrong = |settings: Json| {
        let module = Bluffs::default();
        module.check_settings(&TURN, &value(&settings)).unwrap_err()
    };
    let one = |action: Json| wrong(json!({ "actions": [action] }));
    assert_eq!(wrong(json!({})), "actions must be set");
    assert_eq!(
        wrong(json!({ "actions": [{ "action": "beg" }, { "action": "beg" }] })),
        "action must be a different name for each action"
    );
    assert_eq!(
        one(json!({ "action": "a", "blocked-by": ["b"], "who-blocks": "target" })),
        "who-blocks needs target to be set too"
    );
    assert_eq!(
        one(json!({ "action": "a", "who-blocks": "anyone" })),
        "who-blocks needs blocked-by to be set too"
    );
    assert_eq!(
        one(json!({ "action": "a", "blocked-by": ["b", "b"] })),
        "blocked-by must be a list of different names"
    );
    assert_eq!(
        wrong(json!({ "proof": "luck", "actions": [{ "action": "a" }] })),
        "proof must be role, or a zone such as { zone: hand }"
    );
}

#[test]
fn a_claim_that_no_role_could_prove_is_wrong() {
    let known = |role: &Name| ROLES.contains(&role.as_str());
    assert_eq!(problems(&plan(&settings()), known), []);
    let typo = |role: &Name| role.as_str() != "guard" && known(role);
    let found = problems(&plan(&settings()), typo);
    let found: Vec<String> = found.iter().map(ToString::to_string).collect();
    assert_eq!(found.len(), 1);
    assert!(found[0].contains("guard is claimed"), "{found:?}");
    let mut cards = settings();
    cards["proof"] = json!({ "zone": "hand" });
    assert_eq!(problems(&plan(&cards), |_| false), []);
}

#[test]
fn it_ends_by_itself_only_with_a_timer() {
    let ends = |settings: Json| match Bluffs::default().unattended(&value(&settings)) {
        Unattended::Ends(events) => events.iter().map(Name::to_string).collect(),
        _ => Vec::new(),
    };
    let waits: [String; 0] = [];
    assert_eq!(ends(settings()), waits);
    assert_eq!(
        ends(timed()),
        ["action-stood", "turn-passed", "action-stopped"]
    );
    let plain = json!({ "seconds": 9, "actions": [{ "action": "beg" }] });
    assert_eq!(ends(plain), ["action-stood", "turn-passed"]);
}

// Whole games ---------------------------------------------------------------------------------

/// What a pack would word.
const PACK_WORDING: &str = "
action-beg = Beg
action-tax = Collect taxes
action-rob = Rob
action-gather = Gather wood
action-shove = Shove
claim-steward = the Steward
claim-thief = the Thief
claim-guard = the Guard
";

/// Plays the game by picking among every answer anyone could give, with a timer now and then.
fn step(a: &mut Authority<'_>, pick: usize) {
    if pick.is_multiple_of(7)
        && let Some(deadline) = a.state().deadlines.keys().next().cloned()
    {
        a.submit(Input::TimerFired { deadline }).unwrap();
        return;
    }
    let mut open: Vec<(Viewer, PromptAnswer)> = check::open_answers(a);
    let ends = |id: &str| id.starts_with("declare-") || id.starts_with("advance");
    open.retain(|(_, answer)| !ends(&answer.prompt.0));
    let (by, answer) = open[pick % open.len()].clone();
    a.answer(by, &answer).unwrap();
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    /// However it's played, every prompt can be answered, everything shown is worded, nobody is
    /// shown what another let pass, and the log replays and runs again the same.
    #[test]
    fn games_hold_together_however_they_are_played(
        seed: u64,
        picks in prop::collection::vec(any::<usize>(), 1..80),
    ) {
        let game = game(&timed());
        let words = check::messages(&[PACK_WORDING, ENGLISH]);
        let mut a = Authority::new(&game, Seed::from_u64(seed), AuthorityEpoch(0), None);
        a.submit(Input::Start).unwrap();
        for pick in picks {
            prop_assert_eq!(check::problems(&a), Vec::<String>::new());
            for viewer in check::viewers(&a) {
                for text in check::texts(&a.view(viewer), &a.story(viewer)) {
                    let gaps = check::unworded(&text, &words);
                    prop_assert!(gaps.is_empty(), "{:?}: {:?}", text, gaps);
                }
            }
            step(&mut a, pick);
        }
        for viewer in viewers() {
            if let Some(passed) = last(&a, viewer, "let-pass") {
                let whose = get(&passed, "seat").and_then(|s| s.as_seat());
                prop_assert_eq!(whose.map(Viewer::Seat), Some(viewer));
            }
        }
        prop_assert_eq!(&replay(a.log()).unwrap(), a.state());
        let report = rerun(&game, a.log(), &Seed::from_u64(seed)).unwrap();
        prop_assert_eq!(report.checked, a.log().effective().len());
    }

    /// A player's true role shows only when their claim is challenged: until then, two games that
    /// differ in nothing else look the same to everyone, hidden deaths included (ADR 0040).
    #[test]
    fn what_is_true_stays_hidden_until_a_challenge(
        seed: u64,
        about in 0..4_u16,
        dead: bool,
        picks in prop::collection::vec(any::<usize>(), 1..40),
    ) {
        let game = game(&timed());
        let [mut one, mut other] = [false, true].map(|differs| {
            let mut a = Authority::new(&game, Seed::from_u64(seed), AuthorityEpoch(0), None);
            a.submit(Input::Start).unwrap();
            let (fact, value) = match (dead, differs) {
                (true, true) => ("alive", Value::Bool(false)),
                (true, false) => ("unrelated", Value::Bool(false)),
                (false, true) => ("role", word("thief")),
                (false, false) => ("role", word("guard")),
            };
            truth(&mut a, about, fact, value);
            a
        });
        for pick in picks {
            step(&mut one, pick);
            step(&mut other, pick);
            if !dead && last(&one, Viewer::Public, "claim-challenged").is_some() {
                break;
            }
            for viewer in viewers() {
                prop_assert_eq!(one.project(viewer), other.project(viewer));
                prop_assert_eq!(one.view(viewer), other.view(viewer));
            }
        }
    }
}
