//! Nominate-and-vote, and votes between players.
//!
//! The design is in
//! [voting.md](../../../../../docs/design/voting.md).
//!
//! One module covers the common ways games vote, each a setting in [`VoteSettings`]:
//!
//! - **What's voted on** ([`Kind`]): players nominate, and voters say yes or no to each nominee;
//!   or one vote opens when the phase starts and each voter picks a living player.
//! - **Who sees ballots** ([`Ballots`]): open as cast, hidden until the vote closes, or secret
//!   with only totals shown.
//! - **Who hears nominations** ([`Nominations`]): everyone, with a vote at once; or only the
//!   Narrator, until the day's nominations end and each nominee is put to the vote in seat order.
//!   Nobody else is told who nominated them.
//! - **Order** ([`Order`]): everyone together, or one seat at a time round the circle.
//! - **Passing** ([`Needed`]): plurality, more than half or at least half of the living, or a fixed
//!   number. **Ties** ([`Ties`]) execute nobody, a random one of the tied, whoever wins a second
//!   vote between them, or whoever the Narrator picks.
//! - **When** ([`Resolve`]): a passing nominee is executed at once, or the day's top nominee is
//!   executed when the day's voting is resolved.
//! - **What happens to them** ([`Outcome`]): they're executed, or everyone is only told who was
//!   chosen, for a vote whose result the pack's phase plan and abilities act on.
//! - **Exile** ([`exile`](VoteSettings::exile)): beside the day's vote, anyone may call for a
//!   living player's exile. See [Exile](#exile).
//! - **Skipping**, **changing a ballot** before the vote closes, **nomination limits** per
//!   nominator and nominee each day, and **dead players' votes** (none, one for the rest of the
//!   game, or full). With **`dead-abilities: count`**, what abilities grant a dead player counts:
//!   the nominations they give it, and a ballot they weigh, which it casts on every vote.
//! - **Weights:** each ballot counts for what abilities say, or the seat's [`VOTE_WEIGHT`] truth
//!   fact, or 1. A ballot may count for nothing or against. Totals are weighted, and never below
//!   nothing.
//! - **Today's ballots:** as each day's voting starts, abilities are asked [`BALLOTS_QUERY`], with
//!   no arguments. An answer naming another kind of ballot (`open`, `hidden-until-close` or
//!   `secret`) applies for the rest of that day, and everyone is told with `ballots-today`. A
//!   malfunctioning ability's answer is switched off, as all its statics are.
//!
//! A vote that interrupts another phase is a phase plan matter: an `interrupt` exit into a phase
//! that runs this module.
//!
//! # Commands
//!
//! - `nominate`, by a living seat with the nominee's seat, or by a dead one that abilities give
//!   nominations under `dead-abilities: count`, or by the Narrator with `{nominee, by}` (`by`
//!   optional).
//! - `vote`, by a voter with `yes`, `no`, `skip` or a seat, or by the Narrator with
//!   `{seat, vote}`.
//! - `close`, by the Narrator, host or a policy: closes the open vote now.
//! - `resolve`, by the Narrator, host or a policy: ends the day's voting, executing the leader if
//!   there is one. With private nominations waiting, it first puts each to the vote.
//! - `execute`, by the Narrator, with a living seat: executes it without a vote, or with
//!   `outcome: announce`, chooses it.
//! - `exile`, with `exile: true`, by any seat with the nominee's seat, or by the Narrator with
//!   `{nominee, by}` (`by` optional): calls for the nominee's exile. `close` ends it early.
//! - `support`, by a seat with `yes` or `no`, or by the Narrator with `{seat, support}`: that
//!   seat's answer to the exile being called.
//!
//! The Narrator sends ballots for seats when votes are counted by hand at a real table. A timer
//! that closes a vote is the module's own [`VOTE_TIMER`], set when `seconds` is, or the authority
//! sending `close` as a policy.
//!
//! # Events
//!
//! The vote's working state is kept in truth facts named `vote-…`. Players learn about it only
//! through these events. Each event's visibility is fixed, and tested in `tests/vote.rs`.
//!
//! | Event                 | Seen by       | Data                                                    |
//! | --------------------- | ------------- | ------------------------------------------------------- |
//! | `vote-opened`         | everyone      | `{nominee, by, voters, needed, among}` (each but `voters` if any) |
//! | `vote-tied`           | everyone      | `{seats}`: the tied the Narrator is choosing between    |
//! | `vote-turn`           | everyone      | `{seat}`: whose turn it is, in round order              |
//! | `ballot-cast`         | everyone      | `{seat, vote}`, with open ballots                       |
//! | `voted`               | everyone      | `{seat}`, with hidden or secret ballots                 |
//! | `ballot-recorded`     | the voter     | `{vote, spends}`, with hidden or secret ballots         |
//! | `vote-closed`         | everyone      | totals, whether it passed, every ballot unless secret   |
//! | `leading`             | everyone      | `{seats, votes}`: who the day's execution would fall on |
//! | `executed`            | everyone      | `{seat}`                                                |
//! | `no-execution`        | everyone      | nothing                                                 |
//! | `chosen`              | everyone      | `{seat}`, with `outcome: announce`                      |
//! | `none-chosen`         | everyone      | nothing, with `outcome: announce`                       |
//! | `exile-called`        | everyone      | `{nominee, by, supporters}` (`by` if any)               |
//! | `support-given`       | everyone      | `{seat, support}`, whatever the ballots setting         |
//! | `exile-closed`        | everyone      | `{nominee, support, needed, passed}`                    |
//! | `exiled`              | everyone      | `{seat}`                                                |
//! | `vote-required`       | the voter     | `{seat}`: they must vote yes, or for a player           |
//! | `votes-left-told`     | everyone      | `{seat, votes}`, when abilities change a dead seat's    |
//! | `own-votes-left`      | the seat      | the same, once ballots have been secret                 |
//! | `nomination-sent`     | who made it   | `{nominee, by}`, with private nominations               |
//! | `nominations-allowed` | the seat      | `{seat, nominations}`, when abilities change the limit  |
//! | `ballots-today`       | everyone      | `{ballots}`, when abilities change who sees the ballots |
//! | `voting-resumed`      | everyone      | `{seats}`: who may still nominate after the execution   |
//! | `voting-started`      | truth only    | nothing                                                 |
//! | `nomination`          | truth only    | `{nominee, by}`, before the vote opens                  |
//! | `ballot`              | truth only    | `{seat, vote}`, whoever can see ballots                 |
//! | `voting-ended`        | truth only    | `{executed, seat}`: `seat` if executed or chosen        |
//!
//! An execution also sets the seat's [`ALIVE`] fact to false, announces it, and announces the
//! [`reveal`](VoteSettings::reveal) fact if the settings name one. Abilities can
//! [react to it](crate::abilities#reacting-to-a-death), and any other deaths they cause are
//! announced too. An ability may also stop the death. The seat was still `executed`, and it stays
//! alive.
//!
//! # Exile
//!
//! With `exile: true`, any seat, living or dead, may call for a living player's exile while no
//! vote is open, even after the day's execution. It isn't a nomination and uses none up. Each
//! player can be called for exile once a day, and a day may have any number of exiles. Every seat
//! at the table may support it, the dead too, until each has answered or `close` ends it.
//!
//! Support is a show of hands, not a vote: it's always public, a dead player's support doesn't
//! spend their one vote, and nothing that weighs or changes ballots applies. It passes with
//! support from at least half of every seat at the table. The nominee then dies with the cause
//! `exile`, so abilities that prevent or react to a death do, and those that react to an
//! execution don't. They're announced as `exiled` even if an ability saves them, and the day's
//! voting goes on.
//!
//! # Abilities
//!
//! With a pack's rules, abilities see and change the day's voting:
//!
//! - **They hear** [`HEARD`]: the start of voting, each nomination before its vote opens, each
//!   ballot, each vote's result, the execution or its absence, and the end of the day's voting.
//!   Whatever they do is committed at once, and any deaths are announced.
//! - **An execution by an ability** (a death with the cause `execution`) is the day's execution if
//!   there hasn't been one: it ends any open vote uncounted, is announced as `executed`, and ends
//!   the day's voting. A death of any other kind leaves the vote to go ahead. A nominee who dies at
//!   their nomination faces no vote, and the nomination doesn't count.
//! - **They count ballots:** statics answering the `vote-weight` query, with the seat as its
//!   argument, say how much its ballot counts. They may read every [`VOTE_BALLOT`].
//! - **They change results:** an intercept on `vote-closed` sees the nominee, the totals, whether it
//!   passed and every ballot, secret or not, and may rewrite them. Cancelling it fails the vote.
//! - **They grant nominations:** statics answering the [`NOMINATIONS`] query say how many a seat may
//!   make today. The seat is told when that differs from the settings, so its screen can offer them.
//! - **They say who votes, and what passing takes,** as each vote opens: statics answering
//!   [`MAY_VOTE`] false, with the seat as its argument, leave that seat off the voters, and statics
//!   answering [`NEEDED_QUERY`] set what the vote takes to pass, written as the `needed` setting
//!   is. Both are public: the voters are listed in `vote-opened`, and so is `needed` when it isn't
//!   the settings'. Neither applies to support for an exile, which is a show of hands.
//! - **They make a seat vote:** statics answering [`MUST_VOTE`] true, or the seat fact of the same
//!   name, as each vote opens. That seat may cast only a yes, or a player when choosing. If a vote
//!   on a nominee closes without its ballot, a yes is cast for it. Only the seat is told, with
//!   `vote-required`, but a yes cast as the vote closes is seen as any ballot is.
//! - **They give a dead seat votes, or take them away,** by setting its [`VOTES_LEFT`] fact.
//!   Everyone is told with `votes-left-told`, or, once ballots have been secret, only the seat is,
//!   with `own-votes-left`.
//! - **They let a seat nominate again after the day's execution:** statics answering
//!   [`NOMINATIONS_AFTER_EXECUTION`], with the seat as its argument, are asked once, after the
//!   day's first execution. If any seat is answered with more than nothing, the day's voting goes
//!   on, counted afresh, for those seats' nominations alone. Everyone is told who may nominate
//!   with `voting-resumed`, and each of those seats is told how many with `nominations-allowed`.
//!   The day's voting then ends, with one `voting-ended`, at a second execution, once those
//!   nominations are spent and their votes closed, or when the Narrator ends it. Nobody is told
//!   there was no execution, since there was one. A day that should wait for this ends on
//!   `voting-ended` rather than `executed`.

use std::collections::BTreeMap;
use std::sync::Arc;

use hushfire_engine::event::Event;
use hushfire_engine::id::{BatchIndex, DeadlineId, Fact, ModuleId, Name, PhaseId, SeatId};
use hushfire_engine::input::{Actor, Command};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::language::store::WORKING;
use hushfire_engine::layers::Subject;
use hushfire_engine::module::{EventDecl, Heard, Module, ModuleContext, Refusal, Unattended};
use hushfire_engine::name;
use hushfire_engine::projection::{PublicView, SeatView};
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{NarratorParts, TableParts};
use hushfire_engine::screen::prompt::Offer;
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use crate::abilities::Table;
use crate::abilities::answer_correction;
use crate::data::{end_timer, event, map, read_seats, set_timer, set_truth};

use super::{game_fact, seat_fact, shown_alive};
use crate::states::Withheld;

mod ballots;
mod closing;
mod commands;
mod execution;
mod exile;
mod left;
mod nominations;
mod private;
mod screen;
mod settings;
mod state;
mod tally;
mod ties;

pub use commands::{
    break_tie, call_exile, call_exile_for, close, execute, nominate, resolve, support, support_for,
    vote, vote_for,
};
use execution::execution;
use private::Sent;
use state::{Day, OpenVote};

pub use settings::{
    Ballots, DeadAbilities, DeadVotes, Kind, Needed, Nominations, Order, Outcome, Resolve, Ties,
    VoteSettings,
};

/// The vote module's identifier.
pub const VOTE: ModuleId = ModuleId(name!("vote"));

/// The timer for an open vote, when the settings give it one.
pub const VOTE_TIMER: DeadlineId = DeadlineId(name!("vote-timer"));

/// How much a seat's ballot counts: a whole number, default 1. A seat fact that abilities may set,
/// and a query their statics may answer with the seat as its argument, which wins over the fact.
/// A ballot may count for nothing or against.
pub const VOTE_WEIGHT: Fact = Fact(name!("vote-weight"));
/// A seat's ballot in the open vote, `yes`, `no`, `skip` or a seat, or nothing. A seat fact
/// abilities may read.
pub const VOTE_BALLOT: Fact = Fact(name!("vote-ballot"));
/// How many nominations a seat may make today: a query abilities' statics may answer, with the seat
/// as its argument. Without one, the settings say.
pub const NOMINATIONS: Name = name!("nominations");

/// The day's voting started. Truth only, for abilities to hear.
pub const VOTING_STARTED: Name = name!("voting-started");
/// A seat was nominated: `{nominee, by}`, `by` if a seat made it. Truth only, for abilities to
/// hear before the vote opens.
pub const NOMINATION: Name = name!("nomination");
/// A ballot was cast: `{seat, vote}`. Truth only, for abilities to hear whoever can see ballots.
pub const BALLOT: Name = name!("ballot");
/// The day's voting ended: `{executed, seat}`, `seat` if someone was executed or, with
/// `outcome: announce`, chosen. Truth only, for abilities to hear.
pub const VOTING_ENDED: Name = name!("voting-ended");
/// How many nominations a seat may make today, when abilities make it other than the settings
/// say: `{seat, nominations}`. Seen by that seat.
pub const NOMINATIONS_ALLOWED: Name = name!("nominations-allowed");

/// What abilities are asked, as each day's voting starts, about who sees that day's ballots.
pub const BALLOTS_QUERY: Name = name!("ballots");

/// Tells everyone that today's ballots differ from the settings, and how.
pub const BALLOTS_TODAY: Name = name!("ballots-today");

/// Whether a seat may vote: a query abilities' statics may answer, with the seat as its argument,
/// as each vote opens. An answer of false leaves the seat off the vote's voters, living or dead.
/// Any other answer, or none, leaves it to the settings.
pub const MAY_VOTE: Name = name!("may-vote");

/// How many votes a seat has left once it's dead: a seat fact, `Int`, which abilities may set to
/// give votes back or take them away. Until it's set, the `dead-votes` setting decides: none, one,
/// or as many as they like.
pub const VOTES_LEFT: Fact = Fact(name!("votes-left"));

/// A dead seat's votes aren't what everyone would think. Public. Data: `{seat, votes}`.
pub const VOTES_LEFT_TOLD: Name = name!("votes-left-told");

/// The same with secret ballots, seen only by the seat. Data: `{seat, votes}`.
pub const OWN_VOTES_LEFT: Name = name!("own-votes-left");

/// A private nomination was taken. Seen by whoever made it. Data: `{nominee, by}`.
pub const NOMINATION_SENT: Name = name!("nomination-sent");

/// Whether a seat must cast a ballot that counts: a seat fact that abilities may set, and a query
/// their statics may answer with the seat as its argument, which wins over the fact.
pub const MUST_VOTE: Fact = Fact(name!("must-vote"));

/// The seat must vote in the vote that's just opened. Seen by that seat.
pub const VOTE_REQUIRED: Name = name!("vote-required");

/// What a vote takes to pass: a query abilities' statics may answer, with no arguments, as each
/// vote opens. The answer is written as the `needed` setting is. One other than the settings' is
/// told to everyone with the vote, in `vote-opened`.
pub const NEEDED_QUERY: Name = name!("needed");

/// Every event of the vote's that abilities hear.
pub const HEARD: [Name; 12] = [
    VOTING_STARTED,
    NOMINATION,
    BALLOT,
    VOTE_CLOSED,
    EXECUTED,
    NO_EXECUTION,
    CHOSEN,
    NONE_CHOSEN,
    VOTING_ENDED,
    EXILE_CALLED,
    EXILE_CLOSED,
    EXILED,
];
/// Every event of the vote's that intercepts may change or cancel before it's committed.
pub const INTERCEPTED: [Name; 1] = [VOTE_CLOSED];

/// A vote opened. Public.
pub const VOTE_OPENED: Name = name!("vote-opened");
/// Whose turn it is to vote, in round order. Public.
pub const VOTE_TURN: Name = name!("vote-turn");
/// A ballot, with open ballots. Public.
pub const BALLOT_CAST: Name = name!("ballot-cast");
/// Someone voted, with hidden or secret ballots. Public, without the ballot.
pub const VOTED: Name = name!("voted");
/// A voter's own ballot, with hidden or secret ballots. Seen by that voter only.
pub const BALLOT_RECORDED: Name = name!("ballot-recorded");
/// A vote closed. Public.
pub const VOTE_CLOSED: Name = name!("vote-closed");
/// Who the day's execution would fall on now, when executions wait for the end of the day.
/// Public.
pub const LEADING: Name = name!("leading");
/// The day's vote is tied between these seats, and the Narrator is choosing. Public. Data:
/// `{seats}`.
pub const VOTE_TIED: Name = name!("vote-tied");
/// A seat was executed. Public.
pub const EXECUTED: Name = name!("executed");
/// The day's voting ended without an execution. Public.
pub const NO_EXECUTION: Name = name!("no-execution");
/// The vote fell on a seat, with `outcome: announce`. Public.
pub const CHOSEN: Name = name!("chosen");
/// The day's voting ended without choosing anyone, with `outcome: announce`. Public.
pub const NONE_CHOSEN: Name = name!("none-chosen");
/// A seat's exile was called for, and who may support it. Public.
pub const EXILE_CALLED: Name = name!("exile-called");
/// A seat's answer to an exile. Public, whatever the ballots setting.
pub const SUPPORT_GIVEN: Name = name!("support-given");
/// An exile's support was counted. Public.
pub const EXILE_CLOSED: Name = name!("exile-closed");
/// A seat was exiled: it dies, though not executed, unless an ability saves it. Public.
pub const EXILED: Name = name!("exiled");

/// How many more nominations a seat may make once the day's first execution is done: a query
/// abilities' statics may answer, with the seat as its argument, asked once, after that
/// execution. Seats answered with more than nothing may nominate that many more times, and
/// nobody else may; with no such answer the day's voting ends at its execution.
pub const NOMINATIONS_AFTER_EXECUTION: Name = name!("nominations-after-execution");

/// The day's voting goes on after its execution, for these seats' nominations alone. Public.
/// Data: `{seats}`.
pub const VOTING_RESUMED: Name = name!("voting-resumed");

// Working state, in truth facts.
const OPEN: Fact = Fact(name!("vote-open"));
const LEADERS: Fact = Fact(name!("vote-leaders"));
const LEADER_VOTES: Fact = Fact(name!("vote-leader-votes"));
/// The tied players the Narrator is choosing between.
const TIED: Fact = Fact(name!("vote-tied"));
/// Private nominations nobody has voted on yet, each `{nominee, by}`.
const WAITING: Fact = Fact(name!("vote-nominations-waiting"));
/// Whether the day's private nominations are being put to the vote.
const CALLED: Fact = Fact(name!("vote-nominations-called"));
const DONE: Fact = Fact(name!("vote-done"));
const BALLOTS: Fact = Fact(name!("vote-ballots"));
const NOMINATIONS_MADE: Fact = Fact(name!("vote-nominations-made"));
const TIMES_NOMINATED: Fact = Fact(name!("vote-times-nominated"));
/// What the table, or the player, takes a dead seat's [`VOTES_LEFT`] to be.
const VOTES_TOLD: Fact = Fact(name!("vote-votes-told"));
/// A dead vote spent on a day with secret ballots, which the table never learns of.
const SPENT_IN_SECRET: Fact = Fact(name!("vote-spent-in-secret"));
/// Whether a seat has been called for exile today.
const CALLED_FOR_EXILE: Fact = Fact(name!("vote-called-for-exile"));
/// Once the day's voting has resumed after its execution, the seat that execution fell on.
const RESUMED: Fact = Fact(name!("vote-resumed"));
/// How many nominations a seat has left once the day's voting has resumed.
const AGAIN: Fact = Fact(name!("vote-nominations-again"));

// Data keys.
const NOMINEE: Name = name!("nominee");
const BY: Name = name!("by");
const VOTERS: Name = name!("voters");
const TURN: Name = name!("turn");
const SEAT: Name = name!("seat");
const SEATS: Name = name!("seats");
const VOTE_KEY: Name = name!("vote");
const VOTES: Name = name!("votes");
const YES_KEY: Name = name!("yes");
const NO_KEY: Name = name!("no");
const PASSED: Name = name!("passed");
const BALLOTS_KEY: Name = name!("ballots");
const TOTALS: Name = name!("totals");
const SPENDS: Name = name!("spends");
const CHOICE: Name = name!("choice");
/// In a runoff, the tied players it's between.
const AMONG: Name = name!("among");
const MUST: Name = name!("must");
const NOMINATIONS_KEY: Name = name!("nominations");
const EXECUTED_KEY: Name = name!("executed");
const CAUSE: Name = name!("cause");
const VICTIM: Name = name!("victim");
const SUPPORTERS: Name = name!("supporters");
const SUPPORT: Name = name!("support");
pub(super) const NEEDED: Name = name!("needed");
const EXILE_KEY: Name = name!("exile");

const YES: Name = name!("yes");
const NO: Name = name!("no");
const SKIP: Name = name!("skip");

/// One ballot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ballot {
    /// For the nominee.
    Yes,
    /// Against the nominee.
    No,
    /// Abstain on a nominee, or vote for nobody when choosing. Only if the settings allow it.
    Skip,
    /// For this player, when choosing.
    For(SeatId),
}

impl Ballot {
    /// The ballot as command arguments and event data: `yes`, `no`, `skip` or a seat.
    #[must_use]
    pub fn to_value(self) -> Value {
        match self {
            Self::Yes => Value::Name(YES),
            Self::No => Value::Name(NO),
            Self::Skip => Value::Name(SKIP),
            Self::For(seat) => Value::Seat(seat),
        }
    }

    /// Reads a ballot from command arguments or a fact.
    #[must_use]
    pub fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Seat(seat) => Some(Self::For(*seat)),
            Value::Name(n) if *n == YES => Some(Self::Yes),
            Value::Name(n) if *n == NO => Some(Self::No),
            Value::Name(n) if *n == SKIP => Some(Self::Skip),
            _ => None,
        }
    }

    /// Whether a dead player's one vote is spent by this ballot.
    fn spends(self) -> bool {
        matches!(self, Self::Yes | Self::For(_))
    }
}

/// Runs nominations and votes. See the [module docs](self).
#[derive(Debug, Clone, Default)]
pub struct Vote {
    rules: Option<Arc<Rules>>,
}

impl Vote {
    /// A vote whose executions abilities in a pack's rules can react to.
    #[must_use]
    pub fn with_rules(rules: Arc<Rules>) -> Self {
        Self { rules: Some(rules) }
    }
}

impl Module for Vote {
    fn id(&self) -> ModuleId {
        VOTE
    }

    fn events(&self) -> Vec<EventDecl> {
        let public = [
            VOTE_OPENED,
            VOTE_TURN,
            BALLOT_CAST,
            VOTED,
            VOTE_CLOSED,
            LEADING,
            VOTE_TIED,
            EXECUTED,
            NO_EXECUTION,
            CHOSEN,
            NONE_CHOSEN,
            BALLOTS_TODAY,
            EXILE_CALLED,
            SUPPORT_GIVEN,
            EXILE_CLOSED,
            EXILED,
        ]
        .into_iter()
        .map(|n| EventDecl::new(n, VisibilityClass::Public));
        let public = public.chain(std::iter::once(EventDecl::new(
            VOTING_RESUMED,
            VisibilityClass::Public,
        )));
        let public = public.chain(std::iter::once(EventDecl::new(
            VOTES_LEFT_TOLD,
            VisibilityClass::Public,
        )));
        let truth = [VOTING_STARTED, NOMINATION, BALLOT, VOTING_ENDED]
            .into_iter()
            .map(|n| EventDecl::new(n, VisibilityClass::TruthOnly));
        let seats = [
            BALLOT_RECORDED,
            NOMINATIONS_ALLOWED,
            NOMINATION_SENT,
            VOTE_REQUIRED,
            OWN_VOTES_LEFT,
        ]
        .into_iter()
        .map(|n| EventDecl::new(n, VisibilityClass::Seats));
        public.chain(truth).chain(seats).collect()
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

    fn abilities(&self) -> Option<&Rules> {
        self.rules.as_deref()
    }

    fn waits_for_answers(&self) -> bool {
        true
    }

    fn check_settings(&self, _: &PhaseId, settings: &Value) -> Result<(), String> {
        VoteSettings::parse(settings)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn unattended(&self, settings: &Value) -> Unattended {
        match VoteSettings::parse(settings) {
            Ok(s) if s.ties == Ties::Narrator => {
                Unattended::NeedsNarrator("a tied vote waits for the Narrator".to_owned())
            }
            // Nobody has to nominate, so only a vote the module opens itself is sure to end.
            Ok(s) if s.kind == Kind::Choose && s.seconds.is_some() => {
                Unattended::Ends(match s.outcome {
                    Outcome::Execute => vec![EXECUTED, NO_EXECUTION],
                    Outcome::Announce => vec![CHOSEN, NONE_CHOSEN],
                })
            }
            _ => Unattended::Waits,
        }
    }

    fn without_narrator(&self, settings: &Value) -> Option<Value> {
        let ties = VoteSettings::parse(settings).ok()?.ties;
        let mut settings = settings
            .as_map()
            .filter(|_| ties == Ties::Narrator)?
            .clone();
        settings.insert(name!("ties"), Value::Name(name!("no-one")));
        Some(Value::Map(settings))
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, rng: &mut DetRng) -> Vec<Event> {
        // Bad settings are caught when the pack is compiled; here they mean no voting.
        let Ok(settings) = VoteSettings::parse(ctx.settings) else {
            return Vec::new();
        };
        let mut run = Run::new(self, ctx, &settings);
        run.start_day();
        // Before any vote opens, whose voters would say it first.
        run.tell_votes_left();
        run.raise(VOTING_STARTED, Value::Unit, Visibility::TruthOnly, rng);
        if settings.kind == Kind::Choose && !run.day.done {
            run.open(None, None, rng);
        }
        run.tell_nominations();
        run.time_vote();
        run.events
    }

    fn on_deadline(
        &self,
        ctx: &ModuleContext<'_>,
        deadline: &DeadlineId,
        rng: &mut DetRng,
    ) -> Vec<Event> {
        let Ok(settings) = VoteSettings::parse(ctx.settings) else {
            return Vec::new();
        };
        let mut run = Run::new(self, ctx, &settings);
        if *deadline != VOTE_TIMER {
            return Vec::new();
        }
        let Some(open) = run.day.open.take() else {
            return Vec::new();
        };
        run.close(&open, rng);
        run.settle(rng);
        run.tell_nominations();
        run.tell_votes_left();
        run.time_vote();
        run.events
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        let settings =
            VoteSettings::parse(ctx.settings).map_err(|_| Refusal(name!("bad-settings")))?;
        let mut run = Run::new(self, ctx, &settings);
        let action = command.action.as_str();
        // An exile doesn't wait on the day's vote, so it may follow the day's execution.
        if run.day.done && !matches!(action, "exile" | "support" | "close") {
            return Err(Refusal(name!("voting-over")));
        }
        let actor = &command.actor;
        let args = &command.args;
        match action {
            "nominate" => run.nominate(actor, args, rng)?,
            "vote" if run.day.open.as_ref().is_some_and(|o| o.exile) => {
                return Err(Refusal(name!("not-a-vote")));
            }
            "vote" => run.vote(actor, args, rng)?,
            "exile" => run.call_exile(actor, args, rng)?,
            "support" => run.support(actor, args, rng)?,
            "close" => {
                manager(actor)?;
                let open = run.day.open.take().ok_or(Refusal(name!("no-vote-open")))?;
                run.close(&open, rng);
            }
            "resolve" => {
                manager(actor)?;
                run.no_open_vote()?;
                if !run.call_nominations() {
                    run.resolve(rng);
                }
            }
            "break-tie" => run.break_tie(actor, args, rng)?,
            "execute" => {
                if *actor != Actor::Facilitator {
                    return Err(Refusal(name!("not-allowed")));
                }
                run.no_open_vote()?;
                let seat = args
                    .as_seat()
                    .filter(|s| run.state.has_seat(*s) && shown_alive(run.state, *s))
                    .ok_or(Refusal(name!("bad-target")))?;
                run.execute(seat, rng);
            }
            _ => return Err(Refusal(name!("unknown-action"))),
        }
        run.settle(rng);
        run.tell_nominations();
        run.tell_votes_left();
        run.time_vote();
        Ok(run.events)
    }

    fn table(&self, view: &PublicView, settings: &Value) -> TableParts {
        VoteSettings::parse(settings).map_or_default(|s| screen::table(view, &s))
    }

    fn prompts(&self, view: &SeatView, settings: &Value) -> Vec<Offer> {
        VoteSettings::parse(settings).map_or_default(|s| {
            let withheld = Withheld::seen(self.rules.as_deref(), &view.events);
            screen::prompts(view, &s, &withheld)
        })
    }

    fn host(&self, view: &PublicView, settings: &Value) -> Vec<Offer> {
        VoteSettings::parse(settings).map_or_default(|s| screen::host(view, &s))
    }

    fn narrator(&self, state: &GameState, view: &PublicView, settings: &Value) -> NarratorParts {
        VoteSettings::parse(settings).map_or_default(|s| {
            let withheld = Withheld::of(self.rules.as_deref(), state);
            screen::narrator(state, view, &s, &withheld)
        })
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        // What abilities hear repeats what the public events say.
        if [VOTING_STARTED, NOMINATION, BALLOT, VOTING_ENDED].contains(name) {
            return None;
        }
        screen::story(name, data)
    }

    fn working_facts(&self) -> Vec<Fact> {
        let own = [
            VOTE_BALLOT,
            NOMINATIONS_MADE,
            TIMES_NOMINATED,
            VOTES_LEFT,
            VOTES_TOLD,
            CALLED_FOR_EXILE,
            RESUMED,
            AGAIN,
            WAITING,
            CALLED,
        ];
        own.into_iter().chain(WORKING.map(Fact)).collect()
    }
}

/// Closing votes and resolving the day are for whoever runs the game: the Narrator, the host
/// (it needs no hidden information) or an automation policy such as a timer.
fn manager(actor: &Actor) -> Result<(), Refusal> {
    match actor {
        Actor::Facilitator | Actor::Host | Actor::Policy(_) => Ok(()),
        Actor::Seat(_) => Err(Refusal(name!("not-allowed"))),
    }
}

/// One command's work: the day's voting, and the events produced so far.
struct Run<'a> {
    rules: Option<&'a Rules>,
    /// Everything that happened before the module was called.
    history: &'a [Event],
    at: BatchIndex,
    state: &'a GameState,
    settings: &'a VoteSettings,
    day: Day,
    events: Vec<Event>,
}

impl<'a> Run<'a> {
    fn new(vote: &'a Vote, ctx: &ModuleContext<'a>, settings: &'a VoteSettings) -> Self {
        let state = ctx.state;
        let day = Day {
            open: OpenVote::read(state),
            leaders: game_fact(state, &LEADERS)
                .as_list()
                .unwrap_or_default()
                .iter()
                .filter_map(Value::as_seat)
                .collect(),
            leader_votes: count(game_fact(state, &LEADER_VOTES)),
            tied: Some(read_seats(Some(game_fact(state, &TIED)))).filter(|t| !t.is_empty()),
            waiting: Sent::read(state),
            called: game_fact(state, &CALLED).as_bool().unwrap_or(false),
            done: game_fact(state, &DONE).as_bool().unwrap_or(false),
            resumed: game_fact(state, &RESUMED).as_seat(),
            ballots: game_fact(state, &BALLOTS)
                .as_name()
                .and_then(Ballots::named)
                .unwrap_or(settings.ballots),
        };
        Self {
            rules: vote.rules.as_deref(),
            history: ctx.history,
            at: ctx.at,
            state,
            settings,
            day,
            events: Vec::new(),
        }
    }

    fn truth(&mut self, subject: Subject, fact: Fact, value: Value) {
        self.events.push(set_truth(subject, fact, value));
    }

    fn publish(&mut self, name: Name, data: Value) {
        self.events
            .push(event(VOTE, name, data, Visibility::Public));
    }

    /// Starts the timer for a vote that's just opened, and ends it for one that's closed.
    fn time_vote(&mut self) {
        let Some(seconds) = self.settings.seconds else {
            return;
        };
        if self.day.open.is_none() {
            self.events.extend(end_timer(self.state, VOTE, VOTE_TIMER));
        } else if !self.now().deadlines.contains_key(&VOTE_TIMER) {
            self.events.push(set_timer(VOTE, VOTE_TIMER, seconds));
        }
    }

    /// Clears the previous day's voting.
    fn start_day(&mut self) {
        for seat in &self.state.seats {
            for fact in [NOMINATIONS_MADE, TIMES_NOMINATED] {
                self.truth(Subject::Seat(*seat), fact, Value::Int(0));
            }
            // Only a day whose voting resumed leaves these to clear.
            for fact in [CALLED_FOR_EXILE, AGAIN] {
                if seat_fact(self.state, *seat, &fact) != &Value::Unit {
                    self.truth(Subject::Seat(*seat), fact, Value::Unit);
                }
            }
            self.truth(Subject::Seat(*seat), VOTE_BALLOT, Value::Unit);
        }
        self.truth(Subject::Game, OPEN, Value::Unit);
        self.truth(Subject::Game, LEADERS, Value::List(Vec::new()));
        self.truth(Subject::Game, LEADER_VOTES, Value::Int(0));
        self.truth(Subject::Game, DONE, Value::Bool(false));
        for fact in [TIED, RESUMED, WAITING, CALLED] {
            if *game_fact(self.state, &fact) != Value::Unit {
                self.truth(Subject::Game, fact, Value::Unit);
            }
        }
        let ballots = self.ballots_today();
        if ballots == self.settings.ballots {
            // Only a day that changed them leaves anything to clear.
            if *game_fact(self.state, &BALLOTS) != Value::Unit {
                self.truth(Subject::Game, BALLOTS, Value::Unit);
            }
        } else {
            self.truth(Subject::Game, BALLOTS, Value::Name(ballots.name()));
            self.publish(
                BALLOTS_TODAY,
                map([(BALLOTS_KEY, Value::Name(ballots.name()))]),
            );
        }
        self.day = Day {
            open: None,
            leaders: Vec::new(),
            leader_votes: 0,
            tied: None,
            waiting: Vec::new(),
            called: false,
            done: false,
            ballots,
            resumed: None,
        };
    }

    /// Who sees today's ballots: what abilities answer [`BALLOTS_QUERY`], or the settings.
    fn ballots_today(&self) -> Ballots {
        self.with_table(&[], |table| table.query(&BALLOTS_QUERY, Vec::new()))
            .as_ref()
            .and_then(Value::as_name)
            .and_then(Ballots::named)
            .unwrap_or(self.settings.ballots)
    }

    fn no_open_vote(&self) -> Result<(), Refusal> {
        if self.day.open.is_some() {
            Err(Refusal(name!("vote-in-progress")))
        } else {
            Ok(())
        }
    }

    /// What abilities' statics answer to a query about each seat, if they answer it with a whole
    /// number.
    fn ask(&self, query: &Name, seats: &[SeatId]) -> BTreeMap<SeatId, Option<i64>> {
        let asked = self.with_table(&[], |table| {
            let answer = |seat: &SeatId| {
                let value = table.query(query, vec![Value::Seat(*seat)]);
                (*seat, value.and_then(|v| v.as_int()))
            };
            Some(seats.iter().map(answer).collect())
        });
        asked.unwrap_or_default()
    }

    /// Publishes an event, and runs the abilities that hear it.
    fn raise(&mut self, name: Name, data: Value, visibility: Visibility, rng: &mut DetRng) {
        let event = Event::Module {
            module: VOTE,
            name,
            data,
            visibility,
        };
        let done = self.with_table(std::slice::from_ref(&event), |table| {
            Some(table.hear(vec![event.clone()], rng))
        });
        self.events.push(event);
        self.take_in(done.unwrap_or_default(), rng);
    }

    /// Commits what abilities did, telling everyone who died or came back. An execution by an
    /// ability is the day's execution, if there hasn't been one: it ends the day's voting.
    fn take_in(&mut self, done: Vec<Event>, rng: &mut DetRng) {
        if done.is_empty() {
            return;
        }
        let execution = done.iter().find_map(execution).filter(|_| !self.day.done);
        let reveal = self.settings.reveal.as_ref();
        let told = self.with_table(&[], |table| Some(table.tell(done, reveal, rng)));
        self.events.extend(told.unwrap_or_default());
        if let Some(seat) = execution {
            self.finish();
            self.executed(seat, rng);
        }
    }

    /// The game as it stands now, with this command's events so far.
    fn now(&self) -> GameState {
        let mut state = self.state.clone();
        for event in &self.events {
            // The engine reports an event that doesn't fit when it applies it.
            let _ = state.apply(event, self.at);
        }
        state
    }

    /// Hands the game as it stands to the abilities, if there are any. `heard` has just happened:
    /// it's in the state, but not yet in the history.
    fn with_table<T>(
        &self,
        heard: &[Event],
        run: impl FnOnce(&Table<'_>) -> Option<T>,
    ) -> Option<T> {
        let rules = self.rules?;
        let mut state = self.now();
        for event in heard {
            // The engine reports an event that doesn't fit when it applies it.
            let _ = state.apply(event, self.at);
        }
        let history: Vec<Event> = self.history.iter().chain(&self.events).cloned().collect();
        run(&Table {
            rules,
            state: &state,
            history: &history,
            at: self.at,
        })
    }
}

/// Every ballot in a vote, as the vote's closing announces them.
fn open_ballots(open: &OpenVote) -> Value {
    let list = open
        .ballots
        .iter()
        .map(|(s, b)| map([(SEAT, Value::Seat(*s)), (VOTE_KEY, b.to_value())]))
        .collect();
    Value::List(list)
}

fn count(value: &Value) -> u64 {
    value
        .as_int()
        .and_then(|n| u64::try_from(n).ok())
        .unwrap_or(0)
}
