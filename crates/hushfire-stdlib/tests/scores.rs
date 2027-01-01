//! Scores: who gets points for what, when a match ends, and what the next round starts with.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

use hushfire_engine::engine::{Authority, Game, replay, rerun};
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{AuthorityEpoch, Fact, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Edit, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::Module;
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::projection::Projection;
use hushfire_engine::rng::Seed;
use hushfire_engine::screen::check;
use hushfire_engine::state::PhaseStatus;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::ENGLISH;
use hushfire_stdlib::day::ALIVE;
use hushfire_stdlib::day::end_check::{END_CHECK, EndCheck, TEAM_WON};
use hushfire_stdlib::scores::{self, MATCH_WON, NEXT_ROUND, SCORES, Scores};
use hushfire_stdlib::setup::{SETUP, TEAM};
use proptest::prelude::*;
use serde_json::{Value as Json, json};

const PLAY: PhaseId = PhaseId(name!("play"));
const COUNT: PhaseId = PhaseId(name!("count"));
const TEAMS: &str =
    "team-wardens = Wardens\nteam-smugglers = Smugglers\nphase-play = Play\nphase-count = Count\n";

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

/// Rounds the Narrator ends by saying who won, each followed by the scores.
fn plan(settings: &Json) -> PhasePlan {
    let used = |module, settings| ModuleUse { module, settings };
    let on = |module, name, to| Exit {
        when: Trigger::Event { module, name },
        to,
    };
    PhasePlan {
        start: PLAY,
        phases: vec![
            Phase {
                id: PLAY,
                modules: vec![used(END_CHECK, Value::Unit)],
                exits: vec![on(END_CHECK, TEAM_WON, Transition::To(COUNT))],
            },
            Phase {
                id: COUNT,
                modules: vec![used(SCORES, value(settings))],
                exits: vec![
                    on(SCORES, MATCH_WON, Transition::End),
                    on(SCORES, NEXT_ROUND, Transition::To(PLAY)),
                ],
            },
        ],
    }
}

fn modules() -> Vec<Box<dyn Module>> {
    vec![Box::new(EndCheck::default()), Box::new(Scores::default())]
}

fn game(settings: &Json) -> Game {
    let modules = modules();
    let plan = plan(settings);
    let all: Vec<&dyn Module> = modules.iter().map(AsRef::as_ref).collect();
    plan.check_settings(&all).unwrap();
    Game::new(plan, modules, 4).unwrap()
}

/// Seats 0 and 1 are wardens, and 2 and 3 are smugglers.
fn started(game: &Game) -> Authority<'_> {
    let mut a = Authority::new(game, Seed::from_u64(1), AuthorityEpoch(0), None);
    a.submit(Input::Start).unwrap();
    for seat in 0..4 {
        let team = if seat < 2 { "wardens" } else { "smugglers" };
        set(&mut a, seat, TEAM, word(team));
    }
    a
}

fn set(a: &mut Authority<'_>, seat: u16, fact: Fact, value: Value) {
    let edit = Edit::Truth {
        subject: Subject::Seat(SeatId(seat)),
        fact,
        value,
    };
    a.submit(Input::Edit {
        by: Actor::Facilitator,
        edit,
        reason: None,
    })
    .unwrap();
}

fn dies(a: &mut Authority<'_>, seat: u16) {
    set(a, seat, ALIVE, Value::Bool(false));
    let edit = Edit::Announce {
        about: Subject::Seat(SeatId(seat)),
        fact: ALIVE,
        value: Value::Bool(false),
    };
    a.submit(Input::Edit {
        by: Actor::Facilitator,
        edit,
        reason: None,
    })
    .unwrap();
}

fn wins(a: &mut Authority<'_>, team: &str) {
    a.submit(Input::Command(Command {
        actor: Actor::Facilitator,
        module: END_CHECK,
        action: name!("declare"),
        args: word(team),
    }))
    .unwrap();
}

/// The last data of one of the module's events, as everyone sees it.
fn last(a: &Authority<'_>, event: &Name) -> Option<Value> {
    let Projection::Public(public) = a.project(Viewer::Public) else {
        panic!("not the public view");
    };
    let mut events = public.events.iter().rev();
    events.find_map(|e| match e {
        PlayerEvent::Module { module, name, data } if *module == SCORES && *name == *event => {
            Some(data.clone())
        }
        _ => None,
    })
}

fn totals(a: &Authority<'_>) -> Vec<i64> {
    let data = last(a, &name!("round-scored")).unwrap();
    let totals = data.get(&name!("totals")).unwrap().as_list().unwrap();
    totals.iter().map(|n| n.as_int().unwrap()).collect()
}

fn winners() -> Json {
    json!([{ "to": "winners", "gives": 2 }])
}

#[test]
fn the_first_to_the_target_wins_the_match() {
    let game = game(&json!({ "points": winners(), "target": 4 }));
    let mut a = started(&game);
    wins(&mut a, "wardens");
    assert_eq!(totals(&a), [2, 2, 0, 0]);
    wins(&mut a, "smugglers");
    assert_eq!(totals(&a), [2, 2, 2, 2]);
    assert_eq!(last(&a, &NEXT_ROUND), Some(value(&json!({ "round": 3 }))));
    assert_eq!(last(&a, &MATCH_WON), None);
    wins(&mut a, "smugglers");
    let won = last(&a, &MATCH_WON).unwrap();
    let seats = Value::List(vec![Value::Seat(SeatId(2)), Value::Seat(SeatId(3))]);
    assert_eq!(won.get(&name!("seats")), Some(&seats));
    assert_eq!(won.get(&name!("total")), Some(&Value::Int(4)));
    assert_eq!(a.state().phase, PhaseStatus::Ended);
}

#[test]
fn after_the_last_round_a_tie_is_shared() {
    let game = game(&json!({ "points": winners(), "rounds": 2 }));
    let mut a = started(&game);
    wins(&mut a, "wardens");
    wins(&mut a, "smugglers");
    let won = last(&a, &MATCH_WON).unwrap();
    assert_eq!(
        won.get(&name!("seats")).unwrap().as_list().unwrap().len(),
        4
    );
    assert_eq!(a.state().phase, PhaseStatus::Ended);
}

#[test]
fn points_can_go_to_teams_and_survivors_and_be_taken_away() {
    let won =
        json!([{ "module": "end-check", "event": "team-won", "where": { "team": "wardens" } }]);
    let any = json!([{ "module": "end-check", "event": "team-won" }]);
    let game = game(&json!({
        "points": [
            { "to": "living", "gives": 1, "on": any },
            { "to": { "team": "smugglers" }, "takes": 3, "on": won },
        ],
        "rounds": 9,
    }));
    let mut a = started(&game);
    dies(&mut a, 0);
    wins(&mut a, "wardens");
    assert_eq!(totals(&a), [0, 1, -2, -2]);
    // Points are only for what happened this round, and everyone is back.
    wins(&mut a, "smugglers");
    assert_eq!(totals(&a), [1, 2, -1, -1]);
}

#[test]
fn the_next_round_brings_everyone_back_and_clears_the_last_winner() {
    let game = game(&json!({ "points": winners(), "rounds": 2 }));
    let mut a = started(&game);
    dies(&mut a, 3);
    let table = |a: &Authority<'_>| a.view(Viewer::Public).table;
    assert!(!table(&a).seats[3].alive);
    wins(&mut a, "wardens");
    assert!(table(&a).seats.iter().all(|seat| seat.alive));
    assert_eq!(table(&a).winner, None);
    // The last round leaves the table as it ended.
    dies(&mut a, 3);
    wins(&mut a, "wardens");
    assert!(!table(&a).seats[3].alive);
}

#[test]
fn settings_that_cant_work_are_refused() {
    let any = json!([{ "module": "end-check", "event": "team-won" }]);
    let refused = [
        json!({ "points": winners() }),
        json!({ "target": 3 }),
        json!({ "points": [], "target": 3 }),
        json!({ "points": winners(), "target": 0 }),
        json!({ "points": [{ "to": "winners" }], "target": 3 }),
        json!({ "points": [{ "to": "winners", "gives": 1, "takes": 1 }], "target": 3 }),
        json!({ "points": [{ "to": "winners", "gives": 1, "on": any }], "target": 3 }),
        json!({ "points": [{ "to": "everyone", "gives": 1 }], "target": 3 }),
        json!({ "points": [{ "to": "nobody", "gives": 1, "on": any }], "target": 3 }),
        json!({ "points": [{ "to": {}, "gives": 1, "on": any }], "target": 3 }),
    ];
    for settings in refused {
        let phase = &COUNT;
        let checked = Scores::default().check_settings(phase, &value(&settings));
        assert!(checked.is_err(), "{settings}");
    }
}

#[test]
fn a_plan_that_keeps_scores_wrongly_is_refused() {
    let modules = modules();
    let all: Vec<&dyn Module> = modules.iter().map(AsRef::as_ref).collect();
    let found = |plan: &PhasePlan| -> Vec<String> {
        let is_team = |team: &Name| *team == name!("wardens");
        let found = scores::problems(plan, &all, is_team);
        found.iter().map(ToString::to_string).collect()
    };
    let good = json!({ "points": winners(), "target": 3 });
    assert_eq!(found(&plan(&good)), Vec::<String>::new());
    let typo = json!([{ "module": "end-check", "event": "team-one" }]);
    let bad = json!({
        "points": [{ "to": { "team": "warden" }, "gives": 1, "on": typo }],
        "target": 3,
    });
    let bad = found(&plan(&bad));
    assert_eq!(bad.len(), 2, "{bad:?}");
    let mut again = plan(&good);
    again.phases[0].modules[0].module = SETUP;
    let again = found(&again);
    assert!(again[0].contains("roles are dealt once"), "{again:?}");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// However rounds go, the totals add up, everyone sees the same, and a replay agrees.
    #[test]
    fn totals_add_up_and_replays_agree(rounds in prop::collection::vec(any::<bool>(), 1..8)) {
        let game = game(&json!({ "points": winners(), "target": 6 }));
        let words = check::messages(&[ENGLISH, TEAMS]);
        let mut a = started(&game);
        let mut won = [0_i64, 0];
        for wardens in rounds {
            wins(&mut a, if wardens { "wardens" } else { "smugglers" });
            won[usize::from(!wardens)] += 2;
            prop_assert_eq!(totals(&a), [won[0], won[0], won[1], won[1]]);
            for seat in 0..4 {
                let seen = a.view(Viewer::Seat(SeatId(seat))).table;
                prop_assert_eq!(seen, a.view(Viewer::Public).table);
            }
            let over = won.iter().any(|n| *n >= 6);
            prop_assert_eq!(a.state().phase == PhaseStatus::Ended, over);
            if over {
                break;
            }
        }
        prop_assert_eq!(&replay(a.log()).unwrap(), a.state());
        for viewer in check::viewers(&a) {
            for text in check::texts(&a.view(viewer), &a.story(viewer)) {
                let gaps = check::unworded(&text, &words);
                prop_assert!(gaps.is_empty(), "{:?}: {:?}", text, gaps);
            }
        }
        let report = rerun(&game, a.log(), &Seed::from_u64(1)).unwrap();
        prop_assert_eq!(report.checked, a.log().effective().len());
    }
}
