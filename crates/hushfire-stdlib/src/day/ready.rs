//! Ready to vote: players end a phase early together
//! ([ADR 0075](../../../../docs/adr/0075-ready-to-vote.md)).
//!
//! Each living player can say they're ready, and take it back until the phase ends. Once enough are
//! ready the module publishes `enough-ready`, and an exit on it moves the phase on. Everyone sees
//! how many are ready, and who only if the settings say so.
//!
//! # Settings
//!
//! - `needed`: `off` (the default), `everyone` alive, `more-than-half` of the living, or a whole
//!   number from 1. A number higher than the living means everyone alive.
//! - `names` (true or false, default false): whether everyone sees who's ready.
//!
//! # Commands
//!
//! | Action      | From                                   | Args |
//! | ----------- | -------------------------------------- | ---- |
//! | `ready`     | a living seat, or the Narrator for one | unit |
//! | `not-ready` | a living seat, or the Narrator for one | unit |
//!
//! # Events
//!
//! | Event          | Who sees it   | Data                                             |
//! | -------------- | ------------- | ------------------------------------------------ |
//! | `readied`      | the seat      | `{seat, ready}`                                  |
//! | `ready-count`  | everyone      | `{ready, needed}`, and `seats` where names show  |
//! | `enough-ready` | everyone      | nothing                                          |
//!
//! Who counts as living is who is shown alive, so a hidden death changes no number (ADR 0040).

use hushfire_engine::event::Event;
use hushfire_engine::id::{Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{EventDecl, Heard, Module, ModuleContext, Refusal};
use hushfire_engine::name;
use hushfire_engine::projection::{PublicView, SeatView};
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{TableParts, of_module};
use hushfire_engine::screen::prompt::{Args, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::screen::view::Readiness;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use super::settings::{Fields, SettingsError, wrong};
use super::{seat_fact, shown_alive, shown_living};
use crate::data::{event, int, map, read_seats, seats, set_truth};

/// The module's identifier.
pub const READY: ModuleId = ModuleId(name!("ready"));

/// Enough players are ready, so the phase can end. Public.
pub const ENOUGH_READY: Name = name!("enough-ready");

const COUNT: Name = name!("ready-count");
const READIED: Name = name!("readied");
const IS_READY: Name = name!("ready");
const NOT_READY: Name = name!("not-ready");
const NEEDED: Name = name!("needed");
const NAMES: Name = name!("names");
const SEAT: Name = name!("seat");
const SEATS: Name = name!("seats");
/// Whether a seat is ready in this phase. A working fact.
const STANDS: Fact = Fact(name!("ready"));

/// How many have to be ready.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Needed {
    Off,
    Everyone,
    MoreThanHalf,
    Seats(u32),
}

struct Settings {
    needed: Needed,
    names: bool,
}

impl Settings {
    fn parse(settings: &Value) -> Result<Self, SettingsError> {
        let fields = Fields::new(settings, &[NEEDED, NAMES])?;
        let needed = match fields.get(&NEEDED) {
            None => Needed::Off,
            Some(Value::Int(_)) => {
                Needed::Seats(fields.int(&NEEDED, 1, u32::from(u16::MAX))?.unwrap_or(1))
            }
            Some(given) => match given.as_name().map(Name::as_str) {
                Some("off") => Needed::Off,
                Some("everyone") => Needed::Everyone,
                Some("more-than-half") => Needed::MoreThanHalf,
                _ => {
                    let expected = "off, everyone, more-than-half or a whole number from 1";
                    return Err(wrong(&NEEDED, expected));
                }
            },
        };
        Ok(Self {
            needed,
            names: fields.flag(&NAMES, false)?,
        })
    }

    /// How many of `living` have to be ready, or `None` if nobody is asked.
    fn threshold(&self, living: usize) -> Option<usize> {
        let needed = match self.needed {
            Needed::Off => return None,
            Needed::Everyone => living,
            Needed::MoreThanHalf => living / 2 + 1,
            Needed::Seats(n) => usize::try_from(n).map_or(living, |n| n.min(living)),
        };
        // With nobody alive there's nobody to ask.
        (living > 0).then_some(needed)
    }
}

/// Lets players end a phase early. See the [module docs](self).
#[derive(Debug, Clone, Copy, Default)]
pub struct Ready;

/// What everyone sees with these seats ready.
fn count(settings: &Settings, living: &[SeatId], ready: &[SeatId]) -> Vec<Event> {
    let Some(needed) = settings.threshold(living.len()) else {
        return Vec::new();
    };
    let mut data = vec![(IS_READY, int(ready.len())), (NEEDED, int(needed))];
    if settings.names {
        data.push((SEATS, seats(ready)));
    }
    let mut events = vec![event(READY, COUNT, map(data), Visibility::Public)];
    if ready.len() >= needed {
        events.push(event(READY, ENOUGH_READY, Value::Unit, Visibility::Public));
    }
    events
}

fn is_ready(state: &GameState, seat: SeatId) -> bool {
    *seat_fact(state, seat, &STANDS) == Value::Bool(true)
}

impl Module for Ready {
    fn id(&self) -> ModuleId {
        READY
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![
            EventDecl::new(READIED, VisibilityClass::Seats),
            EventDecl::new(COUNT, VisibilityClass::Public),
            EventDecl::new(ENOUGH_READY, VisibilityClass::Public),
        ]
    }

    fn check_settings(&self, _: &PhaseId, settings: &Value) -> Result<(), String> {
        Settings::parse(settings)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, _: &mut DetRng) -> Vec<Event> {
        // Bad settings are caught when the pack is compiled; here they mean nobody is asked.
        let Ok(settings) = Settings::parse(ctx.settings) else {
            return Vec::new();
        };
        let was = ctx.state.seats.iter().copied();
        let mut events: Vec<Event> = was
            .filter(|seat| is_ready(ctx.state, *seat))
            .map(|seat| set_truth(Subject::Seat(seat), STANDS, Value::Bool(false)))
            .collect();
        let living: Vec<SeatId> = shown_living(ctx.state).collect();
        events.extend(count(&settings, &living, &[]));
        events
    }

    /// Someone who died or left no longer counts, so those still here may be enough.
    fn on_heard(
        &self,
        ctx: &ModuleContext<'_>,
        _: &Heard,
        _: &[Event],
        _: &mut DetRng,
    ) -> Vec<Event> {
        let Ok(settings) = Settings::parse(ctx.settings) else {
            return Vec::new();
        };
        let living: Vec<SeatId> = shown_living(ctx.state).collect();
        let ready: Vec<SeatId> = living
            .iter()
            .copied()
            .filter(|seat| is_ready(ctx.state, *seat))
            .collect();
        let now = count(&settings, &living, &ready);
        // Says something only when it's changed.
        let said = ctx.history.iter().rev().find(|e| is_count(e));
        if now.first() == said { Vec::new() } else { now }
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        _: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let settings = Settings::parse(ctx.settings).map_err(|_| Refusal(name!("bad-settings")))?;
        let seat = match command.actor {
            Actor::Seat(seat) => seat,
            Actor::Facilitator => command.args.as_seat().ok_or(Refusal(name!("bad-seat")))?,
            _ => return Err(Refusal(name!("not-allowed"))),
        };
        if settings.needed == Needed::Off || !shown_alive(ctx.state, seat) {
            return Err(Refusal(name!("not-allowed")));
        }
        let stands = match command.action.as_str() {
            "ready" => true,
            "not-ready" => false,
            _ => return Err(Refusal(name!("unknown-action"))),
        };
        if is_ready(ctx.state, seat) == stands {
            return Err(Refusal(name!("not-now")));
        }
        let living: Vec<SeatId> = shown_living(ctx.state).collect();
        let ready: Vec<SeatId> = living
            .iter()
            .copied()
            .filter(|s| {
                if *s == seat {
                    stands
                } else {
                    is_ready(ctx.state, *s)
                }
            })
            .collect();
        let own = map([(SEAT, Value::Seat(seat)), (IS_READY, Value::Bool(stands))]);
        let mut events = vec![
            set_truth(Subject::Seat(seat), STANDS, Value::Bool(stands)),
            event(READY, READIED, own, Visibility::Seats([seat].into())),
        ];
        events.extend(count(&settings, &living, &ready));
        Ok(events)
    }

    fn table(&self, view: &PublicView, _: &Value) -> TableParts {
        let now = of_module(view.this_phase(), &READY).rfind(|(name, _)| **name == COUNT);
        let number = |data: &Value, key: Name| u32::try_from(data.get(&key)?.as_int()?).ok();
        TableParts {
            ready: now.and_then(|(_, data)| {
                Some(Readiness {
                    ready: number(data, IS_READY)?,
                    needed: number(data, NEEDED)?,
                    seats: read_seats(data.get(&SEATS)),
                })
            }),
            ..TableParts::default()
        }
    }

    fn prompts(&self, view: &SeatView, settings: &Value) -> Vec<Offer> {
        let off = Settings::parse(settings).is_ok_and(|s| s.needed == Needed::Off);
        if off || !view.alive().contains(&view.seat) {
            return Vec::new();
        }
        let (mut changes, mut ready) = (0_usize, false);
        for (name, data) in of_module(view.this_phase(), &READY) {
            if *name != READIED {
                continue;
            }
            changes += 1;
            ready = data.get(&IS_READY).and_then(Value::as_bool) == Some(true);
        }
        let action = if ready { NOT_READY } else { IS_READY };
        // Every change makes a new button, so a double tap counts once.
        let prompt = Prompt::offered(
            format!("ready-{}-{changes}", view.phases_entered()),
            name!("ready"),
            PromptKind::Acknowledge,
            Text::new(if ready {
                "ready-take-back"
            } else {
                "ready-say"
            }),
        );
        vec![Offer {
            prompt,
            reply: Reply::new(action, Args::Fixed(Value::Seat(view.seat))),
        }]
    }

    /// The table shows the count, so only its end is worth a line in the story.
    fn story(&self, name: &Name, _: &Value) -> Option<Text> {
        (*name == ENOUGH_READY).then(|| Text::new("enough-ready"))
    }

    fn working_facts(&self) -> Vec<Fact> {
        vec![STANDS]
    }
}

fn is_count(event: &Event) -> bool {
    matches!(event, Event::Module { module, name, .. } if *module == READY && *name == COUNT)
}
