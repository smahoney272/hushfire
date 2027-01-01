//! Private nominations: who hears of one, and how they're put to the vote.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod support;

use std::sync::Arc;

use hushfire_engine::engine::Game;
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::SeatId;
use hushfire_engine::input::{Actor, Command, Input};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::name;
use hushfire_engine::projection::Projection;
use hushfire_engine::screen::prompt::{Answer, Prompt};
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::day::vote::{
    Ballot, VOTE, Vote, break_tie, call_exile, execute, nominate, resolve, support as back, vote,
};
use serde_json::{Value as Json, json};
use support::{NIGHT, Table, VOTING, game, game_with, map, n, seat, teams, traveller, viewer};

fn private(more: &[(&str, Value)]) -> Value {
    let mut settings = vec![("nominations", n("private"))];
    settings.extend_from_slice(more);
    map(&settings)
}

/// The module events `who` has seen, by name.
fn heard(t: &Table<'_>, who: Viewer) -> Vec<PlayerEvent> {
    let events = match t.0.project(who) {
        Projection::Public(view) => view.events,
        Projection::Seat(view) => view.events,
        Projection::Truth(_) => unreachable!("nobody asks for the truth's"),
    };
    let module = |e: &PlayerEvent| matches!(e, PlayerEvent::Module { .. });
    events.into_iter().filter(module).collect()
}

fn prompt(t: &Table<'_>, who: Viewer, label: &str) -> Option<Prompt> {
    let view = t.0.view(who);
    let prompts = match who {
        Viewer::Truth => view.narrator.unwrap().prompts,
        _ => view.you.unwrap().prompts,
    };
    prompts.into_iter().find(|p| p.label.as_str() == label)
}

/// Who has been put to the vote, in order, as everyone sees it.
fn nominees(t: &Table<'_>) -> Vec<Value> {
    let opened = t.seen_named(Viewer::Public, "vote-opened");
    let nominee = |v: &Value| v.get(&name!("nominee")).cloned().unwrap();
    opened.iter().map(nominee).collect()
}

fn seats(list: &[u16]) -> Vec<Value> {
    list.iter().map(|s| Value::Seat(seat(*s))).collect()
}

/// Everyone living votes this way on the open vote.
fn all_vote(t: &mut Table<'_>, ballot: Ballot) {
    for s in 0..5 {
        if t.alive(s) {
            t.ok(vote(seat(s), ballot));
        }
    }
}

#[test]
fn a_host_ends_the_voting_and_isnt_told_whether_anyone_has_nominated() {
    let game = game(&teams(5), private(&[])).with_host();
    let mut t = Table::at_voting(&game);
    let host = |t: &Table<'_>| t.0.view(Viewer::Public).host.unwrap().prompts;
    let before = host(&t);
    assert_eq!(before.len(), 1);
    assert_eq!(before[0].wording.key, "end-voting");
    t.ok(nominate(seat(0), seat(1)));
    assert_eq!(host(&t), before);
}

fn advance() -> Input {
    Input::Advance {
        by: Actor::Facilitator,
    }
}

fn narrator_nominates(nominee: SeatId) -> Input {
    Input::Command(Command {
        actor: Actor::Facilitator,
        module: VOTE,
        action: name!("nominate"),
        args: map(&[("nominee", Value::Seat(nominee))]),
    })
}

#[test]
fn only_whoever_made_a_nomination_and_the_narrator_hear_of_it() {
    let game = game(&teams(5), private(&[]));
    let mut t = Table::at_voting(&game);
    let everyone_else = [Viewer::Public, viewer(0), viewer(3), viewer(4)];
    let before = everyone_else.map(|who| heard(&t, who));

    t.ok(nominate(seat(1), seat(3)));

    assert_eq!(everyone_else.map(|who| heard(&t, who)), before);
    let sent = map(&[
        ("nominee", Value::Seat(seat(3))),
        ("by", Value::Seat(seat(1))),
    ]);
    assert_eq!(t.seen_named(viewer(1), "nomination-sent"), [sent]);
    let told = t.0.story(Viewer::Truth);
    assert_eq!(told.last().unwrap().text.key, "nomination-sent");
    assert_eq!(nominees(&t), [], "no vote yet");
    // The nominee's screen offers what everyone else's does.
    let asks = |who| prompt(&t, who, "nominate").unwrap();
    assert_eq!(asks(viewer(3)), asks(viewer(4)));
    assert_eq!(prompt(&t, viewer(1), "nominate"), None);
    assert_eq!(t.refused(nominate(seat(1), seat(4))), "nominated-enough");
}

#[test]
fn naming_someone_already_nominated_isnt_refused_so_it_tells_nobody() {
    let settings = private(&[("nominations-per-seat", Value::Int(2))]);
    let game = game(&teams(5), settings);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(3)));
    t.ok(nominate(seat(2), seat(3)));
    // Only their own can be a repeat, and their screen leaves it out.
    let ask = prompt(&t, viewer(1), "nominate").unwrap();
    assert!(!ask.accepts(&Answer::Seats(vec![seat(3)])));
    assert!(ask.accepts(&Answer::Seats(vec![seat(4)])));
    assert_eq!(t.refused(nominate(seat(1), seat(3))), "already-nominated");
    t.ok(nominate(seat(1), seat(4)));
}

#[test]
fn each_nominee_is_voted_on_once_in_seat_order_and_nobody_is_told_who_nominated() {
    let game = game(&teams(5), private(&[]));
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(0), seat(4)));
    t.ok(nominate(seat(1), seat(2)));
    t.ok(nominate(seat(3), seat(4)));
    let end = prompt(&t, Viewer::Truth, "end-voting").unwrap();
    assert_eq!(end.wording.key, "end-nominations");
    t.ok(resolve(Actor::Facilitator));
    assert_eq!(nominees(&t), seats(&[2]));
    assert_eq!(t.refused(nominate(seat(2), seat(0))), "vote-in-progress");
    all_vote(&mut t, Ballot::No);
    assert_eq!(nominees(&t), seats(&[2, 4]));
    all_vote(&mut t, Ballot::No);

    assert_eq!(nominees(&t).len(), 2);
    assert_eq!(t.seen_named(Viewer::Public, "no-execution").len(), 1);
    for who in [Viewer::Public, viewer(2), viewer(4)] {
        let opened = t.seen_named(who, "vote-opened");
        assert!(opened.iter().all(|v| v.get(&name!("by")).is_none()));
        assert_eq!(t.seen_named(who, "nomination-sent"), []);
    }
}

#[test]
fn an_execution_ends_the_days_votes_and_tomorrow_starts_afresh() {
    let game = game(&teams(5), private(&[]));
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(0), seat(4)));
    t.ok(nominate(seat(1), seat(2)));
    t.ok(resolve(Actor::Host));
    all_vote(&mut t, Ballot::Yes);
    assert!(!t.alive(2) && t.alive(4));
    assert_eq!(nominees(&t), seats(&[2]));

    assert_eq!(t.phase(), Some(NIGHT));
    t.ok(advance());
    t.ok(advance());
    assert_eq!(t.phase(), Some(VOTING));
    t.ok(resolve(Actor::Facilitator));
    assert_eq!(nominees(&t), seats(&[2]), "yesterday's are forgotten");
}

#[test]
fn a_tie_at_the_end_still_goes_to_the_narrator() {
    let settings = private(&[
        ("resolve", n("end-of-day")),
        ("ties", n("narrator")),
        ("exile", Value::Bool(true)),
        ("seconds", Value::Int(60)),
    ]);
    let game = game(&teams(5), settings);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(0), seat(4)));
    t.ok(narrator_nominates(seat(2)));
    t.ok(resolve(Actor::Facilitator));
    for _ in 0..2 {
        all_vote(&mut t, Ballot::Yes);
    }
    assert_eq!(t.seen_named(Viewer::Public, "vote-tied").len(), 1);
    assert_eq!(t.seen_named(Viewer::Public, "no-execution"), []);
    // Exiling someone meanwhile leaves the pick to the Narrator.
    t.ok(traveller(3));
    t.ok(call_exile(seat(0), seat(3)));
    for s in 0..5 {
        t.ok(back(seat(s), false));
    }
    assert_eq!(t.seen_named(Viewer::Public, "no-execution"), []);
    t.ok(break_tie(Some(seat(4))));
    assert!(t.alive(2) && !t.alive(4));
}

#[test]
fn the_narrator_can_end_the_day_with_nominations_waiting() {
    let game = game(&teams(5), private(&[]));
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(0), seat(4)));
    t.ok(execute(seat(1)));
    assert!(!t.alive(1));
    assert_eq!(nominees(&t), []);
}

/// The game ability "whoever nominates seat 4 is executed at once".
fn trap() -> Json {
    let field = |name| json!({ "field": { "of": "event", "field": name } });
    json!({
        "id": "trap",
        "trigger": { "event": { "event": "nomination", "filter": { "cmp": [
            field("nominee"), "eq", { "lit": { "seat": 4 } },
        ] } } },
        "body": [{ "kill": { "target": field("by"), "cause": "execution" } }],
    })
}

/// The test game with private nominations and this ability, held by the game itself.
fn with_ability(ability: &Json) -> Game {
    let rules = json!({
        "roles": { "pack": {}, "village": {} },
        "abilities": [{ "ability": ability }],
        "game-abilities": [ability["id"]],
    });
    let rules = Rules::compile(serde_json::from_value(rules).unwrap()).unwrap();
    let vote = Vote::with_rules(Arc::new(rules));
    game_with(vote, &teams(5), private(&[]))
}

#[test]
fn abilities_hear_who_nominated_as_the_vote_would_open() {
    let game = with_ability(&trap());
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(3), seat(4)));
    assert!(t.alive(3), "not until the day's nominations end");
    t.ok(resolve(Actor::Facilitator));
    assert!(!t.alive(3));
    assert_eq!(nominees(&t), [], "that was the day's execution");
    assert_eq!(t.phase(), Some(NIGHT), "the day's voting is over");
}

#[test]
fn nominations_left_when_the_narrator_moves_on_are_forgotten() {
    let game = game(&teams(5), private(&[]));
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(0), seat(4)));
    while t.phase() == Some(VOTING) {
        t.ok(advance());
    }
    while t.phase() != Some(VOTING) {
        t.ok(advance());
    }
    t.ok(resolve(Actor::Facilitator));
    assert_eq!(nominees(&t), []);
}
