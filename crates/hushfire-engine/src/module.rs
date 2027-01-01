//! The module interface ([ADR 0008](../../../docs/adr/0008-core-modules-and-packs.md)).
//!
//! A module runs one whole mechanic, such as night order or nominate-and-vote. Modules meet only
//! through published events: a module reads the [`GameState`] it's given and returns events, and
//! never reaches into another module. The engine checks every event a module returns against the
//! module's declarations before anything is logged.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::event::Event;
use crate::id::{BatchIndex, DeadlineId, Fact, ModuleId, Name, PhaseId, SeatId};
use crate::input::Command;
use crate::language::rules::Rules;
use crate::projection::{PublicView, SeatView};
use crate::rng::DetRng;
use crate::screen::describe::{self, NarratorParts, TableParts};
use crate::screen::prompt::Offer;
use crate::screen::text::Text;
use crate::state::GameState;
use crate::value::Value;
use crate::visibility::VisibilityClass;

/// An event type a module publishes, and who may see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventDecl {
    /// The event's name.
    pub name: Name,
    /// Who may see it.
    pub visibility: VisibilityClass,
}

impl EventDecl {
    /// Declares an event.
    #[must_use]
    pub fn new(name: Name, visibility: VisibilityClass) -> Self {
        Self { name, visibility }
    }
}

/// What a module is given when it runs.
#[derive(Debug, Clone, Copy)]
pub struct ModuleContext<'a> {
    /// The game as it stands, including events already produced in this batch.
    pub state: &'a GameState,
    /// The current phase.
    pub phase: &'a PhaseId,
    /// This module's settings in the current phase, from the phase plan.
    pub settings: &'a Value,
    /// Everything that has happened, oldest first, without steps a rewind replaced. It includes
    /// this batch's events so far.
    pub history: &'a [Event],
    /// The batch being produced.
    pub at: BatchIndex,
}

/// A module's reason for refusing a command, as a name the client translates, such as
/// `not-your-turn`. It must say nothing the sender couldn't already know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Refusal(pub Name);

/// Who committed the events a module hears
/// ([ADR 0042](../../../docs/adr/0042-modules-hear-each-other.md)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    /// Another module in the phase.
    Module(ModuleId),
    /// The Narrator, by a correction. `answers` is true for one module only, the first in the
    /// phase that runs abilities, which answers for the game's rules, so a correction's
    /// consequences run once.
    Narrator {
        /// Whether this module answers for the game's rules.
        answers: bool,
    },
}

/// How a module's part in a phase ends when nobody runs the game
/// ([ADR 0070](../../../docs/adr/0070-games-without-a-narrator.md)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unattended {
    /// It publishes one of these events in the end, whatever players do or don't do.
    Ends(Vec<Name>),
    /// It may wait for ever, so something else has to move the phase on.
    Waits,
    /// It can't be played without a Narrator. Says why, for the pack's author.
    NeedsNarrator(String),
}

/// One mechanic, run by the engine in the phases the plan names it in.
///
/// Implementations must be pure, like the engine: the same context, command and random stream
/// always give the same result. They hold nothing tied to one thread, so a server can run a game on
/// whichever is free.
pub trait Module: fmt::Debug + Send + Sync {
    /// The module's identifier, as phase plans name it.
    fn id(&self) -> ModuleId;

    /// Every event type the module publishes through [`Event::Module`], with its visibility.
    fn events(&self) -> Vec<EventDecl>;

    /// Runs when a phase the module is in starts. Returns the events it produces.
    fn on_enter(&self, ctx: &ModuleContext<'_>, rng: &mut DetRng) -> Vec<Event> {
        let _ = (ctx, rng);
        Vec::new()
    }

    /// Runs when the timer of a deadline this module set fires, unless the phase has an exit on
    /// that deadline. The deadline has already ended. Returns the events it produces, which count
    /// like any of the module's ([ADR 0030](../../../docs/adr/0030-module-timers.md)).
    fn on_deadline(
        &self,
        ctx: &ModuleContext<'_>,
        deadline: &DeadlineId,
        rng: &mut DetRng,
    ) -> Vec<Event> {
        let _ = (ctx, deadline, rng);
        Vec::new()
    }

    /// Runs when another module in the phase, or the Narrator by a correction, has committed
    /// `events` and the phase goes on. The state already holds them. Returns the events it
    /// produces, which count like any of the module's, and which the other modules hear in turn
    /// ([ADR 0042](../../../docs/adr/0042-modules-hear-each-other.md)).
    fn on_heard(
        &self,
        ctx: &ModuleContext<'_>,
        from: &Heard,
        events: &[Event],
        rng: &mut DetRng,
    ) -> Vec<Event> {
        let _ = (ctx, from, events, rng);
        Vec::new()
    }

    /// Handles a command addressed to this module.
    ///
    /// # Errors
    ///
    /// Returns a [`Refusal`] if the command isn't allowed now.
    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal>;

    /// The rules of the abilities the module runs, if it runs any. It may then publish the
    /// language's own events, as [`ABILITIES`](crate::language::events::ABILITIES).
    fn abilities(&self) -> Option<&Rules> {
        None
    }

    /// Checks the settings `phase` gives the module, so that a pack with a mistake in them
    /// doesn't compile. Says what's wrong, for the pack's author. A module that runs
    /// [`abilities`](Self::abilities) also checks here that it can run the ones that phase needs.
    ///
    /// # Errors
    ///
    /// Returns the problem. By default, every setting is accepted.
    fn check_settings(&self, phase: &PhaseId, settings: &Value) -> Result<(), String> {
        let _ = (phase, settings);
        Ok(())
    }

    /// Whether the module's time limit is for players to answer in, so that it's longer when one of
    /// them needs extra time ([ADR 0076](../../../docs/adr/0076-extra-time-for-a-player.md)).
    fn waits_for_answers(&self) -> bool {
        false
    }

    /// How the module's part in a phase with these settings ends when there's no Narrator. By
    /// default, it may never end by itself.
    fn unattended(&self, settings: &Value) -> Unattended {
        let _ = settings;
        Unattended::Waits
    }

    /// These settings as a game without a Narrator plays them, where they'd leave something to one.
    /// `None` if they stay as they are.
    fn without_narrator(&self, settings: &Value) -> Option<Value> {
        let _ = settings;
        None
    }

    /// What the module adds to the public table. It's called in every phase, with the module's
    /// settings in the current phase or, if it isn't running, in the first phase that uses it.
    ///
    /// The module is given only what everyone can see, so the table can't leak.
    fn table(&self, view: &PublicView, settings: &Value) -> TableParts {
        let _ = (view, settings);
        TableParts::default()
    }

    /// What a player can do with the module now. It's called while the module is running.
    ///
    /// The module is given only what that player can see. Choices come from public facts and what
    /// the player already knows, and each prompt's identifier says nothing more.
    fn prompts(&self, view: &SeatView, settings: &Value) -> Vec<Offer> {
        let _ = (view, settings);
        Vec::new()
    }

    /// What the module offers the host of a game with no Narrator. It's called while the module is running.
    ///
    /// It's given only what everyone can see, as a host may play too, and everyone is sent the result. Written words
    /// aren't taken from a host.
    fn host(&self, view: &PublicView, settings: &Value) -> Vec<Offer> {
        let _ = (view, settings);
        Vec::new()
    }

    /// What the module shows the Narrator, and what the Narrator can do with it. It's called
    /// while the module is running, and is the only screen method given the truth. `view` is what
    /// everyone can see, for prompts that depend on no more than that.
    fn narrator(&self, state: &GameState, view: &PublicView, settings: &Value) -> NarratorParts {
        let _ = (state, view, settings);
        NarratorParts::default()
    }

    /// The story log's wording for one of the module's events, or `None` for an event that isn't
    /// worth a line. By default, the event's name with its data as details.
    ///
    /// Whoever may see the event sees this line, so it says nothing the data doesn't.
    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        Some(describe::story(name, data))
    }

    /// What players did in secret, which one of the module's events says, for everyone to read once
    /// the finished game is revealed ([ADR 0123](../../../docs/adr/0123-secret-deeds-in-the-reveal.md)).
    ///
    /// It may use everything the event holds, whoever could see it. It never names words that
    /// someone wrote.
    fn deeds(&self, name: &Name, data: &Value) -> Vec<(SeatId, Text)> {
        let _ = (name, data);
        Vec::new()
    }

    /// What one of the module's events says about how the game was run, for everyone to read once the finished game is revealed
    /// ([ADR 0178](../../../docs/adr/0178-going-back-to-an-earlier-step.md)), such as that the roles were drawn again.
    ///
    /// It may use everything the event holds, whoever could see it. It never names words that someone wrote.
    fn aside(&self, name: &Name, data: &Value) -> Option<Text> {
        let _ = (name, data);
        None
    }

    /// Facts the module keeps for its own bookkeeping, left out of the Narrator's list of true
    /// facts.
    fn working_facts(&self) -> Vec<Fact> {
        Vec::new()
    }
}
