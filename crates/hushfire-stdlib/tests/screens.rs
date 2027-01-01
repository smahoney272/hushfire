//! What the day modules put on screens, and who sees it.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod support;

use hushfire_engine::id::SeatId;
use hushfire_engine::input::Input;
use hushfire_engine::screen::message::PromptAnswer;
use hushfire_engine::screen::prompt::{Answer, Prompt, PromptKind};
use hushfire_engine::screen::view::{self, Pick, Status};
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::day::vote::{Ballot, execute, nominate, vote};
use support::{DAY_TIMER, Table, game, map, n, seat, set_truth, teams, viewer};

fn table(t: &Table<'_>) -> view::Table {
    t.0.view(Viewer::Public).table
}

fn prompts(t: &Table<'_>, who: Viewer) -> Vec<Prompt> {
    let view = t.0.view(who);
    match who {
        Viewer::Truth => view.narrator.unwrap().prompts,
        _ => view.you.unwrap().prompts,
    }
}

fn prompt(t: &Table<'_>, who: Viewer, label: &str) -> Option<Prompt> {
    prompts(t, who)
        .into_iter()
        .find(|p| p.label.as_str() == label)
}

/// The Narrator presses a button. Returns the reason if it's refused.
fn press(t: &mut Table<'_>, prompt: &Prompt) -> Result<(), String> {
    let answer = PromptAnswer {
        prompt: prompt.id.clone(),
        for_seat: None,
        answer: Answer::Acknowledge,
    };
    match t.0.answer(Viewer::Truth, &answer) {
        Ok(_) => Ok(()),
        Err(error) => Err(error.reason().to_string()),
    }
}

#[test]
fn the_deadline_follows_the_narrators_changes_and_a_double_tap_counts_once() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::started(&game);
    let deadline = |t: &Table<'_>| {
        let found = table(t).deadlines;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, DAY_TIMER);
        (found[0].seconds, found[0].paused)
    };
    assert_eq!(table(&t).day, Some(1));
    assert_eq!(deadline(&t), (300, false));

    let extend = prompt(&t, Viewer::Truth, "extend").unwrap();
    press(&mut t, &extend).unwrap();
    assert_eq!(press(&mut t, &extend), Err("prompt-closed".to_owned()));
    assert_eq!(deadline(&t), (360, false));

    let pause = prompt(&t, Viewer::Truth, "pause").unwrap();
    press(&mut t, &pause).unwrap();
    assert_eq!(deadline(&t), (360, true));
    assert_eq!(prompt(&t, Viewer::Truth, "pause"), None);
    let resume = prompt(&t, Viewer::Truth, "resume").unwrap();
    press(&mut t, &resume).unwrap();
    assert_eq!(deadline(&t), (360, false));

    // No player has any of these, and the deadline goes with its phase.
    assert_eq!(prompts(&t, viewer(1)), vec![]);
    t.ok(Input::TimerFired {
        deadline: DAY_TIMER,
    });
    assert_eq!(table(&t).deadlines, vec![]);
    assert_eq!(table(&t).day, Some(1));
}

#[test]
fn a_nominee_is_voted_on_with_the_votes_still_needed() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::at_voting(&game);
    let nominate_prompt = prompt(&t, viewer(1), "nominate").unwrap();
    assert!(matches!(
        nominate_prompt.kind,
        PromptKind::ChooseSeats { .. }
    ));
    t.ok(nominate(seat(1), seat(2)));
    t.ok(vote(seat(3), Ballot::Yes));

    let open = table(&t).vote.unwrap();
    assert_eq!((open.nominee, open.by), (Some(seat(2)), Some(seat(1))));
    assert_eq!(
        (open.rule.as_str(), open.needed),
        ("more-than-half", Some(3))
    );
    assert!(open.open);
    let ballot = prompt(&t, viewer(0), "vote").unwrap();
    assert_eq!(ballot.kind, PromptKind::YesNo);
    assert_eq!(prompt(&t, viewer(3), "vote"), None, "they've voted");

    for s in [0, 1, 2, 4] {
        t.ok(vote(seat(s), Ballot::No));
    }
    assert!(!table(&t).vote.unwrap().open);
    // Seat 1 has had its nomination, and nobody can nominate seat 2 again.
    assert_eq!(prompt(&t, viewer(1), "nominate"), None);
    let again = prompt(&t, viewer(3), "nominate").unwrap();
    assert!(!again.accepts(&Answer::Seats(vec![seat(2)])));
}

#[test]
fn a_hidden_vote_weight_never_shows_while_the_vote_is_open() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(set_truth(3, "vote-weight", Value::Int(3)));
    t.ok(nominate(seat(1), seat(2)));
    t.ok(vote(seat(3), Ballot::Yes));
    let totals = table(&t).vote.unwrap().totals;
    assert_eq!(totals.len(), 1);
    assert_eq!((totals[0].pick, totals[0].votes), (Pick::Yes, 1));
}

#[test]
fn a_secret_ballot_shows_only_on_its_voters_own_screen() {
    let settings = map(&[
        ("ballots", n("secret")),
        ("change-votes", Value::Bool(true)),
    ]);
    let game = game(&teams(5), settings);
    let mut t = Table::at_voting(&game);
    t.ok(nominate(seat(1), seat(2)));
    t.ok(vote(seat(3), Ballot::Yes));
    let open = table(&t).vote.unwrap();
    assert!(open.ballots.iter().all(|b| b.pick.is_none()));
    assert_eq!(open.totals, vec![]);
    let current = |s| prompt(&t, viewer(s), "vote").unwrap().current;
    assert_eq!(current(3), Some(Answer::YesNo(true)));
    assert_eq!(current(0), None);
}

#[test]
fn a_dead_players_last_vote_is_a_badge_until_its_spent() {
    let game = game(&teams(7), map(&[("dead-votes", n("once"))]));
    let mut t = Table::at_voting(&game);
    let badges = |t: &Table<'_>, s: u16| {
        let seats = table(t).seats;
        seats[usize::from(s)].badges.clone()
    };
    assert_eq!(badges(&t, 4), vec![]);
    t.ok(execute(seat(4)));
    assert!(!table(&t).seats[4].alive);
    assert_eq!(badges(&t, 4)[0].key, "votes-left");
    for _ in 0..2 {
        t.ok(Input::Advance {
            by: hushfire_engine::input::Actor::Facilitator,
        });
    }
    t.ok(nominate(seat(1), seat(2)));
    for s in [0, 1, 2, 3, 5, 6] {
        t.ok(vote(seat(s), Ballot::No));
    }
    t.ok(vote(seat(4), Ballot::Yes));
    assert!(!table(&t).vote.unwrap().open);
    assert_eq!(badges(&t, 4), vec![]);
}

#[test]
fn the_narrator_can_declare_a_winner_where_the_rules_name_the_teams() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::at_voting(&game);
    // The voting phase's end check has no rules, so it knows no teams to offer.
    assert_eq!(prompt(&t, Viewer::Truth, "declare"), None);
    t.ok(execute(SeatId(0)));
    let end = table(&t);
    assert_eq!(end.status, Status::Ended);
    assert_eq!(end.winner.unwrap().as_str(), "village");
}
