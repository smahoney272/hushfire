//! Compiling rules: expanding presets and the load-time checks.
//!
//! Termination within one ability is structural ([ADR 0007](../../../../docs/adr/0007-ability-language.md)):
//! bodies are finite trees, presets can't expand into themselves, `each` runs over a snapshot of
//! a finite set, statics have no body, and a used ability can't `use` again. These are checked
//! here. Chains between abilities can't be bounded this way, so the trigger graph is reported
//! here and the interpreter enforces a budget at run time.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::Name;

use super::ast::{
    Ability, Arg, Chooser, Cond, Default, Expr, Later, Lens, Op, Pick, PresentTo, Scope, Set, Step,
    Trigger, Until,
};
use super::events::{self, ABILITY_RESOLVED};
use super::rules::{AbilityDef, ParamKind, Patch, Preset, RulesDef};
use super::script::{ScriptError, Scripts};
use super::walk::{self, Visitor};

/// The deepest presets may nest.
pub const MAX_PRESET_DEPTH: usize = 16;

/// A problem that stops rules compiling.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Error)]
pub enum CheckError {
    /// Two abilities share an identifier.
    #[error("ability {0} is defined more than once")]
    DuplicateAbility(Name),
    /// Something names an ability that doesn't exist.
    #[error("{0} names ability {1}, which doesn't exist")]
    UnknownAbility(Name, Name),
    /// Something names a preset that doesn't exist.
    #[error("{0} uses preset {1}, which doesn't exist")]
    UnknownPreset(Name, Name),
    /// Presets expand into each other in a loop.
    #[error("presets expand into each other: {}", join(.0))]
    PresetCycle(Vec<Name>),
    /// A preset argument is missing.
    #[error("{0} doesn't give preset parameter {1}")]
    MissingArg(Name, Name),
    /// A preset argument isn't one the preset takes.
    #[error("{0} gives {1}, which the preset doesn't take")]
    UnexpectedArg(Name, Name),
    /// A preset argument is the wrong kind.
    #[error("{0} gives {1} as the wrong kind of argument")]
    WrongArgKind(Name, Name),
    /// A parameter is left after expansion.
    #[error("{0} uses parameter {1}, which nothing gives")]
    UnboundParam(Name, Name),
    /// `cancel` or `rewrite` outside an intercept.
    #[error("{0} uses cancel or rewrite, which only intercepts can")]
    RewriteOutsideIntercept(Name),
    /// `judge` in an ability that no seat's turn or action runs, where the Narrator isn't asked.
    #[error("{0} uses judge, which only act and phase abilities can")]
    JudgeOutsideTurn(Name),
    /// A static has a body.
    #[error("{0} is a static, which can't have steps")]
    StaticWithBody(Name),
    /// A used ability uses another.
    #[error("{0} is used by {1} and uses another ability, which could nest without end")]
    NestedUse(Name, Name),
    /// A variable is read that's never bound.
    #[error("{0} reads {1}, which is never bound")]
    UnboundVariable(Name, Name),
    /// An event is raised that isn't declared.
    #[error("{0} raises {1}, which isn't declared")]
    UndeclaredEvent(Name, Name),
    /// A pack event has the name of a language event.
    #[error("pack event {0} has the name of a language event")]
    ReservedEvent(Name),
    /// A pick chooses none.
    #[error("{0} picks zero items")]
    EmptyPick(Name),
    /// An ability's list of the information policies that suit it is empty.
    #[error("no information policy suits {0}")]
    NoPolicy(Name),
    /// Something names a script that doesn't exist.
    #[error("{0} uses script {1}, which doesn't exist")]
    UnknownScript(Name, Name),
    /// No ability uses a script, so nothing says what it's given.
    #[error("no ability uses script {0}")]
    UnusedScript(Name),
    /// A script has something wrong with it.
    #[error("script {0}, {1}")]
    Script(Name, ScriptError),
}

impl CheckError {
    /// The ability with the problem, if it's about one. For a problem with a role or override,
    /// it's that instead.
    #[must_use]
    pub fn about(&self) -> Option<&Name> {
        match self {
            Self::PresetCycle(_)
            | Self::ReservedEvent(_)
            | Self::UnusedScript(_)
            | Self::Script(..) => None,
            Self::DuplicateAbility(name)
            | Self::UnknownAbility(name, _)
            | Self::UnknownPreset(name, _)
            | Self::MissingArg(name, _)
            | Self::UnexpectedArg(name, _)
            | Self::WrongArgKind(name, _)
            | Self::UnboundParam(name, _)
            | Self::RewriteOutsideIntercept(name)
            | Self::JudgeOutsideTurn(name)
            | Self::StaticWithBody(name)
            | Self::NestedUse(name, _)
            | Self::UnboundVariable(name, _)
            | Self::UndeclaredEvent(name, _)
            | Self::EmptyPick(name)
            | Self::NoPolicy(name)
            | Self::UnknownScript(name, _) => Some(name),
        }
    }
}

fn join(names: &[Name]) -> String {
    names
        .iter()
        .map(Name::as_str)
        .collect::<Vec<_>>()
        .join(" > ")
}

/// What the checks found that doesn't stop the rules compiling.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Report {
    /// Loops in the trigger graph, as event names. Rules with any "may cascade": they can rely
    /// on the run-time budget, and rule-builder output with a loop goes to review.
    pub may_cascade: Vec<Vec<Name>>,
    /// Abilities that need a Narrator for a meaningful result.
    pub needs_facilitator: Vec<Name>,
}

pub(crate) fn compile(
    def: &RulesDef,
) -> Result<(BTreeMap<Name, Ability>, Scripts, Report), Vec<CheckError>> {
    let mut errors = Vec::new();
    let presets: BTreeMap<Name, &Preset> =
        def.presets.iter().map(|p| (p.name.clone(), p)).collect();
    check_preset_graph(&presets, &mut errors);
    if !errors.is_empty() {
        return Err(errors);
    }

    let mut abilities = BTreeMap::new();
    // Abilities that failed to expand aren't checked again, so each problem is reported once.
    let mut broken = BTreeSet::new();
    for item in &def.abilities {
        let before = errors.len();
        let id = item.id().clone();
        let expanded = match item {
            AbilityDef::Ability(a) => expand_ability(a.as_ref().clone(), &presets, &mut errors),
            AbilityDef::Preset { id, preset, args } => {
                if let Some(p) = presets.get(preset) {
                    let mut a = p.template.clone();
                    a.id = id.clone();
                    substitute(&mut a, id, p, args, &mut errors);
                    expand_ability(a, &presets, &mut errors)
                } else {
                    errors.push(CheckError::UnknownPreset(id.clone(), preset.clone()));
                    continue;
                }
            }
        };
        if errors.len() > before {
            broken.insert(id.clone());
        }
        if abilities.insert(id.clone(), expanded).is_some() {
            errors.push(CheckError::DuplicateAbility(id));
        }
    }

    for (role, r) in &def.roles {
        for a in &r.abilities {
            if !abilities.contains_key(a) {
                errors.push(CheckError::UnknownAbility(role.clone(), a.clone()));
            }
        }
    }
    for a in &def.game_abilities {
        if !abilities.contains_key(a) {
            errors.push(CheckError::UnknownAbility(crate::name!("game"), a.clone()));
        }
    }
    for o in &def.overrides {
        match abilities.get(&o.ability) {
            None => errors.push(CheckError::UnknownAbility(
                crate::name!("override"),
                o.ability.clone(),
            )),
            Some(target) => {
                if let Patch::Body(body) = &o.patch {
                    let mut patched = target.clone();
                    patched.body.clone_from(body);
                    check_ability(&patched, &abilities, def, &mut errors);
                }
            }
        }
    }
    for (a, suited) in &def.decls.policies {
        if !abilities.contains_key(a) {
            errors.push(CheckError::UnknownAbility(
                crate::name!("policies"),
                a.clone(),
            ));
        }
        if suited.is_empty() {
            errors.push(CheckError::NoPolicy(a.clone()));
        }
    }
    for name in def.decls.events.keys() {
        if events::is_core(name) {
            errors.push(CheckError::ReservedEvent(name.clone()));
        }
    }
    for a in abilities.values().filter(|a| !broken.contains(&a.id)) {
        check_ability(a, &abilities, def, &mut errors);
    }
    let scripts = check_scripts(&abilities, def, &mut errors);
    if !errors.is_empty() {
        return Err(errors);
    }
    let report = Report {
        may_cascade: trigger_cycles(&abilities),
        needs_facilitator: abilities
            .values()
            .filter(|a| a.options.requires_facilitator || facts(a).judges)
            .map(|a| a.id.clone())
            .collect(),
    };
    Ok((abilities, scripts, report))
}

/// Reads the scripts, each with the inputs that every ability using it gives.
fn check_scripts(
    abilities: &BTreeMap<Name, Ability>,
    def: &RulesDef,
    errors: &mut Vec<CheckError>,
) -> Scripts {
    /// The inputs each script is given: the ones that all its uses have.
    #[derive(Default)]
    struct Uses(BTreeMap<Name, Vec<Name>>);
    impl Visitor for Uses {
        fn expr(&mut self, e: &mut Expr) {
            if let Expr::Script { script, with, .. } = e {
                let given = || with.keys().cloned().collect();
                let inputs = self.0.entry(script.clone()).or_insert_with(given);
                inputs.retain(|name| with.contains_key(name));
            }
        }
    }
    let mut uses = Uses::default();
    let patched = def.overrides.iter().filter_map(|o| {
        let mut ability = abilities.get(&o.ability)?.clone();
        o.patch.apply(&mut ability);
        Some(ability)
    });
    for mut ability in abilities.values().cloned().chain(patched) {
        let mut own = Uses::default();
        walk::ability(&mut own, &mut ability);
        for (script, inputs) in own.0 {
            if !def.scripts.contains_key(&script) {
                errors.push(CheckError::UnknownScript(ability.id.clone(), script));
                continue;
            }
            let given = || inputs.clone();
            let all = uses.0.entry(script).or_insert_with(given);
            all.retain(|name| inputs.contains(name));
        }
    }
    let unused = def.scripts.keys().filter(|name| !uses.0.contains_key(name));
    let before = errors.len();
    errors.extend(unused.cloned().map(CheckError::UnusedScript));
    if errors.len() > before {
        return Scripts::default();
    }
    Scripts::new(def.scripts.clone(), &uses.0).unwrap_or_else(|found| {
        let found = found.into_iter();
        errors.extend(found.map(|(name, error)| CheckError::Script(name, error)));
        Scripts::default()
    })
}

/// Presets may use other presets, but never in a loop.
fn check_preset_graph(presets: &BTreeMap<Name, &Preset>, errors: &mut Vec<CheckError>) {
    #[derive(Default)]
    struct Uses(BTreeSet<Name>);
    impl Visitor for Uses {
        fn step(&mut self, s: &mut Step) {
            if let Step::Preset { preset, .. } = s {
                self.0.insert(preset.clone());
            }
        }
    }
    let mut graph = BTreeMap::new();
    for (name, p) in presets {
        let mut uses = Uses::default();
        walk::ability(&mut uses, &mut p.template.clone());
        graph.insert(name.clone(), uses.0.into_iter().collect::<Vec<_>>());
    }
    for cycle in cycles(&graph) {
        errors.push(CheckError::PresetCycle(cycle));
    }
}

/// Expands every preset used as steps inside an ability.
fn expand_ability(
    mut ability: Ability,
    presets: &BTreeMap<Name, &Preset>,
    errors: &mut Vec<CheckError>,
) -> Ability {
    struct Expand<'a> {
        id: Name,
        presets: &'a BTreeMap<Name, &'a Preset>,
        errors: Vec<CheckError>,
        changed: bool,
    }
    impl Visitor for Expand<'_> {
        fn steps(&mut self, list: &mut Vec<Step>) {
            let mut out = Vec::with_capacity(list.len());
            for s in list.drain(..) {
                if let Step::Preset { preset, args } = &s {
                    if let Some(p) = self.presets.get(preset) {
                        let mut inner = p.template.clone();
                        substitute(&mut inner, &self.id, p, args, &mut self.errors);
                        out.extend(inner.body);
                        self.changed = true;
                    } else {
                        self.errors
                            .push(CheckError::UnknownPreset(self.id.clone(), preset.clone()));
                    }
                } else {
                    out.push(s);
                }
            }
            *list = out;
        }
    }
    let mut v = Expand {
        id: ability.id.clone(),
        presets,
        errors: Vec::new(),
        changed: true,
    };
    // The preset graph has no loops, so each pass removes a level of nesting.
    for _ in 0..MAX_PRESET_DEPTH {
        if !v.changed {
            break;
        }
        v.changed = false;
        walk::ability(&mut v, &mut ability);
    }
    errors.extend(v.errors);
    ability
}

/// Replaces a preset's parameters with arguments or defaults.
fn substitute(
    target: &mut Ability,
    user: &Name,
    preset: &Preset,
    args: &BTreeMap<Name, Arg>,
    errors: &mut Vec<CheckError>,
) {
    let mut values = BTreeMap::new();
    for name in args.keys() {
        if !preset.params.contains_key(name) {
            errors.push(CheckError::UnexpectedArg(user.clone(), name.clone()));
        }
    }
    for (name, param) in &preset.params {
        match args.get(name).or(param.default.as_ref()) {
            Some(arg) if ParamKind::of(arg) == param.kind => {
                values.insert(name.clone(), arg.clone());
            }
            Some(_) => errors.push(CheckError::WrongArgKind(user.clone(), name.clone())),
            None => errors.push(CheckError::MissingArg(user.clone(), name.clone())),
        }
    }
    let mut v = Subst {
        values: &values,
        missing: BTreeSet::new(),
    };
    walk::ability(&mut v, target);
    for n in v.missing {
        if values.contains_key(&n) || !preset.params.contains_key(&n) {
            errors.push(CheckError::UnboundParam(user.clone(), n));
        }
    }
}

/// Replaces parameters with their arguments, noting any it can't.
struct Subst<'a> {
    values: &'a BTreeMap<Name, Arg>,
    missing: BTreeSet<Name>,
}
impl Visitor for Subst<'_> {
    fn expr(&mut self, e: &mut Expr) {
        if let Expr::Param(n) = e {
            match self.values.get(n) {
                Some(Arg::Expr(v)) => *e = v.clone(),
                _ => {
                    self.missing.insert(n.clone());
                }
            }
        }
    }
    fn set(&mut self, s: &mut Set) {
        if let Set::Param(n) = s {
            match self.values.get(n) {
                Some(Arg::Set(v)) => *s = v.clone(),
                _ => {
                    self.missing.insert(n.clone());
                }
            }
        }
    }
    fn cond(&mut self, c: &mut Cond) {
        if let Cond::Param(n) = c {
            match self.values.get(n) {
                Some(Arg::Cond(v)) => *c = v.clone(),
                _ => {
                    self.missing.insert(n.clone());
                }
            }
        }
    }
    fn steps(&mut self, list: &mut Vec<Step>) {
        let mut out = Vec::with_capacity(list.len());
        for s in list.drain(..) {
            if let Step::Param(n) = &s {
                match self.values.get(n) {
                    Some(Arg::Steps(v)) => out.extend(v.iter().cloned()),
                    _ => {
                        self.missing.insert(n.clone());
                    }
                }
            } else {
                out.push(s);
            }
        }
        *list = out;
    }
}

fn check_ability(
    a: &Ability,
    all: &BTreeMap<Name, Ability>,
    def: &RulesDef,
    errors: &mut Vec<CheckError>,
) {
    let facts = facts(a);
    let is_intercept = matches!(a.trigger, Trigger::Intercept { .. });
    if facts.rewrites && !is_intercept {
        errors.push(CheckError::RewriteOutsideIntercept(a.id.clone()));
    }
    if facts.judges && !matches!(a.trigger, Trigger::Act { .. } | Trigger::Phase { .. }) {
        errors.push(CheckError::JudgeOutsideTurn(a.id.clone()));
    }
    if matches!(a.trigger, Trigger::Static { .. }) && !a.body.is_empty() {
        errors.push(CheckError::StaticWithBody(a.id.clone()));
    }
    for p in &facts.params {
        errors.push(CheckError::UnboundParam(a.id.clone(), p.clone()));
    }
    for used in &facts.uses {
        match all.get(used) {
            None => errors.push(CheckError::UnknownAbility(a.id.clone(), used.clone())),
            Some(u) if !self::facts(u).uses.is_empty() => {
                errors.push(CheckError::NestedUse(used.clone(), a.id.clone()));
            }
            Some(_) => {}
        }
    }
    for granted in &facts.grants {
        if !all.contains_key(granted) {
            errors.push(CheckError::UnknownAbility(a.id.clone(), granted.clone()));
        }
    }
    for event in &facts.emits {
        if !def.decls.events.contains_key(event) {
            errors.push(CheckError::UndeclaredEvent(a.id.clone(), event.clone()));
        }
    }
    for read in facts.reads.difference(&facts.binds) {
        errors.push(CheckError::UnboundVariable(a.id.clone(), read.clone()));
    }
    if facts.empty_pick {
        errors.push(CheckError::EmptyPick(a.id.clone()));
    }
}

/// What a walk over one ability found.
#[derive(Default)]
struct Facts {
    rewrites: bool,
    judges: bool,
    empty_pick: bool,
    params: BTreeSet<Name>,
    uses: BTreeSet<Name>,
    grants: BTreeSet<Name>,
    emits: BTreeSet<Name>,
    reads: BTreeSet<Name>,
    binds: BTreeSet<Name>,
    raises: BTreeSet<Name>,
}

impl Visitor for Facts {
    fn expr(&mut self, e: &mut Expr) {
        match e {
            Expr::Get(n) => {
                self.reads.insert(n.clone());
            }
            Expr::Param(n) => {
                self.params.insert(n.clone());
            }
            _ => {}
        }
    }
    fn set(&mut self, s: &mut Set) {
        if let Set::Param(n) = s {
            self.params.insert(n.clone());
        }
    }
    fn cond(&mut self, c: &mut Cond) {
        match c {
            Cond::Param(n) => {
                self.params.insert(n.clone());
            }
            Cond::Qnt { var, .. } => {
                self.binds.insert(var.clone());
            }
            _ => {}
        }
    }
    fn step(&mut self, s: &mut Step) {
        let raised: &[Name] = match s {
            Step::Kill { .. } => &[events::KILL_ATTEMPT, events::DEATH],
            Step::Become { set, .. } => {
                if set.contains_key(&crate::name!("alive")) {
                    &[events::ROLE_CHANGED, events::REVIVED, events::DEATH]
                } else {
                    &[events::ROLE_CHANGED]
                }
            }
            Step::Swap { .. } => &[events::ROLE_CHANGED],
            Step::Mark { .. } => &[events::MARKED],
            Step::Grant { ability, .. } => {
                if let Expr::Name(n) = ability {
                    self.grants.insert(n.clone());
                }
                &[events::GRANTED]
            }
            Step::Move { .. } => &[events::CARD_MOVED, events::CARD_SHOWN],
            Step::Channel { .. } => &[events::CHANNEL_CHANGED],
            Step::Call { .. } => &[events::CALL],
            Step::Win { .. } => &[events::RESULT],
            Step::Emit { event, .. } => {
                self.emits.insert(event.clone());
                self.raises.insert(event.clone());
                &[]
            }
            Step::Use { ability, .. } => {
                self.uses.insert(ability.clone());
                &[]
            }
            Step::Cancel | Step::Rewrite { .. } => {
                self.rewrites = true;
                &[]
            }
            Step::Pick(p) => {
                self.pick(p);
                &[]
            }
            Step::Judge { .. } => {
                self.judges = true;
                &[]
            }
            Step::Each { var, .. } | Step::Let { var, .. } => {
                self.binds.insert(var.clone());
                &[]
            }
            Step::Param(n) => {
                self.params.insert(n.clone());
                &[]
            }
            _ => &[],
        };
        self.raises.extend(raised.iter().cloned());
    }
}

impl Facts {
    fn pick(&mut self, p: &Pick) {
        self.binds.insert(p.var.clone());
        if p.n == 0 {
            self.empty_pick = true;
        }
        if p.visit {
            self.raises.insert(events::VISIT);
        }
    }
}

fn facts(a: &Ability) -> Facts {
    let mut f = Facts::default();
    let mut copy = a.clone();
    walk::ability(&mut f, &mut copy);
    for p in &a.signature.targets {
        f.pick(p);
    }
    if !a.signature.targets.is_empty() {
        f.raises.insert(events::ACTION_DECLARED);
    }
    if !matches!(a.trigger, Trigger::Static { .. }) {
        f.raises.insert(ABILITY_RESOLVED);
    }
    f
}

/// Loops in the graph from each event type to the event types raised by abilities that listen
/// to it.
fn trigger_cycles(abilities: &BTreeMap<Name, Ability>) -> Vec<Vec<Name>> {
    let mut graph: BTreeMap<Name, BTreeSet<Name>> = BTreeMap::new();
    for a in abilities.values() {
        let (Trigger::Event { event: listens, .. } | Trigger::Intercept { event: listens, .. }) =
            &a.trigger
        else {
            continue;
        };
        let mut raised = facts(a).raises;
        for used in facts(a).uses {
            if let Some(u) = abilities.get(&used) {
                raised.extend(facts(u).raises);
            }
        }
        graph.entry(listens.clone()).or_default().extend(raised);
    }
    let graph = graph
        .into_iter()
        .map(|(k, v)| (k, v.into_iter().collect()))
        .collect();
    cycles(&graph)
}

/// Every elementary loop found by a depth-first search, each reported once, starting from its
/// smallest node.
fn cycles(graph: &BTreeMap<Name, Vec<Name>>) -> Vec<Vec<Name>> {
    fn dfs(
        graph: &BTreeMap<Name, Vec<Name>>,
        start: &Name,
        node: &Name,
        path: &mut Vec<Name>,
        found: &mut BTreeSet<Vec<Name>>,
    ) {
        for next in graph.get(node).into_iter().flatten() {
            if next == start {
                found.insert(path.clone());
            } else if next > start && !path.contains(next) {
                path.push(next.clone());
                dfs(graph, start, next, path, found);
                path.pop();
            }
        }
    }
    let mut found = BTreeSet::new();
    for start in graph.keys() {
        let mut path = vec![start.clone()];
        dfs(graph, start, start, &mut path, &mut found);
    }
    found.into_iter().collect()
}

/// Every part and construct an ability uses, by its name in the language reference. Builders
/// use this to show what a rule is made of; the tests use it to check presets cover the whole
/// language.
#[must_use]
#[expect(clippy::too_many_lines, reason = "one arm per part")]
pub fn parts(ability: &Ability) -> BTreeSet<&'static str> {
    #[derive(Default)]
    struct Census(BTreeSet<&'static str>);
    impl Census {
        fn lens(&mut self, lens: Lens) {
            if lens != Lens::Seen {
                self.0.insert("lens");
            }
        }
        fn until(&mut self, u: &Until) {
            if *u != Until::Game {
                self.0.insert("until");
            }
        }
    }
    impl Visitor for Census {
        fn expr(&mut self, e: &mut Expr) {
            let part = match e {
                Expr::Attr { lens, .. } => {
                    self.lens(*lens);
                    "attr"
                }
                Expr::Agg { .. } => "agg",
                Expr::Dist { .. } => "dist",
                Expr::Var { scope, .. } => {
                    if matches!(scope, Scope::Team(_)) {
                        self.0.insert("var-team");
                    }
                    "var"
                }
                Expr::Table { .. } => "table",
                Expr::Script { .. } => "script",
                Expr::Stmt { .. } => "stmt",
                Expr::View { .. } => "view",
                Expr::Op(op) => {
                    if matches!(op.as_ref(), Op::SwapIn(..)) {
                        self.0.insert("op-swap");
                    }
                    "op"
                }
                _ => return,
            };
            self.0.insert(part);
        }
        fn set(&mut self, s: &mut Set) {
            let part = match s {
                Set::Players(_) => "players",
                Set::Ring { .. } => "ring",
                Set::Roles { .. } => "roles",
                Set::Log { .. } => "log",
                Set::Zone { .. } => "zone",
                Set::Marks { .. } => "marks",
                _ => return,
            };
            self.0.insert(part);
        }
        fn cond(&mut self, c: &mut Cond) {
            let part = match c {
                Cond::Is { lens, .. } => {
                    self.lens(*lens);
                    "is"
                }
                Cond::Has { .. } => "has",
                Cond::Rel { .. } => "rel",
                Cond::In(..) => "in",
                Cond::Cmp(..) => "cmp",
                Cond::Qnt { .. } => "qnt",
                _ => return,
            };
            self.0.insert(part);
        }
        fn steps(&mut self, list: &mut Vec<Step>) {
            if list.len() > 1 {
                self.0.insert("seq");
            }
        }
        fn step(&mut self, s: &mut Step) {
            let part = match s {
                Step::Kill { hidden, .. } => {
                    if *hidden {
                        self.0.insert("hidden");
                    }
                    "kill"
                }
                Step::RevealDeaths { .. } => "reveal-deaths",
                Step::Become { on_enter, .. } => {
                    if *on_enter != super::ast::OnEnter::default() {
                        self.0.insert("on-enter");
                    }
                    "become"
                }
                Step::Swap { on_enter, .. } => {
                    if !on_enter.is_skip() {
                        self.0.insert("on-enter");
                    }
                    "swap"
                }
                Step::Mark { until, .. } => {
                    self.until(until);
                    "mark"
                }
                Step::Set { .. } => "set",
                Step::Grant {
                    context,
                    until,
                    on_enter,
                    ..
                } => {
                    self.until(until);
                    if *on_enter != super::ast::OnEnter::default() {
                        self.0.insert("on-enter");
                    }
                    if context.is_some() {
                        self.0.insert("context");
                    }
                    "grant"
                }
                Step::Use { .. } => "use",
                Step::Tell { .. } => "tell",
                Step::Reveal { until, lens, .. } => {
                    self.until(until);
                    self.lens(*lens);
                    "reveal"
                }
                Step::Present { until, to, .. } => {
                    self.until(until);
                    if *to == PresentTo::Itself {
                        self.0.insert("lens");
                    }
                    "present"
                }
                Step::Channel { until, .. } => {
                    self.until(until);
                    "channel"
                }
                Step::Move { .. } => "move",
                Step::Emit { .. } => "emit",
                Step::Call { .. } => "call",
                Step::Win { .. } => "win",
                Step::Cancel => "cancel",
                Step::Rewrite { .. } => "rewrite",
                Step::Judge { .. } => "judge",
                Step::If { .. } => "if",
                Step::Pick(p) => {
                    if p.memo.is_some() {
                        self.0.insert("memo");
                    }
                    if matches!(p.by, Chooser::Each(_)) {
                        self.0.insert("chooser-each");
                    }
                    if matches!(p.default, Default::Value(_)) {
                        self.0.insert("default-value");
                    }
                    "pick"
                }
                Step::Each { .. } => "each",
                Step::Let { .. } => "let",
                Step::After { when, .. } => {
                    if matches!(when, Later::Next { .. }) {
                        self.0.insert("after-next");
                    }
                    "after"
                }
                Step::Param(_) | Step::Preset { .. } => "preset",
            };
            self.0.insert(part);
        }
    }
    let mut c = Census::default();
    let mut copy = ability.clone();
    walk::ability(&mut c, &mut copy);
    c.0.insert(match ability.trigger {
        Trigger::Phase { .. } => "phase",
        Trigger::Event { .. } => "event",
        Trigger::Act { .. } => "act",
        Trigger::When { .. } => "when",
        Trigger::Intercept { .. } => "intercept",
        Trigger::Static { .. } => "static",
    });
    if ability.options.limit.is_some() {
        c.0.insert("limit");
    }
    if ability.options.order != super::ast::Order::default() {
        c.0.insert("order");
    }
    if ability.options.flags != super::ast::Flags::default() {
        c.0.insert("flags");
    }
    let sig = &ability.signature;
    if !sig.targets.is_empty() || sig != &super::ast::Signature::default() {
        c.0.insert("signature");
    }
    c.0
}
