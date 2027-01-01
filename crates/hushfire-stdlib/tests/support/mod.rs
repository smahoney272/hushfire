//! A small day-and-night game for testing the day modules through the engine.
//!
//! Plan: `deal` → `discussion` → `voting` → `dusk` → `night` → `dawn` → `discussion` …
//!
//! - `deal` gives seats their teams, from the test, and moves on at once.
//! - `discussion` runs the day clock with a five-minute `day-timer`; the timer or the Narrator
//!   ends it.
//! - `voting` runs the vote with the test's settings; an execution, no execution or the Narrator
//!   ends it. The end check runs there without rules, so the Narrator can declare a winner.
//! - `dusk` and `dawn` run the end check: the village wins when the pack is gone, the pack at half
//!   the living.
//! - `night` does nothing; the Narrator ends it.

#![allow(
    clippy::unwrap_used,
    dead_code,
    reason = "test helpers may panic, and each test file uses only some of them"
)]

use std::collections::BTreeMap;
use std::sync::Arc;

use hushfire_engine::engine::{Authority, Game, Rejection};
use hushfire_engine::event::{Event, PlayerEvent};
use hushfire_engine::id::{AuthorityEpoch, DeadlineId, Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command, Edit, Input};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{EventDecl, Module, ModuleContext, Refusal};
use hushfire_engine::name;
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use hushfire_engine::projection::Projection;
use hushfire_engine::rng::{DetRng, Seed};
use hushfire_engine::state::PhaseStatus;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Viewer, VisibilityClass};
use hushfire_stdlib::day::clock::{DAY_CLOCK, DayClock};
use hushfire_stdlib::day::end_check::{
    CATEGORY, END_CHECK, EndCheck, GAME_CONTINUES, GAME_DRAWN, TEAM_WON,
};
use hushfire_stdlib::day::vote::{CHOSEN, EXECUTED, NO_EXECUTION, NONE_CHOSEN, VOTE, Vote};
use hushfire_stdlib::day::{ALIVE, TEAM};
use hushfire_stdlib::setup::DROP_IN_ROLE;

pub(crate) const VILLAGE: Name = name!("village");
pub(crate) const PACK: Name = name!("pack");
pub(crate) const ROLE: Fact = Fact(name!("role"));
pub(crate) const DAY_TIMER: DeadlineId = DeadlineId(name!("day-timer"));

pub(crate) const DEAL: PhaseId = PhaseId(name!("deal"));
pub(crate) const DISCUSSION: PhaseId = PhaseId(name!("discussion"));
pub(crate) const VOTING: PhaseId = PhaseId(name!("voting"));
pub(crate) const DUSK: PhaseId = PhaseId(name!("dusk"));
pub(crate) const NIGHT: PhaseId = PhaseId(name!("night"));
pub(crate) const DAWN: PhaseId = PhaseId(name!("dawn"));

const DEALER: ModuleId = ModuleId(name!("test-dealer"));
const ABILITY: ModuleId = ModuleId(name!("test-ability"));

/// Lets the Narrator set any seat truth fact, standing in for abilities that change votes.
#[derive(Debug)]
struct Ability;

impl Module for Ability {
    fn id(&self) -> ModuleId {
        ABILITY
    }
    fn events(&self) -> Vec<EventDecl> {
        Vec::new()
    }
    fn handle(
        &self,
        _: &ModuleContext<'_>,
        command: &Command,
        _: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let args = &command.args;
        Ok(vec![Event::TruthSet {
            subject: Subject::Seat(args.get(&name!("seat")).unwrap().as_seat().unwrap()),
            fact: Fact(args.get(&name!("fact")).unwrap().as_name().unwrap().clone()),
            value: args.get(&name!("value")).unwrap().clone(),
        }])
    }
}

/// An input that sets a seat's truth fact during voting, as an ability would.
pub(crate) fn set_truth(seat: u16, fact: &str, value: Value) -> Input {
    Input::Command(Command {
        actor: Actor::Facilitator,
        module: ABILITY,
        action: name!("set"),
        args: map(&[
            ("seat", Value::Seat(SeatId(seat))),
            ("fact", n(fact)),
            ("value", value),
        ]),
    })
}

/// An input that tells the whole table a seat has died, as every module that kills does.
pub(crate) fn death_told(seat: u16) -> Input {
    Input::Edit {
        by: Actor::Facilitator,
        edit: Edit::Announce {
            about: Subject::Seat(SeatId(seat)),
            fact: ALIVE,
            value: Value::Bool(false),
        },
        reason: None,
    }
}

/// An input that tells the whole table a seat's drop-in role, as the Narrator's board does when
/// it gives a newcomer one. Its side isn't told.
pub(crate) fn traveller(seat: u16) -> Input {
    Input::Edit {
        by: Actor::Facilitator,
        edit: Edit::Announce {
            about: Subject::Seat(SeatId(seat)),
            fact: DROP_IN_ROLE,
            value: n("drifter"),
        },
        reason: None,
    }
}

/// Deals the teams in its settings, one per seat, with roles named after them. Each is a team's
/// name, or `{team, category}` for a seat counted in a category of its own.
#[derive(Debug)]
struct Dealer;

impl Module for Dealer {
    fn id(&self) -> ModuleId {
        DEALER
    }
    fn events(&self) -> Vec<EventDecl> {
        vec![EventDecl::new(name!("dealt"), VisibilityClass::Public)]
    }
    fn on_enter(&self, ctx: &ModuleContext<'_>, _: &mut DetRng) -> Vec<Event> {
        let mut events = Vec::new();
        for (seat, dealt) in ctx.state.seats.iter().zip(ctx.settings.as_list().unwrap()) {
            let team = dealt.get(&name!("team")).unwrap_or(dealt).clone();
            let category = dealt.get(&name!("category")).unwrap_or(&team).clone();
            for (fact, value) in [(TEAM, &team), (ROLE, &team), (CATEGORY, &category)] {
                events.push(Event::TruthSet {
                    subject: Subject::Seat(*seat),
                    fact,
                    value: value.clone(),
                });
            }
        }
        events.push(Event::Module {
            module: DEALER,
            name: name!("dealt"),
            data: Value::Unit,
            visibility: hushfire_engine::visibility::Visibility::Public,
        });
        events
    }
    fn handle(
        &self,
        _: &ModuleContext<'_>,
        _: &Command,
        _: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        Err(Refusal(name!("unknown-action")))
    }
}

pub(crate) fn map(entries: &[(&str, Value)]) -> Value {
    Value::Map(
        entries
            .iter()
            .map(|(k, v)| (Name::new(*k).unwrap(), v.clone()))
            .collect::<BTreeMap<_, _>>(),
    )
}

pub(crate) fn n(s: &str) -> Value {
    Value::Name(Name::new(s).unwrap())
}

fn uses(module: ModuleId, settings: Value) -> ModuleUse {
    ModuleUse { module, settings }
}

fn exit(when: Trigger, to: Transition) -> Exit {
    Exit { when, to }
}

fn on(module: ModuleId, name: Name) -> Trigger {
    Trigger::Event { module, name }
}

/// The end check's usual rules: the village wins when the pack is gone, the pack at half the
/// living.
pub(crate) fn end_check() -> Value {
    map(&[(
        "rules",
        Value::List(vec![
            map(&[
                ("wins", Value::Name(VILLAGE)),
                ("when", n("none-left")),
                ("of", Value::Name(PACK)),
            ]),
            map(&[("wins", Value::Name(PACK)), ("when", n("at-least-half"))]),
        ]),
    )])
}

/// The test plan, with these teams and vote settings.
pub(crate) fn plan(teams: &[Name], vote: Value) -> PhasePlan {
    let teams = Value::List(teams.iter().cloned().map(Value::Name).collect());
    plan_checking(teams, vote, &end_check())
}

/// The test plan, with these seats (as the dealer's settings), vote settings and end-check
/// settings for `dusk` and `dawn`.
pub(crate) fn plan_checking(teams: Value, vote: Value, rules: &Value) -> PhasePlan {
    let check = |id: PhaseId, next: PhaseId| Phase {
        id,
        modules: vec![uses(END_CHECK, rules.clone())],
        exits: vec![
            exit(on(END_CHECK, TEAM_WON), Transition::End),
            exit(on(END_CHECK, GAME_DRAWN), Transition::End),
            exit(on(END_CHECK, GAME_CONTINUES), Transition::To(next)),
        ],
    };
    PhasePlan {
        start: DEAL,
        phases: vec![
            Phase {
                id: DEAL,
                modules: vec![uses(DEALER, teams)],
                exits: vec![exit(on(DEALER, name!("dealt")), Transition::To(DISCUSSION))],
            },
            Phase {
                id: DISCUSSION,
                modules: vec![uses(
                    DAY_CLOCK,
                    map(&[("deadline", n("day-timer")), ("seconds", Value::Int(300))]),
                )],
                exits: vec![
                    exit(Trigger::Deadline(DAY_TIMER), Transition::To(VOTING)),
                    exit(Trigger::Advance, Transition::To(VOTING)),
                ],
            },
            Phase {
                id: VOTING,
                modules: vec![
                    uses(DAY_CLOCK, map(&[("counts-day", Value::Bool(false))])),
                    uses(VOTE, vote),
                    uses(ABILITY, Value::Unit),
                    // No rules: here the end check only lets the Narrator declare a winner.
                    uses(END_CHECK, Value::Unit),
                ],
                exits: vec![
                    exit(on(END_CHECK, TEAM_WON), Transition::End),
                    exit(on(VOTE, EXECUTED), Transition::To(DUSK)),
                    exit(on(VOTE, NO_EXECUTION), Transition::To(DUSK)),
                    exit(on(VOTE, CHOSEN), Transition::To(DUSK)),
                    exit(on(VOTE, NONE_CHOSEN), Transition::To(DUSK)),
                    exit(Trigger::Advance, Transition::To(DUSK)),
                ],
            },
            check(DUSK, NIGHT),
            Phase {
                id: NIGHT,
                modules: vec![],
                exits: vec![exit(Trigger::Advance, Transition::To(DAWN))],
            },
            check(DAWN, DISCUSSION),
        ],
    }
}

/// The test game.
pub(crate) fn game(teams: &[Name], vote: Value) -> Game {
    game_with(Vote::default(), teams, vote)
}

/// The test game, with this vote module.
pub(crate) fn game_with(module: Vote, teams: &[Name], vote: Value) -> Game {
    game_with_plan(module, teams, vote, |_| {})
}

/// The test game, with this vote module and its plan changed by `change`.
pub(crate) fn game_with_plan(
    module: Vote,
    teams: &[Name],
    vote: Value,
    change: impl FnOnce(&mut PhasePlan),
) -> Game {
    let seats = u16::try_from(teams.len()).unwrap();
    let mut plan = plan(teams, vote);
    change(&mut plan);
    Game::new(
        plan,
        vec![
            Box::new(Dealer),
            Box::new(DayClock),
            Box::new(module),
            Box::new(EndCheck::default()),
            Box::new(Ability),
        ],
        seats,
    )
    .unwrap()
}

/// The test game with these seats (as the dealer's settings), vote settings and end-check settings,
/// running abilities in `rules` from the vote and the end check.
pub(crate) fn game_checking(rules: Arc<Rules>, seats: Value, vote: Value, check: &Value) -> Game {
    let count = u16::try_from(seats.as_list().unwrap().len()).unwrap();
    Game::new(
        plan_checking(seats, vote, check),
        vec![
            Box::new(Dealer),
            Box::new(DayClock),
            Box::new(Vote::with_rules(Arc::clone(&rules))),
            Box::new(EndCheck::with_rules(rules)),
            Box::new(Ability),
        ],
        count,
    )
    .unwrap()
}

/// `count` seats: the first is in the pack, the rest in the village.
pub(crate) fn teams(count: usize) -> Vec<Name> {
    (0..count)
        .map(|i| if i == 0 { PACK } else { VILLAGE })
        .collect()
}

/// A game in progress.
pub(crate) struct Table<'g>(pub Authority<'g>);

impl<'g> Table<'g> {
    /// Starts `game` and moves to the voting phase.
    pub(crate) fn at_voting(game: &'g Game) -> Self {
        let mut table = Self::started(game);
        table.ok(Input::Advance {
            by: Actor::Facilitator,
        });
        assert_eq!(table.phase(), Some(VOTING));
        table
    }

    /// Starts `game`.
    pub(crate) fn started(game: &'g Game) -> Self {
        let mut table = Self(Authority::new(
            game,
            Seed::from_u64(7),
            AuthorityEpoch(0),
            None,
        ));
        table.ok(Input::Start);
        table
    }

    /// Submits an input that must be accepted, and returns its outcomes.
    pub(crate) fn ok(&mut self, input: Input) -> Vec<Event> {
        let shown = format!("{input:?}");
        match self.0.submit(input) {
            Ok(batch) => batch.outcomes.clone(),
            Err(e) => panic!("{shown} was rejected: {e:?}"),
        }
    }

    /// Submits an input that must be refused, and returns the reason.
    pub(crate) fn refused(&mut self, input: Input) -> String {
        let shown = format!("{input:?}");
        match self.0.submit(input) {
            Err(Rejection::Refused(Refusal(reason))) => reason.as_str().to_owned(),
            other => panic!("{shown} wasn't refused: {other:?}"),
        }
    }

    pub(crate) fn phase(&self) -> Option<PhaseId> {
        match &self.0.state().phase {
            PhaseStatus::In { phase, .. } => Some(phase.clone()),
            PhaseStatus::NotStarted | PhaseStatus::Ended => None,
        }
    }

    pub(crate) fn ended(&self) -> bool {
        self.0.state().phase == PhaseStatus::Ended
    }

    pub(crate) fn alive(&self, seat: u16) -> bool {
        self.0
            .state()
            .truth
            .get(Subject::Seat(SeatId(seat)), &ALIVE)
            .is_none_or(|v| *v == Value::Bool(true))
    }

    /// The module events `viewer` has seen, as (name, data).
    pub(crate) fn seen(&self, viewer: Viewer) -> Vec<(String, Value)> {
        let events = match self.0.project(viewer) {
            Projection::Seat(v) => v.events,
            Projection::Public(v) => v.events,
            Projection::Truth(_) => panic!("truth views hold the log, not player events"),
        };
        events
            .into_iter()
            .filter_map(|e| match e {
                PlayerEvent::Module { name, data, .. } => Some((name.as_str().to_owned(), data)),
                _ => None,
            })
            .collect()
    }

    /// What `viewer` knows about seats: each seat, fact and value, announced or told.
    pub(crate) fn known(&self, viewer: Viewer) -> Vec<(SeatId, Name, Value)> {
        let known = match self.0.project(viewer) {
            Projection::Seat(view) => view.known,
            Projection::Public(view) => view.known,
            Projection::Truth(_) => panic!("not a player's view"),
        };
        known
            .into_iter()
            .filter_map(|k| match k.about {
                Subject::Seat(seat) => Some((seat, k.fact.0, k.value)),
                Subject::Game => None,
            })
            .collect()
    }

    /// The data of the module events named `name` that `viewer` has seen.
    pub(crate) fn seen_named(&self, viewer: Viewer, name: &str) -> Vec<Value> {
        self.seen(viewer)
            .into_iter()
            .filter(|(n, _)| n == name)
            .map(|(_, d)| d)
            .collect()
    }

    /// Every module event in the log, with its name.
    pub(crate) fn logged(&self, name: &Name) -> Vec<Event> {
        self.0
            .log()
            .effective()
            .iter()
            .flat_map(|b| b.outcomes.iter())
            .filter(|e| matches!(e, Event::Module { name: n, .. } if n == name))
            .cloned()
            .collect()
    }
}

pub(crate) fn seat(i: u16) -> SeatId {
    SeatId(i)
}

pub(crate) fn viewer(i: u16) -> Viewer {
    Viewer::Seat(SeatId(i))
}
