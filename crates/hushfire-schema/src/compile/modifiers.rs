//! Compiling game modifiers ([ADR 0080](../../../../docs/adr/0080-game-modifiers.md)).

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::id::{ModuleId, Name, PhaseId};
use hushfire_engine::plan::PhasePlan;
use hushfire_engine::value::Value;

use crate::diagnostic::{Diagnostic, Problem};
use crate::modifier::Modifier;
use crate::narrator::PhaseSettings;
use crate::pack::{Setup, SetupId};
use crate::source::ModifierSource;

use super::setups::phase_settings;
use super::{Compiler, Read};

impl Compiler<'_, '_> {
    /// Reads the pack's modifiers and checks each against the setups it's for. Whether the modules
    /// take the settings is checked with the pack's abilities, as whole plans are.
    pub(super) fn modifiers(
        &mut self,
        sources: &[(Name, Read<'_, ModifierSource>)],
        setups: &BTreeMap<SetupId, Setup>,
        plan: Option<&PhasePlan>,
    ) -> BTreeMap<Name, Modifier> {
        let mut known = BTreeMap::new();
        for (id, read) in sources {
            let written = &read.value;
            let modifier = Modifier {
                setups: written.setups.iter().cloned().collect(),
                excludes: written.excludes.iter().cloned().collect(),
                settings: phase_settings(written.settings.clone()),
            };
            known.insert(id.clone(), modifier);
        }
        for (id, read) in sources {
            let Some(modifier) = known.get(id) else {
                continue;
            };
            let mut problems = Vec::new();
            if modifier.settings.values().all(BTreeMap::is_empty) {
                problems.push(("settings", Problem::ModifierDoesNothing(id.clone())));
            }
            let missing = modifier.setups.iter().filter(|s| !setups.contains_key(*s));
            problems
                .extend(missing.map(|s| ("setups", Problem::ModifierUnknownSetup((*s).clone()))));
            let strange = modifier.excludes.iter().filter(|m| !known.contains_key(*m));
            problems.extend(strange.map(|m| ("excludes", Problem::UnknownModifier((*m).clone()))));
            let plans = setups.iter().filter(|(setup, _)| modifier.is_for(setup));
            let plans: Vec<_> = plans
                .filter_map(|(_, setup)| Some(setup.plan.applied_to(plan?)))
                .collect();
            let misplaced: BTreeSet<_> = plans
                .iter()
                .flat_map(|plan| misplaced(plan, &modifier.settings))
                .collect();
            problems.extend(misplaced.into_iter().map(|(phase, module)| {
                let problem = module.map_or_else(
                    || Problem::ModifierUnknownPhase(phase.clone()),
                    |module| Problem::ModifierUnknownModule(phase.clone(), module),
                );
                ("settings", problem)
            }));
            // Each pair is reported once, in the file of the later one.
            let clashing = known.range(..id.clone()).filter(|(other, with)| {
                !modifier.excludes(id, other, with)
                    && setups.keys().any(|s| modifier.is_for(s) && with.is_for(s))
                    && overlap(&modifier.settings, &with.settings)
            });
            problems.extend(
                clashing.map(|(other, _)| ("settings", Problem::ModifiersOverlap(other.clone()))),
            );
            for (key, problem) in problems {
                let at = read.node.get(key).map(|n| n.location);
                self.out.push(Diagnostic::error(read.path, at, problem));
            }
        }
        known
    }
}

/// The phases these settings name that the plan doesn't have, and the modules those it has don't
/// run.
fn misplaced(plan: &PhasePlan, settings: &PhaseSettings) -> Vec<(PhaseId, Option<ModuleId>)> {
    let mut wrong = Vec::new();
    for (phase, modules) in settings {
        let Some(found) = plan.phase(phase) else {
            wrong.push((phase.clone(), None));
            continue;
        };
        for module in modules.keys() {
            if !found.modules.iter().any(|used| used.module == *module) {
                wrong.push((phase.clone(), Some(module.clone())));
            }
        }
    }
    wrong
}

/// Whether two modifiers change the same setting, so that which one wins would be a matter of
/// their names.
fn overlap(one: &PhaseSettings, other: &PhaseSettings) -> bool {
    one.iter().any(|(phase, modules)| {
        modules.iter().any(|(module, own)| {
            let theirs = other.get(phase).and_then(|modules| modules.get(module));
            match (own, theirs) {
                (_, None) => false,
                (Value::Map(own), Some(Value::Map(theirs))) => {
                    own.keys().any(|key| theirs.contains_key(key))
                }
                (_, Some(_)) => true,
            }
        })
    })
}
