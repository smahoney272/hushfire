//! Scores: points for each player over several rounds, and who wins the match
//! ([ADR 0122](../../../docs/adr/0122-scores-over-several-rounds.md)).
//!
//! It runs in a phase of its own once a round has ended, such as after the
//! [end check](crate::day::end_check). When the phase starts it gives the points for what happened
//! since the last time, tells the table, and then either says who won the match ([`MATCH_WON`]) or
//! brings everyone who's out back in and starts the next round ([`NEXT_ROUND`]). A plan has an
//! exit for each.
//!
//! Roles are dealt once a game, so the next round doesn't go back to [`setup`](crate::setup). A
//! game that needs new sides each round deals them with the [`cards`](crate::cards) module, whose
//! `turns` step changes who is on which team.
//!
//! # Settings
//!
//! ```yaml
//! points:
//!   - { to: winners, gives: 2 }
//!   - to: { seat-in: seat }
//!     takes: 1
//!     on: [{ module: trial, event: acquitted }]
//! target: 10
//! rounds: 5
//! ```
//!
//! - `points` (needed): a list. Each has:
//!   - `to`: `winners`, the teams an end check says won; `everyone`; `living`, whoever is shown
//!     alive when points are given; `leader`; `{ team: spies }`; or `{ seat-in: by }`, the player
//!     or players the event names there.
//!   - `gives` or `takes`: how many points, from 1.
//!   - `on`: the events it's for, written as a [track](crate::missions::tracks)'s `counts` are.
//!     Points are given for each time one happened in the round. `winners` needs none.
//! - `target`: the match is won once someone has this many points.
//! - `rounds`: the match is won after this many rounds, whatever the score.
//!
//! It needs `target`, `rounds` or both. Whoever has the most points wins, and a tie is shared.
//!
//! Points are public. Giving them to a team tells the table who was on it, and giving them for an
//! event tells the table that it happened.
//!
//! # Abilities
//!
//! With a pack's rules, abilities hear `round-scored` before anyone comes back in.
//!
//! # Events
//!
//! | Event           | Who sees it | Data                     |
//! | --------------- | ----------- | ------------------------ |
//! | `points-scored` | everyone    | `{seat, points, total}`  |
//! | `points-lost`   | everyone    | `{seat, points, total}`  |
//! | `round-scored`  | everyone    | `{round, seats, totals}` |
//! | `match-won`     | everyone    | `{seats, total}`         |
//! | `next-round`    | everyone    | `{round}`                |

use std::collections::BTreeMap;
use std::sync::Arc;

use hushfire_engine::event::{Event, PlayerEvent};
use hushfire_engine::id::{Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::Command;
use hushfire_engine::language::rules::Rules;
use hushfire_engine::language::store::{HIDDEN_DEATH, WORKING, hidden_death};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{EventDecl, Heard, Module, ModuleContext, Refusal, Unattended};
use hushfire_engine::name;
use hushfire_engine::plan::{PhasePlan, PlanError, Transition, Trigger};
use hushfire_engine::projection::PublicView;
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{TableParts, of_module};
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use crate::abilities::{answer_correction, raise};
use crate::data::{event, int, map, read_seats, seats, set_truth};
use crate::day::end_check::{END_CHECK, TEAM_WON};
use crate::day::settings::{Fields, SettingsError, wrong};
use crate::day::{ALIVE, game_fact, is_alive, seat_fact, shown_alive, shown_living};
use crate::missions::tracks::{On, events};
use crate::missions::{LEADER, published};
use crate::setup::{SETUP, TEAM};

/// The module's identifier.
pub const SCORES: ModuleId = ModuleId(name!("scores"));
/// How many points a player has. A truth fact about a seat, which the table hears from events.
pub const SCORE: Fact = Fact(name!("score"));

/// Someone got points. Public. Data: `{seat, points, total}`.
pub const POINTS_SCORED: Name = name!("points-scored");
/// Someone lost points. Public. Data: `{seat, points, total}`.
pub const POINTS_LOST: Name = name!("points-lost");
/// A round's points have been given. Public. Data: `{round, seats, totals}`.
pub const ROUND_SCORED: Name = name!("round-scored");
/// The match is over. Public. Data: `{seats, total}`.
pub const MATCH_WON: Name = name!("match-won");
/// Another round starts. Public. Data: `{round}`.
pub const NEXT_ROUND: Name = name!("next-round");

/// The events abilities hear.
pub const HEARD: [Name; 1] = [ROUND_SCORED];

const POINTS: Name = name!("points");
const TARGET: Name = name!("target");
const ROUNDS: Name = name!("rounds");
const TO: Name = name!("to");
const GIVES: Name = name!("gives");
const TAKES: Name = name!("takes");
const ON: Name = name!("on");
const TEAM_KEY: Name = name!("team");
const TEAMS_KEY: Name = name!("teams");
const SEAT_IN: Name = name!("seat-in");
const SEAT: Name = name!("seat");
const SEATS: Name = name!("seats");
const TOTAL: Name = name!("total");
const TOTALS: Name = name!("totals");
const ROUND: Name = name!("round");

/// The most points one entry gives, or a match is played to.
const MOST: u32 = 10_000;

/// Who gets points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum To {
    /// The teams an end check says won.
    Winners,
    /// Everyone.
    Everyone,
    /// Whoever is shown alive.
    Living,
    /// Whoever leads.
    Leader,
    /// Everyone on a team.
    Team(Name),
    /// Whoever the event names in this field.
    SeatIn(Name),
}

/// Points for something that happens in a round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Points {
    /// Who gets them.
    pub to: To,
    /// How many: below nothing to take them away.
    pub points: i64,
    /// What they're for.
    pub on: Vec<On>,
}

/// The module's settings in one phase.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScoresSettings {
    /// What gives points.
    pub points: Vec<Points>,
    /// How many points win the match.
    pub target: Option<u32>,
    /// How many rounds the match lasts.
    pub rounds: Option<u32>,
}

impl ScoresSettings {
    /// Reads the settings from a phase plan.
    ///
    /// # Errors
    ///
    /// Returns a [`SettingsError`] if a setting is unknown, missing or wrong.
    pub fn parse(settings: &Value) -> Result<Self, SettingsError> {
        let fields = Fields::new(settings, &[POINTS, TARGET, ROUNDS])?;
        let list = fields.get(&POINTS).ok_or(SettingsError::Missing(POINTS))?;
        let list = list
            .as_list()
            .filter(|list| !list.is_empty())
            .ok_or_else(|| wrong(&POINTS, "a list of who gets points, and for what"))?;
        let target = fields.int(&TARGET, 1, MOST)?;
        let rounds = fields.int(&ROUNDS, 1, MOST)?;
        if target.is_none() && rounds.is_none() {
            // Without either, the match would never end.
            return Err(SettingsError::Needs(SCORES.0, TARGET));
        }
        Ok(Self {
            points: list.iter().map(points).collect::<Result<_, _>>()?,
            target,
            rounds,
        })
    }
}

fn points(entry: &Value) -> Result<Points, SettingsError> {
    let fields = Fields::new(entry, &[TO, GIVES, TAKES, ON])?;
    let to = to(fields.get(&TO).ok_or(SettingsError::Needs(POINTS, TO))?)?;
    let points = match (fields.int(&GIVES, 1, MOST)?, fields.int(&TAKES, 1, MOST)?) {
        (Some(_), Some(_)) => return Err(SettingsError::Conflict(GIVES, TAKES)),
        (Some(gives), None) => i64::from(gives),
        (None, Some(takes)) => -i64::from(takes),
        (None, None) => return Err(SettingsError::Needs(POINTS, GIVES)),
    };
    let on = match (events(&fields, &ON)?, &to) {
        (Some(_), To::Winners) => return Err(SettingsError::Conflict(TO, ON)),
        (None, To::Winners) => vec![On {
            module: END_CHECK,
            event: TEAM_WON,
            only: BTreeMap::new(),
        }],
        (Some(on), _) => on,
        (None, _) => return Err(SettingsError::Needs(POINTS, ON)),
    };
    Ok(Points { to, points, on })
}

fn to(value: &Value) -> Result<To, SettingsError> {
    let expected = "one of winners, everyone, living, leader, { team: ... } or { seat-in: ... }";
    if value.as_map().is_some() {
        let fields = Fields::new(value, &[TEAM_KEY, SEAT_IN])?;
        return match (fields.name(&TEAM_KEY)?, fields.name(&SEAT_IN)?) {
            (Some(team), None) => Ok(To::Team(team)),
            (None, Some(field)) => Ok(To::SeatIn(field)),
            _ => Err(wrong(&TO, expected)),
        };
    }
    match value.as_name().map(Name::as_str) {
        Some("winners") => Ok(To::Winners),
        Some("everyone") => Ok(To::Everyone),
        Some("living") => Ok(To::Living),
        Some("leader") => Ok(To::Leader),
        _ => Err(wrong(&TO, expected)),
    }
}

/// What has happened since the last round's points were given: the whole game if none were.
pub(crate) fn this_round(history: &[Event]) -> &[Event] {
    let start = history.iter().rposition(scored).map_or(0, |at| at + 1);
    history.get(start..).unwrap_or_default()
}

/// Whether this event says that a round's points have been given.
fn scored(event: &Event) -> bool {
    matches!(event, Event::Module { module, name, .. } if *module == SCORES && *name == ROUND_SCORED)
}

/// The events a viewer has seen since the last round's points were given.
pub(crate) fn since_scored(events: &[PlayerEvent]) -> &[PlayerEvent] {
    let scored = |event: &PlayerEvent| matches!(event, PlayerEvent::Module { module, name, .. } if *module == SCORES && *name == ROUND_SCORED);
    let start = events.iter().rposition(scored).map_or(0, |at| at + 1);
    events.get(start..).unwrap_or_default()
}

/// What's wrong with how a plan keeps scores, which the module can't see alone: an event that no
/// module publishes, a team the game doesn't have, or a next round that would deal roles again.
#[must_use]
pub fn problems(
    plan: &PhasePlan,
    modules: &[&dyn Module],
    is_team: impl Fn(&Name) -> bool,
) -> Vec<PlanError> {
    let mut found = Vec::new();
    for phase in &plan.phases {
        for used in phase.modules.iter().filter(|used| used.module == SCORES) {
            let mut problem = |problem: String| {
                found.push(PlanError::BadSettings {
                    phase: phase.id.clone(),
                    module: SCORES,
                    problem,
                });
            };
            // Settings that are wrong by themselves are left to the module.
            let settings = ScoresSettings::parse(&used.settings).unwrap_or_default();
            for points in &settings.points {
                for on in &points.on {
                    if !published(modules, &on.module, &on.event) {
                        let (module, event) = (&on.module, &on.event);
                        problem(format!(
                            "points wait for {module}'s {event}, which it doesn't publish"
                        ));
                    }
                }
                if let To::Team(team) = &points.to
                    && !is_team(team)
                {
                    problem(format!("points go to {team}, which isn't a team"));
                }
            }
            let again = phase
                .exits
                .iter()
                .find_map(|exit| match (&exit.when, &exit.to) {
                    (Trigger::Event { module, name }, Transition::To(to))
                        if *module == SCORES && *name == NEXT_ROUND =>
                    {
                        Some(to)
                    }
                    _ => None,
                });
            let deals = |id: &PhaseId| {
                let phase = plan.phases.iter().find(|phase| phase.id == *id);
                phase.is_some_and(|phase| phase.modules.iter().any(|used| used.module == SETUP))
            };
            if again.is_some_and(deals) {
                problem(
                    "the next round can't go back to setup, because roles are dealt once a game: \
                     deal new sides with the cards module"
                        .to_owned(),
                );
            }
        }
    }
    found
}

/// Keeps scores. See the [module docs](self).
#[derive(Debug, Clone, Default)]
pub struct Scores {
    rules: Option<Arc<Rules>>,
}

fn public<const N: usize>(name: Name, data: [(Name, Value); N]) -> Event {
    event(SCORES, name, map(data), Visibility::Public)
}

fn score(state: &GameState, seat: SeatId) -> i64 {
    seat_fact(state, seat, &SCORE).as_int().unwrap_or(0)
}

/// Whether the points for this event go to this seat.
fn gets(state: &GameState, seat: SeatId, to: &To, data: &Value) -> bool {
    let team = seat_fact(state, seat, &TEAM);
    match to {
        To::Winners => match data.get(&TEAMS_KEY).and_then(Value::as_list) {
            Some(teams) => teams.contains(team),
            None => team.as_name().is_some() && data.get(&TEAM_KEY) == Some(team),
        },
        To::Everyone => true,
        To::Living => shown_alive(state, seat),
        To::Leader => game_fact(state, &LEADER).as_seat() == Some(seat),
        To::Team(name) => team.as_name() == Some(name),
        To::SeatIn(field) => {
            let named = data.get(field);
            named.and_then(Value::as_seat) == Some(seat) || read_seats(named).contains(&seat)
        }
    }
}

/// Everyone who's out comes back in, for the next round.
fn everyone_back(state: &GameState) -> Vec<Event> {
    let shown: Vec<SeatId> = shown_living(state).collect();
    let mut events = Vec::new();
    for &seat in &state.seats {
        let about = Subject::Seat(seat);
        if hidden_death(state, seat).is_some() {
            events.push(set_truth(about, Fact(HIDDEN_DEATH), Value::Unit));
        }
        if !is_alive(state, seat) {
            events.push(set_truth(about, ALIVE, Value::Bool(true)));
        }
        if !shown.contains(&seat) {
            events.push(Event::Announced {
                about,
                fact: ALIVE,
                value: Value::Bool(true),
            });
        }
    }
    events
}

impl Scores {
    /// Scores whose rounds a pack's abilities hear.
    #[must_use]
    pub fn with_rules(rules: Arc<Rules>) -> Self {
        Self { rules: Some(rules) }
    }
}

impl Module for Scores {
    fn id(&self) -> ModuleId {
        SCORES
    }

    fn events(&self) -> Vec<EventDecl> {
        [
            POINTS_SCORED,
            POINTS_LOST,
            ROUND_SCORED,
            MATCH_WON,
            NEXT_ROUND,
        ]
        .into_iter()
        .map(|name| EventDecl::new(name, VisibilityClass::Public))
        .collect()
    }

    fn abilities(&self) -> Option<&Rules> {
        self.rules.as_deref()
    }

    fn check_settings(&self, _: &PhaseId, settings: &Value) -> Result<(), String> {
        let parsed = ScoresSettings::parse(settings);
        parsed.map(|_| ()).map_err(|e| e.to_string())
    }

    fn unattended(&self, _: &Value) -> Unattended {
        Unattended::Ends(vec![MATCH_WON, NEXT_ROUND])
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, rng: &mut DetRng) -> Vec<Event> {
        // Bad settings are caught when the pack is compiled.
        let settings = ScoresSettings::parse(ctx.settings).unwrap_or_default();
        let state = ctx.state;
        let round = ctx.history.iter().filter(|e| scored(e)).count() + 1;
        let happened = this_round(ctx.history);
        let (mut kept, mut told) = (Vec::new(), Vec::new());
        let mut totals: Vec<(SeatId, i64)> = Vec::new();
        for &seat in &state.seats {
            let points = settings.points.iter().flat_map(|points| {
                let heard = move |e| points.on.iter().find_map(|on| on.heard(e));
                let data = happened.iter().filter_map(heard);
                data.filter(|data| gets(state, seat, &points.to, data))
                    .map(|_| points.points)
            });
            let points = points.fold(0_i64, i64::saturating_add);
            let total = score(state, seat).saturating_add(points);
            totals.push((seat, total));
            if points == 0 {
                continue;
            }
            kept.push(set_truth(Subject::Seat(seat), SCORE, Value::Int(total)));
            let name = if points > 0 {
                POINTS_SCORED
            } else {
                POINTS_LOST
            };
            let points = (POINTS, int(points.unsigned_abs()));
            let seat = (SEAT, Value::Seat(seat));
            told.push(public(name, [seat, points, (TOTAL, Value::Int(total))]));
        }
        let mut events = kept;
        events.extend(told);
        let counts = totals.iter().map(|(_, total)| Value::Int(*total)).collect();
        let done = public(
            ROUND_SCORED,
            [
                (ROUND, int(round)),
                (SEATS, seats(&state.seats)),
                (TOTALS, Value::List(counts)),
            ],
        );
        let done = raise(self.rules.as_deref(), ctx, &events, vec![done], rng);
        events.extend(done);

        let best = totals.iter().map(|(_, total)| *total).max().unwrap_or(0);
        let target = settings.target.is_some_and(|n| best >= i64::from(n));
        let last = settings
            .rounds
            .is_some_and(|n| usize::try_from(n).is_ok_and(|n| round >= n));
        if target || last {
            let won: Vec<SeatId> = totals
                .iter()
                .filter(|(_, total)| *total == best)
                .map(|(seat, _)| *seat)
                .collect();
            let won = [(SEATS, seats(&won)), (TOTAL, Value::Int(best))];
            events.push(public(MATCH_WON, won));
            return events;
        }
        // Abilities may have changed who's alive as they heard the round end.
        let mut after = state.clone();
        for event in &events {
            // The engine reports an event that doesn't fit when it applies it.
            let _ = after.apply(event, ctx.at);
        }
        events.extend(everyone_back(&after));
        events.push(public(NEXT_ROUND, [(ROUND, int(round + 1))]));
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

    fn on_heard(
        &self,
        ctx: &ModuleContext<'_>,
        from: &Heard,
        events: &[Event],
        rng: &mut DetRng,
    ) -> Vec<Event> {
        answer_correction(self.rules.as_deref(), ctx, from, events, rng)
    }

    fn table(&self, view: &PublicView, _: &Value) -> TableParts {
        let counted = of_module(&view.events, &SCORES).rfind(|(name, _)| **name == ROUND_SCORED);
        let badges = counted.map_or_default(|(_, data)| {
            let totals = data.get(&TOTALS).and_then(Value::as_list);
            let totals = totals.unwrap_or_default().iter();
            read_seats(data.get(&SEATS))
                .into_iter()
                .zip(totals)
                .filter(|(seat, _)| view.seats.contains(seat))
                .map(|(seat, total)| (seat, Text::new("score-held").with(TOTAL, total)))
                .collect()
        });
        TableParts {
            badges,
            ..TableParts::default()
        }
    }

    fn working_facts(&self) -> Vec<Fact> {
        let language = WORKING.into_iter().map(Fact);
        std::iter::once(SCORE).chain(language).collect()
    }
}
