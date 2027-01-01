//! The day clock and end checks, through the engine.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod support;

use hushfire_engine::deadline::DeadlineChange;
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::input::{Actor, Input};
use hushfire_engine::name;
use hushfire_engine::projection::Projection;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::day::clock::{self, DAY_CLOCK, day_number};
use hushfire_stdlib::day::end_check::declare;
use hushfire_stdlib::day::vote::execute;
use support::{
    DAY_TIMER, DISCUSSION, NIGHT, PACK, Table, VILLAGE, VOTING, game, map, teams, viewer,
};

fn advance() -> Input {
    Input::Advance {
        by: Actor::Facilitator,
    }
}

/// The changes to the day clock's deadline that `viewer` has seen.
fn deadline_changes(t: &Table<'_>, viewer: Viewer) -> Vec<DeadlineChange> {
    let events = match t.0.project(viewer) {
        Projection::Seat(view) => view.events,
        Projection::Public(view) => view.events,
        Projection::Truth(_) => Vec::new(),
    };
    events
        .into_iter()
        .filter_map(|e| match e {
            PlayerEvent::Deadline {
                module,
                deadline,
                change,
            } if module == DAY_CLOCK && deadline == DAY_TIMER => Some(change),
            _ => None,
        })
        .collect()
}

// The day clock ---------------------------------------------------------------------------------

#[test]
fn each_day_is_counted_and_announced() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::started(&game);
    assert_eq!(day_number(t.0.state()), 1);
    t.ok(advance()); // to voting, which doesn't start a new day
    assert_eq!(day_number(t.0.state()), 1);
    t.ok(execute(support::seat(4)));
    t.ok(advance()); // night to dawn, then a new day
    assert_eq!(t.phase(), Some(DISCUSSION));
    assert_eq!(day_number(t.0.state()), 2);
    assert_eq!(
        t.seen_named(Viewer::Public, "day-started"),
        vec![
            map(&[("day", Value::Int(1))]),
            map(&[("day", Value::Int(2))])
        ]
    );
}

#[test]
fn the_deadline_is_published_for_the_authority_to_time() {
    let game = game(&teams(5), Value::Unit);
    let t = Table::started(&game);
    for v in [viewer(0), Viewer::Public] {
        assert_eq!(
            deadline_changes(&t, v),
            vec![DeadlineChange::Set { seconds: 300 }]
        );
    }
}

#[test]
fn the_deadline_firing_ends_the_discussion() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::started(&game);
    t.ok(Input::TimerFired {
        deadline: DAY_TIMER,
    });
    assert_eq!(t.phase(), Some(VOTING));
}

#[test]
fn the_narrator_or_host_can_pause_resume_extend_and_restart_the_deadline() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::started(&game);
    t.ok(clock::command(Actor::Facilitator, name!("pause")));
    assert_eq!(
        t.refused(clock::command(Actor::Host, name!("pause"))),
        "already-paused"
    );
    t.ok(clock::command(Actor::Host, name!("resume")));
    assert_eq!(
        t.refused(clock::command(Actor::Host, name!("resume"))),
        "not-paused"
    );
    t.ok(clock::extend(Actor::Facilitator, 60));
    t.ok(clock::command(Actor::Facilitator, name!("restart")));

    assert_eq!(
        deadline_changes(&t, Viewer::Public),
        vec![
            DeadlineChange::Set { seconds: 300 },
            DeadlineChange::Paused,
            DeadlineChange::Resumed,
            DeadlineChange::Extended { seconds: 60 },
            DeadlineChange::Set { seconds: 300 },
        ]
    );
}

#[test]
fn players_cannot_touch_the_deadline() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::started(&game);
    assert_eq!(
        t.refused(clock::command(
            Actor::Seat(support::seat(1)),
            name!("pause")
        )),
        "not-allowed"
    );
    assert_eq!(
        t.refused(clock::extend(Actor::Facilitator, 0)),
        "bad-seconds"
    );
}

#[test]
fn a_phase_without_a_deadline_has_nothing_to_pause() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::at_voting(&game);
    assert_eq!(
        t.refused(clock::command(Actor::Facilitator, name!("pause"))),
        "no-deadline"
    );
}

// End checks ------------------------------------------------------------------------------------

#[test]
fn the_game_goes_on_while_no_team_has_won() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(execute(support::seat(2)));
    assert_eq!(t.phase(), Some(NIGHT));
    let public = t.seen(Viewer::Public);
    assert_eq!(public.last().unwrap().0, "game-continues");
}

#[test]
fn the_village_wins_when_the_pack_is_executed() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(execute(support::seat(0)));
    assert!(t.ended());
    assert_eq!(
        t.seen_named(Viewer::Public, "team-won"),
        vec![map(&[("team", Value::Name(VILLAGE))])]
    );
}

#[test]
fn the_pack_wins_at_dawn_once_it_is_half_the_living() {
    // Three seats: executing a villager leaves the pack at half.
    let game = game(&teams(3), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(execute(support::seat(1)));
    assert!(t.ended(), "dusk's check already finds the pack at half");
    assert_eq!(
        t.seen_named(Viewer::Public, "team-won"),
        vec![map(&[("team", Value::Name(PACK))])]
    );
}

#[test]
fn the_narrator_can_declare_a_winner() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::at_voting(&game);
    t.ok(declare(PACK));
    assert!(t.ended());
    assert_eq!(
        t.seen_named(viewer(3), "team-won"),
        vec![map(&[("team", Value::Name(PACK))])]
    );
}

#[test]
fn only_the_narrator_declares_a_winner() {
    let game = game(&teams(5), Value::Unit);
    let mut t = Table::at_voting(&game);
    let mut by_host = declare(PACK);
    if let Input::Command(c) = &mut by_host {
        c.actor = Actor::Host;
    }
    assert_eq!(t.refused(by_host), "not-allowed");
}
