//! Exile: a show of support, called by anyone, that kills its nominee without executing them. Only
//! a seat whose drop-in role the table was told can be called. Who can and can't see each part of
//! it.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod support;

use hushfire_engine::id::SeatId;
use hushfire_engine::input::Actor;
use hushfire_engine::name;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::day::vote::{
    Ballot, call_exile, call_exile_for, close, nominate, support as back, support_for, vote,
};
use support::{Table, VOTING, death_told, game, map, n, seat, set_truth, teams, traveller, viewer};

/// Six seats, seat 0 the pack's only member, with exile allowed.
fn six(more: &[(&str, Value)]) -> hushfire_engine::engine::Game {
    let mut settings = vec![("exile", Value::Bool(true))];
    settings.extend(more.iter().cloned());
    game(&teams(6), map(&settings))
}

/// At voting, with seats 2 to 5 travellers: the table was told their drop-in roles. Seats 0 and 1
/// were dealt their roles at the start.
fn table(game: &hushfire_engine::engine::Game) -> Table<'_> {
    let mut t = Table::at_voting(game);
    for s in 2..6 {
        t.ok(traveller(s));
    }
    t
}

fn backs(t: &mut Table<'_>, yes: &[u16]) {
    for s in 0..6 {
        t.ok(back(seat(s), yes.contains(&s)));
    }
}

/// Seat `s` dies, and the table is told.
fn dead(t: &mut Table<'_>, s: u16) {
    t.ok(set_truth(s, "alive", Value::Bool(false)));
    t.ok(death_told(s));
}

/// Seat `s` dies, and nobody is told.
fn hidden_dead(t: &mut Table<'_>, s: u16) {
    t.ok(set_truth(s, "alive", Value::Bool(false)));
}

#[test]
fn exile_is_off_unless_the_settings_allow_it() {
    let game = game(&teams(6), Value::Unit);
    let mut t = table(&game);
    assert_eq!(t.refused(call_exile(seat(1), seat(2))), "no-exile");
}

#[test]
fn half_of_every_player_dead_or_alive_exiles_the_nominee_without_executing_them() {
    let game = six(&[]);
    let mut t = table(&game);
    dead(&mut t, 5);
    // A dead player calls it, and every seat at the table may support it.
    t.ok(call_exile(seat(5), seat(2)));
    let called = t.seen_named(Viewer::Public, "exile-called");
    let everyone: Vec<Value> = (0..6).map(|s| Value::Seat(seat(s))).collect();
    assert_eq!(
        called,
        [map(&[
            ("nominee", Value::Seat(seat(2))),
            ("by", Value::Seat(seat(5))),
            ("supporters", Value::List(everyone)),
        ])]
    );
    backs(&mut t, &[1, 3, 5]);

    assert!(!t.alive(2), "three of six is half, which passes");
    let closed = t.seen_named(Viewer::Public, "exile-closed");
    assert_eq!(closed[0].get(&name!("support")), Some(&Value::Int(3)));
    assert_eq!(closed[0].get(&name!("needed")), Some(&Value::Int(3)));
    assert_eq!(closed[0].get(&name!("passed")), Some(&Value::Bool(true)));
    assert_eq!(t.seen_named(Viewer::Public, "exiled").len(), 1);
    // It isn't the day's execution: voting goes on.
    assert_eq!(t.seen_named(Viewer::Public, "executed"), []);
    assert_eq!(t.phase(), Some(VOTING));
    t.ok(nominate(seat(1), seat(4)));
}

#[test]
fn less_than_half_leaves_the_nominee_alive() {
    let game = six(&[]);
    let mut t = table(&game);
    t.ok(call_exile(seat(1), seat(2)));
    backs(&mut t, &[1, 3]);
    assert!(t.alive(2));
    let closed = t.seen_named(Viewer::Public, "exile-closed");
    assert_eq!(closed[0].get(&name!("passed")), Some(&Value::Bool(false)));
    assert_eq!(t.seen_named(Viewer::Public, "exiled"), []);
}

#[test]
fn each_player_is_called_for_exile_once_a_day_and_a_day_can_have_many() {
    let game = six(&[]);
    let mut t = table(&game);
    t.ok(call_exile(seat(1), seat(2)));
    backs(&mut t, &[]);
    assert_eq!(t.refused(call_exile(seat(3), seat(2))), "already-called");
    // The same caller may call again, and it uses none of their nominations.
    t.ok(call_exile(seat(1), seat(3)));
    backs(&mut t, &[0, 1, 2]);
    assert!(!t.alive(3));
    t.ok(call_exile(seat(1), seat(4)));
    backs(&mut t, &[0, 1, 2]);
    assert!(!t.alive(4));
    t.ok(nominate(seat(1), seat(5)));
}

#[test]
fn only_the_living_can_be_called_for_exile() {
    let game = six(&[]);
    let mut t = table(&game);
    dead(&mut t, 2);
    assert_eq!(t.refused(call_exile(seat(1), seat(2))), "bad-nominee");
}

#[test]
fn a_death_nobody_was_told_of_is_called_for_exile_as_the_living_are() {
    let game = six(&[]);
    let mut t = table(&game);
    hidden_dead(&mut t, 2);
    t.ok(call_exile(seat(1), seat(2)));
    backs(&mut t, &[0, 1, 2]);
    let exiled = t.seen_named(Viewer::Public, "exiled");
    assert_eq!(exiled, [map(&[("seat", Value::Seat(seat(2)))])]);
    assert!(
        t.known(Viewer::Public)
            .contains(&(seat(2), name!("alive"), Value::Bool(false))),
        "the table is told the exiled seat is dead"
    );
}

#[test]
fn an_exile_and_a_vote_are_never_open_together() {
    let game = six(&[]);
    let mut t = table(&game);
    t.ok(call_exile(seat(1), seat(2)));
    assert_eq!(t.refused(nominate(seat(3), seat(4))), "vote-in-progress");
    // Support isn't a ballot.
    assert_eq!(t.refused(vote(seat(3), Ballot::Yes)), "not-a-vote");
    backs(&mut t, &[]);
    t.ok(nominate(seat(3), seat(4)));
    assert_eq!(t.refused(call_exile(seat(1), seat(5))), "vote-in-progress");
    assert_eq!(t.refused(back(seat(3), true)), "no-exile-open");
}

#[test]
fn support_ignores_weights_and_spends_no_dead_vote() {
    let game = six(&[("dead-votes", n("once"))]);
    let mut t = table(&game);
    t.ok(set_truth(1, "vote-weight", Value::Int(3)));
    dead(&mut t, 5);
    t.ok(call_exile(seat(1), seat(2)));
    backs(&mut t, &[1, 5]);
    assert!(
        t.alive(2),
        "two supporters, however much their ballots weigh, aren't half"
    );
    // The dead player's support didn't spend their one vote.
    t.ok(nominate(seat(1), seat(3)));
    t.ok(vote(seat(5), Ballot::Yes));
}

#[test]
fn support_is_shown_to_everyone_even_when_ballots_are_secret() {
    let game = six(&[("ballots", n("secret"))]);
    let mut t = table(&game);
    dead(&mut t, 5);
    t.ok(call_exile(seat(1), seat(2)));
    backs(&mut t, &[1, 3, 5]);
    for viewer in [Viewer::Public, viewer(0), viewer(2), viewer(5)] {
        let given = t.seen_named(viewer, "support-given");
        assert_eq!(given.len(), 6);
        assert_eq!(
            given[1],
            map(&[
                ("seat", Value::Seat(seat(1))),
                ("support", Value::Bool(true))
            ])
        );
        for event in ["exile-called", "exile-closed", "exiled"] {
            assert_eq!(t.seen_named(viewer, event).len(), 1, "{event}");
        }
    }
}

#[test]
fn the_narrator_calls_for_a_player_records_support_and_closes_early() {
    let game = six(&[]);
    let mut t = table(&game);
    t.ok(call_exile_for(Some(seat(4)), seat(2)));
    assert_eq!(
        t.seen_named(Viewer::Public, "exile-called")[0].get(&name!("by")),
        Some(&Value::Seat(seat(4)))
    );
    for s in [0, 1, 4] {
        t.ok(support_for(seat(s), true));
    }
    // Those who said nothing didn't support it.
    t.ok(close(Actor::Facilitator));
    assert!(!t.alive(2));
    t.ok(call_exile_for(None, seat(3)));
    assert_eq!(
        t.seen_named(Viewer::Public, "exile-called")[1].get(&name!("by")),
        None
    );
    t.ok(close(Actor::Facilitator));
    assert!(t.alive(3), "nobody supported it");
    assert_eq!(t.refused(call_exile_for(None, SeatId(9))), "bad-nominee");
}

#[test]
fn players_are_offered_an_exile_and_asked_for_their_support() {
    let game = six(&[]);
    let mut t = table(&game);
    dead(&mut t, 5);
    let prompt = |t: &Table<'_>, s: u16, label: &str| {
        let you = t.0.view(viewer(s)).you.unwrap();
        you.prompts.into_iter().find(|p| p.label.as_str() == label)
    };
    assert!(prompt(&t, 5, "exile").is_some(), "the dead may call one");
    t.ok(call_exile(seat(5), seat(2)));
    assert!(prompt(&t, 1, "exile").is_none(), "not while one is open");
    let asked = prompt(&t, 5, "support").unwrap();
    assert_eq!(asked.wording.key, "support-exile");
    t.ok(back(seat(5), true));
    assert!(
        prompt(&t, 5, "support").is_none(),
        "once given, it isn't asked again"
    );
}

#[test]
fn the_table_shows_an_exile_like_a_vote_with_its_own_rule() {
    let game = six(&[]);
    let mut t = table(&game);
    t.ok(call_exile(seat(1), seat(2)));
    t.ok(back(seat(1), true));
    t.ok(back(seat(3), false));
    let exile = t.0.view(Viewer::Public).table.vote.unwrap();
    assert_eq!(exile.nominee, Some(seat(2)));
    assert_eq!(exile.voters.len(), 6, "every seat may support it");
    assert_eq!((exile.rule.as_str(), exile.needed), ("exile", Some(3)));
    assert_eq!(exile.ballots.len(), 2);
    assert!(exile.open);
}

#[test]
fn the_narrator_is_offered_an_exile_and_its_closing() {
    let game = six(&[]);
    let mut t = table(&game);
    let offered = |t: &Table<'_>| {
        let narrator = t.0.view(Viewer::Truth).narrator.unwrap();
        narrator
            .prompts
            .into_iter()
            .map(|p| p.wording.key.clone())
            .collect::<Vec<_>>()
    };
    assert!(offered(&t).contains(&"call-exile".to_owned()));
    t.ok(call_exile(seat(1), seat(2)));
    let now = offered(&t);
    assert!(now.contains(&"close-exile".to_owned()), "{now:?}");
    assert!(
        !now.contains(&"call-exile".to_owned()),
        "not while one is open"
    );
}

#[test]
fn only_a_seat_whose_drop_in_role_the_table_was_told_can_be_called_for_exile() {
    let game = six(&[]);
    let mut t = table(&game);
    // Seat 0 is the pack's and seat 1 the village's: each is refused the same way, by a player
    // or the Narrator, so the refusal says nothing about their roles.
    for nominee in [0, 1] {
        assert_eq!(
            t.refused(call_exile(seat(3), seat(nominee))),
            "cant-be-exiled"
        );
        assert_eq!(
            t.refused(call_exile_for(None, seat(nominee))),
            "cant-be-exiled"
        );
    }
    // A traveller can be.
    t.ok(call_exile(seat(0), seat(3)));
}

#[test]
fn only_what_the_table_was_told_makes_a_traveller() {
    let game = six(&[]);
    let mut t = table(&game);
    // Seat 1 gains a drop-in role in secret. The table wasn't told, so seat 1 still can't be
    // called, and the refusal is the one any seat gets.
    t.ok(set_truth(1, "drop-in-role", n("drifter")));
    assert_eq!(t.refused(call_exile(seat(3), seat(1))), "cant-be-exiled");
    // Every player and anyone watching knows seat 3's drop-in role, and none of them knows seat
    // 1's, or seat 3's side.
    for viewer in [Viewer::Public, viewer(0), viewer(1), viewer(4)] {
        let known = t.known(viewer);
        let about = |s: u16, fact: &str| {
            known
                .iter()
                .any(|(about, f, _)| *about == seat(s) && f.as_str() == fact)
        };
        assert!(about(3, "drop-in-role"), "{viewer:?}");
        assert!(!about(1, "drop-in-role"), "{viewer:?}");
        assert!(!about(3, "team"), "{viewer:?}");
    }
}

#[test]
fn players_are_offered_only_travellers_to_call_for_exile() {
    let game = six(&[]);
    let mut t = Table::at_voting(&game);
    let offered = |t: &Table<'_>| {
        let you = t.0.view(viewer(0)).you.unwrap();
        you.prompts
            .into_iter()
            .find(|p| p.label.as_str() == "exile")
    };
    assert!(offered(&t).is_none(), "nobody can be called yet");
    t.ok(traveller(4));
    let prompt = offered(&t).unwrap();
    let choices = format!("{:?}", prompt.kind);
    assert!(choices.contains("SeatId(4)"), "{choices}");
    for other in [0, 1, 2, 3, 5] {
        assert!(!choices.contains(&format!("SeatId({other})")), "{choices}");
    }
}
