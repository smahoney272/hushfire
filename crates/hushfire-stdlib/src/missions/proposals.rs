//! Team proposals: the leader proposes a team, everyone votes on it at once, and a count of teams
//! turned down in a row can force an ending.
//!
//! When the phase starts, [`LEADER`] is asked for a team. Once it's proposed, every player votes yes
//! or no, and can change their vote until everyone has voted. Then the votes are revealed
//! together, and the module publishes one of [`TEAM_APPROVED`], [`TEAM_REJECTED`] and
//! [`PROPOSALS_FAILED`], which a plan needs exits on. An approved team becomes [`CHOSEN_TEAM`].
//!
//! # Settings
//!
//! - `size` (needed): how many are on the team: a whole number from 1, or a list of rows. A team is
//!   never bigger than everyone who can be on it.
//!
//!   ```yaml
//!   size:
//!     - { players: 5, rounds: [2, 3, 2, 3, 3] }
//!     - { players: 7, rounds: [2, 3, 3, 4, 4] }
//!   ```
//!
//!   A row is for that many seats and up. A round ends when a team is approved or the
//!   proposals fail, and the last number goes on for every round after it.
//! - `leader-joins` (true or false, default true): whether leaders can put themselves on the team.
//! - `sits-out`: who can't be on the team because they were last time: `nobody` (the default),
//!   `last-team`, or `last-team-and-leader`. Last time is the last team approved. If that leaves
//!   too few, nobody sits out.
//! - `needed`: `more-than-half` of the players (the default) or `at-least-half`. Someone who doesn't
//!   vote counts as a player, so it's as if they voted no.
//! - `ballots`: `open` (the default) to show who voted how once it's counted, or `secret` for only
//!   the totals.
//! - `limit`: how many teams in a row can be turned down. Without it there's no limit.
//! - `at-limit`: what happens at the limit. With `fail` (the default) the last team turned down
//!   publishes `proposals-failed` instead of `team-rejected`. With `approve` the last team isn't
//!   voted on: it's approved as it's proposed.
//! - `seconds`: how long the leader has, and then how long the vote has. When it runs out, a team is
//!   picked at random, or the vote is counted as it stands.
//!
//! # Commands
//!
//! | Action    | From                             | Args                     |
//! | --------- | -------------------------------- | ------------------------ |
//! | `propose` | the leader, or the Narrator      | a seat or a list of them |
//! | `vote`    | a player, or the Narrator for one | `yes` or `no`           |
//! | `close`   | the Narrator                     | unit                     |
//!
//! The Narrator sends `vote` with `{seat, vote}`.
//!
//! # Events
//!
//! | Event              | Who sees it | Data                                                       |
//! | ------------------ | ----------- | ---------------------------------------------------------- |
//! | `proposal-opened`  | everyone    | `{leader, round, attempt, limit, size, choices}`           |
//! | `team-proposed`    | everyone    | `{leader, team}`                                           |
//! | `team-vote`        | the voter   | `{seat, vote}`                                             |
//! | `team-vote-closed` | everyone    | `{team, yes, no, passed}`, and `for` and `against` if open |
//! | `team-approved`    | everyone    | `{leader, team, round}`                                    |
//! | `team-rejected`    | everyone    | `{leader, team, rejections, limit}`                        |
//! | `proposals-failed` | everyone    | `{round, rejections}`                                      |
//!
//! With a pack's rules ([`Proposals::with_rules`]), abilities hear [`HEARD`]: how the phase ended.
//!
//! Until a vote closes, only the voter and the Narrator know who has voted. `limit` is nothing if
//! there's none.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use hushfire_engine::event::Event;
use hushfire_engine::id::{DeadlineId, Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::language::store::WORKING;
use hushfire_engine::module::{EventDecl, Heard, Module, ModuleContext, Refusal, Unattended};
use hushfire_engine::name;
use hushfire_engine::projection::{PublicView, SeatView};
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{NarratorParts, TableParts, of_module, story};
use hushfire_engine::screen::prompt::{Answer, Args, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use super::{CHOSEN_TEAM, LEADER, Sizes, number, or_everyone, own, players};
use crate::abilities::{answer_correction, raise};
use crate::data::{end_timer, event, int, map, read_seats, seats, set_game, set_timer};
use crate::day::game_fact;
use crate::day::settings::{Fields, SECONDS, SettingsError};
use crate::records::narrator_only;

/// The module's identifier.
pub const PROPOSALS: ModuleId = ModuleId(name!("proposals"));

/// The leader is asked for a team. Public. Data: `{leader, round, attempt, limit, size, choices}`.
pub const PROPOSAL_OPENED: Name = name!("proposal-opened");
/// The leader proposed a team. Public. Data: `{leader, team}`.
pub const TEAM_PROPOSED: Name = name!("team-proposed");
/// A player voted. Seen by that seat. Data: `{seat, vote}`.
pub const TEAM_VOTE: Name = name!("team-vote");
/// The votes were counted. Public. Data: `{team, yes, no, passed}`, and `for` and `against`.
pub const TEAM_VOTE_CLOSED: Name = name!("team-vote-closed");
/// A team was approved. Public. Data: `{leader, team, round}`.
pub const TEAM_APPROVED: Name = name!("team-approved");
/// A team was turned down, and another can be proposed. Public. Data:
/// `{leader, team, rejections, limit}`.
pub const TEAM_REJECTED: Name = name!("team-rejected");
/// Too many teams in a row were turned down. Public. Data: `{round, rejections}`.
pub const PROPOSALS_FAILED: Name = name!("proposals-failed");

/// The events a pack's abilities hear.
pub const HEARD: [Name; 3] = [TEAM_APPROVED, TEAM_REJECTED, PROPOSALS_FAILED];

/// The `propose` action: the seats on the team.
pub const PROPOSE: Name = name!("propose");
/// The `vote` action: `yes` or `no`.
pub const VOTE: Name = name!("vote");
/// The `close` action: count the votes as they stand.
pub const CLOSE: Name = name!("close");

/// The timer for the leader and then the vote, when the settings give them one.
pub const PROPOSAL_TIMER: DeadlineId = DeadlineId(name!("proposal-timer"));

const SIZE: Name = name!("size");
const LEADER_JOINS: Name = name!("leader-joins");
const SITS_OUT: Name = name!("sits-out");
const NEEDED: Name = name!("needed");
const BALLOTS: Name = name!("ballots");
const LIMIT: Name = name!("limit");
const AT_LIMIT: Name = name!("at-limit");
const LEADER_KEY: Name = name!("leader");
const ROUND: Name = name!("round");
const ATTEMPT: Name = name!("attempt");
const CHOICES: Name = name!("choices");
const TEAM: Name = name!("team");
const SEAT: Name = name!("seat");
const YES: Name = name!("yes");
const NO: Name = name!("no");
const PASSED: Name = name!("passed");
const FOR: Name = name!("for");
const AGAINST: Name = name!("against");
const REJECTIONS: Name = name!("rejections");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SitsOut {
    Nobody,
    LastTeam,
    LastTeamAndLeader,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Needed {
    MoreThanHalf,
    AtLeastHalf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ballots {
    Open,
    Secret,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AtLimit {
    Fail,
    Approve,
}

#[derive(Debug)]
struct Settings {
    size: Sizes,
    leader_joins: bool,
    sits_out: SitsOut,
    needed: Needed,
    ballots: Ballots,
    limit: Option<u32>,
    at_limit: AtLimit,
    seconds: Option<u32>,
}

impl Settings {
    fn parse(settings: &Value) -> Result<Self, SettingsError> {
        let known = [
            SIZE,
            LEADER_JOINS,
            SITS_OUT,
            NEEDED,
            BALLOTS,
            LIMIT,
            AT_LIMIT,
            SECONDS,
        ];
        let fields = Fields::new(settings, &known)?;
        let sits_out = [
            (name!("nobody"), SitsOut::Nobody),
            (name!("last-team"), SitsOut::LastTeam),
            (name!("last-team-and-leader"), SitsOut::LastTeamAndLeader),
        ];
        let needed = [
            (name!("more-than-half"), Needed::MoreThanHalf),
            (name!("at-least-half"), Needed::AtLeastHalf),
        ];
        let ballots = [
            (name!("open"), Ballots::Open),
            (name!("secret"), Ballots::Secret),
        ];
        let at_limit = [
            (name!("fail"), AtLimit::Fail),
            (name!("approve"), AtLimit::Approve),
        ];
        let limit = fields.int(&LIMIT, 1, u32::from(u16::MAX))?;
        if limit.is_none() && fields.get(&AT_LIMIT).is_some() {
            return Err(SettingsError::Needs(AT_LIMIT, LIMIT));
        }
        Ok(Self {
            size: Sizes::parse(&fields, &SIZE)?.ok_or(SettingsError::Missing(SIZE))?,
            leader_joins: fields.flag(&LEADER_JOINS, true)?,
            sits_out: fields.choice(&SITS_OUT, &sits_out, SitsOut::Nobody)?,
            needed: fields.choice(&NEEDED, &needed, Needed::MoreThanHalf)?,
            ballots: fields.choice(&BALLOTS, &ballots, Ballots::Open)?,
            limit,
            at_limit: fields.choice(&AT_LIMIT, &at_limit, AtLimit::Fail)?,
            seconds: fields.seconds()?,
        })
    }

    /// Whether this many teams turned down in a row is as many as there can be.
    fn reached(&self, rejections: i64) -> bool {
        self.limit
            .is_some_and(|limit| rejections >= i64::from(limit))
    }

    fn passes(&self, yes: usize, players: usize) -> bool {
        match self.needed {
            Needed::MoreThanHalf => yes.saturating_mul(2) > players,
            Needed::AtLeastHalf => yes > 0 && yes.saturating_mul(2) >= players,
        }
    }

    fn limit_value(&self) -> Value {
        self.limit.map_or(Value::Unit, int)
    }
}

/// A proposal the table is on.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Open {
    leader: SeatId,
    round: i64,
    attempt: i64,
    size: usize,
    /// Who can be on the team.
    choices: Vec<SeatId>,
    /// The team proposed, which is being voted on.
    team: Option<Vec<SeatId>>,
    /// Who voted yes, as far as the events read say.
    votes: BTreeMap<SeatId, bool>,
}

impl Open {
    /// The proposal with only these seats to choose from, in case someone died or left. If nobody
    /// who could be chosen is still playing, anyone who is can be.
    fn among(mut self, playing: &[SeatId]) -> Self {
        self.choices.retain(|seat| playing.contains(seat));
        if self.choices.is_empty() {
            self.choices = playing.to_vec();
        }
        self.size = self.size.min(self.choices.len());
        self
    }

    /// The question of who's on the team, for whoever answers it.
    fn asks_for_team(self, phases_entered: usize, deadline: Option<DeadlineId>) -> Offer {
        let size = u32::try_from(self.size).unwrap_or(u32::MAX);
        let mut prompt = Prompt::asked(
            format!("propose-team-{phases_entered}"),
            name!("propose-team"),
            PromptKind::ChooseSeats {
                choices: self.choices,
                least: size,
                most: size,
            },
            Text::new("propose-team").with(SIZE, &int(size)),
        );
        prompt.deadline = deadline;
        Offer {
            prompt,
            reply: Reply::new(PROPOSE, Args::Answer),
        }
    }
}

/// How proposals have gone, from the module's own events.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Progress {
    /// Rounds that have ended.
    rounds: i64,
    /// Teams turned down in a row.
    rejections: i64,
    /// The last leader and team approved.
    last: Option<(SeatId, Vec<SeatId>)>,
    open: Option<Open>,
}

impl Progress {
    fn read<'e>(events: impl Iterator<Item = (&'e Name, &'e Value)>) -> Self {
        let mut now = Self::default();
        for (name, data) in events {
            now.take(name, data);
        }
        now
    }

    fn take(&mut self, name: &Name, data: &Value) {
        let leader = || data.get(&LEADER_KEY).and_then(Value::as_seat);
        let team = || read_seats(data.get(&TEAM));
        match name.as_str() {
            "proposal-opened" => {
                self.open = leader().map(|leader| Open {
                    leader,
                    round: number(data, &ROUND),
                    attempt: number(data, &ATTEMPT),
                    size: usize::try_from(number(data, &SIZE)).unwrap_or(0),
                    choices: read_seats(data.get(&CHOICES)),
                    team: None,
                    votes: BTreeMap::new(),
                });
            }
            "team-proposed" => {
                if let Some(open) = &mut self.open {
                    open.team = Some(team());
                }
            }
            "team-vote" => {
                let seat = data.get(&SEAT).and_then(Value::as_seat);
                if let (Some(open), Some(seat)) = (&mut self.open, seat) {
                    let yes = data.get(&VOTE).and_then(Value::as_name) == Some(&YES);
                    open.votes.insert(seat, yes);
                }
            }
            "team-approved" => {
                self.rounds += 1;
                self.rejections = 0;
                self.last = leader().map(|leader| (leader, team()));
                self.open = None;
            }
            "team-rejected" => {
                self.rejections += 1;
                self.open = None;
            }
            "proposals-failed" => {
                self.rounds += 1;
                self.rejections = 0;
                self.open = None;
            }
            _ => {}
        }
    }
}

/// Runs team proposals. See the [module docs](self).
#[derive(Debug, Clone, Default)]
pub struct Proposals {
    rules: Option<Arc<Rules>>,
}

impl Proposals {
    /// Proposals whose endings a pack's abilities hear.
    #[must_use]
    pub fn with_rules(rules: Arc<Rules>) -> Self {
        Self { rules: Some(rules) }
    }

    /// These events, with what abilities do on hearing how the phase ends.
    fn heard(&self, ctx: &ModuleContext<'_>, events: Vec<Event>, rng: &mut DetRng) -> Vec<Event> {
        let ends =
            |event: &Event| matches!(event, Event::Module { name, .. } if HEARD.contains(name));
        let (raised, mut before): (Vec<_>, Vec<_>) = events.into_iter().partition(ends);
        let heard = raise(self.rules.as_deref(), ctx, &before, raised, rng);
        before.extend(heard);
        before
    }
}

fn public(name: Name, data: Vec<(Name, Value)>) -> Event {
    event(PROPOSALS, name, map(data), Visibility::Public)
}

/// The timer an answer has, if there is one.
fn timer(settings: &Value) -> Option<DeadlineId> {
    let timed = Settings::parse(settings).is_ok_and(|s| s.seconds.is_some());
    timed.then_some(PROPOSAL_TIMER)
}

/// The proposal as it stands, and the settings it's played with.
fn current(ctx: &ModuleContext<'_>) -> Result<(Settings, Open), Refusal> {
    let settings = Settings::parse(ctx.settings).map_err(|_| Refusal(name!("bad-settings")))?;
    let open = Progress::read(own(ctx.history, &PROPOSALS)).open;
    let open = open.ok_or(Refusal(name!("not-now")))?;
    Ok((settings, open.among(&players(ctx.state))))
}

/// Who can be on a team that `leader` proposes, and how many it takes.
fn choices(
    settings: &Settings,
    now: &Progress,
    playing: &[SeatId],
    leader: SeatId,
    size: usize,
) -> Vec<SeatId> {
    let can: Vec<SeatId> = playing
        .iter()
        .copied()
        .filter(|seat| settings.leader_joins || *seat != leader)
        .collect();
    let mut out: BTreeSet<SeatId> = BTreeSet::new();
    if let Some((led, team)) = &now.last {
        if settings.sits_out != SitsOut::Nobody {
            out.extend(team);
        }
        if settings.sits_out == SitsOut::LastTeamAndLeader {
            out.insert(*led);
        }
    }
    let rested: Vec<SeatId> = can.iter().copied().filter(|s| !out.contains(s)).collect();
    if rested.len() >= size.min(can.len()) && !rested.is_empty() {
        rested
    } else if can.is_empty() {
        // The leader is the only one left.
        playing.to_vec()
    } else {
        can
    }
}

/// The team is approved: it's the chosen team, and the round ends.
fn approved(open: &Open, team: &[SeatId]) -> Vec<Event> {
    vec![
        set_game(CHOSEN_TEAM, seats(team)),
        public(
            TEAM_APPROVED,
            vec![
                (LEADER_KEY, Value::Seat(open.leader)),
                (TEAM, seats(team)),
                (ROUND, Value::Int(open.round)),
            ],
        ),
    ]
}

/// Puts a team to the vote, or approves it at once if it's the last there can be.
fn propose(state: &GameState, settings: &Settings, open: &Open, team: &[SeatId]) -> Vec<Event> {
    let mut events = vec![public(
        TEAM_PROPOSED,
        vec![(LEADER_KEY, Value::Seat(open.leader)), (TEAM, seats(team))],
    )];
    if settings.at_limit == AtLimit::Approve && settings.reached(open.attempt) {
        events.extend(end_timer(state, PROPOSALS, PROPOSAL_TIMER));
        events.extend(approved(open, team));
    } else {
        // Set afresh: the vote has as long as the leader had.
        let timer = settings.seconds;
        events.extend(timer.map(|s| set_timer(PROPOSALS, PROPOSAL_TIMER, s)));
    }
    events
}

/// Counts the votes and ends the phase one way or another.
fn close(state: &GameState, settings: &Settings, open: &Open, team: &[SeatId]) -> Vec<Event> {
    let playing = players(state);
    let voted = |yes: bool| -> Vec<SeatId> {
        let voted = playing.iter().copied();
        voted.filter(|s| open.votes.get(s) == Some(&yes)).collect()
    };
    let (yes, no) = (voted(true), voted(false));
    let passed = settings.passes(yes.len(), playing.len());
    let mut data = vec![
        (TEAM, seats(team)),
        (YES, int(yes.len())),
        (NO, int(no.len())),
        (PASSED, Value::Bool(passed)),
    ];
    if settings.ballots == Ballots::Open {
        data.extend([(FOR, seats(&yes)), (AGAINST, seats(&no))]);
    }
    let mut events: Vec<Event> = end_timer(state, PROPOSALS, PROPOSAL_TIMER)
        .into_iter()
        .collect();
    events.push(public(TEAM_VOTE_CLOSED, data));
    if passed {
        events.extend(approved(open, team));
    } else if settings.reached(open.attempt) {
        events.push(set_game(CHOSEN_TEAM, Value::Unit));
        events.push(public(
            PROPOSALS_FAILED,
            vec![
                (ROUND, Value::Int(open.round)),
                (REJECTIONS, Value::Int(open.attempt)),
            ],
        ));
    } else {
        events.push(public(
            TEAM_REJECTED,
            vec![
                (LEADER_KEY, Value::Seat(open.leader)),
                (TEAM, seats(team)),
                (REJECTIONS, Value::Int(open.attempt)),
                (LIMIT, settings.limit_value()),
            ],
        ));
    }
    events
}

/// The seats in a command, in table order, if they're a team the leader can propose.
fn team_in(args: &Value, open: &Open) -> Option<Vec<SeatId>> {
    let picked: Vec<SeatId> = match args {
        Value::Seat(seat) => vec![*seat],
        _ => args
            .as_list()?
            .iter()
            .map(Value::as_seat)
            .collect::<Option<_>>()?,
    };
    let team: Vec<SeatId> = open
        .choices
        .iter()
        .copied()
        .filter(|seat| picked.contains(seat))
        .collect();
    (picked.len() == open.size && team.len() == open.size).then_some(team)
}

impl Module for Proposals {
    fn id(&self) -> ModuleId {
        PROPOSALS
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![
            EventDecl::new(PROPOSAL_OPENED, VisibilityClass::Public),
            EventDecl::new(TEAM_PROPOSED, VisibilityClass::Public),
            EventDecl::new(TEAM_VOTE, VisibilityClass::Seats),
            EventDecl::new(TEAM_VOTE_CLOSED, VisibilityClass::Public),
            EventDecl::new(TEAM_APPROVED, VisibilityClass::Public),
            EventDecl::new(TEAM_REJECTED, VisibilityClass::Public),
            EventDecl::new(PROPOSALS_FAILED, VisibilityClass::Public),
        ]
    }

    fn abilities(&self) -> Option<&Rules> {
        self.rules.as_deref()
    }

    fn check_settings(&self, _: &PhaseId, settings: &Value) -> Result<(), String> {
        let parsed = Settings::parse(settings);
        parsed.map(|_| ()).map_err(|e| e.to_string())
    }

    fn waits_for_answers(&self) -> bool {
        true
    }

    fn unattended(&self, settings: &Value) -> Unattended {
        let settings = match Settings::parse(settings) {
            Ok(settings) if settings.seconds.is_some() => settings,
            _ => return Unattended::Waits,
        };
        let mut ends = vec![TEAM_APPROVED];
        if settings.limit != Some(1) {
            ends.push(TEAM_REJECTED);
        }
        if settings.limit.is_some() && settings.at_limit == AtLimit::Fail {
            ends.push(PROPOSALS_FAILED);
        }
        Unattended::Ends(ends)
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, _: &mut DetRng) -> Vec<Event> {
        // Bad settings are caught when the pack is compiled.
        let Ok(settings) = Settings::parse(ctx.settings) else {
            return Vec::new();
        };
        let now = Progress::read(own(ctx.history, &PROPOSALS));
        let playing = players(ctx.state);
        let leader = game_fact(ctx.state, &LEADER).as_seat();
        let leader = leader.filter(|seat| playing.contains(seat));
        // A plan that never says who leads has the first player lead.
        let Some(leader) = leader.or_else(|| playing.first().copied()) else {
            return Vec::new();
        };
        let round = now.rounds + 1;
        let size = settings.size.at(ctx.state.seats.len(), round);
        let size = usize::try_from(size).unwrap_or(usize::MAX);
        let choices = choices(&settings, &now, &playing, leader, size);
        let size = size.min(choices.len());
        let opened = public(
            PROPOSAL_OPENED,
            vec![
                (LEADER_KEY, Value::Seat(leader)),
                (ROUND, Value::Int(round)),
                (ATTEMPT, Value::Int(now.rejections + 1)),
                (LIMIT, settings.limit_value()),
                (SIZE, int(size)),
                (CHOICES, seats(&choices)),
            ],
        );
        let timer = settings.seconds;
        let timer = timer.map(|s| set_timer(PROPOSALS, PROPOSAL_TIMER, s));
        [opened].into_iter().chain(timer).collect()
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let (settings, mut open) = current(ctx)?;
        let not_now = || Refusal(name!("not-now"));
        match command.action.as_str() {
            "propose" => {
                match command.actor {
                    Actor::Facilitator => {}
                    Actor::Seat(seat) if seat == open.leader => {}
                    _ => return Err(Refusal(name!("not-allowed"))),
                }
                if open.team.is_some() {
                    return Err(not_now());
                }
                let team = team_in(&command.args, &open).ok_or(Refusal(name!("bad-target")))?;
                let events = propose(ctx.state, &settings, &open, &team);
                Ok(self.heard(ctx, events, rng))
            }
            "vote" => {
                let team = open.team.clone().ok_or_else(not_now)?;
                let (seat, given) = match command.actor {
                    Actor::Seat(seat) => (Some(seat), Some(&command.args)),
                    Actor::Facilitator => (
                        command.args.get(&SEAT).and_then(Value::as_seat),
                        command.args.get(&VOTE),
                    ),
                    _ => return Err(Refusal(name!("not-allowed"))),
                };
                let playing = players(ctx.state);
                let seat = seat
                    .filter(|seat| playing.contains(seat))
                    .ok_or(Refusal(name!("not-allowed")))?;
                let given = given
                    .and_then(Value::as_name)
                    .filter(|vote| **vote == YES || **vote == NO)
                    .ok_or(Refusal(name!("bad-answer")))?;
                let data = map([
                    (SEAT, Value::Seat(seat)),
                    (VOTE, Value::Name(given.clone())),
                ]);
                let only = Visibility::seat(seat);
                let mut events = vec![event(PROPOSALS, TEAM_VOTE, data, only)];
                open.votes.insert(seat, *given == YES);
                if playing.iter().all(|seat| open.votes.contains_key(seat)) {
                    events.extend(close(ctx.state, &settings, &open, &team));
                }
                Ok(self.heard(ctx, events, rng))
            }
            "close" => {
                narrator_only(command)?;
                let team = open.team.clone().ok_or_else(not_now)?;
                let events = close(ctx.state, &settings, &open, &team);
                Ok(self.heard(ctx, events, rng))
            }
            _ => Err(Refusal(name!("unknown-action"))),
        }
    }

    /// Someone who died or left isn't waited for, so everyone still here may have voted.
    fn on_heard(
        &self,
        ctx: &ModuleContext<'_>,
        from: &Heard,
        events: &[Event],
        rng: &mut DetRng,
    ) -> Vec<Event> {
        let told = answer_correction(self.rules.as_deref(), ctx, from, events, rng);
        if !told.is_empty() {
            // What the abilities did is heard next.
            return told;
        }
        let Ok((settings, open)) = current(ctx) else {
            return Vec::new();
        };
        let voted = |seat: &SeatId| open.votes.contains_key(seat);
        match &open.team {
            Some(team) if players(ctx.state).iter().all(voted) => {
                let events = close(ctx.state, &settings, &open, team);
                self.heard(ctx, events, rng)
            }
            _ => Vec::new(),
        }
    }

    fn on_deadline(
        &self,
        ctx: &ModuleContext<'_>,
        deadline: &DeadlineId,
        rng: &mut DetRng,
    ) -> Vec<Event> {
        let Ok((settings, open)) = current(ctx) else {
            return Vec::new();
        };
        if *deadline != PROPOSAL_TIMER {
            return Vec::new();
        }
        if let Some(team) = &open.team {
            let events = close(ctx.state, &settings, &open, team);
            return self.heard(ctx, events, rng);
        }
        let mut shuffled = open.choices.clone();
        rng.shuffle(&mut shuffled);
        shuffled.truncate(open.size);
        // In table order, as a team someone proposed is.
        let picked = open.choices.iter().copied();
        let team: Vec<SeatId> = picked.filter(|seat| shuffled.contains(seat)).collect();
        let events = propose(ctx.state, &settings, &open, &team);
        self.heard(ctx, events, rng)
    }

    fn table(&self, view: &PublicView, _: &Value) -> TableParts {
        let last = of_module(&view.events, &PROPOSALS).rfind(|(name, _)| {
            [
                PROPOSAL_OPENED,
                TEAM_PROPOSED,
                TEAM_APPROVED,
                TEAM_REJECTED,
                PROPOSALS_FAILED,
            ]
            .contains(name)
        });
        let (team, wording) = match last {
            Some((name, data)) if *name == TEAM_PROPOSED => (data.get(&TEAM), "proposed-for-team"),
            Some((name, data)) if *name == TEAM_APPROVED => (data.get(&TEAM), "on-the-team"),
            _ => (None, ""),
        };
        let team = read_seats(team).into_iter();
        TableParts {
            badges: team
                .filter(|seat| view.seats.contains(seat))
                .map(|seat| (seat, Text::new(wording)))
                .collect(),
            ..TableParts::default()
        }
    }

    fn prompts(&self, view: &SeatView, settings: &Value) -> Vec<Offer> {
        let now = Progress::read(of_module(view.this_phase(), &PROPOSALS));
        let Some(open) = now.open else {
            return Vec::new();
        };
        let playing = or_everyone(view.alive(), &view.seats);
        let open = open.among(&playing);
        let deadline = timer(settings);
        let id = view.phases_entered();
        let Some(team) = &open.team else {
            if view.seat != open.leader {
                return Vec::new();
            }
            return vec![open.asks_for_team(id, deadline)];
        };
        if !playing.contains(&view.seat) {
            return Vec::new();
        }
        let mut prompt = Prompt::asked(
            format!("vote-on-team-{id}"),
            name!("vote-on-team"),
            PromptKind::YesNo,
            Text::new("vote-on-team")
                .with(LEADER_KEY, &Value::Seat(open.leader))
                .with(TEAM, &seats(team)),
        );
        prompt.can_change = true;
        prompt.current = open.votes.get(&view.seat).map(|yes| Answer::YesNo(*yes));
        prompt.deadline = deadline;
        vec![Offer {
            prompt,
            reply: Reply::new(VOTE, Args::Answer).for_seat(SEAT, Some(VOTE)),
        }]
    }

    fn narrator(&self, _: &GameState, view: &PublicView, settings: &Value) -> NarratorParts {
        let now = Progress::read(of_module(view.this_phase(), &PROPOSALS));
        let Some(open) = now.open else {
            return NarratorParts::default();
        };
        if open.team.is_none() {
            // The Narrator proposes for a leader who has left. A leader who's here has the question.
            let gone = !view.seats.contains(&open.leader);
            let open = open.among(&or_everyone(view.alive(), &view.seats));
            let asks = gone.then(|| open.asks_for_team(view.phases_entered(), timer(settings)));
            return NarratorParts {
                offers: asks.into_iter().collect(),
                ..NarratorParts::default()
            };
        }
        let prompt = Prompt::offered(
            format!("team-vote-close-{}", view.phases_entered()),
            name!("team-vote-close"),
            PromptKind::Acknowledge,
            Text::new("team-vote-close"),
        );
        NarratorParts {
            offers: vec![Offer {
                prompt,
                reply: Reply::new(CLOSE, Args::Fixed(Value::Unit)),
            }],
            ..NarratorParts::default()
        }
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        let mut text = story(name, data);
        let has = |key: &Name| data.get(key).is_some_and(|v| *v != Value::Unit);
        if *name == TEAM_VOTE_CLOSED {
            // Nobody on one side has wording of its own.
            let none = |key: &Name| read_seats(data.get(key)).is_empty();
            text.key.push_str(match () {
                () if !has(&FOR) => "-secret",
                () if none(&FOR) => "-none-for",
                () if none(&AGAINST) => "-none-against",
                () => "",
            });
        }
        if *name == TEAM_REJECTED && has(&LIMIT) {
            text.key.push_str("-limited");
        }
        Some(text)
    }

    fn working_facts(&self) -> Vec<Fact> {
        let language = WORKING.into_iter().map(Fact);
        std::iter::once(CHOSEN_TEAM).chain(language).collect()
    }
}
