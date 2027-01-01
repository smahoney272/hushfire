//! Seats that must vote, by their abilities or a fact.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod support;

use std::sync::Arc;

use hushfire_engine::engine::Game;
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::name;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::day::vote::{Ballot, Vote, close, execute, nominate, vote, vote_for};
use serde_json::{Value as Json, json};
use support::{NIGHT, Table, VOTING, game_with, map, n, seat, set_truth, teams, viewer};

/// The test game with these abilities, held by the game itself, and these vote settings.
fn with_abilities(abilities: &[Json], settings: Value) -> Game {
    let ids: Vec<Json> = abilities.iter().map(|a| a["id"].clone()).collect();
    let defs: Vec<Json> = abilities.iter().map(|a| json!({ "ability": a })).collect();
    let rules = json!({
        "roles": { "pack": {}, "village": {} },
        "abilities": defs,
        "game-abilities": ids,
    });
    let rules = Rules::compile(serde_json::from_value(rules).unwrap()).unwrap();
    game_with(Vote::with_rules(Arc::new(rules)), &teams(6), settings)
}

/// From night, on to the next day's voting.
fn next_day(t: &mut Table<'_>) {
    assert_eq!(t.phase(), Some(NIGHT));
    for _ in 0..2 {
        t.ok(Input::Advance {
            by: Actor::Facilitator,
        });
    }
    assert_eq!(t.phase(), Some(VOTING));
}

/// Seat 1 must vote.
fn seat_1_must_vote() -> Vec<Json> {
    vec![json!({
        "id": "seat-1-must-vote",
        "trigger": { "static": {
            "query": "must-vote",
            "filter": { "cmp": [
                { "field": { "of": "arg", "field": "0" } }, "eq", { "lit": { "seat": 1 } },
            ] },
            "value": { "lit": { "bool": true } },
        } },
    })]
}

#[test]
fn a_seat_that_must_vote_casts_only_a_yes_and_only_it_is_told() {
    let settings = map(&[("skip", Value::Bool(true))]);
    let game = with_abilities(&seat_1_must_vote(), settings);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(2), seat(5)));
    for (who, times) in [(viewer(1), 1), (viewer(2), 0), (Viewer::Public, 0)] {
        assert_eq!(t.seen_named(who, "vote-required").len(), times, "{who:?}");
    }
    let ask = |t: &Table<'_>, who| {
        let prompts = t.0.view(viewer(who)).you.unwrap().prompts;
        prompts.into_iter().find(|p| p.label.as_str() == "vote")
    };
    assert_eq!(ask(&t, 1).unwrap().wording.key, "vote-must");
    assert_eq!(ask(&t, 2).unwrap().wording.key, "vote-on-nominee");
    for ballot in [Ballot::No, Ballot::Skip] {
        assert_eq!(t.refused(vote(seat(1), ballot)), "must-vote");
        assert_eq!(t.refused(vote_for(seat(1), ballot)), "must-vote");
    }
    t.ok(vote(seat(2), Ballot::Skip));
    t.ok(vote(seat(1), Ballot::Yes));
    assert_eq!(ask(&t, 1), None);
}

#[test]
fn a_required_yes_is_cast_as_the_vote_closes() {
    let game = with_abilities(&seat_1_must_vote(), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(2), seat(5)));
    t.ok(vote(seat(2), Ballot::No));
    t.ok(close(Actor::Facilitator));
    let closed = t.seen_named(Viewer::Public, "vote-closed");
    let total = |key| closed[0].get(&key).cloned();
    assert_eq!(total(name!("yes")), Some(Value::Int(1)));
    assert_eq!(total(name!("no")), Some(Value::Int(1)));
    let cast = t.seen_named(Viewer::Public, "ballot-cast");
    let theirs = map(&[("seat", Value::Seat(seat(1))), ("vote", n("yes"))]);
    assert_eq!(cast.last(), Some(&theirs));
}

#[test]
fn a_seat_that_must_vote_chooses_someone() {
    let settings = map(&[("kind", n("choose")), ("skip", Value::Bool(true))]);
    let game = with_abilities(&[], settings);
    let mut t = Table::at_voting(&game);
    t.ok(set_truth(1, "must-vote", Value::Bool(true)));
    t.ok(close(Actor::Facilitator));
    next_day(&mut t);
    assert_eq!(t.refused(vote(seat(1), Ballot::Skip)), "must-vote");
    for (who, passes) in [(1, false), (2, true)] {
        let prompts = t.0.view(viewer(who)).you.unwrap().prompts;
        let ask = prompts.iter().find(|p| p.label.as_str() == "vote").unwrap();
        assert_eq!(ask.pass.is_some(), passes, "seat {who}");
    }
    t.ok(vote(seat(1), Ballot::For(seat(2))));
}

#[test]
fn nobody_must_spend_a_dead_vote_twice() {
    let settings = map(&[("dead-votes", n("once")), ("ballots", n("secret"))]);
    let game = with_abilities(&[], settings);
    let mut t = Table::at_voting(&game);
    t.ok(set_truth(5, "must-vote", Value::Bool(true)));
    t.ok(execute(seat(5)));
    next_day(&mut t);
    let told = |t: &Table<'_>| t.seen_named(viewer(5), "vote-required").len();
    t.ok(nominate(seat(1), seat(2)));
    assert_eq!(told(&t), 1);
    assert_eq!(t.refused(vote(seat(5), Ballot::No)), "must-vote");
    t.ok(close(Actor::Facilitator));
    let closed = t.seen_named(Viewer::Public, "vote-closed");
    assert_eq!(closed[0].get(&name!("yes")), Some(&Value::Int(1)));

    t.ok(nominate(seat(2), seat(3)));
    assert_eq!(told(&t), 1, "it has none left to spend");
    t.ok(vote(seat(5), Ballot::No));
}
