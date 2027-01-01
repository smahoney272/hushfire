//! Bluffs: a player takes an action by claiming to be, or to have, something. Others can challenge
//! the claim, or block the action with a claim of their own
//! ([ADR 0117](../../../../docs/adr/0117-claims-and-challenges.md)).
//!
//! When the phase starts, whoever leads ([`LEADER`]) takes a turn: they pick one of the pack's
//! actions. Then, one after another and only where they apply:
//!
//! 1. **The claim can be challenged** by anyone else. The first challenge stops the clock. If the
//!    claim was true the challenger has lost it and the action goes on. If not, the player who
//!    made it has, and the action is stopped.
//! 2. **The action can be blocked** by its target or by anyone, with a claim that blocks it.
//! 3. **The block can be challenged** in the same way. If it holds, the action is stopped.
//!
//! The phase ends with [`ACTION_STOOD`], [`ACTION_STOPPED`] or [`TURN_PASSED`], and a plan needs an
//! exit on each. The module doesn't carry the action out, or make anyone pay for a lost challenge:
//! the pack's abilities hear what happened and do that.
//!
//! **Nobody is told whether an unchallenged claim is true,** and until everyone has answered nobody
//! is told who has let it pass. A challenge shows the table only whether the claim was true.
//!
//! Who can answer is whoever is shown alive ([ADR 0040]). If the player whose turn it is dies or
//! leaves, their action is stopped, and if a blocker does, their block is dropped.
//!
//! # Settings
//!
//! ```yaml
//! proof: { zone: hand } # or role, the default
//! seconds: 30
//! actions:
//!   - action: beg
//!   - action: tax
//!     claims: steward
//!   - action: rob
//!     claims: thief
//!     target: true
//!     blocked-by: [thief, guard]
//! ```
//!
//! - `proof`: what makes a claim true: `role`, the player's true role, or a card they have in a
//!   zone the pack's abilities keep.
//! - `actions` (needed): what a player can do. Each has a name (`action`), and optionally:
//!   - `claims`: the role or card that taking it claims. Without it there's nothing to challenge.
//!   - `target`: whether it's aimed at another player.
//!   - `blocked-by`: what can be claimed to block it.
//!   - `who-blocks`: `target` or `anyone`. The target, if there is one, unless it's set.
//!   - `costs`: how many coins it takes to do it. They're paid at once, and given back only if the
//!     claim is caught as false. Someone who can't pay isn't offered it.
//!   - `gains`: how many coins it brings in if it goes ahead.
//!   - `takes`: how many it takes from its target, or as many as they have.
//!   - `forced-at`: with this many coins, the player can do nothing else.
//! - `coins`: `{ start: 2 }` for a game with [`COINS`], and how many each player starts with.
//! - `seconds`: how long each answer has. Out of time, a turn is passed, and whoever hasn't answered
//!   lets it happen.
//!
//! # Commands
//!
//! | Action      | From                 | Args                    |
//! | ----------- | -------------------- | ----------------------- |
//! | `choose`    | whose turn it is     | an action               |
//! | `aim`       | whose turn it is     | a seat                  |
//! | `back`      | whose turn it is     | unit: pick again        |
//! | `challenge` | someone who's asked  | `yes` or `no`           |
//! | `block`     | someone who's asked  | what they claim         |
//! | `let-pass`  | someone who's asked  | unit                    |
//! | `close`     | the Narrator         | unit: go on without the rest |
//!
//! The Narrator sends all but `close` with `{seat, answer}`.
//!
//! # Events
//!
//! | Event              | Who sees it | Data                              |
//! | ------------------ | ----------- | --------------------------------- |
//! | `turn-opened`      | everyone    | `{by}`                            |
//! | `action-picked`    | the player  | `{action}`, or unit to pick again |
//! | `action-taken`     | everyone    | `{by, action, target, claim}`     |
//! | `challenge-asked`  | everyone    | `{by, claim, seats}`              |
//! | `block-asked`      | everyone    | `{by, action, seats}`             |
//! | `let-pass`         | the player  | `{seat}`                          |
//! | `action-blocked`   | everyone    | `{by, claim, against, action}`    |
//! | `claim-challenged` | everyone    | `{by, against, claim}`            |
//! | `claim-proved`     | everyone    | `{by, challenger, claim}`         |
//! | `claim-disproved`  | everyone    | `{by, challenger, claim}`         |
//! | `challenge-lost`   | everyone    | `{seat}`                          |
//! | `action-stood`     | everyone    | `{by, action, target, claim}`     |
//! | `action-stopped`   | everyone    | `{by, action, target, claim}`     |
//! | `turn-passed`      | everyone    | `{by}`                            |
//! | `coins-paid`       | everyone    | `{seat, count}`                   |
//! | `coins-returned`   | everyone    | `{seat, count}`                   |
//! | `coins-gained`     | everyone    | `{seat, count}`                   |
//! | `coins-taken`      | everyone    | `{seat, from, count}`             |
//! | `coins-counted`    | everyone    | `{seats, counts}`                 |
//!
//! `target` and `claim` are unit where there's none.
//!
//! # Abilities
//!
//! With a pack's rules ([`Bluffs::with_rules`]), abilities hear [`HEARD`]. A choice they leave to
//! the Narrator takes its default.
//!
//! [ADR 0040]: ../../../../docs/adr/0040-shown-alive-and-hidden-deaths.md

use std::sync::Arc;

use hushfire_engine::event::Event;
use hushfire_engine::id::{DeadlineId, Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::language::store::WORKING;
use hushfire_engine::module::{EventDecl, Heard, Module, ModuleContext, Refusal, Unattended};
use hushfire_engine::name;
use hushfire_engine::plan::{PhasePlan, PlanError};
use hushfire_engine::projection::{PublicView, SeatView};
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{NarratorParts, TableParts, of_module, story};
use hushfire_engine::screen::prompt::Offer;
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use crate::abilities::{answer_correction, raise};
use crate::data::{end_timer, event, map, seats, set_timer};
use crate::day::game_fact;
use crate::missions::{LEADER, own, players};
use crate::records::narrator_only;

mod coins;
mod prompts;
mod settings;
mod turn;

pub use coins::{COINS, COINS_COUNTED, COINS_GAINED, COINS_PAID, COINS_RETURNED, COINS_TAKEN};
pub use settings::{Action, Blocks, BluffSettings, Proof};
use turn::{Stage, Taken, Turn};

/// The module's identifier.
pub const BLUFFS: ModuleId = ModuleId(name!("bluffs"));

/// Someone's turn starts. Public. Data: `{by}`.
pub const TURN_OPENED: Name = name!("turn-opened");
/// They picked an action that needs a target. Seen by that seat. Data: `{action}`, or unit.
pub const ACTION_PICKED: Name = name!("action-picked");
/// They took an action. Public. Data: `{by, action, target, claim}`.
pub const ACTION_TAKEN: Name = name!("action-taken");
/// These seats can challenge a claim. Public. Data: `{by, claim, seats}`.
pub const CHALLENGE_ASKED: Name = name!("challenge-asked");
/// These seats can block the action. Public. Data: `{by, action, seats}`.
pub const BLOCK_ASKED: Name = name!("block-asked");
/// Someone lets it happen. Seen by that seat. Data: `{seat}`.
pub const LET_PASS: Name = name!("let-pass");
/// Someone blocked the action. Public. Data: `{by, claim, against, action}`.
pub const ACTION_BLOCKED: Name = name!("action-blocked");
/// Someone challenged a claim. Public. Data: `{by, against, claim}`.
pub const CLAIM_CHALLENGED: Name = name!("claim-challenged");
/// A challenged claim was true. Public. Data: `{by, challenger, claim}`.
pub const CLAIM_PROVED: Name = name!("claim-proved");
/// A challenged claim was false. Public. Data: `{by, challenger, claim}`.
pub const CLAIM_DISPROVED: Name = name!("claim-disproved");
/// Someone lost a challenge, by making it or by being caught. Public. Data: `{seat}`.
pub const CHALLENGE_LOST: Name = name!("challenge-lost");
/// The action goes ahead. Public. Data: `{by, action, target, claim}`.
pub const ACTION_STOOD: Name = name!("action-stood");
/// The action doesn't happen. Public. Data: `{by, action, target, claim}`.
pub const ACTION_STOPPED: Name = name!("action-stopped");
/// The turn went by without an action. Public. Data: `{by}`.
pub const TURN_PASSED: Name = name!("turn-passed");

/// The events a pack's abilities hear.
pub const HEARD: [Name; 5] = [
    CLAIM_PROVED,
    CLAIM_DISPROVED,
    CHALLENGE_LOST,
    ACTION_STOOD,
    ACTION_STOPPED,
];

/// The timer for each answer, when the settings give it one.
pub const BLUFF_TIMER: DeadlineId = DeadlineId(name!("bluff-timer"));

const CHOOSE: Name = name!("choose");
const AIM: Name = name!("aim");
const BACK: Name = name!("back");
const CHALLENGE: Name = name!("challenge");
const BLOCK: Name = name!("block");
const CLOSE: Name = name!("close");
const YES: Name = name!("yes");
const NO: Name = name!("no");
const SEAT: Name = name!("seat");
const SEATS: Name = name!("seats");
const ANSWER: Name = name!("answer");
const BY: Name = name!("by");
const ACTION: Name = name!("action");
const TARGET: Name = name!("target");
const CLAIM: Name = name!("claim");
const AGAINST: Name = name!("against");
const CHALLENGER: Name = name!("challenger");
const COUNT: Name = name!("count");
const FROM: Name = name!("from");

/// The actions someone with this many coins can take. One that needs a target needs someone to aim it
/// at. If any that's open is forced on them, there's nothing else.
fn open_actions<'s>(
    settings: &'s BluffSettings,
    playing: &[SeatId],
    by: SeatId,
    coins: i64,
) -> Vec<&'s Action> {
    let alone = !playing.iter().any(|seat| *seat != by);
    let can = |action: &&Action| !(action.target && alone) && i64::from(action.costs) <= coins;
    let mut open: Vec<&Action> = settings.actions.iter().filter(can).collect();
    let forced = |action: &&Action| action.forced_at.is_some_and(|at| i64::from(at) <= coins);
    if open.iter().any(forced) {
        open.retain(forced);
    }
    open
}

fn others(playing: &[SeatId], by: SeatId) -> Vec<SeatId> {
    playing.iter().copied().filter(|seat| *seat != by).collect()
}

fn maybe(value: Option<Value>) -> Value {
    value.unwrap_or(Value::Unit)
}

/// Runs claims, challenges and blocks. See the [module docs](self).
#[derive(Debug, Clone, Default)]
pub struct Bluffs {
    rules: Option<Arc<Rules>>,
}

/// One input's events as they're made, and the turn they leave.
struct Play<'a> {
    ctx: &'a ModuleContext<'a>,
    rules: Option<&'a Rules>,
    settings: BluffSettings,
    turn: Turn,
    events: Vec<Event>,
}

impl Play<'_> {
    /// The game after everything so far.
    fn state(&self) -> GameState {
        let mut state = self.ctx.state.clone();
        for event in &self.events {
            // The engine reports an event that doesn't fit when it applies it.
            let _ = state.apply(event, self.ctx.at);
        }
        state
    }

    fn playing(&self) -> Vec<SeatId> {
        players(&self.state())
    }

    fn publish<const N: usize>(&mut self, name: Name, data: [(Name, Value); N]) {
        let event = event(BLUFFS, name, map(data), Visibility::Public);
        self.events.push(event);
    }

    /// Publishes an event that abilities hear.
    fn raise<const N: usize>(&mut self, name: Name, data: [(Name, Value); N], rng: &mut DetRng) {
        let raised = vec![event(BLUFFS, name, map(data), Visibility::Public)];
        let heard = raise(self.rules, self.ctx, &self.events, raised, rng);
        self.events.extend(heard);
    }

    /// Gives the next answer as long as the last one had.
    fn time(&mut self) {
        let timer = self.settings.seconds;
        self.events
            .extend(timer.map(|s| set_timer(BLUFFS, BLUFF_TIMER, s)));
    }

    /// Ends the turn, with the action going ahead or not.
    fn end(&mut self, name: Name, rng: &mut DetRng) {
        self.events
            .extend(end_timer(self.ctx.state, BLUFFS, BLUFF_TIMER));
        let by = (BY, Value::Seat(self.turn.by));
        let Some(taken) = self.turn.taken.clone() else {
            return self.publish(TURN_PASSED, [by]);
        };
        let data = [
            by,
            (ACTION, Value::Name(taken.action)),
            (TARGET, maybe(taken.target.map(Value::Seat))),
            (CLAIM, maybe(taken.claim.map(Value::Name))),
        ];
        let stood = name == ACTION_STOOD;
        self.raise(name, data, rng);
        if stood {
            self.bring_in();
        }
        self.count_coins();
    }

    fn take(&mut self, action: &Action, target: Option<SeatId>, rng: &mut DetRng) {
        self.publish(
            ACTION_TAKEN,
            [
                (BY, Value::Seat(self.turn.by)),
                (ACTION, Value::Name(action.name.clone())),
                (TARGET, maybe(target.map(Value::Seat))),
                (CLAIM, maybe(action.claims.clone().map(Value::Name))),
            ],
        );
        self.turn.taken = Some(Taken {
            action: action.name.clone(),
            target,
            claim: action.claims.clone(),
        });
        self.pay();
        self.ask_for_challenges(rng);
    }

    /// Lets anyone else challenge the last claim, if there is one and anyone who could.
    fn ask_for_challenges(&mut self, rng: &mut DetRng) {
        let Some((by, claim)) = self.turn.claimed() else {
            return self.ask_for_blocks(rng);
        };
        let asked = others(&self.playing(), by);
        if asked.is_empty() {
            return self.unchallenged(rng);
        }
        let data = [
            (BY, Value::Seat(by)),
            (CLAIM, Value::Name(claim)),
            (SEATS, seats(&asked)),
        ];
        self.publish(CHALLENGE_ASKED, data);
        self.time();
    }

    /// The last claim stands: a block stops the action, and an action can still be blocked.
    fn unchallenged(&mut self, rng: &mut DetRng) {
        if self.turn.block.is_some() {
            self.end(ACTION_STOPPED, rng);
        } else {
            self.ask_for_blocks(rng);
        }
    }

    fn ask_for_blocks(&mut self, rng: &mut DetRng) {
        let by = self.turn.by;
        let playing = self.playing();
        if !playing.contains(&by) {
            return self.end(ACTION_STOPPED, rng);
        }
        let taken = self.turn.taken.as_ref();
        let action = taken.and_then(|taken| self.settings.action(&taken.action));
        let Some(action) = action.filter(|action| !action.blocked_by.is_empty()) else {
            return self.end(ACTION_STOOD, rng);
        };
        let mut asked = others(&playing, by);
        if action.who_blocks == Blocks::Target {
            let target = taken.and_then(|taken| taken.target);
            asked.retain(|seat| Some(*seat) == target);
        }
        if asked.is_empty() {
            return self.end(ACTION_STOOD, rng);
        }
        let data = [
            (BY, Value::Seat(by)),
            (ACTION, Value::Name(action.name.clone())),
            (SEATS, seats(&asked)),
        ];
        self.publish(BLOCK_ASKED, data);
        self.time();
    }

    fn block(&mut self, seat: SeatId, claim: Name, rng: &mut DetRng) {
        let action = self.turn.taken.as_ref().map(|t| t.action.clone());
        let data = [
            (BY, Value::Seat(seat)),
            (CLAIM, Value::Name(claim.clone())),
            (AGAINST, Value::Seat(self.turn.by)),
            (ACTION, maybe(action.map(Value::Name))),
        ];
        self.publish(ACTION_BLOCKED, data);
        self.turn.block = Some((seat, claim));
        self.ask_for_challenges(rng);
    }

    fn challenge(&mut self, seat: SeatId, rng: &mut DetRng) {
        let Some((by, claim)) = self.turn.claimed() else {
            return;
        };
        let word = (CLAIM, Value::Name(claim.clone()));
        let data = [
            (BY, Value::Seat(seat)),
            (AGAINST, Value::Seat(by)),
            word.clone(),
        ];
        self.publish(CLAIM_CHALLENGED, data);
        let proved = self.settings.proof.holds(self.ctx.state, by, &claim);
        let (name, loser) = if proved {
            (CLAIM_PROVED, seat)
        } else {
            (CLAIM_DISPROVED, by)
        };
        let data = [(BY, Value::Seat(by)), (CHALLENGER, Value::Seat(seat)), word];
        self.raise(name, data, rng);
        self.raise(CHALLENGE_LOST, [(SEAT, Value::Seat(loser))], rng);
        match (proved, self.turn.block.is_some()) {
            (true, _) => self.unchallenged(rng),
            (false, true) => self.end(ACTION_STOOD, rng),
            (false, false) => {
                self.pay_back();
                self.end(ACTION_STOPPED, rng);
            }
        }
    }

    /// Goes on as if whoever hasn't answered lets it happen.
    fn go_on(&mut self, rng: &mut DetRng) {
        match self.turn.stage {
            Stage::Choosing(_) => self.end(TURN_PASSED, rng),
            Stage::Challenge => self.unchallenged(rng),
            Stage::Block => self.end(ACTION_STOOD, rng),
        }
    }

    /// Goes on if the answer it waits for can't come, because of who died or left.
    fn catch_up(&mut self, rng: &mut DetRng) {
        let playing = players(self.ctx.state);
        let blocker_gone = |(by, _): &(SeatId, Name)| !playing.contains(by);
        if !playing.contains(&self.turn.by) {
            self.end(ACTION_STOPPED, rng);
        } else if self.turn.block.as_ref().is_some_and(blocker_gone) {
            self.end(ACTION_STOOD, rng);
        } else if !matches!(self.turn.stage, Stage::Choosing(_)) && self.turn.all_passed() {
            self.go_on(rng);
        }
    }
}

/// Who a command is from, and what they answered. The Narrator can answer for anyone.
fn answered(command: &Command) -> Result<(SeatId, Value), Refusal> {
    match command.actor {
        Actor::Seat(seat) => Some((seat, command.args.clone())),
        Actor::Facilitator => {
            let seat = command.args.get(&SEAT).and_then(Value::as_seat);
            seat.map(|seat| (seat, maybe(command.args.get(&ANSWER).cloned())))
        }
        _ => None,
    }
    .ok_or(Refusal(name!("not-allowed")))
}

impl Bluffs {
    /// Bluffs whose outcomes a pack's abilities hear.
    #[must_use]
    pub fn with_rules(rules: Arc<Rules>) -> Self {
        Self { rules: Some(rules) }
    }

    /// The turn as it stands. `None` if none is open.
    fn play<'a>(&'a self, ctx: &'a ModuleContext<'a>) -> Option<Play<'a>> {
        // Bad settings are caught when the pack is compiled.
        let settings = BluffSettings::parse(ctx.settings).ok()?;
        let turn = Turn::read(own(ctx.history, &BLUFFS))?.among(&players(ctx.state));
        Some(Play {
            ctx,
            rules: self.rules.as_deref(),
            settings,
            turn,
            events: Vec::new(),
        })
    }
}

/// What's wrong with the claims in a plan, which the module can't see alone: when a player's role is
/// the proof, everything claimed has to be a role in the pack.
#[must_use]
pub fn problems(plan: &PhasePlan, is_role: impl Fn(&Name) -> bool) -> Vec<PlanError> {
    let mut found = Vec::new();
    for phase in &plan.phases {
        for used in phase.modules.iter().filter(|used| used.module == BLUFFS) {
            let Ok(settings) = BluffSettings::parse(&used.settings) else {
                continue;
            };
            if settings.proof != Proof::Role {
                continue;
            }
            for claim in settings
                .claims()
                .into_iter()
                .filter(|claim| !is_role(claim))
            {
                found.push(PlanError::BadSettings {
                    phase: phase.id.clone(),
                    module: BLUFFS,
                    problem: format!("{claim} is claimed, and it isn't a role in the pack"),
                });
            }
        }
    }
    found
}

impl Module for Bluffs {
    fn id(&self) -> ModuleId {
        BLUFFS
    }

    fn events(&self) -> Vec<EventDecl> {
        let public = [
            TURN_OPENED,
            ACTION_TAKEN,
            CHALLENGE_ASKED,
            BLOCK_ASKED,
            ACTION_BLOCKED,
            CLAIM_CHALLENGED,
            CLAIM_PROVED,
            CLAIM_DISPROVED,
            CHALLENGE_LOST,
            ACTION_STOOD,
            ACTION_STOPPED,
            TURN_PASSED,
            COINS_PAID,
            COINS_RETURNED,
            COINS_GAINED,
            COINS_TAKEN,
            COINS_COUNTED,
        ];
        let public = public.map(|name| EventDecl::new(name, VisibilityClass::Public));
        let private =
            [ACTION_PICKED, LET_PASS].map(|name| EventDecl::new(name, VisibilityClass::Seats));
        public.into_iter().chain(private).collect()
    }

    fn abilities(&self) -> Option<&Rules> {
        self.rules.as_deref()
    }

    fn check_settings(&self, _: &PhaseId, settings: &Value) -> Result<(), String> {
        let parsed = BluffSettings::parse(settings);
        parsed.map(|_| ()).map_err(|e| e.to_string())
    }

    fn waits_for_answers(&self) -> bool {
        true
    }

    fn unattended(&self, settings: &Value) -> Unattended {
        let settings = match BluffSettings::parse(settings) {
            Ok(settings) if settings.seconds.is_some() => settings,
            _ => return Unattended::Waits,
        };
        let mut ends = vec![ACTION_STOOD, TURN_PASSED];
        if !settings.claims().is_empty() {
            ends.push(ACTION_STOPPED);
        }
        Unattended::Ends(ends)
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, _: &mut DetRng) -> Vec<Event> {
        // Bad settings are caught when the pack is compiled.
        let Ok(settings) = BluffSettings::parse(ctx.settings) else {
            return Vec::new();
        };
        let playing = players(ctx.state);
        let leader = game_fact(ctx.state, &LEADER).as_seat();
        let leader = leader.filter(|seat| playing.contains(seat));
        // A plan that never says whose turn it is gives it to the first player.
        let Some(by) = leader.or_else(|| playing.first().copied()) else {
            return Vec::new();
        };
        let public = |name| {
            let data = map([(BY, Value::Seat(by))]);
            event(BLUFFS, name, data, Visibility::Public)
        };
        let mut events = vec![public(TURN_OPENED)];
        events.extend(coins::open(ctx.state, &settings));
        let turn = Turn::read(events.iter().filter_map(|event| match event {
            Event::Module { name, data, .. } => Some((name, data)),
            _ => None,
        }));
        let coins = turn.map_or(0, |turn| turn.coins_of(by));
        if open_actions(&settings, &playing, by, coins).is_empty() {
            events.push(public(TURN_PASSED));
            return events;
        }
        let timer = settings.seconds;
        let timer = timer.map(|s| set_timer(BLUFFS, BLUFF_TIMER, s));
        events.extend(timer);
        events
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let not_now = || Refusal(name!("not-now"));
        let bad_answer = || Refusal(name!("bad-answer"));
        let mut play = self.play(ctx).ok_or_else(not_now)?;
        if command.action == CLOSE {
            narrator_only(command)?;
            play.go_on(rng);
            return Ok(play.events);
        }
        let (seat, answer) = answered(command)?;
        let asked = match play.turn.stage {
            Stage::Choosing(_) => seat == play.turn.by,
            _ => play.turn.asked.contains(&seat),
        };
        if !asked {
            return Err(Refusal(name!("not-allowed")));
        }
        let only = |name, data| event(BLUFFS, name, data, Visibility::seat(seat));
        let playing = players(ctx.state);
        match (command.action.as_str(), play.turn.stage.clone()) {
            ("choose", Stage::Choosing(_)) => {
                let name = answer.as_name();
                let coins = play.turn.coins_of(seat);
                let action = open_actions(&play.settings, &playing, seat, coins)
                    .into_iter()
                    .find(|action| Some(&action.name) == name)
                    .cloned()
                    .ok_or_else(bad_answer)?;
                if action.target {
                    let data = map([(ACTION, Value::Name(action.name))]);
                    play.events.push(only(ACTION_PICKED, data));
                } else {
                    play.take(&action, None, rng);
                }
            }
            ("back", Stage::Choosing(Some(_))) => {
                play.events.push(only(ACTION_PICKED, Value::Unit));
            }
            ("aim", Stage::Choosing(Some(picked))) => {
                let target = answer.as_seat();
                let target = target
                    .filter(|target| others(&playing, seat).contains(target))
                    .ok_or(Refusal(name!("bad-target")))?;
                let action = play.settings.action(&picked).cloned().ok_or_else(not_now)?;
                play.take(&action, Some(target), rng);
            }
            ("challenge", Stage::Challenge) if answer.as_name() == Some(&YES) => {
                play.challenge(seat, rng);
            }
            ("block", Stage::Block) => {
                let taken = play.turn.taken.as_ref().ok_or_else(not_now)?;
                let action = play.settings.action(&taken.action).ok_or_else(not_now)?;
                let claim = answer.as_name();
                let claim = claim
                    .filter(|claim| action.blocked_by.contains(claim))
                    .cloned()
                    .ok_or_else(bad_answer)?;
                play.block(seat, claim, rng);
            }
            ("challenge", Stage::Challenge) if answer.as_name() != Some(&NO) => {
                return Err(bad_answer());
            }
            ("challenge", Stage::Challenge) | ("let-pass", Stage::Challenge | Stage::Block) => {
                let data = map([(SEAT, Value::Seat(seat))]);
                play.events.push(only(LET_PASS, data));
                play.turn.passes.insert(seat);
                if play.turn.all_passed() {
                    play.go_on(rng);
                }
            }
            ("choose" | "aim" | "back" | "challenge" | "block" | "let-pass", _) => {
                return Err(not_now());
            }
            _ => return Err(Refusal(name!("unknown-action"))),
        }
        Ok(play.events)
    }

    /// Someone who died or left isn't waited for, and what they claimed goes with them.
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
        let Some(mut play) = self.play(ctx) else {
            return Vec::new();
        };
        play.catch_up(rng);
        play.events
    }

    fn on_deadline(
        &self,
        ctx: &ModuleContext<'_>,
        deadline: &DeadlineId,
        rng: &mut DetRng,
    ) -> Vec<Event> {
        let play = self.play(ctx).filter(|_| *deadline == BLUFF_TIMER);
        play.map_or_default(|mut play| {
            play.go_on(rng);
            play.events
        })
    }

    fn table(&self, view: &PublicView, _: &Value) -> TableParts {
        let turn = Turn::read(of_module(view.this_phase(), &BLUFFS));
        let turn = turn.filter(|turn| view.seats.contains(&turn.by));
        let turn = turn.map(|turn| (turn.by, Text::new("takes-turn")));
        let counted = of_module(&view.events, &BLUFFS).rfind(|(name, _)| **name == COINS_COUNTED);
        let coins = counted.map(|(_, data)| coins::counted(data));
        let coins = coins.unwrap_or_default().into_iter();
        let coins = coins
            .filter(|(seat, _)| view.seats.contains(seat))
            .map(|(seat, n)| (seat, Text::new("coins-held").with(COUNT, &Value::Int(n))));
        TableParts {
            badges: turn.into_iter().chain(coins).collect(),
            ..TableParts::default()
        }
    }

    fn prompts(&self, view: &SeatView, settings: &Value) -> Vec<Offer> {
        let Ok(settings) = BluffSettings::parse(settings) else {
            return Vec::new();
        };
        let turn = Turn::read(of_module(view.this_phase(), &BLUFFS));
        turn.map_or_default(|turn| {
            prompts::offers(&turn, &settings, view)
                .into_iter()
                .collect()
        })
    }

    fn narrator(&self, _: &GameState, view: &PublicView, _: &Value) -> NarratorParts {
        let turn = Turn::read(of_module(view.this_phase(), &BLUFFS));
        let close = turn.map(|turn| prompts::close(&turn, view));
        NarratorParts {
            offers: close.into_iter().collect(),
            ..NarratorParts::default()
        }
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        // What everyone is asked is in their prompts, and the rest would say it twice.
        let asked = [CHALLENGE_ASKED, BLOCK_ASKED, ACTION_PICKED, CHALLENGE_LOST];
        if asked.contains(name) || *name == COINS_COUNTED {
            return None;
        }
        let mut text = story(name, data);
        let has = |key: &Name| data.get(key).is_some_and(|v| *v != Value::Unit);
        if *name == ACTION_TAKEN {
            text.key.push_str(match (has(&TARGET), has(&CLAIM)) {
                (true, true) => "-at-claiming",
                (true, false) => "-at",
                (false, true) => "-claiming",
                (false, false) => "",
            });
        }
        Some(text)
    }

    fn working_facts(&self) -> Vec<Fact> {
        WORKING.into_iter().map(Fact).collect()
    }
}
