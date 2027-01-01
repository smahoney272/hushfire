//! Nominate-and-vote and votes between players, through the engine: every variation, and who can
//! and can't see each ballot.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod support;

use std::sync::Arc;

use hushfire_engine::engine::Game;
use hushfire_engine::event::Event;
use hushfire_engine::id::SeatId;
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Viewer, Visibility};
use hushfire_stdlib::day::ALIVE;
use hushfire_stdlib::day::vote::{
    BALLOT_RECORDED, Ballot, VOTE_TIMER, Vote, close, execute, nominate, resolve, vote, vote_for,
};
use serde_json::json;
use support::{NIGHT, ROLE, Table, VOTING, game, game_with, map, n, seat, teams, viewer};

use Ballot::{No, Skip, Yes};

fn yes_no(table: &mut Table<'_>, ballots: &[(u16, Ballot)]) {
    for (s, b) in ballots {
        table.ok(vote(seat(*s), *b));
    }
}

// Nominations ---------------------------------------------------------------------------------

#[test]
fn a_majority_of_the_living_executes_the_nominee_at_once() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(0)));
    yes_no(&mut t, &[(0, No), (1, Yes), (2, Yes), (3, Yes), (4, No)]);

    assert!(!t.alive(0));
    let public = t.seen(Viewer::Public);
    let names: Vec<&str> = public.iter().map(|(n, _)| n.as_str()).collect();
    assert!(names.ends_with(&["vote-closed", "executed", "team-won"]));
    assert!(t.ended(), "the pack's only member died, so the village won");
}

#[test]
fn a_failed_vote_lets_the_day_go_on() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(2)));
    yes_no(&mut t, &[(0, Yes), (1, Yes), (2, No), (3, No), (4, No)]);

    assert!(t.alive(2));
    assert_eq!(t.phase(), Some(VOTING));
    let closed = t.seen_named(Viewer::Public, "vote-closed");
    assert_eq!(closed[0].get(&name!("passed")), Some(&Value::Bool(false)));
    assert_eq!(closed[0].get(&name!("yes")), Some(&Value::Int(2)));
    t.ok(nominate(seat(3), seat(4)));
}

#[test]
fn each_seat_nominates_and_is_nominated_once_a_day_by_default() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(2)));
    yes_no(&mut t, &[(0, No), (1, No), (2, No), (3, No), (4, No)]);
    assert_eq!(t.refused(nominate(seat(1), seat(3))), "nominated-enough");
    assert_eq!(t.refused(nominate(seat(3), seat(2))), "already-nominated");
}

#[test]
fn nomination_limits_are_settings() {
    let settings = map(&[
        ("nominations-per-seat", Value::Int(2)),
        ("nominations-per-nominee", Value::Int(2)),
    ]);
    let game = game(&teams(5), settings);
    let mut t = Table::at_voting(&game);
    for _ in 0..2 {
        t.ok(nominate(seat(1), seat(2)));
        yes_no(&mut t, &[(0, No), (1, No), (2, No), (3, No), (4, No)]);
    }
    assert_eq!(t.refused(nominate(seat(1), seat(3))), "nominated-enough");
    assert_eq!(t.refused(nominate(seat(3), seat(2))), "already-nominated");
}

#[test]
fn only_one_vote_is_open_at_a_time() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(2)));
    assert_eq!(t.refused(nominate(seat(3), seat(4))), "vote-in-progress");
}

#[test]
fn ballots_must_fit_the_vote() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::at_voting(&game);
    assert_eq!(t.refused(vote(seat(1), Yes)), "no-vote-open");
    t.ok(nominate(seat(1), seat(2)));
    assert_eq!(t.refused(vote(seat(1), Skip)), "bad-ballot");
    assert_eq!(t.refused(vote(seat(1), Ballot::For(seat(3)))), "bad-ballot");
    t.ok(vote(seat(1), Yes));
    assert_eq!(t.refused(vote(seat(1), No)), "already-voted");
}

#[test]
fn the_dead_neither_nominate_nor_vote_by_default() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(execute(seat(4)));
    assert_eq!(t.phase(), Some(NIGHT), "through dusk, where nobody won");
    next_day(&mut t);
    assert_eq!(t.refused(nominate(seat(4), seat(1))), "cant-nominate");
    assert_eq!(t.refused(nominate(seat(1), seat(4))), "bad-nominee");
    t.ok(nominate(seat(1), seat(2)));
    assert_eq!(t.refused(vote(seat(4), Yes)), "cant-vote");
}

#[test]
fn a_dead_players_one_vote_is_spent_by_a_yes() {
    let settings = map(&[("dead-votes", n("once"))]);
    let game = game(&teams(5), settings);
    let mut t = Table::at_voting(&game);
    t.ok(execute(seat(4)));
    next_day(&mut t);

    // A no doesn't spend it.
    t.ok(nominate(seat(1), seat(2)));
    yes_no(&mut t, &[(0, No), (1, No), (2, No), (3, No), (4, No)]);
    t.ok(nominate(seat(2), seat(3)));
    let opened = t.seen_named(Viewer::Public, "vote-opened");
    let voters = opened[1].get(&name!("voters")).unwrap().as_list().unwrap();
    assert!(voters.contains(&Value::Seat(seat(4))));
    // A yes does, so the next vote leaves them out.
    yes_no(&mut t, &[(0, No), (1, No), (2, No), (3, No), (4, Yes)]);
    t.ok(nominate(seat(3), seat(1)));
    assert_eq!(t.refused(vote(seat(4), Yes)), "cant-vote");
}

#[test]
fn ballot_weights_come_from_the_truth() {
    // Seat 1 counts double: two yes votes make three, a majority of five.
    let game = game(&teams(5), map(&[("needed", n("more-than-half"))]));
    let mut t = Table::at_voting(&game);
    t.ok(support::set_truth(1, "vote-weight", Value::Int(2)));
    t.ok(nominate(seat(1), seat(2)));
    yes_no(&mut t, &[(0, No), (1, Yes), (2, No), (3, Yes), (4, No)]);
    assert!(!t.alive(2));
}

#[test]
fn an_execution_can_reveal_a_fact_to_everyone() {
    let game = game(&teams(5), map(&[("reveal", n("role"))]));
    let mut t = Table::at_voting(&game);
    t.ok(execute(seat(3)));
    let known = &t.0.state().knowledge.public;
    assert!(known.iter().any(|k| k.about == Subject::Seat(seat(3))
        && k.fact == ALIVE
        && k.value == Value::Bool(false)));
    assert!(known.iter().any(|k| k.about == Subject::Seat(seat(3))
        && k.fact == ROLE
        && k.value == Value::Name(support::VILLAGE)));
}

// Outcomes -----------------------------------------------------------------------------------

#[test]
fn a_vote_that_announces_tells_everyone_who_was_chosen_and_nobody_dies() {
    let game = game(&teams(5), map(&[("outcome", n("announce"))]));
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(0)));
    yes_no(&mut t, &[(0, No), (1, Yes), (2, Yes), (3, Yes), (4, No)]);

    assert!(t.alive(0), "an announced result is no death");
    assert!(
        !t.ended(),
        "the pack's only member lives, so nobody has won"
    );
    assert_eq!(t.phase(), Some(NIGHT), "the result ends the day's voting");
    // Everyone sees who was chosen, and no execution.
    for viewer in [Viewer::Public, viewer(0), viewer(4)] {
        let chosen = t.seen_named(viewer, "chosen");
        assert_eq!(chosen.len(), 1);
        assert_eq!(chosen[0].get(&name!("seat")), Some(&Value::Seat(seat(0))));
        assert_eq!(t.seen_named(viewer, "executed"), []);
    }
}

#[test]
fn a_vote_that_announces_says_so_when_nobody_is_chosen() {
    let settings = map(&[
        ("outcome", n("announce")),
        ("kind", n("choose")),
        ("needed", n("plurality")),
    ]);
    let game = game(&teams(4), settings);
    let mut t = Table::at_voting(&game);
    for (voter, choice) in [(0, 1), (1, 0), (2, 1), (3, 0)] {
        t.ok(vote(seat(voter), Ballot::For(seat(choice))));
    }
    assert!(t.alive(0) && t.alive(1));
    for viewer in [Viewer::Public, viewer(2)] {
        assert_eq!(t.seen_named(viewer, "none-chosen").len(), 1);
        assert_eq!(t.seen_named(viewer, "no-execution"), []);
    }
}

#[test]
fn the_narrator_chooses_without_a_vote_when_the_vote_announces() {
    let game = game(&teams(5), map(&[("outcome", n("announce"))]));
    let mut t = Table::at_voting(&game);
    t.ok(execute(seat(3)));
    assert!(t.alive(3));
    assert_eq!(t.seen_named(Viewer::Public, "chosen").len(), 1);
}

#[test]
fn a_vote_that_announces_asks_whom_to_choose_rather_than_vote_out() {
    let wording = |outcome: &str, label: &str, seat: Option<u16>| {
        let game = game(&teams(5), map(&[("outcome", n(outcome))]));
        let mut t = Table::at_voting(&game);
        if seat.is_some() {
            t.ok(nominate(support::seat(1), support::seat(0)));
        }
        let view = t.0.view(seat.map_or(Viewer::Truth, viewer));
        let prompts = match seat {
            Some(_) => view.you.unwrap().prompts,
            None => view.narrator.unwrap().prompts,
        };
        let prompt = prompts.into_iter().find(|p| p.label.as_str() == label);
        prompt.unwrap().wording.key
    };
    assert_eq!(wording("execute", "vote", Some(2)), "vote-on-nominee");
    assert_eq!(wording("announce", "vote", Some(2)), "choose-nominee");
    assert_eq!(wording("execute", "execute", None), "execute-someone");
    assert_eq!(
        wording("announce", "execute", None),
        "choose-without-a-vote"
    );
}

#[test]
fn nothing_is_revealed_on_execution_unless_set() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(execute(seat(3)));
    assert!(t.0.state().knowledge.public.iter().all(|k| k.fact != ROLE));
}

// Who may do what -------------------------------------------------------------------------------

#[test]
fn the_narrator_can_record_ballots_and_nominations_for_seats() {
    let game = game(&teams(3), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(hushfire_engine::input::Input::Command(
        hushfire_engine::input::Command {
            actor: Actor::Facilitator,
            module: hushfire_stdlib::day::vote::VOTE,
            action: name!("nominate"),
            args: map(&[
                ("nominee", Value::Seat(seat(2))),
                ("by", Value::Seat(seat(1))),
            ]),
        },
    ));
    for s in 0..3 {
        t.ok(vote_for(seat(s), Yes));
    }
    assert!(!t.alive(2));
}

#[test]
fn only_whoever_runs_the_game_closes_votes_and_only_the_narrator_executes() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(2)));
    assert_eq!(t.refused(close(Actor::Seat(seat(1)))), "not-allowed");
    t.ok(close(Actor::Policy(name!("vote-timer"))));
    assert_eq!(t.refused(execute_as(Actor::Host, 3)), "not-allowed");
    assert_eq!(t.refused(resolve(Actor::Seat(seat(1)))), "not-allowed");
    t.ok(resolve(Actor::Host));
    assert_eq!(t.phase(), Some(NIGHT), "no execution, then the end check");
}

#[test]
fn closing_early_counts_missing_ballots_as_nothing() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(2)));
    yes_no(&mut t, &[(0, Yes), (1, Yes), (3, Yes)]);
    t.ok(close(Actor::Facilitator));
    assert!(!t.alive(2), "three of five is more than half");
}

// Order -----------------------------------------------------------------------------------------

#[test]
fn round_order_goes_round_the_circle_from_after_the_nominee() {
    let game = game(&teams(5), map(&[("order", n("round"))]));
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(0), seat(2)));
    let opened = t.seen_named(Viewer::Public, "vote-opened");
    assert_eq!(
        opened[0].get(&name!("voters")),
        Some(&Value::List(
            [3, 4, 0, 1, 2].map(|s| Value::Seat(seat(s))).to_vec()
        ))
    );
    assert_eq!(t.refused(vote(seat(0), Yes)), "not-your-turn");
    for s in [3, 4, 0, 1] {
        t.ok(vote(seat(s), No));
    }
    let turns: Vec<Value> = t.seen_named(Viewer::Public, "vote-turn");
    assert_eq!(
        turns,
        [3, 4, 0, 1, 2]
            .map(|s| map(&[("seat", Value::Seat(seat(s)))]))
            .to_vec()
    );
    t.ok(vote(seat(2), No));
    assert_eq!(t.seen_named(Viewer::Public, "vote-closed").len(), 1);
}

#[test]
fn changing_ballots_keeps_the_vote_open_until_it_is_closed() {
    let game = game(&teams(3), map(&[("change-votes", Value::Bool(true))]));
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(0), seat(2)));
    yes_no(&mut t, &[(0, Yes), (1, Yes), (2, No)]);
    t.ok(vote(seat(1), No));
    assert_eq!(
        t.seen_named(Viewer::Public, "vote-closed"),
        Vec::<Value>::new()
    );
    t.ok(close(Actor::Policy(name!("vote-timer"))));
    assert!(t.alive(2), "seat 1 changed to no, so one of three");
}

// Who sees ballots ------------------------------------------------------------------------------

#[test]
fn open_ballots_are_public_as_they_are_cast() {
    let game = game(&teams(3), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(0), seat(2)));
    t.ok(vote(seat(1), Yes));
    assert_eq!(
        t.seen_named(viewer(2), "ballot-cast"),
        vec![map(&[("seat", Value::Seat(seat(1))), ("vote", n("yes"))])]
    );
    assert_eq!(t.seen_named(Viewer::Public, "ballot-cast").len(), 1);
}

#[test]
fn hidden_ballots_are_seen_only_by_their_voter_until_the_vote_closes() {
    let game = game(&teams(3), map(&[("ballots", n("hidden-until-close"))]));
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(0), seat(2)));
    t.ok(vote(seat(1), Yes));

    // The voter sees their ballot; everyone sees that they voted, not how.
    assert_eq!(
        t.seen_named(viewer(1), "ballot-recorded"),
        vec![map(&[("vote", n("yes"))])]
    );
    for other in [viewer(0), viewer(2), Viewer::Public] {
        assert_eq!(t.seen_named(other, "ballot-recorded"), Vec::<Value>::new());
        assert_eq!(t.seen_named(other, "ballot-cast"), Vec::<Value>::new());
        assert_eq!(
            t.seen_named(other, "voted"),
            vec![map(&[("seat", Value::Seat(seat(1)))])]
        );
    }
    only_voters_see_their_ballots(&t);

    // At the close, every ballot is shown.
    yes_no(&mut t, &[(0, Yes), (2, No)]);
    let closed = t.seen_named(Viewer::Public, "vote-closed");
    let ballots = closed[0].get(&name!("ballots")).unwrap().as_list().unwrap();
    assert!(ballots.contains(&map(&[("seat", Value::Seat(seat(1))), ("vote", n("yes"))])));
}

#[test]
fn secret_ballots_are_never_shown_to_anyone_but_the_voter_and_the_narrator() {
    let game = game(&teams(3), map(&[("ballots", n("secret"))]));
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(0), seat(2)));
    yes_no(&mut t, &[(0, Yes), (1, Yes), (2, No)]);

    let closed = t.seen_named(Viewer::Public, "vote-closed");
    assert_eq!(closed[0].get(&name!("ballots")), None);
    assert_eq!(closed[0].get(&name!("yes")), Some(&Value::Int(2)));
    for other in [viewer(0), viewer(1), Viewer::Public] {
        assert_eq!(t.seen_named(other, "ballot-cast"), Vec::<Value>::new());
    }
    // Seat 2's own no is the only ballot seat 2 ever saw.
    assert_eq!(
        t.seen_named(viewer(2), "ballot-recorded"),
        vec![map(&[("vote", n("no"))])]
    );
    only_voters_see_their_ballots(&t);
    // The Narrator sees every ballot in the log.
    assert_eq!(t.logged(&BALLOT_RECORDED).len(), 3);
}

/// Every ballot-recorded event is visible to its voter alone (and truth viewers).
fn only_voters_see_their_ballots(t: &Table<'_>) {
    for batch in t.0.log().effective() {
        let voter = match &batch.input {
            hushfire_engine::input::Input::Command(c) => match c.actor {
                Actor::Seat(s) => Some(s),
                _ => c.args.get(&name!("seat")).and_then(Value::as_seat),
            },
            _ => None,
        };
        for event in &batch.outcomes {
            if let Event::Module {
                name, visibility, ..
            } = event
                && *name == BALLOT_RECORDED
            {
                assert_eq!(*visibility, Visibility::seat(voter.unwrap()));
            }
        }
    }
}

// Choosing between players ----------------------------------------------------------------------

fn choose(extra: &[(&str, Value)]) -> Value {
    let mut entries = vec![("kind", n("choose")), ("needed", n("plurality"))];
    entries.extend(extra.iter().cloned());
    map(&entries)
}

#[test]
fn choosing_opens_a_vote_when_the_phase_starts_and_the_most_votes_wins() {
    let game = game(&teams(5), choose(&[]));
    let mut t = Table::at_voting(&game);
    assert_eq!(t.refused(nominate(seat(1), seat(2))), "no-nominations");
    for (s, pick) in [(0, 3), (1, 3), (2, 0), (3, 0), (4, 3)] {
        t.ok(vote(seat(s), Ballot::For(seat(pick))));
    }
    assert!(!t.alive(3));
    let closed = t.seen_named(Viewer::Public, "vote-closed");
    assert_eq!(
        closed[0].get(&name!("totals")),
        Some(&Value::List(vec![
            map(&[("choice", Value::Seat(seat(0))), ("votes", Value::Int(2))]),
            map(&[("choice", Value::Seat(seat(3))), ("votes", Value::Int(3))]),
        ]))
    );
}

#[test]
fn a_timed_vote_is_counted_as_it_stands_when_time_runs_out() {
    let time_up = || Input::TimerFired {
        deadline: VOTE_TIMER,
    };
    let timed = ("seconds", Value::Int(90));
    let game = game(&teams(5), choose(std::slice::from_ref(&timed)));
    let mut t = Table::at_voting(&game);
    assert_eq!(t.0.state().deadlines[&VOTE_TIMER].seconds, 90);
    t.ok(vote(seat(0), Ballot::For(seat(3))));
    t.ok(time_up());
    assert!(!t.alive(3));

    // Everyone voting ends it, and a nominee's vote has a timer of its own each time.
    let mut t = Table::at_voting(&game);
    for s in 0..5 {
        t.ok(vote(seat(s), Ballot::For(seat((s + 1) % 5))));
    }
    assert!(t.0.state().deadlines.is_empty());
    let game = support::game(&teams(5), map(&[timed]));
    let mut t = Table::at_voting(&game);
    assert!(t.0.state().deadlines.is_empty());
    for (by, nominee) in [(0, 1), (1, 2)] {
        t.ok(nominate(seat(by), seat(nominee)));
        assert!(t.0.state().deadlines.contains_key(&VOTE_TIMER));
        t.ok(vote(seat(by), Yes));
        t.ok(time_up());
        assert!(t.0.state().deadlines.is_empty());
        assert!(t.alive(nominee));
    }
}

#[test]
fn a_tie_executes_nobody_by_default() {
    let game = game(&teams(4), choose(&[]));
    let mut t = Table::at_voting(&game);
    for (s, pick) in [(0, 1), (1, 0), (2, 1), (3, 0)] {
        t.ok(vote(seat(s), Ballot::For(seat(pick))));
    }
    assert!(t.alive(0) && t.alive(1));
    assert_eq!(t.seen_named(Viewer::Public, "no-execution").len(), 1);
}

#[test]
fn a_tie_can_be_broken_at_random_from_the_seed() {
    let game = game(&teams(4), choose(&[("ties", n("random"))]));
    let mut t = Table::at_voting(&game);
    for (s, pick) in [(0, 1), (1, 0), (2, 1), (3, 0)] {
        t.ok(vote(seat(s), Ballot::For(seat(pick))));
    }
    assert!(t.alive(0) != t.alive(1), "exactly one of the tied dies");
}

#[test]
fn skipping_can_win_a_vote_between_players() {
    let game = game(&teams(3), choose(&[("skip", Value::Bool(true))]));
    let mut t = Table::at_voting(&game);
    yes_no(&mut t, &[(0, Skip), (1, Skip), (2, Ballot::For(seat(0)))]);
    assert!(t.alive(0));
    assert_eq!(t.seen_named(Viewer::Public, "no-execution").len(), 1);
}

// Resolving at the end of the day ---------------------------------------------------------------

fn end_of_day() -> Value {
    map(&[
        ("resolve", n("end-of-day")),
        ("needed", n("at-least-half")),
        ("nominations-per-seat", Value::Int(3)),
    ])
}

#[test]
fn at_the_end_of_the_day_the_nominee_with_most_votes_is_executed() {
    let game = game(&teams(6), end_of_day());
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(2)));
    yes_no(
        &mut t,
        &[(0, Yes), (1, Yes), (2, No), (3, Yes), (4, No), (5, No)],
    );
    assert!(t.alive(2), "nobody dies until the day's voting is resolved");
    t.ok(nominate(seat(1), seat(3)));
    yes_no(
        &mut t,
        &[(0, Yes), (1, Yes), (2, Yes), (3, Yes), (4, No), (5, No)],
    );
    let leading = t.seen_named(Viewer::Public, "leading");
    assert_eq!(
        leading.last().unwrap(),
        &map(&[
            ("seats", Value::List(vec![Value::Seat(seat(3))])),
            ("votes", Value::Int(4)),
        ])
    );
    t.ok(resolve(Actor::Facilitator));
    assert!(t.alive(2));
    assert!(!t.alive(3));
}

#[test]
fn a_tie_at_the_top_at_the_end_of_the_day_executes_nobody() {
    let game = game(&teams(6), end_of_day());
    let mut t = Table::at_voting(&game);
    for nominee in [2, 3] {
        t.ok(nominate(seat(1), seat(nominee)));
        yes_no(
            &mut t,
            &[(0, Yes), (1, Yes), (2, Yes), (3, No), (4, No), (5, No)],
        );
    }
    t.ok(resolve(Actor::Facilitator));
    assert!(t.alive(2) && t.alive(3));
    assert_eq!(t.seen_named(Viewer::Public, "no-execution").len(), 1);
}

#[test]
fn a_seat_nominated_twice_with_the_same_votes_doesnt_tie_with_itself() {
    let settings = map(&[
        ("resolve", n("end-of-day")),
        ("needed", n("at-least-half")),
        ("nominations-per-seat", Value::Int(2)),
        ("nominations-per-nominee", Value::Int(2)),
    ]);
    let game = game(&teams(6), settings);
    let mut t = Table::at_voting(&game);
    for _ in 0..2 {
        t.ok(nominate(seat(1), seat(2)));
        yes_no(
            &mut t,
            &[(0, Yes), (1, Yes), (2, No), (3, Yes), (4, No), (5, No)],
        );
    }
    assert_eq!(t.seen_named(Viewer::Public, "leading").len(), 1);
    t.ok(resolve(Actor::Facilitator));
    assert!(!t.alive(2));
}

#[test]
fn voting_is_over_once_resolved() {
    let game = game(&teams(6), end_of_day());
    let mut t = Table::at_voting(&game);
    t.ok(resolve(Actor::Facilitator));
    assert_eq!(t.phase(), Some(NIGHT));
}

// Helpers ---------------------------------------------------------------------------------------

fn execute_as(actor: Actor, target: u16) -> hushfire_engine::input::Input {
    hushfire_engine::input::Input::Command(hushfire_engine::input::Command {
        actor,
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

// Snapshots -------------------------------------------------------------------------------------

/// What a voter and a spectator see of a day with secret ballots, round order and a dead vote.
#[test]
fn projections_of_a_secret_round_vote() {
    let settings = map(&[
        ("ballots", n("secret")),
        ("order", n("round")),
        ("dead-votes", n("once")),
    ]);
    let game = game(&teams(4), settings);
    let mut t = Table::at_voting(&game);
    t.ok(execute(seat(3)));
    next_day(&mut t);
    t.ok(nominate(seat(1), seat(0)));
    yes_no(&mut t, &[(1, Yes), (2, No), (3, Yes), (0, No)]);
    for (label, v) in [("voter", viewer(2)), ("public", Viewer::Public)] {
        insta::assert_json_snapshot!(label, t.0.project(v));
    }
}

// Abilities that react to an execution --------------------------------------------------------

/// The test game with one ability, held by the village or by the game itself.
fn reacting(held_by_village: bool, ability: &serde_json::Value) -> Game {
    let id = ability["id"].clone();
    let (village, game) = if held_by_village {
        (json!([id]), json!([]))
    } else {
        (json!([]), json!([id]))
    };
    let rules = json!({
        "roles": { "pack": {}, "village": { "abilities": village } },
        "abilities": [{ "ability": ability }],
        "game-abilities": game,
        "decls": { "events": { "howl": "public", "whisper": "seats" } },
    });
    let rules = Rules::compile(serde_json::from_value(rules).unwrap()).unwrap();
    game_with(Vote::with_rules(Arc::new(rules)), &teams(6), Value::Unit)
}

/// A test on one field of the event that set an ability off.
fn event_is(field: &str, op: &str, value: &serde_json::Value) -> serde_json::Value {
    json!({ "cmp": [{ "field": { "of": "event", "field": field } }, op, value] })
}

/// What everyone was told about who is alive, in order.
fn lives(t: &Table<'_>) -> Vec<(SeatId, bool)> {
    let outcomes = t.0.log().batches().iter().flat_map(|batch| &batch.outcomes);
    let told = outcomes.filter_map(|event| match event {
        Event::Announced {
            about: Subject::Seat(seat),
            fact,
            value,
        } if *fact == ALIVE => Some((*seat, value.as_bool()?)),
        _ => None,
    });
    told.collect()
}

#[test]
fn an_ability_can_react_to_any_death_to_being_voted_out_or_to_other_deaths() {
    let execution = json!({ "name": "execution" });
    for (filter, howls) in [
        (json!("true"), 1),
        (event_is("cause", "eq", &execution), 1),
        (event_is("cause", "ne", &execution), 0),
    ] {
        let game = reacting(
            false,
            &json!({
                "id": "mourning",
                "trigger": { "event": { "event": "death", "filter": filter } },
                "body": [{ "emit": { "event": "howl" } }],
            }),
        );
        let mut t = Table::at_voting(&game);
        t.ok(execute(seat(2)));
        assert_eq!(t.seen_named(Viewer::Public, "howl").len(), howls);
        assert_eq!(lives(&t), [(seat(2), false)]);
    }
}

#[test]
fn a_seat_can_take_another_with_it_when_its_voted_out() {
    let game = reacting(
        true,
        &json!({
            "id": "grudge",
            // It's already dead when the event comes.
            "options": { "flags": { "dead-ok": true } },
            "trigger": { "event": { "event": "death", "filter": event_is("victim", "eq", &json!("me")) } },
            "body": [
                { "kill": { "target": { "lit": { "seat": 5 } }, "cause": "grudge" } },
                { "emit": { "event": "whisper", "to": { "of": ["me"] } } },
            ],
        }),
    );
    let mut t = Table::at_voting(&game);
    t.ok(execute(seat(2)));
    // Seat 5 has the same ability, and whispers too when it dies.
    assert_eq!(lives(&t), [(seat(2), false), (seat(5), false)]);
    for heard in [2, 5] {
        assert_eq!(t.seen_named(viewer(heard), "whisper").len(), 1);
    }
    for quiet in [Viewer::Public, viewer(0), viewer(1)] {
        assert_eq!(t.seen_named(quiet, "whisper"), []);
    }
}

#[test]
fn an_ability_can_stop_an_execution_from_killing() {
    let game = reacting(
        true,
        &json!({
            "id": "pardon",
            "trigger": { "intercept": { "event": "death", "filter": event_is("victim", "eq", &json!("me")) } },
            "body": ["cancel"],
        }),
    );
    let mut t = Table::at_voting(&game);
    t.ok(execute(seat(2)));
    assert!(t.alive(2));
    assert_eq!(lives(&t), []);
    assert_eq!(t.seen_named(Viewer::Public, "executed").len(), 1);
    assert_eq!(t.phase(), Some(NIGHT), "the day is over all the same");
}

// Secret ballots and dead players' one vote -----------------------------------------------------

/// Plays a day with secret ballots in which dead seat 4 votes yes or no in a first vote that
/// fails, with seat 3 voting the other way so the totals match, then opens a second vote.
fn after_a_secret_dead_vote(game: &Game, dead_says_yes: bool) -> Table<'_> {
    let mut t = Table::at_voting(game);
    t.ok(execute(seat(4)));
    next_day(&mut t);
    t.ok(nominate(seat(1), seat(2)));
    let (three, four) = if dead_says_yes { (No, Yes) } else { (Yes, No) };
    let ballots = [(0, No), (1, No), (2, No), (3, three), (4, four)];
    vote_in_turn(&mut t, &ballots);
    t.ok(nominate(seat(2), seat(3)));
    t
}

/// Casts each seat's ballot, in the order the last vote's turns call for.
fn vote_in_turn(t: &mut Table<'_>, ballots: &[(u16, Ballot)]) {
    let opened = t.seen_named(Viewer::Public, "vote-opened");
    let voters = opened.last().unwrap().get(&name!("voters")).unwrap();
    for voter in voters.as_list().unwrap() {
        let voter = voter.as_seat().unwrap();
        let (_, ballot) = ballots.iter().find(|(s, _)| seat(*s) == voter).unwrap();
        t.ok(vote(voter, *ballot));
    }
}

/// With secret ballots, nobody but the voter and the Narrator learns that a dead player's one
/// vote was spent: everyone else's view is the same whether they voted yes or no.
#[test]
fn a_secret_ballot_never_shows_whether_a_dead_vote_was_spent() {
    for order in ["together", "round"] {
        let settings = map(&[
            ("ballots", n("secret")),
            ("order", n(order)),
            ("dead-votes", n("once")),
        ]);
        let game = game(&teams(5), settings);
        let spent = after_a_secret_dead_vote(&game, true);
        let kept = after_a_secret_dead_vote(&game, false);
        for v in [Viewer::Public, viewer(0), viewer(2)] {
            assert_eq!(
                serde_json::to_value(spent.0.project(v)).unwrap(),
                serde_json::to_value(kept.0.project(v)).unwrap(),
                "{v:?} could tell a dead vote was spent ({order} order)",
            );
        }
    }
}

/// The spent vote still can't be used: the dead player may only vote no, and only they learn
/// why a yes was refused.
#[test]
fn a_spent_dead_vote_under_secret_ballots_allows_only_a_no() {
    let settings = map(&[("ballots", n("secret")), ("dead-votes", n("once"))]);
    let game = game(&teams(5), settings);
    let mut t = after_a_secret_dead_vote(&game, true);
    assert_eq!(t.refused(vote(seat(4), Yes)), "dead-vote-spent");
    t.ok(vote(seat(4), No));
}

/// Even where ballots can be changed, a spent dead voter has nothing to change to: once they've
/// cast the ballot that doesn't count, nothing more is asked of them.
#[test]
fn a_spent_dead_voter_is_asked_once_even_when_ballots_can_change() {
    let settings = map(&[
        ("ballots", n("secret")),
        ("dead-votes", n("once")),
        ("change-votes", Value::Bool(true)),
    ]);
    let game = game(&teams(5), settings);
    let mut t = Table::at_voting(&game);
    t.ok(execute(seat(4)));
    next_day(&mut t);
    t.ok(nominate(seat(1), seat(2)));
    vote_in_turn(&mut t, &[(0, No), (1, No), (2, No), (3, No), (4, Yes)]);
    t.ok(close(Actor::Policy(name!("vote-timer"))));
    t.ok(nominate(seat(2), seat(3)));
    let vote_prompt = |t: &Table<'_>| {
        let you = t.0.view(viewer(4)).you.unwrap();
        you.prompts.into_iter().find(|p| p.label.as_str() == "vote")
    };
    assert!(vote_prompt(&t).is_some());
    t.ok(vote(seat(4), No));
    assert_eq!(vote_prompt(&t), None);
}
