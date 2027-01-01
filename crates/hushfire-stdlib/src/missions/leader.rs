//! Who leads: a place that goes round the table.
//!
//! When its phase starts the module says who leads and publishes [`LEADER_CHOSEN`], so a plan
//! puts it in a short phase of its own with an exit on that. Every time the phase starts again,
//! someone else leads.
//!
//! # Settings
//!
//! - `first`: `random` (the default) or `first-seat`: who leads first.
//! - `next`: how the lead moves after that.
//!   - `next-seat` (the default): to the next player round the table.
//!   - `stays`: it doesn't, while the leader still plays.
//!   - `leader-chooses`: the leader picks anyone else. It breaks the round only once: the next
//!     `next-seat` carries on after whoever led in turn, not after the one picked.
//! - `seconds`: how long the leader has to pick. Then someone else is picked at random.
//!
//! # Commands
//!
//! `choose` with a seat, from the leader or the Narrator, while the leader is picking.
//!
//! # Events
//!
//! | Event             | Who sees it | Data       |
//! | ----------------- | ----------- | ---------- |
//! | `leader-choosing` | everyone    | `{by}`     |
//! | `leader-chosen`   | everyone    | `{leader}` |

use hushfire_engine::event::Event;
use hushfire_engine::id::{DeadlineId, Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command};
use hushfire_engine::module::{EventDecl, Module, ModuleContext, Refusal, Unattended};
use hushfire_engine::name;
use hushfire_engine::projection::{PublicView, SeatView};
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{NarratorParts, TableParts, of_module};
use hushfire_engine::screen::prompt::{Args, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use super::{LEADER, or_everyone, own, players};
use crate::data::{end_timer, event, map, read_seats, seats, set_game, set_timer};
use crate::day::game_fact;
use crate::day::settings::{Fields, SECONDS, SettingsError};

/// The module's identifier.
pub const LEADER_MODULE: ModuleId = ModuleId(name!("leader"));

/// The leader is picking who leads next. Public. Data: `{by}`.
pub const LEADER_CHOOSING: Name = name!("leader-choosing");
/// Someone leads now. Public. Data: `{leader}`.
pub const LEADER_CHOSEN: Name = name!("leader-chosen");
/// The `choose` action: the seat that leads next.
pub const CHOOSE: Name = name!("choose");
/// The timer for the leader's pick, when the settings give it one.
pub const LEADER_TIMER: DeadlineId = DeadlineId(name!("leader-timer"));

const FIRST: Name = name!("first");
const NEXT: Name = name!("next");
const BY: Name = name!("by");
const LEADER_KEY: Name = name!("leader");
const AT: Name = name!("at");
const AFTER: Name = name!("after");
/// Whose turn to lead it was last: `{at, after}`, with everyone who sat after them, in order, in
/// case they leave.
const ROUND: Fact = Fact(name!("leader-round"));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Begins {
    Random,
    FirstSeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Moves {
    NextSeat,
    Stays,
    LeaderChooses,
}

#[derive(Debug)]
struct Settings {
    first: Begins,
    next: Moves,
    seconds: Option<u32>,
}

impl Settings {
    fn parse(settings: &Value) -> Result<Self, SettingsError> {
        let fields = Fields::new(settings, &[FIRST, NEXT, SECONDS])?;
        let first = [
            (name!("random"), Begins::Random),
            (name!("first-seat"), Begins::FirstSeat),
        ];
        let next = [
            (name!("next-seat"), Moves::NextSeat),
            (name!("stays"), Moves::Stays),
            (name!("leader-chooses"), Moves::LeaderChooses),
        ];
        let next = fields.choice(&NEXT, &next, Moves::NextSeat)?;
        let seconds = fields.seconds()?;
        if seconds.is_some() && next != Moves::LeaderChooses {
            return Err(SettingsError::Needs(SECONDS, NEXT));
        }
        Ok(Self {
            first: fields.choice(&FIRST, &first, Begins::Random)?,
            next,
            seconds,
        })
    }
}

/// Says who leads. See the [module docs](self).
#[derive(Debug, Clone, Copy, Default)]
pub struct Leader;

/// Everyone who sits after `seat`, going round.
fn after(seated: &[SeatId], seat: SeatId) -> Option<Vec<SeatId>> {
    let at = seated.iter().position(|s| *s == seat)?;
    let (before, rest) = seated.split_at(at);
    Some(rest.iter().skip(1).chain(before).copied().collect())
}

/// Whose turn it is to lead after the last one in turn, or `None` if nobody has led yet.
fn next_in_turn(state: &GameState, playing: &[SeatId]) -> Option<SeatId> {
    let round = game_fact(state, &ROUND);
    let last = round.get(&AT)?.as_seat()?;
    let order = after(&state.seats, last).unwrap_or_else(|| read_seats(round.get(&AFTER)));
    let next = order.into_iter().find(|seat| playing.contains(seat));
    next.or_else(|| playing.first().copied())
}

fn chosen(leader: SeatId) -> Vec<Event> {
    let data = map([(LEADER_KEY, Value::Seat(leader))]);
    vec![
        set_game(LEADER, Value::Seat(leader)),
        event(LEADER_MODULE, LEADER_CHOSEN, data, Visibility::Public),
    ]
}

/// Someone leads because it's their turn.
fn in_turn(state: &GameState, leader: SeatId) -> Vec<Event> {
    let order = after(&state.seats, leader).unwrap_or_default();
    let round = map([(AT, Value::Seat(leader)), (AFTER, seats(&order))]);
    [set_game(ROUND, round)]
        .into_iter()
        .chain(chosen(leader))
        .collect()
}

/// The leader who's picking the next one, while they are.
fn choosing<'e>(events: impl Iterator<Item = (&'e Name, &'e Value)>) -> Option<SeatId> {
    let (name, data) = events.last()?;
    (*name == LEADER_CHOOSING).then(|| data.get(&BY)?.as_seat())?
}

/// Who the leader can pick.
fn others(playing: &[SeatId], by: SeatId) -> Vec<SeatId> {
    playing.iter().copied().filter(|seat| *seat != by).collect()
}

/// The question of who leads next, for whoever answers it.
fn asks(phases_entered: usize, others: Vec<SeatId>, settings: &Value) -> Offer {
    let mut prompt = Prompt::asked(
        format!("leader-{phases_entered}"),
        name!("choose-leader"),
        PromptKind::one_seat(others),
        Text::new("choose-leader"),
    );
    let timed = Settings::parse(settings).is_ok_and(|s| s.seconds.is_some());
    prompt.deadline = timed.then_some(LEADER_TIMER);
    Offer {
        prompt,
        reply: Reply::new(CHOOSE, Args::Answer),
    }
}

impl Module for Leader {
    fn id(&self) -> ModuleId {
        LEADER_MODULE
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![
            EventDecl::new(LEADER_CHOOSING, VisibilityClass::Public),
            EventDecl::new(LEADER_CHOSEN, VisibilityClass::Public),
        ]
    }

    fn check_settings(&self, _: &PhaseId, settings: &Value) -> Result<(), String> {
        let parsed = Settings::parse(settings);
        parsed.map(|_| ()).map_err(|e| e.to_string())
    }

    fn waits_for_answers(&self) -> bool {
        true
    }

    fn unattended(&self, settings: &Value) -> Unattended {
        match Settings::parse(settings) {
            Ok(s) if s.next != Moves::LeaderChooses || s.seconds.is_some() => {
                Unattended::Ends(vec![LEADER_CHOSEN])
            }
            _ => Unattended::Waits,
        }
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, rng: &mut DetRng) -> Vec<Event> {
        // Bad settings are caught when the pack is compiled.
        let Ok(settings) = Settings::parse(ctx.settings) else {
            return Vec::new();
        };
        let playing = players(ctx.state);
        let leader = game_fact(ctx.state, &LEADER)
            .as_seat()
            .filter(|seat| playing.contains(seat));
        match (settings.next, leader) {
            (Moves::Stays, Some(leader)) => return chosen(leader),
            (Moves::LeaderChooses, Some(leader)) if playing.len() > 1 => {
                let data = map([(BY, Value::Seat(leader))]);
                let asks = event(LEADER_MODULE, LEADER_CHOOSING, data, Visibility::Public);
                let timer = settings.seconds;
                let timer = timer.map(|s| set_timer(LEADER_MODULE, LEADER_TIMER, s));
                return [asks].into_iter().chain(timer).collect();
            }
            _ => {}
        }
        let first = || match settings.first {
            Begins::Random => rng.choose(&playing).copied(),
            Begins::FirstSeat => playing.first().copied(),
        };
        let next = next_in_turn(ctx.state, &playing).or_else(first);
        next.map_or_default(|seat| in_turn(ctx.state, seat))
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        _: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let by = choosing(own(ctx.history, &LEADER_MODULE)).ok_or(Refusal(name!("not-now")))?;
        match command.actor {
            Actor::Facilitator => {}
            Actor::Seat(seat) if seat == by => {}
            _ => return Err(Refusal(name!("not-allowed"))),
        }
        if command.action != CHOOSE {
            return Err(Refusal(name!("unknown-action")));
        }
        let seat = command.args.as_seat();
        let seat = seat
            .filter(|seat| others(&players(ctx.state), by).contains(seat))
            .ok_or(Refusal(name!("bad-target")))?;
        let timer = end_timer(ctx.state, LEADER_MODULE, LEADER_TIMER);
        Ok(timer.into_iter().chain(chosen(seat)).collect())
    }

    fn on_deadline(
        &self,
        ctx: &ModuleContext<'_>,
        deadline: &DeadlineId,
        rng: &mut DetRng,
    ) -> Vec<Event> {
        let by = choosing(own(ctx.history, &LEADER_MODULE));
        let Some(by) = by.filter(|_| *deadline == LEADER_TIMER) else {
            return Vec::new();
        };
        let playing = players(ctx.state);
        // Everyone else may have died or left since. Then whoever is here leads.
        let pick = rng.choose(&others(&playing, by)).copied();
        pick.or_else(|| playing.first().copied())
            .map_or_default(chosen)
    }

    fn table(&self, view: &PublicView, _: &Value) -> TableParts {
        let leader = of_module(&view.events, &LEADER_MODULE)
            .rfind(|(name, _)| **name == LEADER_CHOSEN)
            .and_then(|(_, data)| data.get(&LEADER_KEY)?.as_seat());
        TableParts {
            badges: leader
                .filter(|seat| view.seats.contains(seat))
                .map(|seat| (seat, Text::new("leads")))
                .into_iter()
                .collect(),
            ..TableParts::default()
        }
    }

    fn prompts(&self, view: &SeatView, settings: &Value) -> Vec<Offer> {
        if choosing(of_module(view.this_phase(), &LEADER_MODULE)) != Some(view.seat) {
            return Vec::new();
        }
        let playing = or_everyone(view.alive(), &view.seats);
        let others = others(&playing, view.seat);
        vec![asks(view.phases_entered(), others, settings)]
    }

    fn narrator(&self, _: &GameState, view: &PublicView, settings: &Value) -> NarratorParts {
        // The Narrator picks for a leader who has left. A leader who's here has the question.
        let by = choosing(of_module(view.this_phase(), &LEADER_MODULE));
        let gone = by.filter(|by| !view.seats.contains(by));
        let asks = gone.map(|by| {
            let playing = or_everyone(view.alive(), &view.seats);
            asks(view.phases_entered(), others(&playing, by), settings)
        });
        NarratorParts {
            offers: asks.into_iter().collect(),
            ..NarratorParts::default()
        }
    }

    fn working_facts(&self) -> Vec<Fact> {
        vec![LEADER, ROUND]
    }
}
