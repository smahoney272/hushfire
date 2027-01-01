//! The compiler: a pack's files in, its canonical form and fingerprint out
//! ([game-model section 8](../../../../docs/design/game-model.md#8-pack-files)).
//!
//! 1. Sort the files and check their names and sizes.
//! 2. Read each data file in the safe YAML subset into the source types, filling in defaults.
//! 3. Resolve references between files and to dependencies, pinning each dependency to the newest
//!    installed version that matches.
//! 4. Expand the presets and check the abilities.
//! 5. Check the phase plan against the modules available.
//! 6. Check the base language names everything and describes every image.
//! 7. Write the canonical JSON and its fingerprint.
//!
//! It never stops at the first problem: every problem it can find is returned together.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::id::{ModuleId, Name, PhaseId};
use hushfire_engine::language::rules::AbilityDef;
use hushfire_engine::module::{EventDecl, Module};
use hushfire_engine::plan::{Exit, ModuleUse, Phase, PhasePlan, PlanError};
use serde::de::DeserializeOwned;

use crate::canonical::{self, CanonicalError, Fingerprint};
use crate::diagnostic::{Diagnostic, Diagnostics, Problem};
use crate::pack::{
    ArtName, CategoryId, CompiledPack, FORMAT, Language, PackId, PackRules, PinnedDependency,
    RoleId, SetupId, TeamId,
};
use crate::source::{
    ExitSource, ManifestSource, ModifierSource, PhaseSource, RoleSource, RulesSource, SetupSource,
};
use crate::yaml::{self, Location, Node, NodeKind};

mod cards;
mod modifiers;
mod roles;
mod setups;
mod sort;
mod words;

use sort::sort_file;

/// Size limits that keep packs quick to load on phones and cheap to host. Operators can change
/// them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The most files a pack may hold.
    pub max_files: usize,
    /// The largest a data or translation file may be, in bytes.
    pub max_text_bytes: usize,
    /// The largest an image may be, in bytes.
    pub max_art_bytes: usize,
    /// The largest a whole pack may be, in bytes.
    pub max_pack_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_files: 500,
            max_text_bytes: 256 * 1024,
            max_art_bytes: 512 * 1024,
            max_pack_bytes: 8 * 1024 * 1024,
        }
    }
}

/// What a pack can build on: the modules the server offers and the packs installed.
#[derive(Debug, Clone, Copy)]
pub struct Catalogue<'a> {
    /// The available modules.
    pub modules: &'a [&'a dyn Module],
    /// The installed packs, any version.
    pub packs: &'a [Compiled],
}

/// A compiled pack, its canonical JSON and its fingerprint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compiled {
    /// The pack.
    pub pack: CompiledPack,
    /// Its canonical JSON.
    pub json: String,
    /// The fingerprint of that JSON.
    pub fingerprint: Fingerprint,
}

impl Compiled {
    /// Writes a pack's canonical form and fingerprint.
    ///
    /// # Errors
    ///
    /// Returns a [`CanonicalError`] if the pack can't be written canonically.
    pub fn new(pack: CompiledPack) -> Result<Self, CanonicalError> {
        let json = canonical::to_string(&pack)?;
        let fingerprint = Fingerprint::of(&json);
        Ok(Self {
            pack,
            json,
            fingerprint,
        })
    }

    /// Reads a stored pack back from its canonical JSON.
    ///
    /// # Errors
    ///
    /// Returns a [`CanonicalError`] if the JSON isn't a pack in canonical form.
    pub fn from_json(json: &str) -> Result<Self, CanonicalError> {
        let pack = canonical::from_str(json)?;
        Ok(Self {
            pack,
            json: json.to_owned(),
            fingerprint: Fingerprint::of(json),
        })
    }
}

/// How much of the text a translation covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Completeness {
    /// Messages the base language has that this language also has.
    pub translated: usize,
    /// Messages the base language has.
    pub total: usize,
}

/// A successful compile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// The compiled pack.
    pub compiled: Compiled,
    /// Things that are probably mistakes but don't stop the pack compiling.
    pub warnings: Diagnostics,
    /// How complete each language is.
    pub languages: BTreeMap<Language, Completeness>,
}

/// Compiles a pack from its files, given by path relative to the pack's folder.
///
/// # Errors
///
/// Returns every [`Diagnostic`] found, warnings included, if there's at least one error.
pub fn compile(
    files: &BTreeMap<String, Vec<u8>>,
    catalogue: &Catalogue<'_>,
    limits: &Limits,
) -> Result<Output, Diagnostics> {
    let mut out = Diagnostics::default();
    let sorted = sort_files(files, limits, &mut out);
    let result = Compiler {
        files: &sorted,
        catalogue,
        out: &mut out,
    }
    .run();
    let out = out.sorted();
    match result {
        Some(pack) if !out.has_errors() => match Compiled::new(pack.pack) {
            Ok(compiled) => Ok(Output {
                compiled,
                warnings: out,
                languages: pack.languages,
            }),
            Err(error) => {
                let mut out = out;
                out.push(Diagnostic::error(
                    "",
                    None,
                    Problem::Canonical(error.to_string()),
                ));
                Err(out)
            }
        },
        _ => Err(out),
    }
}

/// A data file: its path, its text and the name it gives what it defines.
struct DataFile<'a, Id> {
    path: &'a str,
    text: &'a str,
    id: Id,
}

#[derive(Default)]
struct Sorted<'a> {
    manifest: Option<(&'a str, &'a str)>,
    roles: Vec<DataFile<'a, RoleId>>,
    setups: Vec<DataFile<'a, SetupId>>,
    rules: Vec<DataFile<'a, Name>>,
    modifiers: Vec<DataFile<'a, Name>>,
    scripts: Vec<DataFile<'a, Name>>,
    translations: Vec<DataFile<'a, Language>>,
    art: BTreeMap<ArtName, (&'a str, &'a [u8])>,
}

fn sort_files<'a>(
    files: &'a BTreeMap<String, Vec<u8>>,
    limits: &Limits,
    out: &mut Diagnostics,
) -> Sorted<'a> {
    check_totals(files, limits, out);
    let mut sorted = Sorted::default();
    for (path, bytes) in files {
        if let Err(problem) = sort_file(path, bytes, limits, &mut sorted) {
            out.push(Diagnostic::error(path, None, problem));
        }
    }
    check_duplicates(&sorted, out);
    sorted
}

fn check_totals(files: &BTreeMap<String, Vec<u8>>, limits: &Limits, out: &mut Diagnostics) {
    if files.len() > limits.max_files {
        out.push(Diagnostic::error(
            "",
            None,
            Problem::TooManyFiles {
                count: files.len(),
                limit: limits.max_files,
            },
        ));
    }
    let total: usize = files.values().map(Vec::len).fold(0, usize::saturating_add);
    if total > limits.max_pack_bytes {
        out.push(Diagnostic::error(
            "",
            None,
            Problem::PackTooLarge {
                size: total,
                limit: limits.max_pack_bytes,
            },
        ));
    }
}

fn check_duplicates(sorted: &Sorted<'_>, out: &mut Diagnostics) {
    let roles = sorted.roles.iter().map(|f| ("role", f.id.to_string()));
    let setups = sorted.setups.iter().map(|f| ("setup", f.id.to_string()));
    let modifiers = sorted.modifiers.iter();
    let modifiers = modifiers.map(|f| ("modifier", f.id.to_string()));
    let mut seen = BTreeSet::new();
    for (kind, id) in roles.chain(setups).chain(modifiers) {
        if !seen.insert((kind, id.clone())) {
            out.push(Diagnostic::error(
                "",
                None,
                Problem::DuplicateDefinition { kind, id },
            ));
        }
    }
}

/// Notes kept beside a pack, such as `README.md`, `SOURCE.md` and `LICENSE`. They aren't
/// compiled.
fn is_note(file: &str) -> bool {
    std::path::Path::new(file)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
        || file.starts_with("LICENSE")
        || file.starts_with("COPYING")
}

fn data_stem(file: &str) -> Option<&str> {
    [".yaml", ".yml", ".json"]
        .iter()
        .find_map(|ext| file.strip_suffix(ext))
}

struct Compiler<'a, 'b> {
    files: &'a Sorted<'a>,
    catalogue: &'a Catalogue<'a>,
    out: &'b mut Diagnostics,
}

struct Built {
    pack: CompiledPack,
    languages: BTreeMap<Language, Completeness>,
}

/// A data file read into its source type, with its tree for finding places in it.
struct Read<'a, T> {
    path: &'a str,
    node: Node,
    value: T,
}

/// An ability as a file writes it, with where its identifier is.
struct Written {
    def: AbilityDef,
    path: String,
    location: Option<Location>,
}

impl Written {
    /// The abilities of one list in a file. `node` is that list.
    fn list<'a>(
        path: &'a str,
        node: Option<&'a Node>,
        abilities: Vec<AbilityDef>,
    ) -> impl Iterator<Item = Self> + 'a {
        let place = move |index| {
            let item = node?.item(index)?;
            let written = item.get("ability").or_else(|| item.get("preset"))?;
            Some(written.get("id")?.location)
        };
        abilities.into_iter().enumerate().map(move |(i, def)| Self {
            def,
            path: path.to_owned(),
            location: place(i),
        })
    }
}

/// Adds one file's declarations of a kind to the rest, noting any name already taken.
fn merge<V>(
    kind: &'static str,
    into: &mut BTreeMap<Name, V>,
    from: BTreeMap<Name, V>,
    twice: &mut Vec<(&'static str, Name)>,
) {
    for (name, value) in from {
        match into.entry(name) {
            Entry::Occupied(taken) => twice.push((kind, taken.key().clone())),
            Entry::Vacant(free) => {
                free.insert(value);
            }
        }
    }
}

/// The teams and categories a role may name.
struct Known<'a> {
    teams: &'a BTreeSet<&'a TeamId>,
    categories: &'a BTreeSet<&'a CategoryId>,
}

/// What dependencies provide.
#[derive(Default)]
struct Provided {
    teams: BTreeSet<TeamId>,
    categories: BTreeSet<CategoryId>,
    roles: BTreeMap<RoleId, PackId>,
}

impl Compiler<'_, '_> {
    fn run(mut self) -> Option<Built> {
        let Some((path, text)) = self.files.manifest else {
            self.out
                .push(Diagnostic::error("", None, Problem::MissingManifest));
            // Read the rest anyway, so their problems are reported too.
            self.read_all::<RoleSource, _>(&self.files.roles);
            self.read_all::<SetupSource, _>(&self.files.setups);
            self.read_all::<RulesSource, _>(&self.files.rules);
            self.read_all::<ModifierSource, _>(&self.files.modifiers);
            return None;
        };
        let manifest = self.read::<ManifestSource>(path, text);
        let roles = self.read_all::<RoleSource, _>(&self.files.roles);
        let setups = self.read_all::<SetupSource, _>(&self.files.setups);
        let shared = self.read_all::<RulesSource, _>(&self.files.rules);
        let modifiers = self.read_all::<ModifierSource, _>(&self.files.modifiers);
        let manifest = manifest?;

        let (dependencies, provided) = self.resolve_dependencies(&manifest);
        let teams = self.teams(&manifest);
        let known_teams: BTreeSet<&TeamId> = teams.iter().chain(&provided.teams).collect();
        let known_roles: BTreeSet<&RoleId> = self
            .files
            .roles
            .iter()
            .map(|f| &f.id)
            .chain(provided.roles.keys())
            .collect();

        let categories = self.categories(&manifest);
        let known_categories: BTreeSet<&CategoryId> =
            categories.iter().chain(&provided.categories).collect();
        let (roles, abilities) = self.roles(
            roles,
            &Known {
                teams: &known_teams,
                categories: &known_categories,
            },
            &provided,
        );
        let pack_rules = self.rules(&roles, abilities, shared);
        let declared = self.declared(&pack_rules);
        let (plan, mut modules) = self.plan(&manifest, &declared);
        let context = SetupContext {
            roles: &known_roles,
            rules: &pack_rules,
            plan: plan.as_ref(),
            declared: &declared,
            manifest: &manifest.value,
        };
        let setups = self.setups(setups, &context, &mut modules);
        let modifiers = self.modifiers(&modifiers, &setups, plan.as_ref());
        let without_narrator = setups::phase_settings(manifest.value.without_narrator.clone());
        if let Some(plan) = &plan {
            self.without_narrator(plan, &without_narrator, (path, &manifest.node));
            self.timers(plan, &manifest.value.timers, (path, &manifest.node));
        }
        let (text, languages) = self.text(
            &manifest,
            (&teams, &categories),
            &roles,
            (&setups, &modifiers),
        );

        self.cards(&roles, &pack_rules.abilities, &text);
        self.unused(&teams, &categories, &roles, (path, &manifest.node));

        let ManifestSource {
            id,
            version,
            licence,
            provenance,
            rating,
            content_tags,
            base_language,
            narrator,
            timers,
            ..
        } = manifest.value;
        Some(Built {
            pack: CompiledPack {
                format: FORMAT,
                id,
                version,
                licence,
                provenance,
                rating,
                content_tags: content_tags.into_iter().collect(),
                base_language,
                dependencies,
                teams,
                categories,
                art: self.art(&roles),
                roles,
                rules: pack_rules,
                setups,
                modifiers,
                plan: plan?,
                narrator,
                without_narrator,
                timers,
                modules,
                text,
            },
            languages,
        })
    }

    /// Warns of teams and categories that no role is in.
    fn unused(
        &mut self,
        teams: &[TeamId],
        categories: &[CategoryId],
        roles: &BTreeMap<RoleId, crate::pack::Role>,
        (path, manifest): (&str, &Node),
    ) {
        for team in teams {
            if !roles.values().any(|r| &r.team == team) {
                self.out.push(Diagnostic::warning(
                    path,
                    manifest.get("teams").map(|n| n.location),
                    Problem::UnusedTeam(team.clone()),
                ));
            }
        }
        for category in categories {
            if !roles.values().any(|r| &r.category == category) {
                self.out.push(Diagnostic::warning(
                    path,
                    manifest.get("categories").map(|n| n.location),
                    Problem::UnusedCategory(category.clone()),
                ));
            }
        }
    }

    fn read<'f, T: DeserializeOwned>(&mut self, path: &'f str, text: &str) -> Option<Read<'f, T>> {
        let parsed = yaml::parse(text).and_then(|node| {
            let value = node.read::<T>()?;
            Ok((node, value))
        });
        match parsed {
            Ok((node, value)) => Some(Read { path, node, value }),
            Err(e) => {
                self.out.push(Diagnostic::error(
                    path,
                    e.location,
                    Problem::Yaml(e.problem),
                ));
                None
            }
        }
    }

    fn read_all<'f, T: DeserializeOwned, Id: Clone>(
        &mut self,
        files: &'f [DataFile<'f, Id>],
    ) -> Vec<(Id, Read<'f, T>)> {
        files
            .iter()
            .filter_map(|f| self.read::<T>(f.path, f.text).map(|r| (f.id.clone(), r)))
            .collect()
    }

    fn manifest_path(&self) -> &str {
        self.files.manifest.map_or("", |(p, _)| p)
    }

    fn teams(&mut self, manifest: &Read<'_, ManifestSource>) -> Vec<TeamId> {
        let mut teams: Vec<TeamId> = Vec::new();
        for (i, team) in manifest.value.teams.iter().enumerate() {
            if teams.contains(team) {
                let at = manifest
                    .node
                    .get("teams")
                    .and_then(|n| n.item(i))
                    .map(|n| n.location);
                self.out.push(Diagnostic::error(
                    self.manifest_path(),
                    at,
                    Problem::DuplicateTeam(team.clone()),
                ));
            } else {
                teams.push(team.clone());
            }
        }
        let tags = &manifest.value.content_tags;
        if tags.iter().collect::<BTreeSet<_>>().len() != tags.len() {
            self.out.push(Diagnostic::error(
                self.manifest_path(),
                manifest.node.get("content-tags").map(|n| n.location),
                Problem::DuplicateContentTag,
            ));
        }
        teams
    }

    fn categories(&mut self, manifest: &Read<'_, ManifestSource>) -> Vec<CategoryId> {
        let mut categories: Vec<CategoryId> = Vec::new();
        for (i, category) in manifest.value.categories.iter().enumerate() {
            if categories.contains(category) {
                let at = manifest
                    .node
                    .get("categories")
                    .and_then(|n| n.item(i))
                    .map(|n| n.location);
                self.out.push(Diagnostic::error(
                    self.manifest_path(),
                    at,
                    Problem::DuplicateCategory(category.clone()),
                ));
            } else {
                categories.push(category.clone());
            }
        }
        categories
    }

    fn resolve_dependencies(
        &mut self,
        manifest: &Read<'_, ManifestSource>,
    ) -> (BTreeMap<PackId, PinnedDependency>, Provided) {
        let mut pinned = BTreeMap::new();
        let mut provided = Provided::default();
        for (id, requires) in &manifest.value.dependencies {
            let at = manifest
                .node
                .get("dependencies")
                .and_then(|n| n.get(id.as_str()))
                .map(|n| n.location);
            let error = |problem| Diagnostic::error(self.manifest_path(), at, problem);
            if id == &manifest.value.id {
                self.out.push(error(Problem::SelfDependency));
                continue;
            }
            let installed: Vec<&Compiled> = self
                .catalogue
                .packs
                .iter()
                .filter(|c| &c.pack.id == id)
                .collect();
            if installed.is_empty() {
                self.out.push(error(Problem::MissingDependency(id.clone())));
                continue;
            }
            let Some(best) = installed
                .iter()
                .filter(|c| requires.matches(&c.pack.version))
                .max_by(|a, b| a.pack.version.cmp(&b.pack.version))
            else {
                let mut available: Vec<_> =
                    installed.iter().map(|c| c.pack.version.clone()).collect();
                available.sort();
                self.out.push(error(Problem::NoMatchingVersion {
                    pack: id.clone(),
                    requires: requires.to_string(),
                    available,
                }));
                continue;
            };
            provided.teams.extend(best.pack.teams.iter().cloned());
            provided
                .categories
                .extend(best.pack.categories.iter().cloned());
            for role in best.pack.roles.keys() {
                provided.roles.insert(role.clone(), id.clone());
            }
            pinned.insert(
                id.clone(),
                PinnedDependency {
                    requires: requires.clone(),
                    version: best.pack.version.clone(),
                    fingerprint: best.fingerprint.clone(),
                },
            );
        }
        (pinned, provided)
    }
}

/// Phases as written, as the engine runs them.
fn phases(written: Vec<PhaseSource>) -> Vec<Phase> {
    written
        .into_iter()
        .map(|p| Phase {
            id: p.id,
            modules: p
                .modules
                .into_iter()
                .map(|m| ModuleUse {
                    module: m.module,
                    settings: m.settings.0,
                })
                .collect(),
            exits: exits(p.exits),
        })
        .collect()
}

/// Exits as written, as the engine runs them.
fn exits(written: Vec<ExitSource>) -> Vec<Exit> {
    written
        .into_iter()
        .map(|e| Exit {
            when: e.when,
            to: e.then,
        })
        .collect()
}

/// What a setup is checked against.
struct SetupContext<'a> {
    /// The roles the pack and its dependencies define.
    roles: &'a BTreeSet<&'a RoleId>,
    /// The pack's rules: a setup names abilities the game holds, and any for what it decides.
    rules: &'a PackRules,
    /// The pack's plan, if it's sound.
    plan: Option<&'a PhasePlan>,
    /// The events exits can wait on.
    declared: &'a BTreeMap<ModuleId, Vec<EventDecl>>,
    /// The pack's file, for what a setup takes from it unless it says otherwise.
    manifest: &'a ManifestSource,
}

/// Where in the plan a problem is: the phase or reference it names.
fn locate_plan_error(plan: &Node, error: &PlanError) -> Option<Location> {
    let phases = plan.get("phases");
    let phase = |id: &PhaseId| {
        phases.and_then(|list| match &list.kind {
            NodeKind::List(items) => items
                .iter()
                .rev()
                .find(|p| p.get("id").and_then(Node::scalar) == Some(id.as_str())),
            _ => None,
        })
    };
    match error {
        PlanError::DuplicatePhase(id)
        | PlanError::NoExit(id)
        | PlanError::ResumeOutsideInterruption(id)
        | PlanError::CannotEnd(id)
        | PlanError::Unreachable(id) => phase(id).map(|p| p.location),
        PlanError::UnknownPhase(id) => {
            if plan.get("start").and_then(Node::scalar) == Some(id.as_str()) {
                return plan.get("start").map(|n| n.location);
            }
            phases.and_then(|n| find_scalar(n, id.as_str()))
        }
        PlanError::UnknownModule { phase: p, module }
        | PlanError::BadSettings {
            phase: p, module, ..
        } => phase(p).and_then(|n| find_scalar(n.get("modules")?, module.as_str())),
        PlanError::UndeclaredEvent { phase: p, name, .. } => {
            phase(p).and_then(|n| find_scalar(n.get("exits")?, name.as_str()))
        }
    }
}

/// The first value under `node` whose text is `text`.
fn find_scalar(node: &Node, text: &str) -> Option<Location> {
    match &node.kind {
        NodeKind::Scalar { text: t, .. } => (t == text).then_some(node.location),
        NodeKind::List(items) => items.iter().find_map(|n| find_scalar(n, text)),
        NodeKind::Map(entries) => entries.iter().find_map(|(_, v)| find_scalar(v, text)),
    }
}
