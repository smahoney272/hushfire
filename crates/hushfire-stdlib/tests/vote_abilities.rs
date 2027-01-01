//! Abilities that see and change the day's voting: they hear the start of voting, each
//! nomination and ballot, each vote's result and the end of the day's voting; they can execute at
//! once, say how much a ballot counts, change a vote's result and grant extra nominations.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod support;

use std::sync::Arc;

use hushfire_engine::engine::Game;
use hushfire_engine::event::Event;
use hushfire_engine::id::SeatId;
use hushfire_engine::input::Actor;
use hushfire_engine::language::events::DEATH_TOLD;
use hushfire_engine::language::rules::Rules;
use hushfire_engine::name;
use hushfire_engine::screen::prompt::PromptKind;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Viewer, Visibility};
use hushfire_stdlib::day::vote::{
    BALLOT, BALLOT_RECORDED, Ballot, NOMINATION, VOTING_ENDED, VOTING_STARTED, Vote, call_exile,
    close, nominate, resolve, support as back, vote,
};
use serde_json::{Value as Json, json};
use support::{DUSK, NIGHT, Table, VOTING, game_with, map, n, seat, teams, traveller, viewer};

/// The test game with these abilities, held by the game itself, these declarations and these
/// vote settings.
fn with_abilities(abilities: &[Json], decls: &Json, settings: Value) -> Game {
    let ids: Vec<Json> = abilities.iter().map(|a| a["id"].clone()).collect();
    let defs: Vec<Json> = abilities.iter().map(|a| json!({ "ability": a })).collect();
    let mut all = json!({ "events": { "howl": "public" } });
    all.as_object_mut()
        .unwrap()
        .extend(decls.as_object().unwrap().clone());
    let rules = json!({
        "roles": { "pack": {}, "village": {} },
        "abilities": defs,
        "game-abilities": ids,
        "decls": all,
    });
    let rules = Rules::compile(serde_json::from_value(rules).unwrap()).unwrap();
    game_with(Vote::with_rules(Arc::new(rules)), &teams(6), settings)
}

fn field(name: &str) -> Json {
    json!({ "field": { "of": "event", "field": name } })
}

fn seat_lit(n: u16) -> Json {
    json!({ "lit": { "seat": n } })
}

fn howl() -> Json {
    json!({ "emit": { "event": "howl" } })
}

fn howls(t: &Table<'_>) -> usize {
    t.seen_named(Viewer::Public, "howl").len()
}

/// An ability, held by the game, that howls on every event of this name that passes `filter`.
fn on(event: &str, filter: &Json) -> Json {
    json!({
        "id": format!("on-{event}"),
        "trigger": { "event": { "event": event, "filter": filter } },
        "body": [howl()],
    })
}

/// Everyone votes: these seats yes, the rest no.
fn votes_yes(t: &mut Table<'_>, yes: &[u16]) {
    for voter in 0..6 {
        let ballot = if yes.contains(&voter) {
            Ballot::Yes
        } else {
            Ballot::No
        };
        t.ok(vote(seat(voter), ballot));
    }
}

// Hearing the day's voting ----------------------------------------------------------------------

#[test]
fn an_ability_hears_each_nomination_with_who_made_it() {
    let filter = json!({ "cmp": [field("nominee"), "eq", seat_lit(3)] });
    let game = with_abilities(&[on("nomination", &filter)], &json!({}), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(2)));
    assert_eq!(howls(&t), 0);
    t.ok(close(Actor::Facilitator));
    t.ok(nominate(seat(4), seat(3)));
    assert_eq!(howls(&t), 1);
    assert_eq!(t.seen_named(Viewer::Public, "vote-opened").len(), 2);
}

#[test]
fn an_ability_hears_who_made_a_nomination() {
    let filter = json!({ "cmp": [field("by"), "eq", seat_lit(4)] });
    let game = with_abilities(&[on("nomination", &filter)], &json!({}), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(2)));
    t.ok(close(Actor::Facilitator));
    assert_eq!(howls(&t), 0);
    t.ok(nominate(seat(4), seat(3)));
    assert_eq!(howls(&t), 1);
}

#[test]
fn an_ability_hears_each_ballot_even_when_ballots_are_secret() {
    let filter = json!({ "cmp": [field("vote"), "eq", { "name": "yes" }] });
    let settings = map(&[("ballots", n("secret"))]);
    let game = with_abilities(&[on("ballot", &filter)], &json!({}), settings);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(2)));
    votes_yes(&mut t, &[1, 3]);
    assert_eq!(howls(&t), 2);
}

#[test]
fn an_ability_hears_each_votes_result() {
    let filter = json!({ "cmp": [field("passed"), "eq", { "lit": { "bool": false } }] });
    let game = with_abilities(&[on("vote-closed", &filter)], &json!({}), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(2)));
    votes_yes(&mut t, &[1]);
    assert_eq!(howls(&t), 1);
}

#[test]
fn an_ability_hears_the_start_of_the_days_voting() {
    let game = with_abilities(
        &[on("voting-started", &json!("true"))],
        &json!({}),
        Value::Unit,
    );
    let t = Table::at_voting(&game);
    assert_eq!(howls(&t), 1);
}

#[test]
fn an_ability_hears_when_the_days_voting_ends_and_whether_anyone_was_executed() {
    let filter = json!({ "cmp": [field("executed"), "eq", { "lit": { "bool": false } }] });
    let settings = map(&[("resolve", n("end-of-day"))]);
    let game = with_abilities(&[on("voting-ended", &filter)], &json!({}), settings);
    let mut t = Table::at_voting(&game);
    t.ok(resolve(Actor::Facilitator));
    assert_eq!(howls(&t), 1);
}

#[test]
fn the_end_of_the_days_voting_says_who_was_executed() {
    let filter = json!({ "cmp": [field("seat"), "eq", seat_lit(2)] });
    let game = with_abilities(&[on("voting-ended", &filter)], &json!({}), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(2)));
    votes_yes(&mut t, &[1, 2, 3, 4]);
    assert!(!t.alive(2));
    assert_eq!(howls(&t), 1);
}

#[test]
fn an_ability_hears_who_a_vote_that_announces_chose_and_that_nobody_was_executed() {
    let chosen = json!({ "cmp": [field("seat"), "eq", seat_lit(2)] });
    let no_execution = json!({ "and": [
        { "cmp": [field("seat"), "eq", seat_lit(2)] },
        { "cmp": [field("executed"), "eq", { "lit": { "bool": false } }] },
    ] });
    let settings = map(&[("outcome", n("announce"))]);
    let heard = [on("chosen", &chosen), on("voting-ended", &no_execution)];
    let game = with_abilities(&heard, &json!({}), settings);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(2)));
    votes_yes(&mut t, &[1, 2, 3, 4]);
    assert!(t.alive(2));
    assert_eq!(howls(&t), 2);
}

#[test]
fn abilities_can_count_the_days_failed_nominations() {
    // On the second failed vote of the day, a howl.
    let failed = json!({ "log": {
        "event": "vote-closed",
        "window": "phase",
        "filter": { "cmp": [{ "field": { "of": "it", "field": "passed" } }, "eq", { "lit": { "bool": false } }] },
    } });
    let second =
        json!({ "cmp": [{ "agg": { "agg": "count", "set": failed } }, "eq", { "int": 2 }] });
    let game = with_abilities(&[on("vote-closed", &second)], &json!({}), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(2)));
    votes_yes(&mut t, &[]);
    assert_eq!(howls(&t), 0);
    t.ok(nominate(seat(2), seat(3)));
    votes_yes(&mut t, &[]);
    assert_eq!(howls(&t), 1);
}

/// What abilities hear of nominations, ballots and the start and end of voting is for the truth:
/// the table learns of them only through the vote's public events.
#[test]
fn what_abilities_hear_is_kept_from_the_table() {
    let settings = map(&[("ballots", n("secret"))]);
    let game = with_abilities(&[], &json!({}), settings);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(2)));
    votes_yes(&mut t, &[1, 2, 3, 4]);
    for heard in [VOTING_STARTED, NOMINATION, BALLOT, VOTING_ENDED] {
        let logged = t.logged(&heard);
        assert!(!logged.is_empty(), "{heard} wasn't raised");
        for event in logged {
            let Event::Module { visibility, .. } = event else {
                unreachable!()
            };
            assert_eq!(visibility, Visibility::TruthOnly, "{heard}");
        }
        for v in [Viewer::Public, viewer(1), viewer(2)] {
            assert_eq!(t.seen_named(v, heard.as_str()), [], "{v:?} saw {heard}");
        }
    }
}

// Executing at once -----------------------------------------------------------------------------

/// The game ability "whoever nominates seat 3 is executed at once".
fn trap() -> Json {
    json!({
        "id": "trap",
        "trigger": { "event": { "event": "nomination", "filter": { "cmp": [
            field("nominee"), "eq", seat_lit(3),
        ] } } },
        "body": [{ "kill": { "target": field("by"), "cause": "execution" } }],
    })
}

#[test]
fn an_ability_can_execute_at_a_nomination_and_end_the_days_voting() {
    let game = with_abilities(&[trap()], &json!({}), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(4), seat(3)));
    assert!(!t.alive(4));
    assert!(t.alive(3));
    let executed = t.seen_named(Viewer::Public, "executed");
    assert_eq!(executed, [map(&[("seat", Value::Seat(seat(4)))])]);
    assert_eq!(t.seen_named(Viewer::Public, "vote-opened"), []);
    assert_eq!(t.phase(), Some(NIGHT), "the day's voting is over");
}

#[test]
fn an_execution_at_a_nomination_is_the_one_the_end_of_voting_reports() {
    let filter = json!({ "cmp": [field("seat"), "eq", seat_lit(4)] });
    let game = with_abilities(
        &[trap(), on("voting-ended", &filter)],
        &json!({}),
        Value::Unit,
    );
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(4), seat(3)));
    assert_eq!(howls(&t), 1);
}

#[test]
fn an_execution_at_once_can_still_be_stopped() {
    let pardon = json!({
        "id": "pardon",
        "trigger": { "intercept": { "event": "death", "filter": { "cmp": [
            { "field": { "of": "event", "field": "victim" } }, "eq", seat_lit(4),
        ] } } },
        "body": ["cancel"],
    });
    let game = with_abilities(&[trap(), pardon], &json!({}), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(4), seat(3)));
    assert!(t.alive(4));
    // Stopped before it happened, it isn't an execution: the vote goes ahead.
    assert_eq!(t.seen_named(Viewer::Public, "executed"), []);
    assert_eq!(t.seen_named(Viewer::Public, "vote-opened").len(), 1);
}

#[test]
fn a_death_of_another_kind_at_a_nomination_leaves_the_vote_to_go_ahead() {
    let sting = json!({
        "id": "sting",
        "trigger": { "event": { "event": "nomination" } },
        "body": [{ "kill": { "target": field("by"), "cause": "sting" } }],
    });
    let game = with_abilities(&[sting], &json!({}), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(4), seat(2)));
    assert!(!t.alive(4));
    // Everyone is told of the death at once.
    assert!(
        t.0.state()
            .knowledge
            .public
            .iter()
            .any(|known| known.about == hushfire_engine::layers::Subject::Seat(seat(4)))
    );
    assert_eq!(t.seen_named(Viewer::Public, "executed"), []);
    let opened = t.seen_named(Viewer::Public, "vote-opened");
    assert_eq!(opened.len(), 1);
    let voters = opened[0].get(&name!("voters")).unwrap().as_list().unwrap();
    assert!(
        !voters.contains(&Value::Seat(seat(4))),
        "the dead don't vote"
    );
    assert_ne!(t.phase(), Some(DUSK));
}

#[test]
fn a_nominee_killed_at_their_nomination_faces_no_vote() {
    let strike = json!({
        "id": "strike",
        "trigger": { "event": { "event": "nomination" } },
        "body": [{ "kill": { "target": field("nominee"), "cause": "strike" } }],
    });
    let game = with_abilities(&[strike], &json!({}), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(4), seat(2)));
    assert!(!t.alive(2));
    assert_eq!(t.seen_named(Viewer::Public, "vote-opened"), []);
    assert_eq!(t.phase(), Some(VOTING), "the day goes on");
    t.ok(nominate(seat(1), seat(3)));
}

#[test]
fn an_ability_can_execute_in_the_middle_of_a_vote() {
    // Whoever votes yes on seat 5 is executed at once, which ends the vote and the day's voting.
    let ability = json!({
        "id": "snare",
        "trigger": { "event": { "event": "ballot", "filter": { "and": [
            { "cmp": [field("vote"), "eq", { "name": "yes" }] },
            { "cmp": [{ "attr": { "of": seat_lit(5), "facet": "vote-times-nominated" } }, "gt", { "int": 0 }] },
        ] } } },
        "body": [{ "kill": { "target": field("seat"), "cause": "execution" } }],
    });
    let game = with_abilities(&[ability], &json!({}), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(5)));
    t.ok(vote(seat(0), Ballot::No));
    t.ok(vote(seat(2), Ballot::Yes));
    assert!(!t.alive(2));
    assert_eq!(t.seen_named(Viewer::Public, "vote-closed"), []);
    let executed = t.seen_named(Viewer::Public, "executed");
    assert_eq!(executed, [map(&[("seat", Value::Seat(seat(2)))])]);
    assert_eq!(t.phase(), Some(NIGHT));
}

// Changing votes --------------------------------------------------------------------------------

#[test]
fn a_ballot_counts_for_what_abilities_say() {
    // Seat 2's ballot counts only if seat 3 voted yes.
    let follower = json!({
        "id": "follower",
        "trigger": { "static": {
            "query": "vote-weight",
            "filter": { "and": [
                { "cmp": [{ "field": { "of": "arg", "field": "0" } }, "eq", seat_lit(2)] },
                { "cmp": [
                    { "attr": { "of": seat_lit(3), "facet": "vote-ballot" } }, "ne", { "name": "yes" },
                ] },
            ] },
            "value": { "int": 0 },
        } },
    });
    let game = with_abilities(&[follower], &json!({}), map(&[("needed", n("plurality"))]));
    for (patron, passed) in [(Ballot::Yes, true), (Ballot::No, false)] {
        let mut t = Table::at_voting(&game);
        t.ok(nominate(seat(1), seat(5)));
        t.ok(vote(seat(2), Ballot::Yes));
        t.ok(vote(seat(3), patron));
        for voter in [0, 1, 4, 5] {
            t.ok(vote(seat(voter), Ballot::No));
        }
        let closed = t.seen_named(Viewer::Public, "vote-closed");
        let yes = closed[0].get(&name!("yes")).cloned();
        let expected = if passed { 2 } else { 0 };
        assert_eq!(yes, Some(Value::Int(expected)), "{patron:?}");
    }
}

#[test]
fn a_ballot_can_count_three_times_or_against() {
    let weight = |seat: u16, value: i64| {
        json!({
            "id": format!("weight-{seat}"),
            "trigger": { "static": {
                "query": "vote-weight",
                "filter": { "cmp": [{ "field": { "of": "arg", "field": "0" } }, "eq", seat_lit(seat)] },
                "value": { "int": value },
            } },
        })
    };
    let game = with_abilities(
        &[weight(1, 3), weight(2, -1)],
        &json!({}),
        map(&[("needed", n("plurality"))]),
    );
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(5)));
    votes_yes(&mut t, &[1, 2, 3]);
    let closed = t.seen_named(Viewer::Public, "vote-closed");
    assert_eq!(closed[0].get(&name!("yes")), Some(&Value::Int(3)));
}

#[test]
fn an_ability_can_change_whether_a_vote_passed() {
    // A vote that seat 0 voted yes on fails, whatever the count.
    let veto = json!({
        "id": "veto",
        "trigger": { "intercept": { "event": "vote-closed", "filter": { "cmp": [
            { "attr": { "of": seat_lit(0), "facet": "vote-ballot" } }, "eq", { "name": "yes" },
        ] } } },
        "body": [{ "rewrite": { "field": "passed", "value": { "lit": { "bool": false } } } }],
    });
    let game = with_abilities(&[veto], &json!({}), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(5)));
    votes_yes(&mut t, &[0, 1, 2, 3, 4]);
    assert!(t.alive(5));
    let closed = t.seen_named(Viewer::Public, "vote-closed");
    assert_eq!(closed[0].get(&name!("passed")), Some(&Value::Bool(false)));
    assert_eq!(closed[0].get(&name!("yes")), Some(&Value::Int(5)));
    assert_eq!(t.phase(), Some(VOTING));
}

#[test]
fn an_ability_can_grant_extra_nominations() {
    let extra = json!({
        "id": "extra",
        "trigger": { "static": {
            "query": "nominations",
            "filter": { "cmp": [{ "field": { "of": "arg", "field": "0" } }, "eq", seat_lit(1)] },
            "value": { "int": 2 },
        } },
    });
    let game = with_abilities(&[extra], &json!({}), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(2)));
    t.ok(close(Actor::Facilitator));
    t.ok(nominate(seat(1), seat(3)));
    t.ok(close(Actor::Facilitator));
    assert_eq!(t.refused(nominate(seat(1), seat(4))), "nominated-enough");
    t.ok(nominate(seat(2), seat(4)));
    t.ok(close(Actor::Facilitator));
    assert_eq!(t.refused(nominate(seat(2), seat(5))), "nominated-enough");
}

/// A seat that may nominate more or less often than the settings say learns so, and nobody else
/// does; its screen offers what it may do.
#[test]
fn only_the_seat_learns_how_many_nominations_abilities_give_it() {
    let nominations = |seat: u16, value: i64| {
        json!({
            "id": format!("nominations-{seat}"),
            "trigger": { "static": {
                "query": "nominations",
                "filter": { "cmp": [{ "field": { "of": "arg", "field": "0" } }, "eq", seat_lit(seat)] },
                "value": { "int": value },
            } },
        })
    };
    let game = with_abilities(
        &[nominations(1, 2), nominations(2, 0)],
        &json!({}),
        Value::Unit,
    );
    let mut t = Table::at_voting(&game);
    let allowed = |t: &Table<'_>, v| t.seen_named(v, "nominations-allowed");
    assert_eq!(
        allowed(&t, viewer(1)),
        [map(&[
            ("seat", Value::Seat(seat(1))),
            ("nominations", Value::Int(2))
        ])]
    );
    assert_eq!(
        allowed(&t, viewer(2)),
        [map(&[
            ("seat", Value::Seat(seat(2))),
            ("nominations", Value::Int(0))
        ])]
    );
    for v in [Viewer::Public, viewer(0), viewer(3)] {
        assert_eq!(allowed(&t, v), [], "{v:?}");
    }
    let offers = |t: &Table<'_>, s: u16| {
        let prompts = t.0.view(viewer(s)).you.unwrap().prompts;
        prompts.iter().any(|p| p.label.as_str() == "nominate")
    };
    assert!(!offers(&t, 2));
    t.ok(nominate(seat(1), seat(3)));
    t.ok(close(Actor::Facilitator));
    assert!(offers(&t, 1), "seat 1 has a second nomination");
    t.ok(nominate(seat(1), seat(4)));
    t.ok(close(Actor::Facilitator));
    assert!(!offers(&t, 1));
    // Nothing changed, so nobody is told again.
    assert_eq!(allowed(&t, viewer(1)).len(), 1);
}

// Dead seats and what abilities grant them ----------------------------------------------------

/// A static, held by the game and working for the dead, that answers `query` with `value` for
/// `seat`.
fn dead_ok_static(query: &str, seat: u16, value: i64) -> Json {
    json!({
        "id": format!("{query}-{seat}"),
        "trigger": { "static": {
            "query": query,
            "filter": { "cmp": [{ "field": { "of": "arg", "field": "0" } }, "eq", seat_lit(seat)] },
            "value": { "int": value },
        } },
        "options": { "flags": { "dead-ok": true } },
    })
}

fn execute(target: u16) -> hushfire_engine::input::Input {
    hushfire_engine::input::Input::Command(hushfire_engine::input::Command {
        actor: Actor::Facilitator,
        module: hushfire_stdlib::day::vote::VOTE,
        action: name!("execute"),
        args: Value::Seat(seat(target)),
    })
}

/// From night, on to the next day's voting.
fn next_day(t: &mut Table<'_>) {
    let advance = || hushfire_engine::input::Input::Advance {
        by: Actor::Facilitator,
    };
    assert_eq!(t.phase(), Some(NIGHT));
    t.ok(advance());
    t.ok(advance());
    assert_eq!(t.phase(), Some(VOTING));
}

/// Seat 5 is given two nominations and a ballot that counts twice, by abilities that work for the
/// dead, then executed.
fn dead_and_granted(settings: Value) -> Game {
    with_abilities(
        &[
            dead_ok_static("nominations", 5, 2),
            dead_ok_static("vote-weight", 5, 2),
        ],
        &json!({}),
        settings,
    )
}

#[test]
fn by_default_what_abilities_grant_a_dead_seat_doesnt_let_it_nominate_or_vote() {
    let game = dead_and_granted(Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(execute(5));
    next_day(&mut t);
    assert_eq!(t.refused(nominate(seat(5), seat(1))), "cant-nominate");
    t.ok(nominate(seat(1), seat(2)));
    assert_eq!(t.refused(vote(seat(5), Ballot::Yes)), "cant-vote");
}

/// With `dead-abilities: count`, a dead seat nominates as often as abilities say, and votes on
/// every vote with the weight they give it, whatever `dead-votes` says.
#[test]
fn with_dead_abilities_counted_a_dead_seat_nominates_and_votes_as_abilities_say() {
    let settings = map(&[("dead-abilities", n("count")), ("dead-votes", n("once"))]);
    let game = dead_and_granted(settings);
    let mut t = Table::at_voting(&game);
    t.ok(execute(5));
    next_day(&mut t);

    // It's told how many nominations it has, and nobody else is.
    let allowed = |t: &Table<'_>, v| t.seen_named(v, "nominations-allowed");
    assert_eq!(
        allowed(&t, viewer(5)).last(),
        Some(&map(&[
            ("seat", Value::Seat(seat(5))),
            ("nominations", Value::Int(2))
        ]))
    );
    for v in [Viewer::Public, viewer(0), viewer(1)] {
        assert_eq!(allowed(&t, v), [], "{v:?}");
    }
    let offers = |t: &Table<'_>, s: u16| {
        let prompts = t.0.view(viewer(s)).you.unwrap().prompts;
        prompts.iter().any(|p| p.label.as_str() == "nominate")
    };
    assert!(offers(&t, 5), "its screen offers a nomination");

    // Its yes counts twice, and isn't spent, so it votes again on the next nominee.
    t.ok(nominate(seat(5), seat(1)));
    let all_no_but = |t: &mut Table<'_>, yes: u16| {
        for voter in 0..6 {
            let ballot = if voter == yes {
                Ballot::Yes
            } else {
                Ballot::No
            };
            t.ok(vote(seat(voter), ballot));
        }
    };
    all_no_but(&mut t, 5);
    let closed = t.seen_named(Viewer::Public, "vote-closed");
    assert_eq!(closed[0].get(&name!("yes")), Some(&Value::Int(2)));
    t.ok(nominate(seat(5), seat(2)));
    all_no_but(&mut t, 5);
    let closed = t.seen_named(Viewer::Public, "vote-closed");
    assert_eq!(closed[1].get(&name!("yes")), Some(&Value::Int(2)));
    // Its two nominations are spent.
    assert_eq!(t.refused(nominate(seat(5), seat(3))), "nominated-enough");
    assert!(!offers(&t, 5));
}

/// Another dead seat, which abilities give nothing, still has only its one vote.
#[test]
fn counting_dead_abilities_changes_nothing_for_a_dead_seat_without_them() {
    let settings = map(&[("dead-abilities", n("count")), ("dead-votes", n("none"))]);
    let game = dead_and_granted(settings);
    let mut t = Table::at_voting(&game);
    t.ok(execute(4));
    next_day(&mut t);
    assert_eq!(t.refused(nominate(seat(4), seat(1))), "cant-nominate");
    t.ok(nominate(seat(1), seat(2)));
    assert_eq!(t.refused(vote(seat(4), Ballot::Yes)), "cant-vote");
}

// Who sees today's ballots -------------------------------------------------------------------------

/// An ability, held by the game, that answers the vote's `ballots` question with `ballots` while
/// `when` holds.
fn ballots_today(ballots: &str, when: &Json) -> Json {
    json!({
        "id": "ballots-today",
        "trigger": { "static": { "query": "ballots", "filter": when, "value": { "name": ballots } } },
    })
}

fn always() -> Json {
    json!({ "cmp": [{ "lit": { "int": 1 } }, "eq", { "lit": { "int": 1 } }] })
}

/// An ability can make a day's ballots secret. Everyone is told so as the day's voting starts;
/// then each seat sees that others voted but never how, and only the totals are told.
#[test]
fn an_ability_can_make_the_days_ballots_secret_and_everyone_is_told() {
    let game = with_abilities(
        &[ballots_today("secret", &always())],
        &json!({}),
        Value::Unit,
    );
    let mut t = Table::at_voting(&game);
    let told = [map(&[("ballots", Value::Name(name!("secret")))])];
    for v in [Viewer::Public, viewer(0), viewer(3)] {
        assert_eq!(t.seen_named(v, "ballots-today"), told, "{v:?}");
    }
    t.ok(nominate(seat(0), seat(2)));
    votes_yes(&mut t, &[0, 1, 3, 4]);

    for v in [Viewer::Public, viewer(0), viewer(2)] {
        assert_eq!(t.seen_named(v, "ballot-cast"), Vec::<Value>::new(), "{v:?}");
        assert_eq!(t.seen_named(v, "voted").len(), 6, "{v:?}");
    }
    // Each voter sees only its own ballot.
    assert_eq!(
        t.seen_named(viewer(2), "ballot-recorded"),
        [map(&[("vote", n("no"))])]
    );
    let closed = t.seen_named(Viewer::Public, "vote-closed");
    assert_eq!(closed[0].get(&name!("ballots")), None);
    assert_eq!(closed[0].get(&name!("yes")), Some(&Value::Int(4)));
    // The Narrator still sees every ballot.
    assert_eq!(t.logged(&BALLOT_RECORDED).len(), 6);
}

/// Nothing is told when abilities say nothing, or say what the settings already do, and ballots
/// are then as the settings say.
#[test]
fn ballots_are_as_the_settings_say_unless_an_ability_changes_them() {
    let open = with_abilities(&[ballots_today("open", &always())], &json!({}), Value::Unit);
    let quiet = with_abilities(&[], &json!({}), Value::Unit);
    for game in [&open, &quiet] {
        let mut t = Table::at_voting(game);
        assert_eq!(t.logged(&name!("ballots-today")).len(), 0);
        t.ok(nominate(seat(0), seat(2)));
        t.ok(vote(seat(1), Ballot::Yes));
        assert_eq!(t.seen_named(viewer(3), "ballot-cast").len(), 1);
    }
}

/// What abilities say is asked as each day's voting starts, so it can change from day to day.
#[test]
fn ballots_go_back_to_the_settings_on_a_day_no_ability_changes_them() {
    let opened = json!({ "var": { "name": "opened", "scope": "game" } });
    let open_again = json!({
        "id": "open-again",
        "trigger": { "event": { "event": "voting-ended" } },
        "body": [{ "set": { "name": "opened", "scope": "game", "value": { "lit": { "bool": true } } } }],
    });
    let secret_until = ballots_today("secret", &json!({ "not": { "holds": opened } }));
    let settings = map(&[("resolve", n("end-of-day"))]);
    let game = with_abilities(&[secret_until, open_again], &json!({}), settings);
    let mut t = Table::at_voting(&game);
    t.ok(resolve(Actor::Facilitator));
    next_day(&mut t);

    // Only the first day was told its ballots were secret, and today's are open again.
    assert_eq!(t.seen_named(Viewer::Public, "ballots-today").len(), 1);
    t.ok(nominate(seat(0), seat(2)));
    t.ok(vote(seat(1), Ballot::Yes));
    assert_eq!(t.seen_named(viewer(3), "ballot-cast").len(), 1);
}

/// A dead player's one vote spent on a secret day stays secret on the days after: they stay among
/// the voters, as under secret settings, and nobody is shown how many votes the dead have left.
#[test]
fn a_dead_vote_spent_on_a_secret_day_stays_secret_on_open_days() {
    let opened = json!({ "var": { "name": "opened", "scope": "game" } });
    let no_execution = json!({ "cmp": [field("executed"), "eq", { "lit": { "bool": false } }] });
    let open_again = json!({
        "id": "open-again",
        "trigger": { "event": { "event": "voting-ended", "filter": no_execution } },
        "body": [{ "set": { "name": "opened", "scope": "game", "value": { "lit": { "bool": true } } } }],
    });
    let secret_until = ballots_today("secret", &json!({ "not": { "holds": opened } }));
    let settings = map(&[("resolve", n("end-of-day")), ("dead-votes", n("once"))]);
    let game = with_abilities(&[secret_until, open_again], &json!({}), settings);
    let badges = |t: &Table<'_>| t.0.view(Viewer::Public).table.seats[5].badges.clone();

    // Day 1 is secret. Seat 5 is executed, and isn't shown with a vote left.
    let mut t = Table::at_voting(&game);
    t.ok(hushfire_stdlib::day::vote::execute(seat(5)));
    assert_eq!(badges(&t), vec![]);

    // Day 2 is secret too. Seat 5 spends its vote, and nobody else can tell.
    next_day(&mut t);
    t.ok(nominate(seat(0), seat(1)));
    votes_yes(&mut t, &[5]);
    t.ok(resolve(Actor::Facilitator));

    // Day 3 is open, and seat 5 is still among the voters, though its vote no longer counts.
    next_day(&mut t);
    assert_eq!(t.seen_named(Viewer::Public, "ballots-today").len(), 2);
    t.ok(nominate(seat(0), seat(2)));
    let opened = t.seen_named(Viewer::Public, "vote-opened");
    let voters = opened.last().unwrap().get(&name!("voters")).unwrap();
    assert!(voters.as_list().unwrap().contains(&Value::Seat(seat(5))));
    assert_eq!(t.refused(vote(seat(5), Ballot::Yes)), "dead-vote-spent");
    t.ok(vote(seat(5), Ballot::No));
    assert_eq!(badges(&t), vec![]);
}

/// On a secret day, a dead player whose abilities grant them a vote is told their ballot doesn't
/// spend a vote, so their screen keeps offering a full ballot. One with only their one vote is
/// told it's spent.
#[test]
fn a_secret_day_tells_a_dead_voter_whether_their_ballot_spends_their_vote() {
    let granted = json!({
        "id": "granted",
        "trigger": { "static": {
            "query": "vote-weight",
            "filter": { "cmp": [{ "field": { "of": "arg", "field": "0" } }, "eq", seat_lit(5)] },
            "value": { "int": 1 },
        } },
    });
    let settings = map(&[("dead-votes", n("once")), ("dead-abilities", n("count"))]);
    let game = with_abilities(
        &[ballots_today("secret", &always()), granted],
        &json!({}),
        settings,
    );
    let mut t = Table::at_voting(&game);
    t.ok(hushfire_stdlib::day::vote::execute(seat(5)));
    next_day(&mut t);
    t.ok(hushfire_stdlib::day::vote::execute(seat(4)));
    next_day(&mut t);
    t.ok(nominate(seat(0), seat(1)));
    t.ok(vote(seat(5), Ballot::Yes));
    t.ok(vote(seat(4), Ballot::Yes));
    let recorded = |s| t.seen_named(viewer(s), "ballot-recorded");
    assert_eq!(recorded(5), [map(&[("vote", n("yes"))])]);
    assert_eq!(
        recorded(4),
        [map(&[("vote", n("yes")), ("spends", Value::Bool(true))])]
    );
    for s in [0, 1, 2, 3] {
        t.ok(vote(seat(s), Ballot::No));
    }

    // At the next vote, seat 5 still has a full ballot, and seat 4 only one that won't count.
    t.ok(nominate(seat(1), seat(2)));
    let wording = |t: &Table<'_>, s: u16| {
        let you = t.0.view(viewer(s)).you.unwrap();
        let vote = you.prompts.into_iter().find(|p| p.label.as_str() == "vote");
        vote.unwrap().wording.key
    };
    assert_eq!(wording(&t, 5), "vote-on-nominee");
    assert_eq!(wording(&t, 4), "vote-spent");
}

// Exile -----------------------------------------------------------------------------------------

/// Calls for seat 2's exile, and seats 1, 3 and 4 support it: half of six, enough.
fn exile_seat_2(t: &mut Table<'_>) {
    t.ok(traveller(2));
    t.ok(call_exile(seat(1), seat(2)));
    for s in 0..6 {
        t.ok(back(seat(s), [1, 3, 4].contains(&s)));
    }
}

#[test]
fn an_exile_is_a_death_that_isnt_an_execution() {
    let cause = |c: &str| json!({ "cmp": [field("cause"), "eq", { "name": c }] });
    let abilities = [
        json!({
            "id": "on-exile-death",
            "trigger": { "event": { "event": "death", "filter": cause("exile") } },
            "body": [howl()],
        }),
        json!({
            "id": "on-execution-death",
            "trigger": { "event": { "event": "death", "filter": cause("execution") } },
            "body": [howl(), howl()],
        }),
    ];
    let settings = map(&[("exile", Value::Bool(true))]);
    let game = with_abilities(&abilities, &json!({}), settings);
    let mut t = Table::at_voting(&game);
    exile_seat_2(&mut t);
    assert!(!t.alive(2));
    assert_eq!(
        howls(&t),
        1,
        "only what reacts to any death, or an exile, runs"
    );
}

#[test]
fn an_ability_that_prevents_a_death_can_save_an_exiled_player() {
    let pardon = json!({
        "id": "pardon",
        "trigger": { "intercept": { "event": "death", "filter": { "cmp": [
            { "field": { "of": "event", "field": "victim" } }, "eq", seat_lit(2),
        ] } } },
        "body": ["cancel"],
    });
    let settings = map(&[("exile", Value::Bool(true))]);
    let game = with_abilities(&[pardon], &json!({}), settings);
    let mut t = Table::at_voting(&game);
    exile_seat_2(&mut t);
    assert!(t.alive(2));
    // They were still exiled, as a stopped execution is still the day's execution.
    assert_eq!(t.seen_named(Viewer::Public, "exiled").len(), 1);
}

#[test]
fn abilities_hear_an_exile_called_closed_and_carried_out() {
    let on_seat_2 = json!({ "cmp": [field("nominee"), "eq", seat_lit(2)] });
    let exiled = json!({ "cmp": [field("seat"), "eq", seat_lit(2)] });
    let heard = [
        on("exile-called", &on_seat_2),
        on("exile-closed", &on_seat_2),
        on("exiled", &exiled),
    ];
    let settings = map(&[("exile", Value::Bool(true))]);
    let game = with_abilities(&heard, &json!({}), settings);
    let mut t = Table::at_voting(&game);
    exile_seat_2(&mut t);
    assert_eq!(howls(&t), 3);
}

#[test]
fn what_changes_ballots_leaves_support_alone() {
    // An ability that would make seat 1's ballot count three times.
    let weigh = json!({
        "id": "weigh",
        "trigger": { "static": {
            "query": "vote-weight",
            "filter": { "cmp": [{ "field": { "of": "arg", "field": "0" } }, "eq", seat_lit(1)] },
            "value": { "int": 3 },
        } },
    });
    let settings = map(&[("exile", Value::Bool(true))]);
    let game = with_abilities(&[weigh], &json!({}), settings);
    let mut t = Table::at_voting(&game);
    t.ok(traveller(2));
    t.ok(call_exile(seat(1), seat(2)));
    for s in 0..6 {
        t.ok(back(seat(s), s == 1));
    }
    assert!(t.alive(2));
    let closed = t.seen_named(Viewer::Public, "exile-closed");
    assert_eq!(closed[0].get(&name!("support")), Some(&Value::Int(1)));
}

// Who votes, and what passing takes -------------------------------------------------------------

/// Whether `seat` is alive.
fn lives(seat: &Json) -> Json {
    json!({ "is": { "of": seat, "facet": "alive", "value": { "lit": { "bool": true } } } })
}

/// While seat 0 lives, no other living seat may vote, and one vote is enough.
fn while_seat_0_lives() -> Vec<Json> {
    let asked = field_of_arg();
    vec![
        json!({
            "id": "only-seat-0-votes",
            "trigger": { "static": {
                "query": "may-vote",
                "filter": { "and": [
                    lives(&seat_lit(0)),
                    lives(&asked),
                    { "cmp": [asked, "ne", seat_lit(0)] },
                ] },
                "value": { "lit": { "bool": false } },
            } },
        }),
        json!({
            "id": "one-vote-is-enough",
            "trigger": { "static": { "query": "needed", "filter": lives(&seat_lit(0)), "value": { "int": 1 } } },
        }),
    ]
}

/// The seat a query asks about.
fn field_of_arg() -> Json {
    json!({ "field": { "of": "arg", "field": "0" } })
}

/// The open vote, as `viewer`'s screen shows it.
fn shown_vote(t: &Table<'_>, viewer: Viewer) -> hushfire_engine::screen::view::Vote {
    t.0.view(viewer).table.vote.unwrap()
}

#[test]
fn abilities_can_say_who_may_vote_and_what_passing_takes() {
    let game = with_abilities(&while_seat_0_lives(), &json!({}), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(5)));
    let opened = t.seen_named(Viewer::Public, "vote-opened");
    assert_eq!(
        opened[0].get(&name!("voters")),
        Some(&Value::List(vec![Value::Seat(seat(0))]))
    );
    // Everyone is told what passing takes, since it isn't what the settings say.
    assert_eq!(opened[0].get(&name!("needed")), Some(&Value::Int(1)));
    let shown = shown_vote(&t, viewer(3));
    assert_eq!((shown.rule.as_str(), shown.needed), ("at-least", Some(1)));
    assert_eq!(t.refused(vote(seat(2), Ballot::Yes)), "cant-vote");
    // One yes of six living passes, and the nominee is executed.
    t.ok(vote(seat(0), Ballot::Yes));
    let closed = t.seen_named(Viewer::Public, "vote-closed");
    assert_eq!(closed[0].get(&name!("passed")), Some(&Value::Bool(true)));
    assert_eq!(t.seen_named(Viewer::Public, "executed").len(), 1);
}

#[test]
fn when_abilities_stop_answering_the_settings_decide_again() {
    let game = with_abilities(&while_seat_0_lives(), &json!({}), Value::Unit);
    let mut t = Table::at_voting(&game);
    // Seat 0 dies, and the Narrator tells the table.
    let dead = Value::Bool(false);
    let zero = hushfire_engine::layers::Subject::Seat(seat(0));
    let alive = hushfire_stdlib::day::ALIVE;
    for edit in [
        hushfire_engine::input::Edit::Truth {
            subject: zero,
            fact: alive.clone(),
            value: dead.clone(),
        },
        hushfire_engine::input::Edit::Announce {
            about: zero,
            fact: alive,
            value: dead,
        },
    ] {
        t.ok(hushfire_engine::input::Input::Edit {
            by: Actor::Facilitator,
            edit,
            reason: None,
        });
    }
    t.ok(nominate(seat(1), seat(5)));
    let opened = t.seen_named(Viewer::Public, "vote-opened");
    let voters: Vec<Value> = (1..6).map(|s| Value::Seat(seat(s))).collect();
    assert_eq!(opened[0].get(&name!("voters")), Some(&Value::List(voters)));
    assert_eq!(opened[0].get(&name!("needed")), None, "nothing new to tell");
    let shown = shown_vote(&t, viewer(3));
    assert_eq!(
        (shown.rule.as_str(), shown.needed),
        ("more-than-half", Some(3))
    );
}

// Learning of a death -----------------------------------------------------------------------------

#[test]
fn an_execution_tells_the_table_of_the_death_and_abilities_hear_it() {
    let filter = json!({ "cmp": [field("victim"), "eq", seat_lit(4)] });
    let game = with_abilities(&[on("death-told", &filter)], &json!({}), Value::Unit);
    let mut t = Table::at_voting(&game);
    assert_eq!(howls(&t), 0);
    t.ok(execute(4));
    assert_eq!(t.logged(&DEATH_TOLD).len(), 1);
    assert_eq!(howls(&t), 1);
    for v in [Viewer::Public, viewer(4), viewer(1)] {
        assert_eq!(t.seen_named(v, "death-told").len(), 0, "{v:?} saw it");
    }
}

// A hidden death (ADR 0040) ---------------------------------------------------------------------

#[test]
fn executing_a_seat_whose_death_is_hidden_tells_the_table_as_any_execution_does() {
    let game = with_abilities(&[], &json!({}), Value::Unit);
    let mut t = Table::at_voting(&game);
    // Seat 2 died in secret, as a hidden kill leaves it.
    t.ok(support::set_truth(2, "alive", Value::Bool(false)));
    let hidden = map(&[("cause", n("stalked")), ("victim", n("not-told"))]);
    t.ok(support::set_truth(2, "hidden-death", hidden));
    t.ok(nominate(seat(1), seat(2)));
    votes_yes(&mut t, &[0, 1, 3, 4]);
    assert_eq!(t.seen_named(Viewer::Public, "executed").len(), 1);
    assert!(
        t.known(Viewer::Public).contains(&(
            seat(2),
            hushfire_engine::name!("alive"),
            Value::Bool(false)
        )),
        "the execution is announced"
    );
    let hidden = t.0.state().truth.get(
        hushfire_engine::layers::Subject::Seat(seat(2)),
        &hushfire_engine::id::Fact(hushfire_engine::name!("hidden-death")),
    );
    assert!(hidden.is_none_or(|v| *v == Value::Unit), "no longer hidden");
}

// Player states ----------------------------------------------------------------------------------

/// An ability, held by the game, that puts a seat in a state as the day's voting starts.
fn puts(at: u16, state: &str) -> Json {
    json!({
        "id": format!("puts-{state}"),
        "trigger": { "event": { "event": "voting-started" } },
        "body": [{ "tell": {
            "to": { "players": null },
            "about": seat_lit(at),
            "fact": format!("state-{state}"),
            "value": { "lit": { "bool": true } },
            "kind": "public",
        } }],
    })
}

/// The seats offered to be nominated, to a seat or the Narrator.
fn nominees(t: &Table<'_>, who: Viewer) -> Option<Vec<SeatId>> {
    let view = t.0.view(who);
    let prompts = match view.narrator {
        Some(narrator) => narrator.prompts,
        None => view.you.unwrap().prompts,
    };
    let found = prompts
        .into_iter()
        .find(|p| p.id.0.starts_with("nominate-"))?;
    let PromptKind::ChooseSeats { choices, .. } = found.kind else {
        panic!("{found:?}");
    };
    Some(choices)
}

/// What a state withholds is neither offered nor taken, and nobody else is affected.
#[test]
fn a_state_a_pack_declares_keeps_someone_from_what_it_says() {
    let states = json!({ "states": {
        "hushed": { "withholds": ["vote", "nominate"] },
        "sheltered": { "withholds": ["be-nominated"] },
    } });
    let abilities = [puts(1, "hushed"), puts(2, "sheltered")];
    let game = with_abilities(&abilities, &states, Value::Unit);
    let mut t = Table::at_voting(&game);

    let open: Vec<SeatId> = [0, 1, 3, 4, 5].map(seat).into();
    assert_eq!(nominees(&t, viewer(0)), Some(open.clone()));
    assert_eq!(nominees(&t, viewer(2)), Some(open.clone()));
    assert_eq!(nominees(&t, Viewer::Truth), Some(open));
    assert_eq!(nominees(&t, viewer(1)), None);
    assert_eq!(t.refused(nominate(seat(1), seat(3))), "cant-nominate");
    assert_eq!(t.refused(nominate(seat(0), seat(2))), "bad-nominee");

    t.ok(nominate(seat(0), seat(1)));
    let opened = t.seen_named(Viewer::Public, "vote-opened");
    let voters = [0, 2, 3, 4, 5].map(|s| Value::Seat(seat(s)));
    let voters = Value::List(voters.into());
    let voted: Vec<_> = opened.iter().map(|v| v.get(&name!("voters"))).collect();
    assert_eq!(voted, [Some(&voters)]);
}
