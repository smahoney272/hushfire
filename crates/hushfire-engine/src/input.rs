//! Inputs: what the authority accepts and logs.
//!
//! A [`Command`] is a request, not a fact. The authority runs each [`Input`] through the engine,
//! which either rejects it or produces events ([engine section 1](../../../docs/design/engine.md)).

use serde::{Deserialize, Serialize};

use crate::deciding::Deciders;
use crate::id::{BatchIndex, DeadlineId, Fact, FreeTextRef, ModuleId, Name, SeatId};
use crate::layers::Subject;
use crate::timing::Timings;
use crate::value::Value;

/// Who sent a command.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Actor {
    /// A player, by seat.
    Seat(SeatId),
    /// The Narrator (the facilitator, in engine terms).
    Facilitator,
    /// The host of a game without a Narrator. Has a player's visibility, and can only do what
    /// needs no hidden information.
    Host,
    /// A named automation policy making a decision no person made, such as
    /// `random-among-allowed`.
    Policy(Name),
}

/// A request to a module: "accuse seat 3", "target seat 1 tonight".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Command {
    /// Who sent it.
    pub actor: Actor,
    /// The module it's for. It must be running in the current phase.
    pub module: ModuleId,
    /// What to do, in the module's terms.
    pub action: Name,
    /// The action's arguments.
    pub args: Value,
}

/// Something the authority accepted and logged, before the engine worked out its outcome
/// ([ADR 0006](../../../docs/adr/0006-game-log.md)).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Input {
    /// Start the game: enter the phase plan's first phase.
    Start,
    /// A command for a module.
    Command(Command),
    /// The Narrator or host ends the current phase by hand.
    Advance {
        /// Who advanced it.
        by: Actor,
    },
    /// Stops the game where it is, with every timer
    /// ([ADR 0066](../../../docs/adr/0066-pausing.md)). Until it's resumed, only corrections are taken.
    Pause {
        /// Who paused it: the Narrator, the host, or a policy, whose name says why.
        by: Actor,
    },
    /// Carries on from where the game was paused.
    Resume {
        /// Who resumed it.
        by: Actor,
    },
    /// The authority's timer for a deadline fired. The engine never reads a clock.
    TimerFired {
        /// Which deadline.
        deadline: DeadlineId,
    },
    /// The Narrator corrects the game by hand
    /// ([engine section 6](../../../docs/design/engine.md#6-correcting-mistakes)).
    Edit {
        /// Who made the edit. Only the Narrator may.
        by: Actor,
        /// What changes.
        edit: Edit,
        /// Why, as text stored outside the log.
        reason: Option<FreeTextRef>,
    },
    /// Undo back to a batch. That batch and every later one stay in the log, marked as replaced,
    /// and the corrected inputs follow as new batches.
    Rewind {
        /// Who went back. The Narrator, or a policy acting for a moderator in a game without one.
        by: Actor,
        /// The first batch to replace.
        to: BatchIndex,
    },
    /// Shows everyone how the finished game really went
    /// ([ADR 0079](../../../docs/adr/0079-the-end-of-game-reveal.md)).
    Reveal {
        /// Who shows it: the Narrator, or a policy in a game the rules run.
        by: Actor,
    },
}

/// One correction by the Narrator. Each changes one thing: killing a player and telling the table
/// is an edit of the truth, then an announcement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Edit {
    /// Changes a true fact. Nobody is told.
    Truth {
        /// What it's about.
        subject: Subject,
        /// Which fact.
        fact: Fact,
        /// Its new value.
        value: Value,
    },
    /// Changes how a seat appears to abilities. Nobody is told.
    Appearance {
        /// The seat.
        seat: SeatId,
        /// Which fact.
        fact: Fact,
        /// What it appears as, or `None` to appear as it truly is.
        appears_as: Option<Value>,
    },
    /// Tells one seat something, true or not.
    Tell {
        /// Who is told.
        seat: SeatId,
        /// What it's about.
        about: Subject,
        /// Which fact.
        fact: Fact,
        /// What they're told.
        value: Value,
    },
    /// Tells everyone something.
    Announce {
        /// What it's about.
        about: Subject,
        /// Which fact.
        fact: Fact,
        /// What they're told.
        value: Value,
    },
    /// Seats someone new, such as a traveller, with the next seat number
    /// ([ADR 0033](../../../docs/adr/0033-seats-join-leave-and-move.md)). Everyone sees it.
    Join {
        /// The seat they sit after, going clockwise, or `None` to sit first.
        after: Option<SeatId>,
    },
    /// Takes a seat out of the game. Everyone sees it.
    Leave {
        /// The seat.
        seat: SeatId,
    },
    /// Changes how phases are timed, for the rest of the game. Everyone sees it.
    Timers(Timings),
    /// Gives a player longer to answer, for the rest of the game. Only they and the Narrator see it.
    ExtraTime {
        /// The player.
        seat: SeatId,
        /// How much longer, in percent, or 0 for no longer than anyone.
        percent: u16,
    },
    /// Changes who decides what abilities tell players, for the rest of the game. Only the
    /// Narrator sees it.
    Deciders(Deciders),
    /// Moves a seat to another place at the table. Everyone sees it.
    Move {
        /// The seat.
        seat: SeatId,
        /// The seat it sits after, going clockwise, or `None` to sit first.
        after: Option<SeatId>,
    },
}
