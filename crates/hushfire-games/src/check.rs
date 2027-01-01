//! Checks a pack someone wants to install: that it compiles, and that an instance may have it
//! ([ADR 0100](../../../docs/adr/0100-installing-packs.md)). Nothing is installed.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub use hushfire_schema::compile::Compiled;
pub use hushfire_schema::diagnostic::{Diagnostic, Severity};
use hushfire_schema::pack::CompiledPack;
pub use hushfire_schema::pack::{ContentTag, Licence, Provenance, Rating};
use hushfire_schema::release;
pub use hushfire_schema::release::Level;
use hushfire_schema::release::ReleaseError;

use crate::catalog::{Catalog, Entry, InstallError};
use crate::pack;

/// Why a pack can't be installed here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// It doesn't compile. The problems say why.
    Broken,
    /// It has no setup, so there'd be nothing to play.
    NoGames,
    /// It has the name of a pack that comes with the app.
    NameTaken,
    /// One of its games would have the id of another pack's.
    GameTaken(String),
    /// Its name and one of its setups' are too long together.
    LongName(String),
    /// The instance doesn't accept its licence, or that of the work it's adapted from.
    Licence(Licence),
    /// This version was taken down here. Whoever keeps the packs says so: a check can't tell.
    TakenDown,
    /// It's the version installed now.
    Installed,
    /// It has the version number that's installed, and isn't the same.
    SameNumber,
    /// Its version number says less has changed than has.
    Understated {
        /// What kind of release it has to be.
        needed: Level,
        /// What needs it to be, in English.
        because: Vec<String>,
    },
}

/// What a check found.
#[derive(Debug, Clone)]
pub struct Checked {
    /// The pack, if it compiles.
    pub pack: Option<Arc<Compiled>>,
    /// The games it would add.
    pub games: Vec<Entry>,
    /// The version of it that's installed now.
    pub installed: Option<Arc<Compiled>>,
    /// What the compiler found. They're only warnings if it compiles.
    pub problems: Vec<Diagnostic>,
    /// Why it can't be installed, if it can't.
    pub refused: Option<Refused>,
}

/// Checks a pack's files, by path within the pack, for an instance with these packs that accepts these SPDX
/// licences.
#[must_use]
pub fn check(
    files: &BTreeMap<String, Vec<u8>>,
    catalog: &Catalog,
    accepted: &BTreeSet<String>,
) -> Checked {
    let output = match pack::compile_files(files) {
        Ok(output) => output,
        Err(problems) => {
            return Checked {
                pack: None,
                games: Vec::new(),
                installed: None,
                problems: problems.0,
                refused: Some(Refused::Broken),
            };
        }
    };
    let checked = check_compiled(Arc::new(output.compiled), catalog, accepted);
    Checked {
        problems: output.warnings.0,
        ..checked
    }
}

/// The same for a pack stored earlier, by its fingerprint.
///
/// # Errors
///
/// Returns an [`InstallError`] if it's another document, or this version can't play it.
pub fn check_stored(
    fingerprint: &str,
    document: &str,
    catalog: &Catalog,
    accepted: &BTreeSet<String>,
) -> Result<Checked, InstallError> {
    let compiled = Catalog::default().add_stored(fingerprint, document)?;
    Ok(check_compiled(compiled, catalog, accepted))
}

fn check_compiled(
    compiled: Arc<Compiled>,
    catalog: &Catalog,
    accepted: &BTreeSet<String>,
) -> Checked {
    let mut alone = Catalog::default();
    // If it can't be added, `refusal` finds the same.
    let _ = alone.add(Arc::clone(&compiled));
    let installed = catalog.pack(&compiled.pack.id).cloned();
    let refused = refusal(&compiled, catalog, installed.as_deref(), accepted);
    Checked {
        games: alone.games().cloned().collect(),
        pack: Some(compiled),
        installed,
        problems: Vec::new(),
        refused,
    }
}

fn refusal(
    new: &Compiled,
    catalog: &Catalog,
    installed: Option<&Compiled>,
    accepted: &BTreeSet<String>,
) -> Option<Refused> {
    if new.pack.setups.is_empty() {
        return Some(Refused::NoGames);
    }
    match catalog
        .clone()
        .replace_stored(&new.fingerprint.to_string(), &new.json)
    {
        Ok(_) => {}
        Err(InstallError::Installed(_)) => return Some(Refused::NameTaken),
        Err(InstallError::Taken { id, .. }) => return Some(Refused::GameTaken(id)),
        Err(InstallError::LongId(setup)) => return Some(Refused::LongName(setup.to_string())),
        Err(InstallError::Pack(_) | InstallError::Altered(_) | InstallError::Unreadable(_)) => {
            return Some(Refused::Broken);
        }
    }
    let licences = licences(&new.pack);
    if let Some(licence) = licences.into_iter().find(|l| !l.is_met_by(accepted)) {
        return Some(Refused::Licence(licence.clone()));
    }
    let old = installed?;
    if old.fingerprint == new.fingerprint {
        return Some(Refused::Installed);
    }
    // Going back to a version from before needs no new number.
    if new.pack.version < old.pack.version {
        return None;
    }
    match release::check(&old.pack, &new.pack) {
        Err(ReleaseError::NotNewer { .. }) => Some(Refused::SameNumber),
        Err(ReleaseError::Understated {
            declared,
            needed,
            changes,
            ..
        }) => {
            let because = changes.iter().filter(|change| change.level() > declared);
            Some(Refused::Understated {
                needed,
                because: because.map(ToString::to_string).collect(),
            })
        }
        // A new number and nothing else is harmless.
        _ => None,
    }
}

/// Whether every licence a pack is under lets someone charge for a game of it.
#[must_use]
pub fn may_be_sold(pack: &CompiledPack) -> bool {
    licences(pack).into_iter().all(Licence::allows_selling)
}

/// The licences whoever shares a pack has to meet.
fn licences(pack: &CompiledPack) -> Vec<&Licence> {
    let mut licences = vec![&pack.licence];
    if let Provenance::Adapted(from) = &pack.provenance {
        licences.push(&from.licence);
    }
    licences
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::built_in;

    fn lantern(changes: &[(&str, &str)]) -> BTreeMap<String, Vec<u8>> {
        let manifest = "id: lantern\nversion: 1.0.0\nlicence: CC-BY-4.0\nprovenance: original\n\
             rating: everyone\nbase-language: en\nteams: [keepers, shades]\nplan:\n  start: day\n  \
             phases:\n    - id: day\n      exits:\n        - when: advance\n          then: end\n";
        let setup = "players: { min: 2, max: 2 }\nroles: [watcher, shade]\nsettings:\n  \
             counts: [{ players: 2, keepers: 1, shades: 1 }]\n";
        let text = "pack-name = Lantern\nteam-keepers = Keepers\nteam-shades = Shades\n\
             role-watcher = Watcher\nrole-shade = Shade\nsetup-vigil = Vigil\n";
        let files = [
            ("pack.yaml", manifest),
            ("roles/watcher.yaml", "team: keepers"),
            ("roles/shade.yaml", "team: shades"),
            ("setups/vigil.yaml", setup),
            ("i18n/en.ftl", text),
        ];
        let change = |text: &str| {
            changes.iter().fold(text.to_owned(), |text, (from, to)| {
                text.replacen(from, to, 1)
            })
        };
        files
            .iter()
            .map(|(path, text)| ((*path).to_owned(), change(text).into_bytes()))
            .collect()
    }

    fn accepted() -> BTreeSet<String> {
        ["CC-BY-4.0", "MIT"].map(str::to_owned).into()
    }

    /// Why this pack is refused where the first version of the lantern is installed.
    fn refused(changes: &[(&str, &str)]) -> Option<Refused> {
        let mut catalog = built_in().unwrap().clone();
        catalog.install(&lantern(&[])).unwrap();
        check(&lantern(changes), &catalog, &accepted()).refused
    }

    #[test]
    fn a_sound_pack_says_what_it_would_add() {
        let checked = check(&lantern(&[]), built_in().unwrap(), &accepted());
        assert_eq!(checked.refused, None);
        assert_eq!(checked.problems, []);
        assert_eq!(checked.installed, None);
        let games: Vec<&str> = checked.games.iter().map(Entry::id).collect();
        assert_eq!(games, ["lantern-vigil"]);
    }

    #[test]
    fn a_pack_that_doesnt_compile_says_where() {
        let checked = check(
            &lantern(&[("team: shades", "team: shaeds")]),
            built_in().unwrap(),
            &accepted(),
        );
        assert_eq!(checked.refused, Some(Refused::Broken));
        let mut errors = checked.problems.iter();
        let found = errors.find(|found| found.severity == Severity::Error);
        let found = found.unwrap();
        assert_eq!(found.file, "roles/shade.yaml", "{found:?}");
        assert!(found.problem.to_string().contains("shades"), "{found:?}");
    }

    #[test]
    fn names_that_are_taken_are_refused() {
        assert_eq!(
            refused(&[("id: lantern", "id: werewolf")]),
            Some(Refused::NameTaken)
        );
        let long = "l".repeat(62);
        assert_eq!(
            refused(&[("id: lantern", &format!("id: {long}"))]),
            Some(Refused::LongName("vigil".to_owned()))
        );
    }

    #[test]
    fn every_licence_involved_has_to_be_accepted() {
        let licence = |text: &str| {
            let changed = [("licence: CC-BY-4.0", text), ("1.0.0", "1.0.1")];
            refused(&changed)
        };
        let no = |id: &str| Some(Refused::Licence(Licence::try_from(id.to_owned()).unwrap()));
        assert_eq!(licence("licence: CC-BY-NC-4.0"), no("CC-BY-NC-4.0"));
        // Whoever shares it can choose.
        assert_eq!(licence("licence: CC-BY-NC-4.0 OR MIT"), None);
        assert_eq!(
            licence("licence: CC-BY-NC-4.0 AND MIT"),
            no("CC-BY-NC-4.0 AND MIT")
        );
        let adapted = "provenance:\n  adapted: { title: Watch, author: A, \
             url: 'https://example.org', licence: CC-BY-ND-4.0 }";
        assert_eq!(
            refused(&[("provenance: original", adapted), ("1.0.0", "1.0.1")]),
            no("CC-BY-ND-4.0")
        );
    }

    #[test]
    fn a_new_version_is_numbered_for_what_changed() {
        assert_eq!(refused(&[]), Some(Refused::Installed));
        let words = ("team-keepers = Keepers", "team-keepers = Wardens");
        assert_eq!(refused(&[words]), Some(Refused::SameNumber));
        assert_eq!(refused(&[words, ("1.0.0", "1.0.1")]), None);
        // The two roles change sides.
        let sides = [
            ("team: shades", "team: neither"),
            ("team: keepers", "team: shades"),
            ("team: neither", "team: keepers"),
        ];
        let moved = |number| refused(&[&sides[..], &[("1.0.0", number)]].concat());
        assert!(matches!(
            moved("1.0.1"),
            Some(Refused::Understated { needed: Level::Major, because }) if !because.is_empty()
        ));
        assert_eq!(moved("2.0.0"), None);
        // Going back.
        assert_eq!(moved("0.9.0"), None);
    }
}
