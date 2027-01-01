//! Phase plans: a pack's flow, as data ([ADR 0008](../../../docs/adr/0008-core-modules-and-packs.md)).
//!
//! A plan lists phases, the modules that run in each and their settings, and the exits that end
//! each phase. Repeats are cycles between phases; interruptions enter a phase that later resumes
//! the one it interrupted. [`PhasePlan::check`] runs on install and makes sure the game can't get
//! stuck.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::{DeadlineId, ModuleId, Name, PhaseId};
use crate::language::events::ABILITIES;
use crate::module::{EventDecl, Module};
use crate::value::Value;

/// A module running in a phase, with its settings there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModuleUse {
    /// The module.
    pub module: ModuleId,
    /// Its settings in this phase.
    pub settings: Value,
}

/// What ends a phase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Trigger {
    /// A module running in the phase publishes this event.
    Event {
        /// The module.
        module: ModuleId,
        /// The event's name.
        name: Name,
    },
    /// The authority fires this deadline.
    Deadline(DeadlineId),
    /// The Narrator or host advances by hand.
    Advance,
}

/// Where an exit leads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Transition {
    /// Move on to this phase.
    To(PhaseId),
    /// Interrupt the current phase with this one. The current phase resumes when the
    /// interrupting phase takes a [`Transition::Resume`] exit.
    Interrupt(PhaseId),
    /// Resume the phase this one interrupted.
    Resume,
    /// End the game.
    End,
}

/// One way out of a phase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exit {
    /// What takes it.
    pub when: Trigger,
    /// Where it leads.
    pub to: Transition,
}

/// One phase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Phase {
    /// The phase's identifier.
    pub id: PhaseId,
    /// The modules that run in it, in order.
    pub modules: Vec<ModuleUse>,
    /// Its exits, checked in order. The first that matches is taken.
    pub exits: Vec<Exit>,
}

/// A pack's whole flow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhasePlan {
    /// The first phase.
    pub start: PhaseId,
    /// Every phase.
    pub phases: Vec<Phase>,
}

/// Something wrong with a phase plan.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Error)]
pub enum PlanError {
    /// Two phases share an identifier.
    #[error("phase {0} is defined more than once")]
    DuplicatePhase(PhaseId),
    /// A phase that's named isn't defined.
    #[error("phase {0} isn't defined")]
    UnknownPhase(PhaseId),
    /// A module that's named isn't available.
    #[error("module {module} in phase {phase} isn't available")]
    UnknownModule {
        /// The phase naming it.
        phase: PhaseId,
        /// The module.
        module: ModuleId,
    },
    /// A phase gives a module settings it can't use.
    #[error("{module}'s settings in phase {phase} are wrong: {problem}")]
    BadSettings {
        /// The phase.
        phase: PhaseId,
        /// The module.
        module: ModuleId,
        /// What's wrong, in the module's words.
        problem: String,
    },
    /// An exit waits for an event that no module running in the phase publishes.
    #[error("phase {phase} waits for {module}'s {name}, which isn't published there")]
    UndeclaredEvent {
        /// The phase.
        phase: PhaseId,
        /// The module named.
        module: ModuleId,
        /// The event named.
        name: Name,
    },
    /// A phase has no exits, so the game would get stuck in it.
    #[error("phase {0} has no way to end")]
    NoExit(PhaseId),
    /// A resume exit in a phase that isn't only ever entered as an interruption. Resumes come
    /// straight from the interrupting phase.
    #[error("phase {0} resumes, but isn't only entered as an interruption")]
    ResumeOutsideInterruption(PhaseId),
    /// No phase can be reached from this one that ends the game.
    #[error("the game can't end from phase {0}")]
    CannotEnd(PhaseId),
    /// The phase can't be reached from the start.
    #[error("phase {0} can't be reached")]
    Unreachable(PhaseId),
}

impl PhasePlan {
    /// The phase with this identifier.
    #[must_use]
    pub fn phase(&self, id: &PhaseId) -> Option<&Phase> {
        self.phases.iter().find(|p| &p.id == id)
    }

    /// Checks the plan against the modules available, given as each module's declared events.
    /// Every problem found is returned, sorted, so authors can fix them all at once.
    ///
    /// # Errors
    ///
    /// Returns every [`PlanError`] found.
    pub fn check(
        &self,
        modules: &BTreeMap<ModuleId, Vec<EventDecl>>,
    ) -> Result<(), Vec<PlanError>> {
        let mut errors = BTreeSet::new();
        let mut ids = BTreeSet::new();
        for phase in &self.phases {
            if !ids.insert(&phase.id) {
                errors.insert(PlanError::DuplicatePhase(phase.id.clone()));
            }
        }
        if !ids.contains(&self.start) {
            errors.insert(PlanError::UnknownPhase(self.start.clone()));
        }

        let interrupt_targets: BTreeSet<&PhaseId> = self
            .exits()
            .filter_map(|(_, e)| match &e.to {
                Transition::Interrupt(target) => Some(target),
                _ => None,
            })
            .collect();
        let plain_targets: BTreeSet<&PhaseId> = self
            .exits()
            .filter_map(|(_, e)| match &e.to {
                Transition::To(target) => Some(target),
                _ => None,
            })
            .chain([&self.start])
            .collect();

        for phase in &self.phases {
            Self::check_phase(phase, modules, &ids, &mut errors);
            let resumes = phase.exits.iter().any(|e| e.to == Transition::Resume);
            let only_interrupt =
                interrupt_targets.contains(&phase.id) && !plain_targets.contains(&phase.id);
            if resumes && !only_interrupt {
                errors.insert(PlanError::ResumeOutsideInterruption(phase.id.clone()));
            }
        }

        if errors.is_empty() {
            self.check_flow(&mut errors);
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.into_iter().collect())
        }
    }

    /// Checks every phase's settings with the module they're for. Modules that aren't available
    /// are left to [`check`](Self::check).
    ///
    /// # Errors
    ///
    /// Returns a [`PlanError::BadSettings`] for each one that's wrong, in the plan's order.
    pub fn check_settings(&self, modules: &[&dyn Module]) -> Result<(), Vec<PlanError>> {
        let mut errors = Vec::new();
        for phase in &self.phases {
            for used in &phase.modules {
                let module = modules.iter().find(|m| m.id() == used.module);
                if let Some(Err(problem)) =
                    module.map(|m| m.check_settings(&phase.id, &used.settings))
                {
                    errors.push(PlanError::BadSettings {
                        phase: phase.id.clone(),
                        module: used.module.clone(),
                        problem,
                    });
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    fn exits(&self) -> impl Iterator<Item = (&Phase, &Exit)> {
        self.phases
            .iter()
            .flat_map(|p| p.exits.iter().map(move |e| (p, e)))
    }

    fn check_phase(
        phase: &Phase,
        modules: &BTreeMap<ModuleId, Vec<EventDecl>>,
        ids: &BTreeSet<&PhaseId>,
        errors: &mut BTreeSet<PlanError>,
    ) {
        for used in &phase.modules {
            if !modules.contains_key(&used.module) {
                errors.insert(PlanError::UnknownModule {
                    phase: phase.id.clone(),
                    module: used.module.clone(),
                });
            }
        }
        if phase.exits.is_empty() {
            errors.insert(PlanError::NoExit(phase.id.clone()));
        }
        for exit in &phase.exits {
            if let Trigger::Event { module, name } = &exit.when {
                // Abilities can act in any phase, so their events can end any phase.
                let published = (*module == ABILITIES
                    || phase.modules.iter().any(|m| &m.module == module))
                    && modules
                        .get(module)
                        .is_some_and(|decls| decls.iter().any(|d| &d.name == name));
                if !published {
                    errors.insert(PlanError::UndeclaredEvent {
                        phase: phase.id.clone(),
                        module: module.clone(),
                        name: name.clone(),
                    });
                }
            }
            if let Transition::To(target) | Transition::Interrupt(target) = &exit.to
                && !ids.contains(target)
            {
                errors.insert(PlanError::UnknownPhase(target.clone()));
            }
        }
    }

    /// Reachability: every phase is reachable from the start, and every phase can reach the end.
    fn check_flow(&self, errors: &mut BTreeSet<PlanError>) {
        // For each interrupting phase, the phases it interrupts, so a resume can lead back there.
        let mut interrupted_by: BTreeMap<&PhaseId, BTreeSet<&PhaseId>> = BTreeMap::new();
        for (phase, exit) in self.exits() {
            if let Transition::Interrupt(target) = &exit.to {
                interrupted_by.entry(target).or_default().insert(&phase.id);
            }
        }
        // A resume leads back to any phase the interrupting phase interrupts.
        let mut graph: BTreeMap<&PhaseId, Vec<Option<&PhaseId>>> = BTreeMap::new();
        for phase in &self.phases {
            let mut next: Vec<Option<&PhaseId>> = Vec::new();
            for exit in &phase.exits {
                match &exit.to {
                    Transition::To(t) | Transition::Interrupt(t) => next.push(Some(t)),
                    Transition::End => next.push(None),
                    Transition::Resume => next.extend(
                        interrupted_by
                            .get(&phase.id)
                            .into_iter()
                            .flatten()
                            .map(|p| Some(*p)),
                    ),
                }
            }
            graph.insert(&phase.id, next);
        }

        // Reachable from the start.
        let mut reached = BTreeSet::from([&self.start]);
        let mut stack = vec![&self.start];
        while let Some(id) = stack.pop() {
            for next in graph.get(id).into_iter().flatten().flatten() {
                if reached.insert(*next) {
                    stack.push(next);
                }
            }
        }
        for phase in &self.phases {
            if !reached.contains(&phase.id) {
                errors.insert(PlanError::Unreachable(phase.id.clone()));
            }
        }

        // Can reach the end: fixed point over the graph.
        let mut can_end: BTreeSet<&PhaseId> = BTreeSet::new();
        loop {
            let before = can_end.len();
            for (id, next) in &graph {
                if next.iter().any(|n| n.is_none_or(|p| can_end.contains(p))) {
                    can_end.insert(id);
                }
            }
            if can_end.len() == before {
                break;
            }
        }
        for phase in &self.phases {
            if !can_end.contains(&phase.id) {
                errors.insert(PlanError::CannotEnd(phase.id.clone()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::name;
    use crate::visibility::VisibilityClass;

    fn p(s: &str) -> PhaseId {
        PhaseId::new(s).unwrap()
    }
    fn m(s: &str) -> ModuleId {
        ModuleId::new(s).unwrap()
    }
    fn phase(id: &str, modules: &[&str], exits: Vec<Exit>) -> Phase {
        Phase {
            id: p(id),
            modules: modules
                .iter()
                .map(|x| ModuleUse {
                    module: m(x),
                    settings: Value::Unit,
                })
                .collect(),
            exits,
        }
    }
    fn exit(when: Trigger, to: Transition) -> Exit {
        Exit { when, to }
    }
    fn on(module: &str, name: &str) -> Trigger {
        Trigger::Event {
            module: m(module),
            name: Name::new(name).unwrap(),
        }
    }
    fn available() -> BTreeMap<ModuleId, Vec<EventDecl>> {
        BTreeMap::from([
            (
                m("vote"),
                vec![
                    EventDecl::new(name!("executed"), VisibilityClass::Public),
                    EventDecl::new(name!("team-won"), VisibilityClass::Public),
                ],
            ),
            (
                m("night-order"),
                vec![EventDecl::new(name!("dawn"), VisibilityClass::Public)],
            ),
        ])
    }

    /// Day and night repeat until a team wins, with a pause that can interrupt the day.
    fn day_night() -> PhasePlan {
        PhasePlan {
            start: p("night"),
            phases: vec![
                phase(
                    "night",
                    &["night-order"],
                    vec![exit(on("night-order", "dawn"), Transition::To(p("day")))],
                ),
                phase(
                    "day",
                    &["vote"],
                    vec![
                        exit(on("vote", "team-won"), Transition::End),
                        exit(on("vote", "executed"), Transition::To(p("night"))),
                        exit(
                            Trigger::Deadline(DeadlineId(name!("day-timer"))),
                            Transition::To(p("night")),
                        ),
                        exit(Trigger::Advance, Transition::Interrupt(p("pause"))),
                    ],
                ),
                phase(
                    "pause",
                    &[],
                    vec![exit(Trigger::Advance, Transition::Resume)],
                ),
            ],
        }
    }

    #[test]
    fn a_sound_plan_passes() {
        assert_eq!(day_night().check(&available()), Ok(()));
    }

    #[test]
    fn plans_round_trip_through_json() {
        let plan = day_night();
        let json = serde_json::to_string(&plan).unwrap();
        assert_eq!(serde_json::from_str::<PhasePlan>(&json).unwrap(), plan);
    }

    #[test]
    fn missing_phases_and_modules_are_reported_together() {
        let mut plan = day_night();
        plan.phases[0].modules.push(ModuleUse {
            module: m("ghost"),
            settings: Value::Unit,
        });
        plan.phases[0].exits[0].to = Transition::To(p("dusk"));
        assert_eq!(
            plan.check(&available()),
            Err(vec![
                PlanError::UnknownPhase(p("dusk")),
                PlanError::UnknownModule {
                    phase: p("night"),
                    module: m("ghost")
                },
            ])
        );
    }

    #[test]
    fn an_exit_can_follow_an_event_the_abilities_declare_in_any_phase() {
        let mut plan = day_night();
        plan.phases[2].exits.insert(
            0,
            exit(on("abilities", "fuse-lit"), Transition::To(p("night"))),
        );
        let mut declared = available();
        declared.insert(
            ABILITIES,
            vec![EventDecl::new(name!("fuse-lit"), VisibilityClass::Public)],
        );
        assert_eq!(plan.check(&declared), Ok(()));
        plan.phases[2].exits[0].when = on("abilities", "fuse-out");
        assert_eq!(
            plan.check(&declared),
            Err(vec![PlanError::UndeclaredEvent {
                phase: p("pause"),
                module: ABILITIES,
                name: name!("fuse-out")
            }])
        );
    }

    #[test]
    fn an_exit_on_an_event_no_module_there_publishes_is_refused() {
        let mut plan = day_night();
        // `vote` publishes `executed`, but it doesn't run at night.
        plan.phases[0].exits[0].when = on("vote", "executed");
        assert_eq!(
            plan.check(&available()),
            Err(vec![PlanError::UndeclaredEvent {
                phase: p("night"),
                module: m("vote"),
                name: name!("executed")
            }])
        );
    }

    #[test]
    fn a_phase_without_exits_is_refused() {
        let mut plan = day_night();
        plan.phases[2].exits.clear();
        assert!(
            plan.check(&available())
                .unwrap_err()
                .contains(&PlanError::NoExit(p("pause")))
        );
    }

    #[test]
    fn a_game_that_can_never_end_is_refused() {
        let mut plan = day_night();
        plan.phases[1].exits.remove(0);
        assert_eq!(
            plan.check(&available()),
            Err(vec![
                PlanError::CannotEnd(p("day")),
                PlanError::CannotEnd(p("night")),
                PlanError::CannotEnd(p("pause")),
            ])
        );
    }

    #[test]
    fn unreachable_phases_are_refused() {
        let mut plan = day_night();
        plan.phases.push(phase(
            "limbo",
            &[],
            vec![exit(Trigger::Advance, Transition::End)],
        ));
        assert_eq!(
            plan.check(&available()),
            Err(vec![PlanError::Unreachable(p("limbo"))])
        );
    }

    #[test]
    fn resume_only_works_in_interruptions() {
        let mut plan = day_night();
        plan.phases[0]
            .exits
            .push(exit(Trigger::Advance, Transition::Resume));
        assert_eq!(
            plan.check(&available()),
            Err(vec![PlanError::ResumeOutsideInterruption(p("night"))])
        );
    }

    /// A phase that's also moved to in the usual way may have nothing to go back to.
    #[test]
    fn a_phase_that_resumes_is_only_ever_an_interruption() {
        let mut plan = day_night();
        plan.phases[1].exits[1].to = Transition::To(p("pause"));
        assert_eq!(
            plan.check(&available()),
            Err(vec![PlanError::ResumeOutsideInterruption(p("pause"))])
        );
    }

    #[test]
    fn duplicate_phases_are_refused() {
        let mut plan = day_night();
        plan.phases.push(plan.phases[2].clone());
        assert_eq!(
            plan.check(&available()),
            Err(vec![PlanError::DuplicatePhase(p("pause"))])
        );
    }
}
