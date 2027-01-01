//! The setup module in a game: dealing, review, the reveal, and who sees what.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use common::{
    Mode, PLAY, authority, config, game, game_with, narrator, role_name, roles, seen, team,
};
use hushfire_engine::engine::{Authority, Rejection, replay, rerun};
use hushfire_engine::event::{Event, PlayerEvent};
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::Refusal;
use hushfire_engine::name;
use hushfire_engine::projection::{Projection, SeatView};
use hushfire_engine::state::PhaseStatus;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Viewer, Visibility};
use hushfire_stdlib::setup::composition::Picks;
use hushfire_stdlib::setup::config::Constraint;
use hushfire_stdlib::setup::deal;
use hushfire_stdlib::setup::module::{
    ALL_SEEN, DEAL_DRAWN, DEAL_PROBLEMS, READING_TIMER, ROLE_SEEN, ROLES_REVEALED, SETUP_FAILED,
};
use hushfire_stdlib::setup::{ROLE, ROLE_LIST, RoleId, SETUP, TEAM};

fn seat_view(authority: &Authority<'_>, seat: u16) -> SeatView {
    match authority.project(Viewer::Seat(SeatId(seat))) {
        Projection::Seat(view) => view,
        other => panic!("expected a seat view, got {other:?}"),
    }
}

fn refused(result: Result<impl std::fmt::Debug, Rejection>, reason: &str) {
    assert_eq!(
        result.unwrap_err(),
        Rejection::Refused(Refusal(Name::new(reason).unwrap()))
    );
}

/// The module events of one name in the whole log.
fn module_events(authority: &Authority<'_>, name: &Name) -> Vec<Event> {
    authority
        .log()
        .effective()
        .iter()
        .flat_map(|b| b.outcomes.iter())
        .filter(
            |e| matches!(e, Event::Module { module, name: n, .. } if module == &SETUP && n == name),
        )
        .cloned()
        .collect()
}

fn last_problems(authority: &Authority<'_>) -> Vec<Value> {
    match module_events(authority, &DEAL_PROBLEMS).last().unwrap() {
        Event::Module { data, .. } => data.as_list().unwrap().to_vec(),
        _ => unreachable!(),
    }
}

fn pack_seats(authority: &Authority<'_>) -> Vec<SeatId> {
    authority
        .state()
        .seats
        .iter()
        .copied()
        .filter(|s| team(authority, *s) == Some(name!("pack")))
        .collect()
}

#[test]
fn a_random_deal_without_review_reveals_at_once() {
    let game = game(7, Mode::Random);
    let mut a = authority(&game, 11);
    a.submit(Input::Start).unwrap();

    let dealt = roles(&a);
    assert_eq!(dealt.len(), 7);
    let seats: Vec<SeatId> = a.state().seats.clone();
    assert_eq!(
        deal::problems(&common::config(), &seats, &dealt, &Picks::new()),
        vec![],
        "an automated deal breaks no rule"
    );
    for (seat, role) in &dealt {
        let view = seat_view(&a, seat.0);
        let own: Vec<_> = view
            .known
            .iter()
            .filter(|k| k.about == Subject::Seat(*seat) && k.fact == ROLE)
            .collect();
        assert_eq!(own.len(), 1);
        assert_eq!(own[0].value, Value::Name(role.0.clone()));
    }
    assert_eq!(module_events(&a, &ROLES_REVEALED).len(), 1);
}

#[test]
fn players_learn_only_their_own_role_and_their_pack_mates() {
    let game = game(9, Mode::Random);
    let mut a = authority(&game, 4);
    a.submit(Input::Start).unwrap();
    let pack = pack_seats(&a);
    assert_eq!(pack.len(), 3);

    for seat in a.state().seats.clone() {
        let view = seat_view(&a, seat.0);
        for known in &view.known {
            match known.about {
                Subject::Game => assert_eq!(known.fact, ROLE_LIST),
                Subject::Seat(about) if about == seat => {}
                Subject::Seat(about) => {
                    // Only the pack learns about anyone else: each other's team.
                    assert!(pack.contains(&seat), "{seat} learned about {about}");
                    assert!(pack.contains(&about));
                    assert_eq!(known.fact, TEAM);
                    assert_eq!(known.value, role_name("pack"));
                }
            }
        }
        let about_others = view
            .known
            .iter()
            .filter(|k| matches!(k.about, Subject::Seat(s) if s != seat))
            .count();
        let expected = if pack.contains(&seat) { 2 } else { 0 };
        assert_eq!(about_others, expected, "{seat}");
        // Nothing about the deal itself reaches a player.
        for event in &view.events {
            if let PlayerEvent::Module { name, .. } = event {
                assert!(
                    [ROLES_REVEALED, ALL_SEEN, ROLE_SEEN].contains(name),
                    "{seat} saw {name}"
                );
            }
        }
    }
}

#[test]
fn the_public_view_shows_the_role_list_and_the_reveal_but_no_roles() {
    let game = game(7, Mode::Random);
    let mut a = authority(&game, 11);
    a.submit(Input::Start).unwrap();
    let Projection::Public(view) = a.project(Viewer::Public) else {
        panic!("expected the public view");
    };
    insta::assert_json_snapshot!("public_view_after_reveal", view);
}

#[test]
fn a_seat_view_after_the_reveal_is_stable() {
    let game = game(7, Mode::Random);
    let mut a = authority(&game, 11);
    a.submit(Input::Start).unwrap();
    let pack = pack_seats(&a);
    insta::assert_json_snapshot!("pack_seat_view_after_reveal", seat_view(&a, pack[0].0));
}

#[test]
fn confirmations_are_private_and_the_last_one_moves_the_game_on() {
    let game = game(5, Mode::Random);
    let mut a = authority(&game, 2);
    a.submit(Input::Start).unwrap();
    for seat in 0..5 {
        let batch = a.submit(seen(seat)).unwrap().clone();
        let role_seen = batch
            .outcomes
            .iter()
            .find(|e| matches!(e, Event::Module { name, .. } if name == &ROLE_SEEN))
            .unwrap();
        assert_eq!(role_seen.visibility(), Visibility::seat(SeatId(seat)));
        let others_see = (0..5)
            .filter(|s| *s != seat)
            .any(|s| role_seen.visibility().allows(Viewer::Seat(SeatId(s))));
        assert!(!others_see, "another seat saw {seat} confirm");
        assert!(!role_seen.visibility().allows(Viewer::Public));
        if seat < 4 {
            assert_eq!(a.state().phase.current(), Some(&common::SETUP_PHASE));
        }
    }
    assert_eq!(module_events(&a, &ALL_SEEN).len(), 1);
    assert_eq!(a.state().phase.current(), Some(&PLAY));
}

#[test]
fn the_game_moves_on_when_the_time_to_read_a_role_runs_out() {
    let game = game(5, Mode::RandomTimed);
    let mut a = authority(&game, 2);
    a.submit(Input::Start).unwrap();
    assert_eq!(a.state().deadlines[&READING_TIMER].seconds, 60);
    a.submit(seen(0)).unwrap();
    a.submit(Input::TimerFired {
        deadline: READING_TIMER,
    })
    .unwrap();
    assert_eq!(a.state().phase.current(), Some(&PLAY));
    // It doesn't say who hadn't read theirs.
    assert_eq!(module_events(&a, &ROLE_SEEN).len(), 1);
    assert_eq!(module_events(&a, &ALL_SEEN).len(), 1);
}

#[test]
fn a_seat_confirms_once_and_only_after_the_reveal() {
    let game = game(5, Mode::RandomReviewed);
    let mut a = authority(&game, 2);
    a.submit(Input::Start).unwrap();
    refused(a.submit(seen(0)), "not-revealed");
    a.submit(narrator("reveal", &[])).unwrap();
    a.submit(seen(0)).unwrap();
    refused(a.submit(seen(0)), "already-seen");
}

#[test]
fn under_review_players_know_nothing_but_the_role_list() {
    let game = game(8, Mode::RandomReviewed);
    let mut a = authority(&game, 9);
    a.submit(Input::Start).unwrap();
    assert_eq!(roles(&a).len(), 8, "the Narrator has a deal to review");
    assert_eq!(last_problems(&a), vec![]);
    for seat in 0..8 {
        let view = seat_view(&a, seat);
        assert!(view.known.iter().all(|k| k.fact == ROLE_LIST), "{view:?}");
        assert!(
            view.events
                .iter()
                .all(|e| !matches!(e, PlayerEvent::Module { .. })),
            "{view:?}"
        );
    }
    assert_eq!(module_events(&a, &ROLES_REVEALED), vec![]);
}

#[test]
fn the_narrator_can_swap_assign_and_redeal_before_the_reveal() {
    let game = game(8, Mode::RandomReviewed);
    let mut a = authority(&game, 9);
    a.submit(Input::Start).unwrap();
    let before = roles(&a);

    let seat = |n: u16| Value::Seat(SeatId(n));
    a.submit(narrator("swap", &[("seat", seat(0)), ("with", seat(1))]))
        .unwrap();
    let swapped = roles(&a);
    assert_eq!(swapped[&SeatId(0)], before[&SeatId(1)]);
    assert_eq!(swapped[&SeatId(1)], before[&SeatId(0)]);

    a.submit(narrator(
        "assign",
        &[("seat", seat(2)), ("role", role_name("hermit"))],
    ))
    .unwrap();
    assert_eq!(roles(&a)[&SeatId(2)], RoleId(name!("hermit")));
    assert_eq!(team(&a, SeatId(2)), Some(name!("village")));

    // A re-deal keeps the fixed seat and deals the rest again by the rules.
    for _ in 0..5 {
        a.submit(narrator("redeal", &[])).unwrap();
        let dealt = roles(&a);
        assert_eq!(dealt[&SeatId(2)], RoleId(name!("hermit")));
        assert!(!dealt.values().any(|r| r == &RoleId(name!("healer"))));
        assert_eq!(last_problems(&a), vec![]);
    }
    assert_eq!(module_events(&a, &DEAL_DRAWN).len(), 6);

    a.submit(narrator("reveal", &[])).unwrap();
    refused(a.submit(narrator("redeal", &[])), "already-revealed");
    refused(
        a.submit(narrator("swap", &[("seat", seat(0)), ("with", seat(1))])),
        "already-revealed",
    );
}

#[test]
fn a_hand_deal_shows_problems_as_warnings_and_needs_every_seat_filled() {
    let game = game(5, Mode::ByHand);
    let mut a = authority(&game, 1);
    a.submit(Input::Start).unwrap();
    assert!(roles(&a).is_empty());
    assert_eq!(
        last_problems(&a).len(),
        5 + 1 + 2,
        "5 empty seats, lookout, counts"
    );
    refused(a.submit(narrator("reveal", &[])), "deal-incomplete");

    // Two of the pack side by side and no lookout: against the rules, but the Narrator decides.
    for (seat, role) in [
        (0, "howler"),
        (1, "howler"),
        (2, "farmer"),
        (3, "farmer"),
        (4, "farmer"),
    ] {
        a.submit(narrator(
            "assign",
            &[
                ("seat", Value::Seat(SeatId(seat))),
                ("role", role_name(role)),
            ],
        ))
        .unwrap();
    }
    let kinds: Vec<Value> = last_problems(&a)
        .iter()
        .map(|p| p.get(&name!("kind")).unwrap().clone())
        .collect();
    assert!(kinds.contains(&role_name("required-missing")));
    assert!(kinds.contains(&role_name("seat-rule-broken")));
    assert!(kinds.contains(&role_name("count-mismatch")));
    a.submit(narrator("reveal", &[])).unwrap();
    assert_eq!(module_events(&a, &ROLES_REVEALED).len(), 1);
}

/// Two roles that clash can be dealt, so the Narrator is told and nobody else is.
#[test]
fn only_the_narrator_is_warned_that_two_roles_clash() {
    let (one, other) = (RoleId(name!("lookout")), RoleId(name!("hermit")));
    let mut config = config();
    config.constraints = vec![Constraint::Clashes(one, other)];
    let game = game_with(5, Mode::ByHand, config);
    let mut a = authority(&game, 1);
    a.submit(Input::Start).unwrap();
    let dealt = ["howler", "lookout", "hermit", "farmer", "farmer"];
    for (seat, role) in (0..).zip(dealt) {
        let seat = ("seat", Value::Seat(SeatId(seat)));
        let given = narrator("assign", &[seat, ("role", role_name(role))]);
        a.submit(given).unwrap();
    }
    let warnings = a.view(Viewer::Truth).narrator.unwrap().warnings;
    let clash = warnings.iter().find(|w| w.key == "clash-lookout-hermit");
    let clash = clash.unwrap_or_else(|| panic!("{warnings:?}"));
    assert_eq!(clash.fallback.as_deref(), Some("problem-clashing"));
    for viewer in (0..5)
        .map(|s| Viewer::Seat(SeatId(s)))
        .chain([Viewer::Public])
    {
        assert!(!format!("{:?}", a.view(viewer)).contains("clash"));
        assert!(!format!("{:?}", a.story(viewer)).contains("clash"));
        assert!(!format!("{:?}", a.project(viewer)).contains("clash"));
    }
    a.submit(narrator("reveal", &[])).unwrap();
}

#[test]
fn bad_narrator_commands_are_refused() {
    let game = game(5, Mode::ByHand);
    let mut a = authority(&game, 1);
    a.submit(Input::Start).unwrap();
    refused(
        a.submit(narrator(
            "assign",
            &[
                ("seat", Value::Seat(SeatId(9))),
                ("role", role_name("farmer")),
            ],
        )),
        "bad-seat",
    );
    refused(
        a.submit(narrator(
            "assign",
            &[
                ("seat", Value::Seat(SeatId(0))),
                ("role", role_name("ghost")),
            ],
        )),
        "unknown-role",
    );
    refused(
        a.submit(narrator(
            "swap",
            &[
                ("seat", Value::Seat(SeatId(0))),
                ("with", Value::Seat(SeatId(1))),
            ],
        )),
        "seat-unassigned",
    );
    refused(a.submit(narrator("shuffle", &[])), "unknown-action");
}

#[test]
fn only_the_narrator_reviews_and_only_when_review_is_on() {
    let reviewed = game(5, Mode::RandomReviewed);
    let mut a = authority(&reviewed, 1);
    a.submit(Input::Start).unwrap();
    for actor in [Actor::Seat(SeatId(0)), Actor::Host] {
        refused(
            a.submit(common::command(actor, "redeal", Value::Unit)),
            "not-allowed",
        );
    }

    let unreviewed = game(5, Mode::Random);
    let mut a = authority(&unreviewed, 1);
    a.submit(Input::Start).unwrap();
    refused(a.submit(narrator("redeal", &[])), "no-review");
}

#[test]
fn a_setup_that_cannot_be_dealt_fails_publicly_and_ends_the_game() {
    for (seats, mode, reason) in [
        (3, Mode::Random, "no-count-for-players"),
        (5, Mode::ByHandUnreviewed, "hand-deal-needs-review"),
    ] {
        let game = game(seats, mode);
        let mut a = authority(&game, 1);
        a.submit(Input::Start).unwrap();
        let failed = module_events(&a, &SETUP_FAILED);
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].visibility(), Visibility::Public);
        assert!(
            matches!(&failed[0], Event::Module { data, .. } if data == &role_name(reason)),
            "{failed:?}"
        );
        assert_eq!(a.state().phase, PhaseStatus::Ended);
        assert!(roles(&a).is_empty());
    }
}

#[test]
fn a_reviewed_game_replays_and_reruns_to_the_same_deal() {
    let game = game(9, Mode::RandomReviewed);
    let mut a = authority(&game, 21);
    a.submit(Input::Start).unwrap();
    a.submit(narrator(
        "assign",
        &[
            ("seat", Value::Seat(SeatId(4))),
            ("role", role_name("ringleader")),
        ],
    ))
    .unwrap();
    a.submit(narrator("redeal", &[])).unwrap();
    a.submit(narrator("reveal", &[])).unwrap();
    for seat in 0..9 {
        a.submit(seen(seat)).unwrap();
    }
    assert_eq!(&replay(a.log()).unwrap(), a.state());
    let report = rerun(&game, a.log(), &hushfire_engine::rng::Seed::from_u64(21)).unwrap();
    assert_eq!(report.checked, a.log().batches().len());
    assert_eq!(
        pack_seats(&a).len(),
        4,
        "the ringleader adds one to the pack"
    );
}

/// Who sees each of the module's events.
#[test]
fn who_sees_each_setup_event() {
    let game = game(5, Mode::RandomReviewed);
    let mut a = authority(&game, 3);
    a.submit(Input::Start).unwrap();
    a.submit(narrator("redeal", &[])).unwrap();
    a.submit(narrator("reveal", &[])).unwrap();
    for seat in 0..5 {
        a.submit(seen(seat)).unwrap();
    }
    let mut table = Vec::new();
    let mut named = std::collections::BTreeSet::new();
    for event in a.log().batches().iter().flat_map(|b| b.outcomes.iter()) {
        let kind = match event {
            Event::Module { name, .. } => name.to_string(),
            Event::TruthSet { fact, .. } => format!("truth-set {fact}"),
            Event::Told { fact, .. } => format!("told {fact}"),
            Event::Announced { fact, .. } => format!("announced {fact}"),
            Event::PhaseEntered { .. } => "phase-entered".to_owned(),
            other => format!("{other:?}"),
        };
        if named.insert(kind.clone()) {
            let v = event.visibility();
            table.push(format!(
                "{kind:<22} seat0={} seat1={} public={} truth={}",
                v.allows(Viewer::Seat(SeatId(0))),
                v.allows(Viewer::Seat(SeatId(1))),
                v.allows(Viewer::Public),
                v.allows(Viewer::Truth),
            ));
        }
    }
    insta::assert_snapshot!(table.join("\n"));
}
