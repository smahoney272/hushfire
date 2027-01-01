//! The votes a dead player has left, which abilities can give back or take away.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod support;

use hushfire_engine::engine::Game;
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::name;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::day::vote::{Ballot, close, execute, nominate, vote};
use support::{NIGHT, Table, VOTING, death_told, game, map, n, seat, set_truth, teams, viewer};

fn game_where(settings: &[(&str, Value)]) -> Game {
    let mut all = vec![("resolve", n("end-of-day"))];
    all.extend_from_slice(settings);
    game(&teams(6), map(&all))
}

/// From voting, or the night after it, on to the next day's voting.
fn next_day(t: &mut Table<'_>) {
    assert_eq!(t.phase(), Some(NIGHT));
    for _ in 0..2 {
        t.ok(Input::Advance {
            by: Actor::Facilitator,
        });
    }
    assert_eq!(t.phase(), Some(VOTING));
}

/// Day 2, with seat 5 dead since day 1.
fn with_seat_5_dead(game: &Game) -> Table<'_> {
    let mut t = Table::at_voting(game);
    t.ok(execute(seat(5)));
    next_day(&mut t);
    t
}

fn give(t: &mut Table<'_>, votes: i64) {
    t.ok(set_truth(5, "votes-left", Value::Int(votes)));
}

/// Opens and closes a vote in which seat 5 casts this ballot.
fn seat_5_votes(t: &mut Table<'_>, by: u16, on: u16, ballot: Ballot) {
    t.ok(nominate(seat(by), seat(on)));
    t.ok(vote(seat(5), ballot));
    t.ok(close(Actor::Facilitator));
}

/// Seat 5's badge: how many votes everyone sees it has left.
fn badge(t: &Table<'_>) -> Option<String> {
    let badges = t.0.view(Viewer::Public).table.seats[5].badges.clone();
    badges.first().map(|b| {
        assert_eq!(b.key, "votes-left");
        format!("{:?}", b.details.values().next().unwrap())
    })
}

fn told(t: &Table<'_>, who: Viewer, event: &str) -> Vec<Value> {
    let seen = t.seen_named(who, event);
    seen.iter()
        .map(|v| v.get(&name!("votes")).cloned().unwrap())
        .collect()
}

fn votes_now(t: &Table<'_>) -> bool {
    let opened = t.seen_named(Viewer::Public, "vote-opened");
    let voters = opened.last().unwrap().get(&name!("voters")).cloned();
    voters
        .unwrap()
        .as_list()
        .unwrap()
        .contains(&Value::Seat(seat(5)))
}

#[test]
fn an_ability_can_give_a_spent_vote_back_and_everyone_is_told() {
    let game = game_where(&[("dead-votes", n("once"))]);
    let mut t = with_seat_5_dead(&game);
    let one = badge(&t);
    assert!(one.is_some());
    seat_5_votes(&mut t, 0, 1, Ballot::Yes);
    assert_eq!(badge(&t), None);

    give(&mut t, 1);
    t.ok(nominate(seat(1), seat(2)));
    for who in [Viewer::Public, viewer(5), viewer(0)] {
        assert_eq!(told(&t, who, "votes-left-told"), [Value::Int(1)]);
    }
    assert_eq!(badge(&t), one);
    t.ok(close(Actor::Facilitator));
    t.ok(nominate(seat(2), seat(3)));
    assert!(votes_now(&t));
    t.ok(vote(seat(5), Ballot::Yes));
    t.ok(close(Actor::Facilitator));
    assert_eq!(badge(&t), None);
    t.ok(nominate(seat(3), seat(4)));
    assert!(!votes_now(&t));
    assert_eq!(told(&t, Viewer::Public, "votes-left-told").len(), 1);
}

#[test]
fn an_ability_can_take_a_dead_players_votes_away() {
    for votes in ["once", "full"] {
        let game = game_where(&[("dead-votes", n(votes))]);
        let mut t = Table::at_voting(&game);
        // Nothing is said of a living player's.
        give(&mut t, 0);
        t.ok(nominate(seat(0), seat(1)));
        assert_eq!(told(&t, Viewer::Public, "votes-left-told"), []);
        t.ok(close(Actor::Facilitator));
        t.ok(execute(seat(5)));
        next_day(&mut t);
        assert_eq!(
            told(&t, Viewer::Public, "votes-left-told"),
            [Value::Int(0)],
            "{votes}"
        );
        assert_eq!(badge(&t), None);
        t.ok(nominate(seat(0), seat(1)));
        assert_eq!(t.refused(vote(seat(5), Ballot::Yes)), "cant-vote");
    }
}

#[test]
fn votes_given_where_the_dead_have_none_count_down() {
    let game = game_where(&[]);
    let mut t = with_seat_5_dead(&game);
    assert_eq!(badge(&t), None);
    give(&mut t, 2);
    seat_5_votes(&mut t, 0, 1, Ballot::No);
    let two = badge(&t);
    assert!(two.is_some(), "a no is free");
    seat_5_votes(&mut t, 1, 2, Ballot::Yes);
    assert!(badge(&t).is_some_and(|one| Some(one) != two));
    seat_5_votes(&mut t, 2, 3, Ballot::Yes);
    assert_eq!(badge(&t), None);
    t.ok(nominate(seat(3), seat(4)));
    assert!(!votes_now(&t));
}

#[test]
fn with_secret_ballots_only_the_player_is_told() {
    for votes in ["once", "none"] {
        let game = game_where(&[("dead-votes", n(votes)), ("ballots", n("secret"))]);
        let mut t = with_seat_5_dead(&game);
        give(&mut t, 2);
        let wording = |t: &Table<'_>| {
            let you = t.0.view(viewer(5)).you.unwrap();
            let vote = you.prompts.into_iter().find(|p| p.label.as_str() == "vote");
            vote.unwrap().wording.key
        };
        for (by, on) in [(0, 1), (1, 2)] {
            t.ok(nominate(seat(by), seat(on)));
            assert_eq!(wording(&t), "vote-on-nominee", "{votes}");
            t.ok(vote(seat(5), Ballot::Yes));
            t.ok(close(Actor::Facilitator));
        }
        // Out of votes, it stays on the list, so nobody can tell it voted yes.
        t.ok(nominate(seat(2), seat(3)));
        assert!(votes_now(&t), "{votes}");
        assert_eq!(wording(&t), "vote-spent", "{votes}");
        assert_eq!(told(&t, viewer(5), "own-votes-left"), [Value::Int(2)]);
        for who in [Viewer::Public, viewer(0)] {
            assert_eq!(told(&t, who, "own-votes-left"), []);
            assert_eq!(told(&t, who, "votes-left-told"), []);
        }
        assert_eq!(badge(&t), None);
    }
}

/// Everyone was told who votes as it opened, so dying then takes nobody's vote away.
#[test]
fn a_player_who_dies_while_a_vote_is_open_still_votes_where_the_dead_dont() {
    let game = game(&teams(5), map(&[("resolve", n("end-of-day"))]));
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(2)));
    t.ok(death_told(4));
    t.ok(vote(seat(4), Ballot::Yes));
    for s in 0..4 {
        t.ok(vote(seat(s), Ballot::No));
    }
    // They have none in the next one.
    t.ok(nominate(seat(0), seat(3)));
    assert_eq!(t.refused(vote(seat(4), Ballot::No)), "cant-vote");
}
