//! A tiny game for tests: one seat secretly holds a token, and the others try to find it.
//!
//! It isn't real content. It exists to exercise the engine end to end: dealing from the seed,
//! private knowledge, public announcements, module events, deadlines, an interruption and the end
//! of the game. Enabled by the `toy` feature.
//!
//! Plan: `deal` → `search` → end. In `search`, a seat accuses another; accusing the holder
//! announces it and ends the game. A `search-timer` deadline also ends it, and the Narrator can
//! interrupt the search with a `pause`.

use std::collections::BTreeMap;

use crate::engine::{Game, GameError};
use crate::event::Event;
use crate::id::{DeadlineId, Fact, ModuleId, PhaseId, SeatId};
use crate::input::{Actor, Command, Input};
use crate::layers::{Chooser, Look, Subject};
use crate::module::{EventDecl, Module, ModuleContext, Refusal};
use crate::name;
use crate::plan::{Exit, ModuleUse, Phase, PhasePlan, Transition, Trigger};
use crate::projection::SeatView;
use crate::rng::DetRng;
use crate::screen::prompt::{Args, Offer, Prompt, PromptKind, Reply};
use crate::screen::text::Text;
use crate::value::Value;
use crate::visibility::{Visibility, VisibilityClass};

/// The fact each seat's token-holding is recorded under.
pub const HOLDS_TOKEN: Fact = Fact(name!("holds-token"));

/// The dealing module's identifier.
pub const DEAL_MODULE: ModuleId = ModuleId(name!("token-deal"));

/// The search module's identifier.
pub const SEARCH_MODULE: ModuleId = ModuleId(name!("token-search"));

/// The search deadline.
pub const SEARCH_TIMER: DeadlineId = DeadlineId(name!("search-timer"));

const DEAL: PhaseId = PhaseId(name!("deal"));
const SEARCH: PhaseId = PhaseId(name!("search"));
const PAUSE: PhaseId = PhaseId(name!("pause"));

/// An input in which `by` accuses `target`.
#[must_use]
pub fn accuse(by: SeatId, target: SeatId) -> Input {
    Input::Command(Command {
        actor: Actor::Seat(by),
        module: SEARCH_MODULE,
        action: name!("accuse"),
        args: Value::Seat(target),
    })
}

#[derive(Debug)]
struct Deal;

impl Module for Deal {
    fn id(&self) -> ModuleId {
        DEAL_MODULE
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![EventDecl::new(
            name!("token-dealt"),
            VisibilityClass::Public,
        )]
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, rng: &mut DetRng) -> Vec<Event> {
        let Some(holder) = rng.choose(&ctx.state.seats).copied() else {
            return Vec::new();
        };
        let mut events: Vec<Event> = ctx
            .state
            .seats
            .iter()
            .map(|seat| Event::TruthSet {
                subject: Subject::Seat(*seat),
                fact: HOLDS_TOKEN,
                value: Value::Bool(*seat == holder),
            })
            .collect();
        events.push(Event::Told {
            seat: holder,
            about: Subject::Seat(holder),
            fact: HOLDS_TOKEN,
            look: Look {
                truth: Value::Bool(true),
                shown: Value::Bool(true),
                chosen_by: Chooser::Truth,
            },
        });
        events.push(Event::Module {
            module: DEAL_MODULE,
            name: name!("token-dealt"),
            data: Value::Unit,
            visibility: Visibility::Public,
        });
        events
    }

    fn handle(
        &self,
        _ctx: &ModuleContext<'_>,
        _command: &Command,
        _rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        Err(Refusal(name!("unknown-action")))
    }
}

#[derive(Debug)]
struct Search;

impl Module for Search {
    fn id(&self) -> ModuleId {
        SEARCH_MODULE
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![
            EventDecl::new(name!("accused"), VisibilityClass::Public),
            EventDecl::new(name!("token-found"), VisibilityClass::Public),
        ]
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        _rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        if command.action != name!("accuse") {
            return Err(Refusal(name!("unknown-action")));
        }
        // The Narrator can accuse for a seat, with `{by, target}`.
        let (by, target) = match command.actor {
            Actor::Seat(by) => (by, &command.args),
            Actor::Facilitator => {
                let by = command.args.get(&name!("by")).and_then(Value::as_seat);
                let target = command.args.get(&name!("target"));
                by.zip(target).ok_or(Refusal(name!("only-seats-accuse")))?
            }
            Actor::Host | Actor::Policy(_) => {
                return Err(Refusal(name!("only-seats-accuse")));
            }
        };
        let target = target
            .as_seat()
            .filter(|t| *t != by && ctx.state.has_seat(*t))
            .ok_or(Refusal(name!("bad-target")))?;

        let mut data = BTreeMap::new();
        data.insert(name!("by"), Value::Seat(by));
        data.insert(name!("target"), Value::Seat(target));
        let mut events = vec![Event::Module {
            module: SEARCH_MODULE,
            name: name!("accused"),
            data: Value::Map(data),
            visibility: Visibility::Public,
        }];
        // Ending the game is a rule that runs the game, so it reads the truth directly.
        let found = ctx
            .state
            .truth
            .get(Subject::Seat(target), &HOLDS_TOKEN)
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if found {
            events.push(Event::Announced {
                about: Subject::Seat(target),
                fact: HOLDS_TOKEN,
                value: Value::Bool(true),
            });
            events.push(Event::Module {
                module: SEARCH_MODULE,
                name: name!("token-found"),
                data: Value::Seat(target),
                visibility: Visibility::Public,
            });
        }
        Ok(events)
    }

    fn prompts(&self, view: &SeatView, _settings: &Value) -> Vec<Offer> {
        let others = view.seats.iter().copied().filter(|s| *s != view.seat);
        vec![Offer {
            prompt: Prompt::offered(
                "accuse",
                name!("accuse"),
                PromptKind::one_seat(others.collect()),
                Text::new("accuse-someone"),
            ),
            reply: Reply::new(name!("accuse"), Args::Answer)
                .for_seat(name!("by"), Some(name!("target"))),
        }]
    }
}

/// The toy game's phase plan.
#[must_use]
pub fn plan() -> PhasePlan {
    let uses = |module: ModuleId| ModuleUse {
        module,
        settings: Value::Unit,
    };
    PhasePlan {
        start: DEAL,
        phases: vec![
            Phase {
                id: DEAL,
                modules: vec![uses(DEAL_MODULE)],
                exits: vec![Exit {
                    when: Trigger::Event {
                        module: DEAL_MODULE,
                        name: name!("token-dealt"),
                    },
                    to: Transition::To(SEARCH),
                }],
            },
            Phase {
                id: SEARCH,
                modules: vec![uses(SEARCH_MODULE)],
                exits: vec![
                    Exit {
                        when: Trigger::Event {
                            module: SEARCH_MODULE,
                            name: name!("token-found"),
                        },
                        to: Transition::End,
                    },
                    Exit {
                        when: Trigger::Deadline(SEARCH_TIMER),
                        to: Transition::End,
                    },
                    Exit {
                        when: Trigger::Advance,
                        to: Transition::Interrupt(PAUSE),
                    },
                ],
            },
            Phase {
                id: PAUSE,
                modules: vec![],
                exits: vec![Exit {
                    when: Trigger::Advance,
                    to: Transition::Resume,
                }],
            },
        ],
    }
}

/// The toy game for `seat_count` seats.
///
/// # Errors
///
/// Never in practice; returns a [`GameError`] only if the plan above stops passing its checks.
pub fn game(seat_count: u16) -> Result<Game, GameError> {
    Game::new(plan(), vec![Box::new(Deal), Box::new(Search)], seat_count)
}
