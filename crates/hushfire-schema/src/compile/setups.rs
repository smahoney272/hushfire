//! Compiling setups and phase plans.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::id::{ModuleId, PhaseId};
use hushfire_engine::language::events::{ABILITIES, CORE};
use hushfire_engine::language::information::Policies;
use hushfire_engine::module::EventDecl;
use hushfire_engine::plan::{Phase, PhasePlan, PlanError, Trigger};
use hushfire_engine::timing::{Adjustable, SECONDS};
use hushfire_engine::value::Value;

use crate::diagnostic::{Diagnostic, Problem, TimerProblem, suggest};
use crate::narrator::PhaseSettings;
use crate::pack::{PackRules, RoleId, Setup, SetupId, SetupPlan};
use crate::source::{
    Authored, ManifestSource, PhaseSettingsSource, PlanSource, SetupPlanSource, SetupSource,
};
use crate::yaml::Node;

use super::{Compiler, Read, SetupContext, exits, locate_plan_error, phases};

/// Settings on phases as written, read.
pub(super) fn phase_settings(written: PhaseSettingsSource) -> PhaseSettings {
    let read = |modules: BTreeMap<ModuleId, Authored>| {
        modules.into_iter().map(|(m, s)| (m, s.0)).collect()
    };
    written
        .into_iter()
        .map(|(phase, modules)| (phase, read(modules)))
        .collect()
}

impl Compiler<'_, '_> {
    pub(super) fn setups(
        &mut self,
        sources: Vec<(SetupId, Read<'_, SetupSource>)>,
        context: &SetupContext<'_>,
        modules: &mut BTreeSet<ModuleId>,
    ) -> BTreeMap<SetupId, Setup> {
        let known_roles = context.roles;
        let mut setups = BTreeMap::new();
        for (id, read) in sources {
            let SetupSource {
                players,
                roles,
                role_order,
                table,
                settings,
                plan,
                rules,
                drop_ins,
                narrator,
                information,
                channels,
                private_talk,
                cameras,
                offers_seats_after,
                without_narrator,
            } = read.value;
            if players.min == 0 || players.min > players.max {
                self.out.push(Diagnostic::error(
                    read.path,
                    read.node.get("players").map(|n| n.location),
                    Problem::BadPlayerRange {
                        min: players.min,
                        max: players.max,
                    },
                ));
            }
            if roles.is_empty() {
                self.out.push(Diagnostic::error(
                    read.path,
                    read.node.get("roles").map(|n| n.location),
                    Problem::SetupWithoutRoles(id.clone()),
                ));
            }
            let pool = self.setup_roles(roles, (read.path, &read.node, "roles"), known_roles);
            let drop_ins =
                self.setup_roles(drop_ins, (read.path, &read.node, "drop-ins"), known_roles);
            for (i, role) in drop_ins.iter().enumerate() {
                if pool.contains(role) {
                    let at = read.node.get("drop-ins").and_then(|n| n.item(i));
                    self.out.push(Diagnostic::error(
                        read.path,
                        at.map(|n| n.location),
                        Problem::DropInDealt(role.clone()),
                    ));
                }
            }
            for (i, rule) in rules.iter().enumerate() {
                if !context.rules.game_abilities.contains(rule) {
                    let at = read.node.get("rules").and_then(|n| n.item(i));
                    self.out.push(Diagnostic::error(
                        read.path,
                        at.map(|n| n.location),
                        Problem::UnknownRule(rule.clone()),
                    ));
                }
            }
            let plan = self.setup_plan(plan, (read.path, &read.node), context);
            self.information(&information, context.rules, (read.path, &read.node));
            let without_narrator = phase_settings(without_narrator);
            if let Some(pack_plan) = context.plan {
                let base = plan.applied_to(pack_plan);
                self.without_narrator(&base, &without_narrator, (read.path, &read.node));
                // One that's wrong in the pack's own plan is reported there.
                let sound =
                    context.manifest.timers.iter().filter(|(phase, timer)| {
                        timer_works(pack_plan.phase(phase), timer).is_ok()
                    });
                self.timers(&base, sound, (read.path, &read.node));
            }
            let used = plan.phases.iter().flat_map(|p| &p.modules);
            modules.extend(used.map(|m| m.module.clone()));
            setups.insert(
                id,
                Setup {
                    players,
                    roles: pool,
                    role_order,
                    table: table.unwrap_or(context.manifest.table),
                    settings: settings.0,
                    plan,
                    rules,
                    drop_ins,
                    narrator,
                    information,
                    channels,
                    private_talk,
                    cameras,
                    offers_seats_after,
                    without_narrator,
                },
            );
        }
        setups
    }

    /// A setup's list of roles, each known and listed once, in order.
    fn setup_roles(
        &mut self,
        roles: Vec<RoleId>,
        (path, file, key): (&str, &Node, &str),
        known_roles: &BTreeSet<&RoleId>,
    ) -> Vec<RoleId> {
        let mut listed = Vec::new();
        for (i, role) in roles.into_iter().enumerate() {
            let at = file.get(key).and_then(|n| n.item(i)).map(|n| n.location);
            if !known_roles.contains(&role) {
                self.out.push(Diagnostic::error(
                    path,
                    at,
                    Problem::UnknownRole {
                        suggestion: suggest(role.as_str(), known_roles.iter().map(|r| r.as_str())),
                        role: role.clone(),
                    },
                ));
            }
            if listed.contains(&role) {
                self.out.push(Diagnostic::error(
                    path,
                    at,
                    Problem::DuplicateSetupRole(role),
                ));
            } else {
                listed.push(role);
            }
        }
        listed
    }

    /// Checks that a setup's information policies are for abilities the pack has and suit them.
    fn information(&mut self, policies: &Policies, rules: &PackRules, (path, file): (&str, &Node)) {
        let written = file.get("information").and_then(|n| n.get("abilities"));
        for (ability, policy) in &policies.abilities {
            let suited = rules.decls.policies.get(ability);
            let problem = if !rules.abilities.iter().any(|a| a.id == *ability) {
                Problem::InformationUnknownAbility(ability.clone())
            } else if suited.is_some_and(|suited| !suited.contains(policy)) {
                Problem::InformationUnsuited {
                    ability: ability.clone(),
                    policy: policy.name(),
                }
            } else {
                continue;
            };
            let at = written.and_then(|n| n.get(ability.as_str()));
            self.out
                .push(Diagnostic::error(path, at.map(|n| n.location), problem));
        }
    }

    /// Checks that settings for games without a Narrator are for the plan's own phases and modules.
    /// Whether each module takes them is checked with the pack's abilities, as the whole plan is.
    pub(super) fn without_narrator(
        &mut self,
        plan: &PhasePlan,
        settings: &PhaseSettings,
        (path, file): (&str, &Node),
    ) {
        let written = file.get("without-narrator");
        for (phase, modules) in settings {
            let at = written.and_then(|n| n.get(phase.0.as_str())).or(written);
            let found = plan.phase(phase);
            let unknown = modules
                .keys()
                .filter(|m| found.is_some_and(|p| !p.modules.iter().any(|used| used.module == **m)))
                .map(|m| Problem::WithoutNarratorUnknownModule(phase.clone(), m.clone()));
            let missing = found
                .is_none()
                .then(|| Problem::WithoutNarratorUnknownPhase(phase.clone()));
            for problem in missing.into_iter().chain(unknown) {
                self.out
                    .push(Diagnostic::error(path, at.map(|n| n.location), problem));
            }
        }
    }

    /// Checks the timers a game can change against a plan its games play.
    pub(super) fn timers<'t>(
        &mut self,
        plan: &PhasePlan,
        timers: impl IntoIterator<Item = (&'t PhaseId, &'t Adjustable)>,
        (path, file): (&str, &Node),
    ) {
        // In a setup it's the setup's plan that's wrong.
        let written = file.get("timers").or_else(|| file.get("plan"));
        for (id, timer) in timers {
            let Err(problem) = timer_works(plan.phase(id), timer) else {
                continue;
            };
            let at = written.and_then(|n| n.get(id.0.as_str())).or(written);
            let phase = id.clone();
            let problem = Problem::Timer { phase, problem };
            self.out
                .push(Diagnostic::error(path, at.map(|n| n.location), problem));
        }
    }

    /// What a setup adds to the plan, checked with the plan it makes.
    fn setup_plan(
        &mut self,
        source: SetupPlanSource,
        (path, file): (&str, &Node),
        context: &SetupContext<'_>,
    ) -> SetupPlan {
        let added = SetupPlan {
            phases: phases(source.phases),
            exits: source
                .exits
                .into_iter()
                .map(|(phase, written)| (phase, exits(written)))
                .collect(),
            replace_exits: source
                .replace_exits
                .into_iter()
                .map(|(phase, written)| (phase, exits(written)))
                .collect(),
            settings: phase_settings(source.settings),
        };
        let (Some(plan), false) = (context.plan, added.is_empty()) else {
            return added;
        };
        let node = file.get("plan");
        let error = |at: Option<&Node>, problem| {
            Diagnostic::error(path, at.or(node).map(|n| n.location), problem)
        };
        let mut sound = true;
        for (i, phase) in added.phases.iter().enumerate() {
            if plan.phase(&phase.id).is_some() {
                let at = node.and_then(|n| n.get("phases")).and_then(|n| n.item(i));
                self.out
                    .push(error(at, Problem::SetupPhaseClash(phase.id.clone())));
                sound = false;
            }
        }
        for phase in added.exits.keys() {
            if plan.phase(phase).is_none() {
                let at = node.and_then(|n| n.get("exits"));
                self.out
                    .push(error(at, Problem::SetupExitsUnknownPhase(phase.clone())));
                sound = false;
            }
        }
        for phase in added.replace_exits.keys() {
            let at = node.and_then(|n| n.get("replace-exits"));
            let problem = if plan.phase(phase).is_none() {
                Problem::SetupReplaceExitsUnknownPhase(phase.clone())
            } else if added.exits.contains_key(phase) {
                Problem::SetupExitsAddedAndReplaced(phase.clone())
            } else {
                continue;
            };
            self.out.push(error(at, problem));
            sound = false;
        }
        for (phase, modules) in &added.settings {
            let at = node
                .and_then(|n| n.get("settings"))
                .and_then(|n| n.get(phase.0.as_str()));
            let Some(found) = plan.phase(phase) else {
                self.out
                    .push(error(at, Problem::SetupSettingsUnknownPhase(phase.clone())));
                sound = false;
                continue;
            };
            for module in modules.keys() {
                if !found.modules.iter().any(|m| m.module == *module) {
                    let problem =
                        Problem::SetupSettingsUnknownModule(phase.clone(), module.clone());
                    self.out.push(error(at, problem));
                    sound = false;
                }
            }
        }
        if sound {
            let whole = added.applied_to(plan);
            let available = self.catalogue.modules;
            let checks = [
                whole.check(context.declared),
                whole.check_settings(available),
            ];
            for problem in checks.into_iter().filter_map(Result::err).flatten() {
                self.out.push(error(None, Problem::Plan(problem)));
            }
        }
        added
    }

    /// The events each module publishes, and the events abilities raise, for exits to wait on.
    pub(super) fn declared(&self, rules: &PackRules) -> BTreeMap<ModuleId, Vec<EventDecl>> {
        let mut declared: BTreeMap<ModuleId, Vec<EventDecl>> = self
            .catalogue
            .modules
            .iter()
            .map(|m| (m.id(), m.events()))
            .collect();
        let core = CORE.map(|(name, class)| EventDecl::new(name, class));
        let raised = core
            .into_iter()
            .chain(
                rules
                    .decls
                    .events
                    .iter()
                    .map(|(name, class)| EventDecl::new(name.clone(), *class)),
            )
            .collect();
        declared.insert(ABILITIES, raised);
        declared
    }

    pub(super) fn plan(
        &mut self,
        manifest: &Read<'_, ManifestSource>,
        declared: &BTreeMap<ModuleId, Vec<EventDecl>>,
    ) -> (Option<PhasePlan>, BTreeSet<ModuleId>) {
        let PlanSource {
            start,
            phases: written,
        } = manifest.value.plan.clone();
        let plan = PhasePlan {
            start,
            phases: phases(written),
        };
        let modules = plan
            .phases
            .iter()
            .flat_map(|p| p.modules.iter().map(|m| m.module.clone()))
            .collect();
        let available = self.catalogue.modules;
        let checks = [plan.check(declared), plan.check_settings(available)];
        let errors: Vec<PlanError> = checks
            .into_iter()
            .filter_map(Result::err)
            .flatten()
            .collect();
        if errors.is_empty() {
            return (Some(plan), modules);
        }
        let plan_node = manifest.node.get("plan");
        for error in errors {
            let at = plan_node.and_then(|n| locate_plan_error(n, &error));
            self.out.push(Diagnostic::error(
                self.manifest_path(),
                at.or(plan_node.map(|n| n.location)),
                Problem::Plan(error),
            ));
        }
        (None, modules)
    }
}

/// Whether a phase's timer can change as the pack says: it's there, its limits make sense, and the
/// Narrator can go on by hand.
fn timer_works(phase: Option<&Phase>, timer: &Adjustable) -> Result<(), TimerProblem> {
    let phase = phase.ok_or(TimerProblem::NoPhase)?;
    let used = phase.modules.iter().find(|u| u.module == timer.module);
    let used = used.ok_or_else(|| TimerProblem::NoModule(timer.module.clone()))?;
    if timer.least == 0 || !timer.allows(timer.usual) {
        return Err(TimerProblem::Limits);
    }
    if let Some(own) = used.settings.get(&SECONDS).and_then(Value::as_int)
        && !u32::try_from(own).is_ok_and(|s| timer.allows(s))
    {
        return Err(TimerProblem::Outside(own));
    }
    let on_deadline = phase
        .exits
        .iter()
        .any(|e| matches!(e.when, Trigger::Deadline(_)));
    if on_deadline && !phase.exits.iter().any(|e| e.when == Trigger::Advance) {
        return Err(TimerProblem::NoWayOn);
    }
    Ok(())
}
