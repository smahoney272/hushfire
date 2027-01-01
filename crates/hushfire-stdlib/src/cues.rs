//! Cues: a moment in the plan when the game's own abilities do something
//! ([ADR 0125](../../../docs/adr/0125-cues-and-unseen-cards.md)).
//!
//! Abilities act in someone's turn or on hearing an event. Some things have neither, such as drawing
//! a secret word once everyone has their role, or working out who won from the cards people ended up
//! with. When a phase with this module starts, it raises [`CUE_GIVEN`] with the cue's name, which the
//! pack's abilities hear, and then [`CUE_DONE`].
//!
//! Nobody is asked anything and nothing waits, so the phase is over at once. What an ability emits
//! comes before `cue-done`, so a plan can leave on that instead, and go a different way depending on
//! what's true.
//!
//! # Settings
//!
//! ```yaml
//! cue: draw-a-word
//! ```
//!
//! - `cue` (needed): its name, which abilities look for.
//!
//! # Events
//!
//! | Event       | Who sees it | Data    |
//! | ----------- | ----------- | ------- |
//! | `cue-given` | everyone    | `{cue}` |
//! | `cue-done`  | everyone    | `{cue}` |
//!
//! Neither is a line in the story: what abilities do is.

use std::sync::Arc;

use hushfire_engine::event::Event;
use hushfire_engine::id::{Fact, ModuleId, Name, PhaseId};
use hushfire_engine::input::Command;
use hushfire_engine::language::rules::Rules;
use hushfire_engine::language::store::WORKING;
use hushfire_engine::module::{EventDecl, Heard, Module, ModuleContext, Refusal, Unattended};
use hushfire_engine::name;
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::text::Text;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use crate::abilities::{answer_correction, raise};
use crate::data::{event, map};
use crate::day::settings::{Fields, SettingsError};

/// The module's identifier.
pub const CUES: ModuleId = ModuleId(name!("cues"));

/// The moment has come. Public. Data: `{cue}`.
pub const CUE_GIVEN: Name = name!("cue-given");
/// Abilities have done what they do. Public. Data: `{cue}`.
pub const CUE_DONE: Name = name!("cue-done");

/// The events a pack's abilities hear.
pub const HEARD: [Name; 1] = [CUE_GIVEN];

const CUE: Name = name!("cue");

fn parse(settings: &Value) -> Result<Name, SettingsError> {
    let fields = Fields::new(settings, &[CUE])?;
    fields.name(&CUE)?.ok_or(SettingsError::Missing(CUE))
}

/// Gives a cue when its phase starts. See the [module docs](self).
#[derive(Debug, Clone, Default)]
pub struct Cues {
    rules: Option<Arc<Rules>>,
}

impl Cues {
    /// Cues that a pack's abilities hear.
    #[must_use]
    pub fn with_rules(rules: Arc<Rules>) -> Self {
        Self { rules: Some(rules) }
    }
}

impl Module for Cues {
    fn id(&self) -> ModuleId {
        CUES
    }

    fn events(&self) -> Vec<EventDecl> {
        [CUE_GIVEN, CUE_DONE]
            .map(|name| EventDecl::new(name, VisibilityClass::Public))
            .into()
    }

    fn abilities(&self) -> Option<&Rules> {
        self.rules.as_deref()
    }

    fn check_settings(&self, _: &PhaseId, settings: &Value) -> Result<(), String> {
        parse(settings).map(|_| ()).map_err(|e| e.to_string())
    }

    fn unattended(&self, _: &Value) -> Unattended {
        Unattended::Ends(vec![CUE_DONE])
    }

    fn on_enter(&self, ctx: &ModuleContext<'_>, rng: &mut DetRng) -> Vec<Event> {
        // Bad settings are caught when the pack is compiled. Here the phase only ends.
        let cue = parse(ctx.settings).map_or(Value::Unit, Value::Name);
        let public = |name| event(CUES, name, map([(CUE, cue.clone())]), Visibility::Public);
        let given = vec![public(CUE_GIVEN)];
        let mut events = raise(self.rules.as_deref(), ctx, &[], given, rng);
        events.push(public(CUE_DONE));
        events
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

    fn handle(
        &self,
        _: &ModuleContext<'_>,
        _: &Command,
        _: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        Err(Refusal(name!("unknown-action")))
    }

    fn story(&self, _: &Name, _: &Value) -> Option<Text> {
        None
    }

    fn working_facts(&self) -> Vec<Fact> {
        WORKING.into_iter().map(Fact).collect()
    }
}
