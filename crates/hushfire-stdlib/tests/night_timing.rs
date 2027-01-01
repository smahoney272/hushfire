//! The timing visibility test ([ADR 0013](../../../docs/adr/0013-release-points.md)): when
//! anything reaches a player at night depends only on public facts, never on hidden state.
//!
//! Each case plays two nights twice, with the same public facts (seats, role list, settings) but
//! different hidden state: who holds which role, and what everyone chooses and when. Slots are
//! closed by the slot timer, as an online authority would, reading the open slot from the public
//! view alone.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod night_common;

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::engine::{Authority, Game};
use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::input::{Actor, Command, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_stdlib::night::{ALIVE, CHOOSE, MODULE};
use night_common::*;
use proptest::prelude::*;

/// Something hidden: a seat's choice, or the Narrator's.
#[derive(Debug, Clone)]
enum Hidden {
    Choose(u16, u16),
    NarratorChooses(u16, u16),
    NarratorTells(u16, u16),
}

#[derive(Debug, Clone)]
struct Public {
    seats: u16,
    simultaneous: bool,
    planning: bool,
}

#[derive(Debug, Clone)]
struct Secret {
    roles: Vec<Name>,
    /// Hidden inputs, each sent before the timing input with the same number.
    script: Vec<(usize, Hidden)>,
}

const POOL: [Name; 4] = [GUARD, WOLF, WATCHER, VILLAGER];
const NIGHTS: usize = 2;

fn public() -> impl Strategy<Value = Public> {
    (4..8_u16, any::<bool>(), any::<bool>()).prop_map(|(seats, simultaneous, planning)| Public {
        seats,
        simultaneous,
        planning,
    })
}

fn secret(seats: u16) -> impl Strategy<Value = Secret> {
    let hidden = prop_oneof![
        6 => (0..seats, 0..seats).prop_map(|(a, b)| Hidden::Choose(a, b)),
        1 => (0..seats, 0..seats).prop_map(|(a, b)| Hidden::NarratorChooses(a, b)),
        1 => (0..seats, 0..seats).prop_map(|(a, b)| Hidden::NarratorTells(a, b)),
    ];
    (
        prop::collection::vec(prop::sample::select(POOL.to_vec()), usize::from(seats)),
        prop::collection::vec((0..12_usize, hidden), 0..24),
    )
        .prop_map(|(roles, script)| Secret { roles, script })
}

fn night_settings(p: &Public) -> Value {
    let mut steps = usual_steps();
    if p.simultaneous {
        for (step, priority) in steps.iter_mut().zip([1, 2, 3]) {
            if let Value::Map(m) = step {
                m.insert(name!("priority"), Value::Int(priority));
            }
        }
    }
    map(vec![
        (
            "style",
            Value::Name(if p.simultaneous {
                name!("simultaneous")
            } else {
                name!("ordered")
            }),
        ),
        ("planning", Value::Bool(p.planning)),
        ("steps", Value::List(steps)),
    ])
}

fn hidden_input(h: &Hidden) -> Input {
    let narrator = |action: Name, args: Vec<(&str, Value)>| {
        Input::Command(Command {
            actor: Actor::Facilitator,
            module: MODULE,
            action,
            args: map(args),
        })
    };
    match *h {
        Hidden::Choose(a, b) => choose(a, b),
        Hidden::NarratorChooses(a, b) => narrator(
            CHOOSE,
            vec![
                ("seat", Value::Seat(SeatId(a))),
                ("target", Value::Seat(SeatId(b))),
            ],
        ),
        Hidden::NarratorTells(a, b) => tell(a, b, &TEAM, Value::Name(name!("pack"))),
    }
}

/// The open slot, read from the public view only.
fn open_slot(a: &Authority<'_>) -> i64 {
    seen(a, Viewer::Public)
        .iter()
        .rev()
        .find_map(|e| match e {
            PlayerEvent::Module { name, data, .. } if name.as_str() == "slot-opened" => {
                data.get(&name!("slot")).and_then(Value::as_int)
            }
            _ => None,
        })
        .unwrap()
}

/// What one play-through looked like from outside, and what went wrong.
struct Trace {
    /// What the public saw at each timing input.
    public: Vec<Vec<PlayerEvent>>,
    problems: Vec<String>,
}

fn is_timing(input: &Input) -> bool {
    match input {
        Input::Start | Input::Advance { .. } => true,
        Input::Command(c) => c.action.as_str() == "close-slot",
        Input::TimerFired { .. }
        | Input::Edit { .. }
        | Input::Rewind { .. }
        | Input::Pause { .. }
        | Input::Resume { .. }
        | Input::Reveal { .. } => false,
    }
}

/// Whether a choice's seat can see that it's awake: it was woken after the last slot opened.
fn awake(a: &Authority<'_>, h: &Hidden) -> bool {
    let (Hidden::Choose(by, _) | Hidden::NarratorChooses(by, _)) = *h else {
        return false;
    };
    seen(a, Viewer::Seat(SeatId(by)))
        .iter()
        .rev()
        .find_map(|e| match e {
            PlayerEvent::Module { name, .. } => match name.as_str() {
                "woken" => Some(true),
                "slot-opened" => Some(false),
                _ => None,
            },
            _ => None,
        })
        .unwrap_or(false)
}

fn play(game: &Game, seed: u64, secret: &Secret, seats: u16) -> Trace {
    let mut a = start(game, seed);
    let mut public = vec![last(&a, Viewer::Public)];
    let mut problems = Vec::new();
    let mut nights = 1;
    let mut timing = 0;
    while timing < 64 {
        match a
            .state()
            .phase
            .current()
            .map(ToString::to_string)
            .as_deref()
        {
            Some("night") => {
                for (_, h) in secret.script.iter().filter(|(t, _)| *t == timing) {
                    let refused = a.submit(hidden_input(h)).is_err();
                    // A refusal would tell a seat that nobody expected it to act.
                    if refused && awake(&a, h) {
                        problems.push(format!("{h:?} was refused, though the seat is awake"));
                    }
                }
                a.submit(timer(open_slot(&a))).unwrap();
            }
            Some("day") if nights < NIGHTS => {
                nights += 1;
                a.submit(Input::Advance {
                    by: Actor::Facilitator,
                })
                .unwrap();
            }
            _ => break,
        }
        timing += 1;
        public.push(last(&a, Viewer::Public));
    }
    problems.extend(check_batches(&a, seats));
    Trace { public, problems }
}

/// Checks every batch for deliveries that could only come from hidden state.
fn check_batches(a: &Authority<'_>, seats: u16) -> Vec<String> {
    let mut problems = Vec::new();
    // The group each seat was last woken with, from what that seat saw.
    let mut groups: BTreeMap<u16, Vec<SeatId>> = BTreeMap::new();
    let mut dead = BTreeSet::new();
    for batch in a.log().batches() {
        let sees = |viewer| -> Vec<PlayerEvent> {
            batch
                .outcomes
                .iter()
                .filter_map(|e| e.project(viewer))
                .collect()
        };
        if is_timing(&batch.input) {
            check_shape(
                batch.index.0,
                seats,
                &sees,
                &mut groups,
                &mut dead,
                &mut problems,
            );
            continue;
        }
        let actor = match &batch.input {
            Input::Command(Command {
                actor: Actor::Seat(s),
                ..
            }) => Some(*s),
            Input::Command(Command { args, .. }) => {
                args.get(&name!("seat")).and_then(Value::as_seat)
            }
            _ => None,
        };
        if let Some(problem) = check_echo(&batch.input, actor, &sees) {
            problems.push(format!("batch {}: {problem}", batch.index.0));
        }
        if !sees(Viewer::Public).is_empty() {
            problems.push(format!(
                "batch {}: the public saw a hidden input",
                batch.index.0
            ));
        }
        for n in 0..seats {
            for event in sees(Viewer::Seat(SeatId(n))) {
                let echo = matches!(&event, PlayerEvent::Module { name, .. } if name.as_str() == "choice-made");
                let in_group = actor.is_some_and(|actor| {
                    actor == SeatId(n) || groups.get(&n).is_some_and(|g| g.contains(&actor))
                });
                if !(echo && in_group) {
                    problems.push(format!(
                        "batch {}: seat {n} got {event:?} from someone else's hidden input",
                        batch.index.0
                    ));
                }
            }
        }
    }
    problems
}

/// A choice that counts and a padded seat's, which doesn't, are echoed the same way: whoever it was
/// made for sees exactly who chose and what.
fn check_echo(
    input: &Input,
    actor: Option<SeatId>,
    sees: &dyn Fn(Viewer) -> Vec<PlayerEvent>,
) -> Option<String> {
    let Input::Command(command) = input else {
        return None;
    };
    let seat = actor.filter(|_| command.action == CHOOSE)?;
    let target = match command.actor {
        Actor::Seat(_) => command.args.clone(),
        _ => command.args.get(&name!("target"))?.clone(),
    };
    let echo = PlayerEvent::Module {
        module: MODULE,
        name: name!("choice-made"),
        data: map(vec![("by", Value::Seat(seat)), ("target", target)]),
    };
    let got = sees(Viewer::Seat(seat));
    (got != vec![echo]).then(|| format!("{seat:?} chose and saw {got:?}"))
}

/// In a batch that opens a slot where steps wake, every seat not publicly dead gets exactly one
/// wake, whatever its role, and nobody is woken otherwise.
fn check_shape(
    batch: u64,
    seats: u16,
    sees: &dyn Fn(Viewer) -> Vec<PlayerEvent>,
    groups: &mut BTreeMap<u16, Vec<SeatId>>,
    dead: &mut BTreeSet<SeatId>,
    problems: &mut Vec<String>,
) {
    let public = sees(Viewer::Public);
    let opened_steps = public.iter().any(|e| {
        matches!(e, PlayerEvent::Module { name, data, .. }
            if name.as_str() == "slot-opened"
                && data.get(&name!("planning")) == Some(&Value::Bool(false)))
    });
    for event in &public {
        if let PlayerEvent::Announced {
            about: Subject::Seat(seat),
            fact,
            value,
        } = event
            && *fact == ALIVE
        {
            if *value == Value::Bool(false) {
                dead.insert(*seat);
            } else {
                dead.remove(seat);
            }
        }
    }
    for n in 0..seats {
        let wakes: Vec<Value> = sees(Viewer::Seat(SeatId(n)))
            .into_iter()
            .filter_map(|e| match e {
                PlayerEvent::Module { name, data, .. } if name.as_str() == "woken" => Some(data),
                _ => None,
            })
            .collect();
        if let Some(data) = wakes.last() {
            let with = data
                .get(&name!("with"))
                .and_then(Value::as_list)
                .unwrap_or(&[])
                .iter()
                .filter_map(Value::as_seat)
                .collect();
            groups.insert(n, with);
        }
        let expected = usize::from(opened_steps && !dead.contains(&SeatId(n)));
        if wakes.len() != expected {
            problems.push(format!(
                "batch {batch}: seat {n} was woken {} times, not {expected}",
                wakes.len()
            ));
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    /// Nothing reaches anyone in a batch caused by someone else's hidden input, apart from the
    /// echo of a choice to the group making it.
    #[test]
    fn results_arrive_only_at_public_release_points(
        (p, s) in public().prop_flat_map(|p| { let seats = p.seats; (Just(p), secret(seats)) }),
        seed: u64,
    ) {
        let list: Vec<Name> = POOL.to_vec();
        let game = game(&s.roles, &list, night_settings(&p));
        let trace = play(&game, seed, &s, p.seats);
        prop_assert!(trace.problems.is_empty(), "{:#?}", trace.problems);
    }

    /// The public schedule of slots is the same whatever the hidden state, so two tables with the
    /// same setup see the same night, slot for slot.
    #[test]
    fn the_schedule_is_the_same_whatever_the_hidden_state(
        (p, s1, s2) in public().prop_flat_map(|p| {
            let seats = p.seats;
            (Just(p), secret(seats), secret(seats))
        }),
        seed1: u64,
        seed2: u64,
    ) {
        let list: Vec<Name> = POOL.to_vec();
        let one = play(&game(&s1.roles, &list, night_settings(&p)), seed1, &s1, p.seats);
        let two = play(&game(&s2.roles, &list, night_settings(&p)), seed2, &s2, p.seats);
        let shape = |t: &Trace| -> Vec<Vec<PlayerEvent>> {
            t.public
                .iter()
                .map(|batch| {
                    batch
                        .iter()
                        .filter(|e| !matches!(e, PlayerEvent::Announced { .. }))
                        .cloned()
                        .collect()
                })
                .collect()
        };
        prop_assert_eq!(shape(&one), shape(&two));
    }
}

#[test]
fn a_hidden_role_changes_nothing_the_public_sees() {
    let list: Vec<Name> = POOL.to_vec();
    let p = Public {
        seats: 4,
        simultaneous: false,
        planning: true,
    };
    let with_guard = Secret {
        roles: vec![GUARD, WOLF, WATCHER, VILLAGER],
        script: vec![(1, Hidden::Choose(0, 3)), (3, Hidden::Choose(2, 1))],
    };
    let without = Secret {
        roles: vec![VILLAGER, WOLF, WATCHER, VILLAGER],
        script: vec![],
    };
    let one = play(
        &game(&with_guard.roles, &list, night_settings(&p)),
        1,
        &with_guard,
        4,
    );
    let two = play(
        &game(&without.roles, &list, night_settings(&p)),
        2,
        &without,
        4,
    );
    assert_eq!(one.problems, Vec::<String>::new());
    assert_eq!(two.problems, Vec::<String>::new());
    assert_eq!(one.public, two.public);
}
