//! A second round of nominations after the day's execution (NL3, _Long Night_'s Hangman's mate):
//! abilities may let a seat nominate again once the day's first execution is done, and the day's
//! voting goes on for it alone.
//!
//! Here, as in _Long Night_, the day waits for the end of the day's voting, not its first
//! execution.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod support;

use std::sync::Arc;

use hushfire_engine::engine::Game;
use hushfire_engine::input::Actor;
use hushfire_engine::language::rules::Rules;
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, PhasePlan, Transition, Trigger};
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::day::vote::{
    Ballot, EXECUTED, VOTE, VOTING_ENDED, Vote, nominate, resolve, vote,
};
use serde_json::{Value as Json, json};
use support::{DUSK, NIGHT, Table, VOTING, game_with_plan, map, n, seat, teams, viewer};

fn seat_lit(n: u16) -> Json {
    json!({ "lit": { "seat": n } })
}

/// Seat 0 may nominate once more after the day's execution.
fn once_more() -> Json {
    json!({
        "id": "once-more",
        "trigger": { "static": {
            "query": "nominations-after-execution",
            "filter": { "cmp": [{ "field": { "of": "arg", "field": "0" } }, "eq", seat_lit(0)] },
            "value": { "int": 1 },
        } },
    })
}

/// Howls when the day's voting ends, which only the truth sees.
fn ended() -> Json {
    json!({
        "id": "on-voting-ended",
        "trigger": { "event": { "event": "voting-ended" } },
        "body": [{ "emit": { "event": "howl" } }],
    })
}

/// The test game with these abilities and vote settings. Its voting phase ends when the day's
/// voting does, or by the Narrator.
fn game(abilities: &[Json], settings: Value) -> Game {
    let ids: Vec<Json> = abilities.iter().map(|a| a["id"].clone()).collect();
    let defs: Vec<Json> = abilities.iter().map(|a| json!({ "ability": a })).collect();
    let rules = json!({
        "roles": { "pack": {}, "village": {} },
        "abilities": defs,
        "game-abilities": ids,
        "decls": { "events": { "howl": "public" } },
    });
    let rules = Rules::compile(serde_json::from_value(rules).unwrap()).unwrap();
    game_with_plan(
        Vote::with_rules(Arc::new(rules)),
        &teams(6),
        settings,
        |plan| {
            let voting = plan.phases.iter_mut().find(|p| p.id == VOTING).unwrap();
            voting.exits = vec![
                Exit {
                    when: Trigger::Event {
                        module: VOTE,
                        name: VOTING_ENDED,
                    },
                    to: Transition::To(DUSK),
                },
                Exit {
                    when: Trigger::Advance,
                    to: Transition::To(DUSK),
                },
            ];
        },
    )
}

fn howls(t: &Table<'_>) -> usize {
    t.seen_named(Viewer::Public, "howl").len()
}

/// Everyone living votes: these seats yes, the rest no.
fn votes_yes(t: &mut Table<'_>, yes: &[u16]) {
    let living: Vec<u16> = (0..6).filter(|s| t.alive(*s)).collect();
    for voter in living {
        let ballot = if yes.contains(&voter) {
            Ballot::Yes
        } else {
            Ballot::No
        };
        t.ok(vote(seat(voter), ballot));
    }
}

fn resumed(t: &Table<'_>, v: Viewer) -> Vec<Value> {
    t.seen_named(v, "voting-resumed")
}

#[test]
fn after_the_days_execution_a_seat_abilities_let_nominate_again_does() {
    let game = game(&[once_more(), ended()], Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(5)));
    votes_yes(&mut t, &[0, 1, 2, 3]);
    assert!(!t.alive(5));
    // The day's voting goes on, for seat 0 alone, and everyone is told so.
    assert_eq!(t.phase(), Some(VOTING));
    assert_eq!(howls(&t), 0, "the day's voting hasn't ended");
    let only_0 = map(&[("seats", Value::List(vec![Value::Seat(seat(0))]))]);
    for v in [Viewer::Public, viewer(0), viewer(2)] {
        assert_eq!(resumed(&t, v), std::slice::from_ref(&only_0), "{v:?}");
    }
    assert_eq!(t.refused(nominate(seat(2), seat(3))), "voting-over");
    t.ok(nominate(seat(0), seat(3)));
    votes_yes(&mut t, &[0, 1, 2, 4]);
    // A second execution ends the day's voting, once, though seat 0's ability still answers.
    assert!(!t.alive(3));
    assert_eq!(t.seen_named(Viewer::Public, EXECUTED.as_str()).len(), 2);
    assert_eq!(howls(&t), 1);
    assert_eq!(t.phase(), Some(NIGHT));
}

#[test]
fn the_days_voting_ends_when_the_second_nomination_fails() {
    let game = game(&[once_more(), ended()], Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(5)));
    votes_yes(&mut t, &[0, 1, 2, 3]);
    t.ok(nominate(seat(0), seat(3)));
    votes_yes(&mut t, &[0]);
    assert!(t.alive(3));
    assert_eq!(howls(&t), 1);
    assert_eq!(t.phase(), Some(NIGHT));
    // There was an execution today, so nobody is told there wasn't.
    assert_eq!(t.seen_named(Viewer::Public, "no-execution"), []);
}

#[test]
fn the_narrator_can_end_the_days_voting_instead() {
    let game = game(&[once_more(), ended()], Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(5)));
    votes_yes(&mut t, &[0, 1, 2, 3]);
    t.ok(resolve(Actor::Facilitator));
    assert_eq!(howls(&t), 1);
    assert_eq!(t.phase(), Some(NIGHT));
    assert_eq!(t.seen_named(Viewer::Public, "no-execution"), []);
}

#[test]
fn without_such_abilities_the_days_voting_ends_at_its_execution() {
    let game = game(&[ended()], Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(5)));
    votes_yes(&mut t, &[0, 1, 2, 3]);
    assert_eq!(howls(&t), 1);
    assert_eq!(t.phase(), Some(NIGHT));
    assert_eq!(resumed(&t, Viewer::Public), []);
}

#[test]
fn resolved_at_the_end_of_the_day_the_second_round_is_counted_afresh() {
    let settings = map(&[("resolve", n("end-of-day"))]);
    let game = game(&[once_more(), ended()], settings);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(5)));
    votes_yes(&mut t, &[0, 1, 2, 3, 4]);
    t.ok(resolve(Actor::Facilitator));
    assert!(!t.alive(5));
    assert_eq!(t.phase(), Some(VOTING));
    // Fewer votes than the first round's leader had still lead the second round, and once seat
    // 0's nomination is spent the round is resolved without waiting for the Narrator.
    t.ok(nominate(seat(0), seat(3)));
    votes_yes(&mut t, &[0, 1, 2]);
    assert!(!t.alive(3));
    assert_eq!(howls(&t), 1);
    assert_eq!(t.phase(), Some(NIGHT));
}

#[test]
fn only_the_seat_that_may_nominate_again_is_offered_it_and_told_how_often() {
    let game = game(&[once_more()], Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(5)));
    votes_yes(&mut t, &[0, 1, 2, 3]);
    let offers = |t: &Table<'_>, s: u16| {
        let prompts = t.0.view(viewer(s)).you.unwrap().prompts;
        prompts.iter().any(|p| p.label.as_str() == "nominate")
    };
    assert!(offers(&t, 0));
    for other in [1, 2, 4] {
        assert!(!offers(&t, other), "seat {other} is offered a nomination");
    }
    // Seat 0 learns how many nominations it has today; nobody else does.
    let allowed = |t: &Table<'_>, v| t.seen_named(v, "nominations-allowed");
    assert_eq!(
        allowed(&t, viewer(0)).last(),
        Some(&map(&[
            ("seat", Value::Seat(seat(0))),
            ("nominations", Value::Int(1))
        ]))
    );
    for v in [Viewer::Public, viewer(1), viewer(2)] {
        assert_eq!(allowed(&t, v), [], "{v:?}");
    }
    // The Narrator nominates for seat 0.
    let narrator = t.0.view(Viewer::Truth).narrator.unwrap();
    assert!(
        narrator
            .prompts
            .iter()
            .any(|p| p.label.as_str() == "nominate")
    );
}

#[test]
fn with_private_nominations_a_later_one_is_voted_on_at_once_without_a_name() {
    let private = map(&[("nominations", n("private"))]);
    let game = game(&[once_more()], private);
    let mut t = Table::at_voting(&game);
    let nominees = |t: &Table<'_>| -> Vec<Value> {
        let opened = t.seen_named(Viewer::Public, "vote-opened");
        assert!(opened.iter().all(|v| v.get(&name!("by")).is_none()));
        let nominee = |v: &Value| v.get(&name!("nominee")).cloned().unwrap();
        opened.iter().map(nominee).collect()
    };
    t.ok(nominate(seat(1), seat(4)));
    t.ok(nominate(seat(3), seat(2)));
    t.ok(resolve(Actor::Facilitator));
    for s in 0..6 {
        t.ok(vote(seat(s), Ballot::Yes));
    }
    assert!(!t.alive(2));
    let two = Value::Seat(seat(2));
    assert_eq!(nominees(&t), vec![two.clone()], "the rest are forgotten");

    t.ok(nominate(seat(0), seat(4)));
    assert_eq!(nominees(&t), [two, Value::Seat(seat(4))]);
    assert_eq!(t.seen_named(viewer(0), "nomination-sent").len(), 1);
}

#[test]
fn a_host_has_nothing_to_do_once_the_voting_is_over() {
    // A phase that waits for something else after its voting.
    let stays = |plan: &mut PhasePlan| {
        let voting = plan.phases.iter_mut().find(|p| p.id == VOTING).unwrap();
        voting.exits.retain(|exit| exit.when == Trigger::Advance);
    };
    let game = game_with_plan(Vote::default(), &teams(6), Value::Unit, stays).with_host();
    let mut t = Table::at_voting(&game);
    let prompts = |t: &Table<'_>| t.0.view(Viewer::Public).host.unwrap().prompts.len();
    assert_eq!(prompts(&t), 1);
    t.ok(resolve(Actor::Facilitator));
    assert_eq!(t.phase(), Some(VOTING));
    assert_eq!(prompts(&t), 0);
}
