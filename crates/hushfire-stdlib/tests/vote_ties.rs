//! Settling a tied vote with a second vote, or with the Narrator's pick.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod support;

use hushfire_engine::deadline::DeadlineChange;
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::SeatId;
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::module::{Module, Unattended};
use hushfire_engine::name;
use hushfire_engine::projection::Projection;
use hushfire_engine::screen::prompt::{Answer, Prompt, PromptKind};
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::day::vote::{
    Ballot, VOTE_TIMER, Vote, break_tie, close, nominate, resolve, vote,
};
use support::{Table, game, map, n, seat, teams, viewer};

fn choose(ties: &str, more: &[(&str, Value)]) -> Value {
    let mut settings = vec![
        ("kind", n("choose")),
        ("needed", n("plurality")),
        ("ties", n(ties)),
    ];
    settings.extend_from_slice(more);
    map(&settings)
}

/// Seats vote for these seats, in order from the first.
fn picks(t: &mut Table<'_>, picks: &[u16]) {
    for (s, pick) in (0..).zip(picks) {
        t.ok(vote(seat(s), Ballot::For(seat(*pick))));
    }
}

fn list(seats: &[u16]) -> Value {
    Value::List(seats.iter().map(|s| Value::Seat(seat(*s))).collect())
}

fn prompt(t: &Table<'_>, who: Viewer, label: &str) -> Option<Prompt> {
    let view = t.0.view(who);
    let prompts = match who {
        Viewer::Truth => view.narrator.unwrap().prompts,
        _ => view.you.unwrap().prompts,
    };
    prompts.into_iter().find(|p| p.label.as_str() == label)
}

fn offers(prompt: &Prompt, s: SeatId) -> bool {
    assert!(matches!(prompt.kind, PromptKind::ChooseSeats { .. }));
    prompt.accepts(&Answer::Seats(vec![s]))
}

fn count(t: &Table<'_>, event: &str) -> usize {
    t.seen_named(Viewer::Public, event).len()
}

#[test]
fn a_tie_goes_to_a_second_vote_between_the_tied() {
    let game = game(&teams(5), choose("runoff", &[]));
    let mut t = Table::at_voting(&game);
    picks(&mut t, &[1, 0, 1, 0, 2]);

    assert!(t.alive(0) && t.alive(1), "nobody is out yet");
    assert_eq!(count(&t, "no-execution"), 0);
    for who in [Viewer::Public, viewer(4)] {
        let opened = t.seen_named(who, "vote-opened");
        assert_eq!(opened[1].get(&name!("among")), Some(&list(&[0, 1])));
    }
    let ballot = prompt(&t, viewer(4), "vote").unwrap();
    assert!(offers(&ballot, seat(0)) && offers(&ballot, seat(1)));
    assert!(!offers(&ballot, seat(2)), "only the tied");
    assert_eq!(ballot.wording.key, "vote-again");
    assert_eq!(t.refused(vote(seat(4), Ballot::For(seat(2)))), "bad-ballot");

    picks(&mut t, &[1, 0, 1, 1, 1]);
    assert!(t.alive(0) && !t.alive(1));
    assert_eq!(count(&t, "executed"), 1);
}

#[test]
fn a_second_tie_puts_nobody_out() {
    let game = game(&teams(4), choose("runoff", &[]));
    let mut t = Table::at_voting(&game);
    for round in 1..=2 {
        assert_eq!(count(&t, "vote-opened"), round);
        picks(&mut t, &[1, 0, 1, 0]);
    }
    assert!(t.alive(0) && t.alive(1));
    assert_eq!(count(&t, "vote-opened"), 2);
    assert_eq!(count(&t, "no-execution"), 1);
}

#[test]
fn a_runoff_goes_to_the_most_votes_whatever_the_first_vote_took() {
    let settings = map(&[
        ("kind", n("choose")),
        ("needed", Value::Int(2)),
        ("ties", n("runoff")),
    ]);
    let game = game(&teams(5), settings);
    let mut t = Table::at_voting(&game);
    picks(&mut t, &[1, 0, 1, 0, 2]);
    let opened = t.seen_named(Viewer::Public, "vote-opened");
    assert_eq!(opened[1].get(&name!("needed")), Some(&n("plurality")));

    t.ok(vote(seat(0), Ballot::For(seat(1))));
    t.ok(close(Actor::Facilitator));
    assert!(!t.alive(1), "one vote is the most");
}

#[test]
fn a_second_vote_has_its_whole_time() {
    let timed = ("seconds", Value::Int(60));
    let game = game(&teams(4), choose("runoff", &[timed]));
    let time_up = || Input::TimerFired {
        deadline: VOTE_TIMER,
    };
    let mut t = Table::at_voting(&game);
    picks(&mut t, &[1, 0]);
    t.ok(time_up());
    assert_eq!(count(&t, "vote-opened"), 2);
    assert_eq!(t.0.state().deadlines[&VOTE_TIMER].seconds, 60);
    t.ok(vote(seat(2), Ballot::For(seat(0))));
    t.ok(time_up());
    assert!(!t.alive(0));

    // Closed early, the first vote's timer doesn't carry over.
    let mut t = Table::at_voting(&game);
    picks(&mut t, &[1, 0, 1, 0]);
    let Projection::Public(view) = t.0.project(Viewer::Public) else {
        panic!("the public's view");
    };
    let set = view.events.iter().filter(|event| {
        let PlayerEvent::Deadline {
            deadline, change, ..
        } = event
        else {
            return false;
        };
        *deadline == VOTE_TIMER && matches!(change, DeadlineChange::Set { .. })
    });
    assert_eq!(set.count(), 2, "set afresh");
}

#[test]
fn the_days_tied_leaders_go_to_a_second_vote() {
    let settings = |ties| {
        map(&[
            ("resolve", n("end-of-day")),
            ("needed", n("at-least-half")),
            ("nominations-per-seat", Value::Int(3)),
            ("ties", n(ties)),
        ])
    };
    let game = game(&teams(6), settings("runoff"));
    let mut t = Table::at_voting(&game);
    tied_leaders(&mut t);
    t.ok(resolve(Actor::Facilitator));

    assert!(t.alive(2) && t.alive(3));
    assert_eq!(t.refused(nominate(seat(0), seat(4))), "vote-in-progress");
    assert_eq!(t.refused(vote(seat(0), Ballot::Yes)), "bad-ballot");
    picks(&mut t, &[2, 2, 3, 2, 2, 3]);
    assert!(!t.alive(2) && t.alive(3));

    let game = support::game(&teams(6), settings("narrator"));
    let mut t = Table::at_voting(&game);
    tied_leaders(&mut t);
    t.ok(resolve(Actor::Facilitator));
    assert_eq!(t.refused(nominate(seat(0), seat(4))), "tie-to-break");
    assert_eq!(prompt(&t, viewer(0), "nominate"), None);
    t.ok(break_tie(Some(seat(3))));
    assert!(t.alive(2) && !t.alive(3));
}

/// Seats 2 and 3 are nominated, and both get three votes.
fn tied_leaders(t: &mut Table<'_>) {
    for nominee in [2, 3] {
        t.ok(nominate(seat(1), seat(nominee)));
        for s in 0..6 {
            t.ok(vote(seat(s), if s < 3 { Ballot::Yes } else { Ballot::No }));
        }
    }
}

#[test]
fn the_narrator_breaks_a_tie_and_only_they_are_asked() {
    let game = game(&teams(5), choose("narrator", &[]));
    let mut t = Table::at_voting(&game);
    assert_eq!(t.refused(break_tie(None)), "vote-in-progress");
    picks(&mut t, &[1, 0, 1, 0, 2]);

    for who in [Viewer::Public, viewer(2)] {
        let tied = t.seen_named(who, "vote-tied");
        assert_eq!(tied, [map(&[("seats", list(&[0, 1]))])]);
    }
    let ask = prompt(&t, Viewer::Truth, "break-tie").unwrap();
    assert!(offers(&ask, seat(0)) && offers(&ask, seat(1)));
    assert!(!offers(&ask, seat(2)));
    assert!(ask.pass.is_some(), "or nobody");
    for s in 0..5 {
        assert_eq!(prompt(&t, viewer(s), "break-tie"), None);
        let mut pick = break_tie(Some(seat(0)));
        if let Input::Command(command) = &mut pick {
            command.actor = Actor::Seat(seat(s));
        }
        assert_eq!(t.refused(pick), "not-allowed");
    }
    assert_eq!(t.refused(break_tie(Some(seat(2)))), "bad-target");
    t.ok(break_tie(Some(seat(0))));
    assert!(!t.alive(0) && t.alive(1));
}

#[test]
fn the_narrator_can_let_the_tied_be() {
    let game = game(&teams(4), choose("narrator", &[]));
    for spare in [break_tie(None), resolve(Actor::Facilitator)] {
        let mut t = Table::at_voting(&game);
        picks(&mut t, &[1, 0, 1, 0]);
        t.ok(spare);
        assert!(t.alive(0) && t.alive(1));
        assert_eq!(count(&t, "no-execution"), 1);
    }
}

#[test]
fn without_a_narrator_a_tie_puts_nobody_out() {
    let vote = Vote::default();
    let narrator = choose("narrator", &[("seconds", Value::Int(60))]);
    assert!(matches!(
        vote.unattended(&narrator),
        Unattended::NeedsNarrator(_)
    ));
    let settled = vote.without_narrator(&narrator).unwrap();
    assert_eq!(settled, choose("no-one", &[("seconds", Value::Int(60))]));
    assert!(matches!(vote.unattended(&settled), Unattended::Ends(_)));
    for ties in ["no-one", "random", "runoff"] {
        assert_eq!(vote.without_narrator(&choose(ties, &[])), None);
    }
}
