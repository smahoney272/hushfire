//! What the compiler tells authors: every problem it finds, where it is, and what to do.
//!
//! The compiler doesn't stop at the first problem. It reports all it can find at once, sorted by
//! file and place, so an author can fix them in one go.

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};

use hushfire_engine::id::{ModuleId, Name, PhaseId};
use hushfire_engine::language::check::CheckError;
use hushfire_engine::language::script::ScriptProblem;
use hushfire_engine::plan::PlanError;
use hushfire_engine::suggest::closest;
use semver::Version;
use thiserror::Error;

use crate::pack::{ArtName, CategoryId, FieldError, Language, PackId, RoleId, SetupId, TeamId};
use crate::yaml::{Location, YamlProblem};

/// How serious a diagnostic is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// The pack can't be compiled until it's fixed.
    Error,
    /// The pack compiles, but something is probably a mistake.
    Warning,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Error => "error",
            Self::Warning => "warning",
        })
    }
}

/// A suggested fix for a misspelt name: `; did you mean `village`?`, or nothing.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Suggestion(pub Option<String>);

impl fmt::Display for Suggestion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Some(name) => write!(f, "; did you mean `{name}`?"),
            None => Ok(()),
        }
    }
}

/// What's wrong.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Error)]
pub enum Problem {
    /// A YAML file couldn't be read.
    #[error(transparent)]
    Yaml(YamlProblem),
    /// A text file isn't UTF-8.
    #[error("this file isn't UTF-8 text")]
    NotUtf8,
    /// A file is larger than allowed.
    #[error("this file is {size} bytes; the most allowed is {limit}")]
    FileTooLarge {
        /// Its size.
        size: usize,
        /// The limit.
        limit: usize,
    },
    /// The pack is larger than allowed.
    #[error("the pack is {size} bytes; the most allowed is {limit}")]
    PackTooLarge {
        /// Its size.
        size: usize,
        /// The limit.
        limit: usize,
    },
    /// The pack has more files than allowed.
    #[error("the pack has {count} files; the most allowed is {limit}")]
    TooManyFiles {
        /// How many it has.
        count: usize,
        /// The limit.
        limit: usize,
    },
    /// A path that isn't allowed in a pack.
    #[error("this path isn't allowed: paths are relative, use `/`, and never contain `..`")]
    BadPath,
    /// A file in a place packs don't use.
    #[error(
        "packs don't use this file; they hold pack.yaml, roles/, setups/, rules/, scripts/, \
         i18n/, art/ and Markdown notes"
    )]
    UnexpectedFile,
    /// A folder the format reserves but this compiler can't read yet.
    #[error("{0}/ isn't supported by this version of the compiler yet")]
    NotSupportedYet(&'static str),
    /// A script whose file isn't named as one.
    #[error("script files are named by what they work out, such as `highest-bid.rhai`")]
    BadScriptName,
    /// A file whose name isn't a valid identifier.
    #[error("the file name must be a name such as `night-watch` followed by .yaml, .yml or .json")]
    BadFileName,
    /// A translation file not named by a language tag.
    #[error("translation files are named by language, such as `en.ftl` or `pt-BR.ftl`")]
    BadTranslationName,
    /// A value that failed its own check.
    #[error(transparent)]
    Field(FieldError),
    /// The pack has no `pack.yaml`.
    #[error("the pack has no pack.yaml")]
    MissingManifest,
    /// The same thing is defined twice.
    #[error("{kind} `{id}` is defined more than once")]
    DuplicateDefinition {
        /// What it is, such as a role or preset.
        kind: &'static str,
        /// Its identifier.
        id: String,
    },
    /// A team is listed twice.
    #[error("team `{0}` is listed more than once")]
    DuplicateTeam(TeamId),
    /// A team that isn't defined.
    #[error("team `{team}` isn't defined in pack.yaml or a dependency{suggestion}")]
    UnknownTeam {
        /// The team.
        team: TeamId,
        /// A likely fix.
        suggestion: Suggestion,
    },
    /// A category is listed twice.
    #[error("category `{0}` is listed more than once")]
    DuplicateCategory(CategoryId),
    /// A category that isn't defined.
    #[error("category `{category}` isn't defined in pack.yaml or a dependency{suggestion}")]
    UnknownCategory {
        /// The category.
        category: CategoryId,
        /// A likely fix.
        suggestion: Suggestion,
    },
    /// One of a role's count changes doesn't add up to zero.
    #[error(
        "this count change adds up to {0}, but each must add up to 0 so the player count still \
         fits"
    )]
    UnbalancedAdjustment(i32),
    /// A role that isn't defined.
    #[error("role `{role}` isn't defined in roles/ or a dependency{suggestion}")]
    UnknownRole {
        /// The role.
        role: RoleId,
        /// A likely fix.
        suggestion: Suggestion,
    },
    /// An image that isn't in `art/`.
    #[error("`{art}` isn't in art/{suggestion}")]
    UnknownArt {
        /// The image.
        art: ArtName,
        /// A likely fix.
        suggestion: Suggestion,
    },
    /// A setup's player range is empty or starts at zero.
    #[error("a setup needs at least 1 player and `min` no greater than `max` ({min} to {max})")]
    BadPlayerRange {
        /// The fewest players.
        min: u16,
        /// The most players.
        max: u16,
    },
    /// A setup has no roles.
    #[error("setup `{0}` draws from no roles")]
    SetupWithoutRoles(SetupId),
    /// A role is listed twice in a setup.
    #[error("role `{0}` is listed more than once")]
    DuplicateSetupRole(RoleId),
    /// A setup's drop-in role is also one it deals at the start.
    #[error("`{0}` is dealt at the start, so it can't also be a drop-in role")]
    DropInDealt(RoleId),
    /// A setup adds a phase the pack's plan already has.
    #[error("phase `{0}` is already in the pack's plan")]
    SetupPhaseClash(PhaseId),
    /// A setup adds exits to a phase the pack's plan doesn't have.
    #[error("there's no phase `{0}` in the pack's plan to add exits to")]
    SetupExitsUnknownPhase(PhaseId),
    /// A setup replaces the exits of a phase the pack's plan doesn't have.
    #[error("there's no phase `{0}` in the pack's plan to replace the exits of")]
    SetupReplaceExitsUnknownPhase(PhaseId),
    /// A setup both adds exits to a phase and replaces them.
    #[error("`{0}` has exits added and replaced: put them all under `replace-exits`")]
    SetupExitsAddedAndReplaced(PhaseId),
    /// A setup sets module settings on a phase the pack's plan doesn't have.
    #[error("there's no phase `{0}` in the pack's plan to set module settings on")]
    SetupSettingsUnknownPhase(PhaseId),
    /// A setup sets settings for a module that the pack's phase doesn't run.
    #[error("`{0}` doesn't run the module `{1}`, so a setup can't set its settings there")]
    SetupSettingsUnknownModule(PhaseId, ModuleId),
    /// Settings for games without a Narrator name a phase the plan doesn't have.
    #[error("`without-narrator` sets settings in the phase `{0}`, which the plan doesn't have")]
    WithoutNarratorUnknownPhase(PhaseId),
    /// Settings for games without a Narrator name a module the phase doesn't run.
    #[error("`without-narrator` sets settings for `{1}`, which `{0}` doesn't run")]
    WithoutNarratorUnknownModule(PhaseId, ModuleId),
    /// A modifier changes no setting.
    #[error("the modifier `{0}` changes nothing")]
    ModifierDoesNothing(Name),
    /// A modifier is for a setup the pack doesn't have.
    #[error("there's no setup `{0}` for this modifier to be for")]
    ModifierUnknownSetup(SetupId),
    /// A modifier excludes one the pack doesn't have.
    #[error("there's no modifier `{0}` to exclude")]
    UnknownModifier(Name),
    /// A modifier sets settings in a phase that a setup it's for doesn't have.
    #[error("this modifier changes the phase `{0}`, which a setup it's for doesn't have")]
    ModifierUnknownPhase(PhaseId),
    /// A modifier sets settings for a module that the phase doesn't run.
    #[error("this modifier changes `{1}`, which `{0}` doesn't run")]
    ModifierUnknownModule(PhaseId, ModuleId),
    /// Two modifiers change the same setting, and could be played together.
    #[error("this modifier changes a setting `{0}` changes too, so one has to exclude the other")]
    ModifiersOverlap(Name),
    /// A phase's timer can change, and isn't right.
    #[error("the timer for `{phase}` can't change: {problem}")]
    Timer {
        /// The phase.
        phase: PhaseId,
        /// What's wrong.
        problem: TimerProblem,
    },
    /// A setup chooses an information policy for an ability the pack doesn't have.
    #[error("`information` names the ability `{0}`, which the pack doesn't have")]
    InformationUnknownAbility(Name),
    /// A setup chooses an information policy that doesn't suit the ability.
    #[error("the information policy `{policy}` doesn't suit `{ability}`")]
    InformationUnsuited {
        /// The ability.
        ability: Name,
        /// The policy.
        policy: Name,
    },
    /// A setup allows games without a Narrator, and one couldn't be played.
    #[error("setup `{setup}` can't be played without a Narrator: {problem}")]
    NeedsNarrator {
        /// The setup.
        setup: SetupId,
        /// What stops it.
        problem: String,
    },
    /// A setup lists a rule that isn't one of the game's abilities.
    #[error("rule `{0}` isn't one of the game's abilities")]
    UnknownRule(Name),
    /// A setup turns a channel on or off that it can't.
    #[error(
        "setup `{setup}` can't turn channel `{channel}` on or off: it isn't one of the game's, or it's players' own lines to the Narrator"
    )]
    FixedChannel {
        /// The setup.
        setup: SetupId,
        /// The channel.
        channel: Name,
    },
    /// A content tag is listed twice.
    #[error("content tags are listed more than once")]
    DuplicateContentTag,
    /// The phase plan doesn't work.
    #[error(transparent)]
    Plan(PlanError),
    /// An ability doesn't work.
    #[error(transparent)]
    Ability(CheckError),
    /// A script has something wrong with it.
    #[error("{0}")]
    Script(ScriptProblem),
    /// An ability the pack's modules can't run as written.
    #[error("ability {ability} can't be played: {problem}")]
    AbilityNotPlayable {
        /// The ability.
        ability: Name,
        /// What's wrong.
        problem: String,
    },
    /// A channel's declaration doesn't fit the pack.
    #[error("channel {channel} is wrong: {problem}")]
    Channel {
        /// The channel.
        channel: Name,
        /// What's wrong.
        problem: String,
    },
    /// A setup's settings aren't what the setup module needs.
    #[error("the setup's settings are wrong: {0}")]
    SetupSettings(String),
    /// The pack depends on itself.
    #[error("a pack can't depend on itself")]
    SelfDependency,
    /// A dependency that isn't installed.
    #[error("pack `{0}` isn't installed")]
    MissingDependency(PackId),
    /// No installed version of a dependency matches.
    #[error(
        "no installed version of `{pack}` matches `{requires}` (installed: {})",
        list(available)
    )]
    NoMatchingVersion {
        /// The pack.
        pack: PackId,
        /// What's required.
        requires: String,
        /// What's installed.
        available: Vec<Version>,
    },
    /// A role with the same name as one in a dependency.
    #[error(
        "role `{role}` is already defined by `{pack}`; a pack can't silently change another \
         pack's roles, so choose another name"
    )]
    RoleClash {
        /// The role.
        role: RoleId,
        /// The dependency defining it.
        pack: PackId,
    },
    /// The base language has no translation file.
    #[error("the base language `{0}` needs a translation file, i18n/{0}.ftl")]
    MissingBaseLanguage(Language),
    /// A translation file that isn't valid Fluent.
    #[error("this isn't valid Fluent: {0}")]
    Fluent(String),
    /// A message defined twice in one translation file.
    #[error("message `{0}` is defined more than once")]
    DuplicateMessage(String),
    /// The base language lacks a message the pack needs.
    #[error("the base language has no message `{id}`, {why}")]
    MissingMessage {
        /// The message.
        id: String,
        /// What needs it.
        why: String,
    },
    /// A translation has a message the base language doesn't.
    #[error("message `{0}` isn't in the base language, so it's never used")]
    ExtraMessage(String),
    /// A role's card says its information might be false when its abilities never tell it that way.
    #[error(
        "role `{role}`'s card says \"{said}\", but nothing it learns might be: its exact rules say \
         \"must\""
    )]
    CardSaysMight {
        /// The role.
        role: RoleId,
        /// The words on the card.
        said: String,
    },
    /// A role's card leaves out a number its player needs.
    #[error("role `{role}`'s card doesn't mention the number {number}, which its ability uses")]
    CardLacksNumber {
        /// The role.
        role: RoleId,
        /// The number.
        number: u32,
    },
    /// The compiled pack couldn't be written canonically. A bug in the compiler.
    #[error("the compiled pack couldn't be written: {0}")]
    Canonical(String),
    /// A team no role plays for.
    #[error("no role plays for team `{0}`")]
    UnusedTeam(TeamId),
    /// A declared category no role is in.
    #[error("no role is in category `{0}`")]
    UnusedCategory(CategoryId),
    /// An image nothing uses.
    #[error("nothing uses `{0}`")]
    UnusedArt(ArtName),
}

fn list(versions: &[Version]) -> String {
    if versions.is_empty() {
        return "none".to_owned();
    }
    versions
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// One problem, where it is, and how serious it is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Diagnostic {
    /// The file, relative to the pack's folder. Empty for the pack as a whole.
    pub file: String,
    /// Where in the file, when known.
    pub location: Option<Location>,
    /// How serious it is.
    pub severity: Severity,
    /// What's wrong.
    pub problem: Problem,
}

impl Diagnostic {
    /// An error.
    #[must_use]
    pub fn error(file: &str, location: Option<Location>, problem: Problem) -> Self {
        Self {
            file: file.to_owned(),
            location,
            severity: Severity::Error,
            problem,
        }
    }

    /// A warning.
    #[must_use]
    pub fn warning(file: &str, location: Option<Location>, problem: Problem) -> Self {
        Self {
            severity: Severity::Warning,
            ..Self::error(file, location, problem)
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let place = match (self.file.as_str(), self.location) {
            ("", _) => "pack".to_owned(),
            (file, Some(at)) => format!("{file}:{at}"),
            (file, None) => file.to_owned(),
        };
        write!(f, "{place}: {}: {}", self.severity, self.problem)
    }
}

/// Every diagnostic from one compile, sorted by file and place.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Diagnostics(pub Vec<Diagnostic>);

impl Diagnostics {
    pub(crate) fn push(&mut self, diagnostic: Diagnostic) {
        self.0.push(diagnostic);
    }

    pub(crate) fn sorted(mut self) -> Self {
        self.0.sort();
        self.0.dedup();
        self
    }

    /// Whether any diagnostic is an error.
    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.0.iter().any(|d| d.severity == Severity::Error)
    }

    /// The diagnostics as a report for people, quoting the line each one points at from the
    /// pack's `files`, the same files given to [`compile`](crate::compile::compile).
    #[must_use]
    pub fn render(&self, files: &BTreeMap<String, Vec<u8>>) -> String {
        let mut out = String::new();
        // Writing to a String can't fail.
        let _ = self.write_report(files, &mut out);
        out
    }

    fn write_report(&self, files: &BTreeMap<String, Vec<u8>>, out: &mut String) -> fmt::Result {
        for d in &self.0 {
            writeln!(out, "{}: {}", d.severity, d.problem)?;
            let Some(at) = d.location else {
                if !d.file.is_empty() {
                    writeln!(out, "  --> {}", d.file)?;
                }
                writeln!(out)?;
                continue;
            };
            writeln!(out, "  --> {}:{at}", d.file)?;
            let line = files
                .get(&d.file)
                .and_then(|bytes| std::str::from_utf8(bytes).ok())
                .and_then(|text| text.lines().nth(at.line.saturating_sub(1)));
            if let Some(line) = line {
                let number = at.line.to_string();
                let pad = " ".repeat(number.len());
                let caret = " ".repeat(at.column.saturating_sub(1));
                writeln!(out, "{pad} |\n{number} | {line}\n{pad} | {caret}^")?;
            }
            writeln!(out)?;
        }
        let errors = self
            .0
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count();
        let warnings = self.0.len().saturating_sub(errors);
        writeln!(
            out,
            "{errors} {}, {warnings} {}",
            if errors == 1 { "error" } else { "errors" },
            if warnings == 1 { "warning" } else { "warnings" }
        )
    }
}

impl fmt::Display for Diagnostics {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for d in &self.0 {
            writeln!(f, "{d}")?;
        }
        Ok(())
    }
}

/// The closest of `candidates` to a misspelt `name`, if one is close enough to be a likely typo.
pub(crate) fn suggest<'a>(name: &str, candidates: impl IntoIterator<Item = &'a str>) -> Suggestion {
    Suggestion(closest(name, candidates))
}

/// Why a phase's timer can't change as the pack says.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Error)]
pub enum TimerProblem {
    /// The plan doesn't have the phase.
    #[error("the plan doesn't have that phase")]
    NoPhase,
    /// The phase doesn't run the module.
    #[error("it doesn't run `{0}`")]
    NoModule(ModuleId),
    /// The limits are out of order.
    #[error("`usual` has to be from `least` to `most`, and `least` at least 1")]
    Limits,
    /// The plan's own limit is outside them.
    #[error("its own {0} seconds aren't from `least` to `most`")]
    Outside(i64),
    /// Only its deadline ends the phase.
    #[error("without a limit nothing would end it, so it needs an exit on `advance`")]
    NoWayOn,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_misspellings_get_a_suggestion() {
        let teams = ["village", "wolves"];
        assert_eq!(suggest("vilage", teams).0.as_deref(), Some("village"));
        assert_eq!(suggest("wolfs", teams).0.as_deref(), Some("wolves"));
        assert_eq!(suggest("pirates", teams).0, None);
    }

    #[test]
    fn a_report_quotes_the_line_and_points_at_the_column() {
        let diagnostics = Diagnostics(vec![Diagnostic::error(
            "roles/seer.yaml",
            Some(Location { line: 1, column: 7 }),
            Problem::UnknownTeam {
                team: TeamId::new("vilage").unwrap(),
                suggestion: Suggestion(Some("village".into())),
            },
        )]);
        let files = BTreeMap::from([("roles/seer.yaml".to_owned(), b"team: vilage\n".to_vec())]);
        let report = diagnostics.render(&files);
        assert_eq!(
            report,
            "error: team `vilage` isn't defined in pack.yaml or a dependency; did you mean \
             `village`?\n  --> roles/seer.yaml:1:7\n  |\n1 | team: vilage\n  |       ^\n\n\
             1 error, 0 warnings\n"
        );
    }
}
