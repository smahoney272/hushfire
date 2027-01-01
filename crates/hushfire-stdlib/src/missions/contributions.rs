//! Secret contributions: a team helps or harms in secret, and only the totals are revealed.
//!
//! When the phase starts, each player on the team is asked to help or to harm. They can change
//! their mind until everyone has answered. Then the module counts the answers and publishes
//! [`CONTRIBUTIONS_PASSED`] or [`CONTRIBUTIONS_FAILED`], and a plan needs an exit on each.
//!
//! **Nobody learns who harmed** until the finished game is revealed. Until the end nobody but the Narrator knows who has answered
//! either, and the result has totals but no names. If someone never answered, the table can't tell
//! that from the result: they count as helping. What a player can choose is shown to them alone.
//!
//! # Settings
//!
//! - `who`: `team` (the default), the last team approved ([`CHOSEN_TEAM`]), or `everyone`.
//! - `needed`: how many have to harm for it to fail: a whole number from 1 (the default), or a list
//!   of `{players, rounds}` rows, as in [proposals](super::proposals).
//! - `may-harm`: a list of teams, such as `[wreckers]`. Only their players can harm. Without it anyone
//!   can. It goes by a player's true team, so in a game where some don't know their own, leave
//!   it out: what they're offered would tell them.
//! - `reveal`: `totals` (the default), or `result` to say only whether it failed.
//! - `seconds`: how long they have. Then whoever hasn't answered counts as helping.
//!
//! # Commands
//!
//! | Action       | From                                          | Args             |
//! | ------------ | --------------------------------------------- | ---------------- |
//! | `contribute` | a player on the team, or the Narrator for one | `help` or `harm` |
//! | `close`      | the Narrator                                  | unit             |
//!
//! The Narrator sends `contribute` with `{seat, contribution}`.
//!
//! # Events
//!
//! | Event                   | Who sees it  | Data                                |
//! | ----------------------- | ------------ | ----------------------------------- |
//! | `contributions-asked`   | everyone     | `{round, seats, needed}`            |
//! | `contribution-offered`  | the player   | `{round, may-harm}`                 |
//! | `contributed`           | the player   | `{round, seat, contribution}`       |
//! | `contributions-counted` | the Narrator | `{round, helps, harms, harmed-by}`  |
//! | `contributions-passed`  | everyone     | `{round, helps, harms}`, or `{round}` |
//! | `contributions-failed`  | everyone     | `{round, helps, harms}`, or `{round}` |

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::event::Event;
use hushfire_engine::id::{DeadlineId, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command};
use hushfire_engine::module::{EventDecl, Heard, Module, ModuleContext, Refusal, Unattended};
use hushfire_engine::name;
use hushfire_engine::projection::{PublicView, SeatView};
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{NarratorParts, of_module, story};
use hushfire_engine::screen::prompt::{Answer, Args, Choice, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use super::{CHOSEN_TEAM, Sizes, number, or_everyone, own, players};
use crate::data::{end_timer, event, int, map, read_seats, seats, set_timer};
use crate::day::settings::{Fields, SECONDS, SettingsError, wrong};
use crate::day::{TEAM, game_fact, seat_fact};
use crate::records::narrator_only;

/// The module's identifier.
pub const CONTRIBUTIONS: ModuleId = ModuleId(name!("contributions"));

/// A team is asked to contribute. Public. Data: `{round, seats, needed}`.
pub const CONTRIBUTIONS_ASKED: Name = name!("contributions-asked");
/// What one player can choose. Seen by that seat. Data: `{round, may-harm}`.
pub const CONTRIBUTION_OFFERED: Name = name!("contribution-offered");
/// A player chose. Seen by that seat. Data: `{round, seat, contribution}`.
pub const CONTRIBUTED: Name = name!("contributed");
/// Who harmed. Truth only. Data: `{round, helps, harms, harmed-by}`.
pub const CONTRIBUTIONS_COUNTED: Name = name!("contributions-counted");
/// Too few harmed it. Public. Data: `{round, helps, harms}`, or `{round}`.
pub const CONTRIBUTIONS_PASSED: Name = name!("contributions-passed");
/// Enough harmed it. Public. Data: `{round, helps, harms}`, or `{round}`.
pub const CONTRIBUTIONS_FAILED: Name = name!("contributions-failed");

/// The `contribute` action: [`HELP`] or [`HARM`].
pub const CONTRIBUTE: Name = name!("contribute");
/// The `close` action: count the answers as they stand.
pub const CLOSE: Name = name!("close");
/// Helping the team.
pub const HELP: Name = name!("help");
/// Harming the team.
pub const HARM: Name = name!("harm");

/// The timer for contributing, when the settings give it one.
pub const CONTRIBUTION_TIMER: DeadlineId = DeadlineId(name!("contribution-timer"));

const WHO: Name = name!("who");
const NEEDED: Name = name!("needed");
const MAY_HARM: Name = name!("may-harm");
const REVEAL: Name = name!("reveal");
const ROUND: Name = name!("round");
const SEAT: Name = name!("seat");
const SEATS: Name = name!("seats");
const CONTRIBUTION: Name = name!("contribution");
const HELPS: Name = name!("helps");
const HARMS: Name = name!("harms");
const HARMED_BY: Name = name!("harmed-by");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Who {
    Team,
    Everyone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reveal {
    Totals,
    Result,
}

#[derive(Debug)]
struct Settings {
    who: Who,
    needed: Sizes,
    /// The teams whose players can harm, or `None` for anyone.
    may_harm: Option<BTreeSet<Name>>,
    reveal: Reveal,
    seconds: Option<u32>,
}

impl Settings {
    fn parse(settings: &Value) -> Result<Self, SettingsError> {
        let fields = Fields::new(settings, &[WHO, NEEDED, MAY_HARM, REVEAL, SECONDS])?;
        let may_harm = fields.get(&MAY_HARM).map(|teams| {
            let teams = teams.as_list().unwrap_or_default();
            let teams: Option<BTreeSet<Name>> =
                teams.iter().map(|t| t.as_name().cloned()).collect();
            teams
                .filter(|teams| !teams.is_empty())
                .ok_or_else(|| wrong(&MAY_HARM, "a list of teams"))
        });
        let who = [
            (name!("team"), Who::Team),
            (name!("everyone"), Who::Everyone),
        ];
        let reveal = [
            (name!("totals"), Reveal::Totals),
            (name!("result"), Reveal::Result),
        ];
        Ok(Self {
            who: fields.choice(&WHO, &who, Who::Team)?,
            needed: Sizes::parse(&fields, &NEEDED)?.unwrap_or(Sizes::Same(1)),
            may_harm: may_harm.transpose()?,
            reveal: fields.choice(&REVEAL, &reveal, Reveal::Totals)?,
            seconds: fields.seconds()?,
        })
    }
}

/// A team that's contributing.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Open {
    round: i64,
    seats: Vec<SeatId>,
    needed: i64,
    /// What each seat was offered and chose, as far as the events read say.
    may_harm: BTreeMap<SeatId, bool>,
    chose: BTreeMap<SeatId, Name>,
}

impl Open {
    /// Those on the team who still play and haven't answered.
    fn waiting(&self, state: &GameState) -> Vec<SeatId> {
        let playing = players(state);
        let waits = |seat: &SeatId| playing.contains(seat) && !self.chose.contains_key(seat);
        self.seats.iter().copied().filter(waits).collect()
    }
}

/// The team contributing now, if one is, and how many have finished.
///
/// The offer to a seat names nobody, so `me` is whose it is where only one seat's events are read.
fn read<'e>(
    events: impl Iterator<Item = (&'e Name, &'e Value)>,
    me: Option<SeatId>,
) -> (Option<Open>, i64) {
    let (mut open, mut done): (Option<Open>, i64) = (None, 0);
    for (name, data) in events {
        if *name == CONTRIBUTIONS_ASKED {
            open = Some(Open {
                round: number(data, &ROUND),
                seats: read_seats(data.get(&SEATS)),
                needed: number(data, &NEEDED),
                may_harm: BTreeMap::new(),
                chose: BTreeMap::new(),
            });
        } else if *name == CONTRIBUTIONS_PASSED || *name == CONTRIBUTIONS_FAILED {
            open = None;
            done += 1;
        } else if let Some(open) = &mut open {
            let seat = data.get(&SEAT).and_then(Value::as_seat).or(me);
            let chose = data.get(&CONTRIBUTION).and_then(Value::as_name);
            if let (Some(seat), Some(chose)) = (seat, chose) {
                open.chose.insert(seat, chose.clone());
            } else if let (Some(seat), Some(may)) = (seat, data.get(&MAY_HARM)) {
                open.may_harm.insert(seat, *may == Value::Bool(true));
            }
        }
    }
    (open, done)
}

/// Runs secret contributions. See the [module docs](self).
#[derive(Debug, Clone, Copy, Default)]
pub struct Contributions;

fn settings(ctx: &ModuleContext<'_>) -> Result<Settings, Refusal> {
    Settings::parse(ctx.settings).map_err(|_| Refusal(name!("bad-settings")))
}

fn may_harm(state: &GameState, settings: &Settings, seat: SeatId) -> bool {
    settings.may_harm.as_ref().is_none_or(|teams| {
        let team = seat_fact(state, seat, &TEAM).as_name();
        team.is_some_and(|team| teams.contains(team))
    })
}

/// Counts the answers and says how it went.
fn finish(state: &GameState, settings: &Settings, open: &Open) -> Vec<Event> {
    let harmed: Vec<SeatId> = open
        .seats
        .iter()
        .copied()
        .filter(|seat| open.chose.get(seat) == Some(&HARM))
        .collect();
    let round = (ROUND, Value::Int(open.round));
    let totals = [
        (HELPS, int(open.seats.len().saturating_sub(harmed.len()))),
        (HARMS, int(harmed.len())),
    ];
    let failed = i64::try_from(harmed.len()).unwrap_or(i64::MAX) >= open.needed;
    let counted = [round.clone(), (HARMED_BY, seats(&harmed))];
    let counted = map(counted.into_iter().chain(totals.clone()));
    let told = match settings.reveal {
        Reveal::Totals => map([round].into_iter().chain(totals)),
        Reveal::Result => map([round]),
    };
    let result = if failed {
        CONTRIBUTIONS_FAILED
    } else {
        CONTRIBUTIONS_PASSED
    };
    let timer = end_timer(state, CONTRIBUTIONS, CONTRIBUTION_TIMER);
    let truth = Visibility::TruthOnly;
    timer
        .into_iter()
        .chain([
            event(CONTRIBUTIONS, CONTRIBUTIONS_COUNTED, counted, truth),
            event(CONTRIBUTIONS, result, told, Visibility::Public),
        ])
        .collect()
}

impl Module for Contributions {
    fn id(&self) -> ModuleId {
        CONTRIBUTIONS
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![
            EventDecl::new(CONTRIBUTIONS_ASKED, VisibilityClass::Public),
            EventDecl::new(CONTRIBUTION_OFFERED, VisibilityClass::Seats),
            EventDecl::new(CONTRIBUTED, VisibilityClass::Seats),
            EventDecl::new(CONTRIBUTIONS_COUNTED, VisibilityClass::TruthOnly),
            EventDecl::new(CONTRIBUTIONS_PASSED, VisibilityClass::Public),
            EventDecl::new(CONTRIBUTIONS_FAILED, VisibilityClass::Public),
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
            Ok(s) if s.seconds.is_some() => {
                Unattended::Ends(vec![CONTRIBUTIONS_PASSED, CONTRIBUTIONS_FAILED])
            }
            _ => Unattended::Waits,
        }
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, _: &mut DetRng) -> Vec<Event> {
        // Bad settings are caught when the pack is compiled.
        let Ok(settings) = settings(ctx) else {
            return Vec::new();
        };
        let playing = players(ctx.state);
        let team = read_seats(Some(game_fact(ctx.state, &CHOSEN_TEAM)));
        let chosen: Vec<SeatId> = match settings.who {
            Who::Team => team.into_iter().filter(|s| playing.contains(s)).collect(),
            Who::Everyone => Vec::new(),
        };
        // With no team left to ask, everyone is.
        let team = if chosen.is_empty() { playing } else { chosen };
        let (_, done) = read(own(ctx.history, &CONTRIBUTIONS), None);
        let round = done + 1;
        let needed = settings.needed.at(ctx.state.seats.len(), round);
        let asked = map([
            (ROUND, Value::Int(round)),
            (SEATS, seats(&team)),
            (NEEDED, int(needed)),
        ]);
        let mut events = vec![event(
            CONTRIBUTIONS,
            CONTRIBUTIONS_ASKED,
            asked,
            Visibility::Public,
        )];
        events.extend(team.iter().map(|seat| {
            let offer = map([
                (ROUND, Value::Int(round)),
                (MAY_HARM, Value::Bool(may_harm(ctx.state, &settings, *seat))),
            ]);
            let only = Visibility::seat(*seat);
            event(CONTRIBUTIONS, CONTRIBUTION_OFFERED, offer, only)
        }));
        let timer = settings.seconds;
        events.extend(timer.map(|s| set_timer(CONTRIBUTIONS, CONTRIBUTION_TIMER, s)));
        events
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        _: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let settings = settings(ctx)?;
        let (open, _) = read(own(ctx.history, &CONTRIBUTIONS), None);
        let mut open = open.ok_or(Refusal(name!("not-now")))?;
        if command.action == CLOSE {
            narrator_only(command)?;
            return Ok(finish(ctx.state, &settings, &open));
        }
        if command.action != CONTRIBUTE {
            return Err(Refusal(name!("unknown-action")));
        }
        let (seat, given) = match command.actor {
            Actor::Seat(seat) => (Some(seat), Some(&command.args)),
            Actor::Facilitator => (
                command.args.get(&SEAT).and_then(Value::as_seat),
                command.args.get(&CONTRIBUTION),
            ),
            _ => return Err(Refusal(name!("not-allowed"))),
        };
        let seat = seat
            .filter(|seat| open.seats.contains(seat) && players(ctx.state).contains(seat))
            .ok_or(Refusal(name!("not-allowed")))?;
        let given = given
            .and_then(Value::as_name)
            .filter(|c| **c == HELP || (**c == HARM && may_harm(ctx.state, &settings, seat)))
            .ok_or(Refusal(name!("bad-answer")))?;
        let data = map([
            (ROUND, Value::Int(open.round)),
            (SEAT, Value::Seat(seat)),
            (CONTRIBUTION, Value::Name(given.clone())),
        ]);
        let only = Visibility::seat(seat);
        let mut events = vec![event(CONTRIBUTIONS, CONTRIBUTED, data, only)];
        open.chose.insert(seat, given.clone());
        if open.waiting(ctx.state).is_empty() {
            events.extend(finish(ctx.state, &settings, &open));
        }
        Ok(events)
    }

    /// Someone who died or left isn't waited for, so everyone still here may have answered.
    fn on_heard(
        &self,
        ctx: &ModuleContext<'_>,
        _: &Heard,
        _: &[Event],
        _: &mut DetRng,
    ) -> Vec<Event> {
        let (open, _) = read(own(ctx.history, &CONTRIBUTIONS), None);
        match (open, settings(ctx)) {
            (Some(open), Ok(settings)) if open.waiting(ctx.state).is_empty() => {
                finish(ctx.state, &settings, &open)
            }
            _ => Vec::new(),
        }
    }

    fn on_deadline(
        &self,
        ctx: &ModuleContext<'_>,
        deadline: &DeadlineId,
        _: &mut DetRng,
    ) -> Vec<Event> {
        let (open, _) = read(own(ctx.history, &CONTRIBUTIONS), None);
        match (open, settings(ctx)) {
            (Some(open), Ok(settings)) if *deadline == CONTRIBUTION_TIMER => {
                finish(ctx.state, &settings, &open)
            }
            _ => Vec::new(),
        }
    }

    fn prompts(&self, view: &SeatView, settings: &Value) -> Vec<Offer> {
        let events = view.this_phase();
        let (Some(open), _) = read(of_module(events, &CONTRIBUTIONS), Some(view.seat)) else {
            return Vec::new();
        };
        let playing = or_everyone(view.alive(), &view.seats);
        if !open.seats.contains(&view.seat) || !playing.contains(&view.seat) {
            return Vec::new();
        }
        let may_harm = open.may_harm.get(&view.seat) == Some(&true);
        let choices = [Some(HELP), may_harm.then_some(HARM)];
        let choices = choices.into_iter().flatten().map(|id| Choice {
            wording: Text::new(format!("contribution-{id}")),
            id,
        });
        let mut prompt = Prompt::asked(
            format!("contribution-{}", open.round),
            CONTRIBUTION,
            PromptKind::ChooseOptions {
                choices: choices.collect(),
                least: 1,
                most: 1,
            },
            Text::new("contribution"),
        );
        prompt.can_change = true;
        let chose = open.chose.get(&view.seat);
        prompt.current = chose.map(|chose| Answer::Options(vec![chose.clone()]));
        if Settings::parse(settings).is_ok_and(|s| s.seconds.is_some()) {
            prompt.deadline = Some(CONTRIBUTION_TIMER);
        }
        vec![Offer {
            prompt,
            reply: Reply::new(CONTRIBUTE, Args::Answer).for_seat(SEAT, Some(CONTRIBUTION)),
        }]
    }

    fn narrator(&self, _: &GameState, view: &PublicView, _: &Value) -> NarratorParts {
        let events = view.this_phase();
        let (Some(open), _) = read(of_module(events, &CONTRIBUTIONS), None) else {
            return NarratorParts::default();
        };
        let close = Prompt::offered(
            format!("contribution-close-{}", open.round),
            name!("contribution-close"),
            PromptKind::Acknowledge,
            Text::new("contribution-close"),
        );
        NarratorParts {
            offers: vec![Offer {
                prompt: close,
                reply: Reply::new(CLOSE, Args::Fixed(Value::Unit)),
            }],
            ..NarratorParts::default()
        }
    }

    fn deeds(&self, name: &Name, data: &Value) -> Vec<(SeatId, Text)> {
        if *name != CONTRIBUTIONS_COUNTED {
            return Vec::new();
        }
        let harmed = read_seats(data.get(&HARMED_BY)).into_iter();
        harmed
            .map(|seat| (seat, Text::new("harmed-in-secret")))
            .collect()
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        // What a player was offered is on their screen already.
        if *name == CONTRIBUTION_OFFERED {
            return None;
        }
        let mut text = story(name, data);
        let told = *name == CONTRIBUTIONS_PASSED || *name == CONTRIBUTIONS_FAILED;
        if told && data.get(&HARMS).is_none() {
            text.key.push_str("-untold");
        }
        if *name == CONTRIBUTIONS_COUNTED && read_seats(data.get(&HARMED_BY)).is_empty() {
            text.key.push_str("-none");
        }
        Some(text)
    }
}
