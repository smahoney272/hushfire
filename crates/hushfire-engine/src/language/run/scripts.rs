//! Running a pack's scripts, and logging the ones that fail.

use std::collections::{BTreeMap, BTreeSet};

use crate::id::Name;
use crate::language::events;
use crate::language::script::{MAX_RUNS, ScriptProblem};
use crate::name;
use crate::state::ApplyError;
use crate::value::Value;
use crate::visibility::Visibility;

use super::{ABILITIES, Run};
use crate::event::Event;

/// What this resolution's scripts have done. Reading a value runs them, and reads don't change
/// the game, so failures wait here to be logged.
#[derive(Debug, Clone, Default)]
pub(super) struct ScriptsRun {
    runs: u32,
    /// Each failure once, as the event's data.
    failed: BTreeSet<Value>,
}

impl Run<'_> {
    /// A script's answer, or `None` if it failed.
    pub(crate) fn script(&self, script: &Name, inputs: &BTreeMap<Name, Value>) -> Option<Value> {
        let runs = {
            let mut ran = self.scripts.borrow_mut();
            ran.runs = ran.runs.saturating_add(1);
            ran.runs
        };
        let (line, why) = if runs > MAX_RUNS {
            (0, ScriptProblem::TooMany)
        } else {
            match self.rules.scripts().run(script, inputs) {
                Ok(answer) => return Some(answer),
                Err(error) => (error.line, error.why),
            }
        };
        let why = Name::new(why.name()).map_or(Value::Unit, Value::Name);
        let failure = Value::Map(BTreeMap::from([
            (name!("script"), Value::Name(script.clone())),
            (name!("line"), Value::Int(i64::from(line))),
            (name!("why"), why),
        ]));
        self.scripts.borrow_mut().failed.insert(failure);
        None
    }

    /// Logs every script that failed, for the Narrator and the reveal.
    pub(super) fn log_failed_scripts(&mut self) -> Result<(), ApplyError> {
        let failed = std::mem::take(&mut self.scripts.borrow_mut().failed);
        for data in failed {
            let event = Event::Module {
                module: ABILITIES,
                name: events::SCRIPT_FAILED,
                data,
                visibility: Visibility::TruthOnly,
            };
            self.state.apply(&event, self.host.at)?;
            self.events.push(event);
        }
        Ok(())
    }
}
