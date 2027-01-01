//! What's found in a pack, as whoever is installing it is told.

use hushfire_board::catalog::{Catalog, Entry, InstallError};
use hushfire_board::check::{Checked, Compiled, Diagnostic, Provenance, Refused as Why, Severity};
use hushfire_board::words::{PackWords, fetched_by};
use hushfire_packs::ReadError;
use serde_json::{Value, json};

use super::protocol::{AdaptedFrom, PackAbout, PackProblem, PackRefused, PackReport, PackScript};

/// The packs in a catalog, besides those that come with the app.
#[must_use]
pub fn packs_in(catalog: &Catalog) -> Vec<PackAbout> {
    let mut packs: Vec<PackAbout> = Vec::new();
    for game in catalog.games() {
        if fetched_by(game.compiled()).is_none() {
            continue;
        }
        let id = game.pack().id.as_str();
        if let Some(pack) = packs.iter_mut().find(|pack| pack.id == id) {
            pack.games.push(game.id().to_owned());
        } else {
            packs.push(about(game.compiled(), std::slice::from_ref(game)));
        }
    }
    packs
}

/// What checking a file found.
///
/// # Errors
///
/// Returns an [`InstallError`] if a pack that compiled can't be worded.
pub fn report(checked: &Result<Checked, ReadError>) -> Result<PackReport, InstallError> {
    let checked = match checked {
        Ok(checked) => checked,
        Err(error) => {
            return Ok(PackReport {
                pack: None,
                words: None,
                installed: None,
                problems: Vec::new(),
                pictures: Vec::new(),
                waits: false,
                trusted: false,
                refused: Some(match error {
                    ReadError::TooMany(_) | ReadError::TooLarge(_) => PackRefused::TooLarge,
                    _ => PackRefused::Unreadable,
                }),
            });
        }
    };
    let words = checked
        .pack
        .as_deref()
        .map(|pack| PackWords::read(pack.fingerprint.as_str(), &pack.json));
    let installed = checked.installed.as_deref();
    Ok(PackReport {
        pack: checked.pack.as_deref().map(|p| about(p, &checked.games)),
        words: words.transpose()?,
        installed: installed.map(|pack| pack.pack.version.to_string()),
        problems: checked.problems.iter().map(problem).collect(),
        pictures: Vec::new(),
        waits: false,
        trusted: false,
        refused: checked.refused.as_ref().map(refusal),
    })
}

/// A game of the pack that was checked, if it can be installed and is the one `fingerprint` is of.
#[must_use]
pub fn agreed<'c>(checked: &'c Checked, fingerprint: &str) -> Option<&'c Entry> {
    let game = checked.games.first()?;
    let same = game.compiled().fingerprint.as_str() == fingerprint;
    (same && checked.refused.is_none()).then_some(game)
}

/// A version of a pack, for the audit log.
#[must_use]
pub fn version(pack: &Compiled) -> Value {
    json!({
        "version": pack.pack.version.to_string(),
        "fingerprint": pack.fingerprint.as_str(),
    })
}

fn about(compiled: &Compiled, games: &[Entry]) -> PackAbout {
    let pack = &compiled.pack;
    PackAbout {
        id: pack.id.to_string(),
        version: pack.version.to_string(),
        fingerprint: compiled.fingerprint.to_string(),
        licence: pack.licence.to_string(),
        adapted: match &pack.provenance {
            Provenance::Original => None,
            Provenance::Adapted(from) => Some(AdaptedFrom {
                title: from.title.as_str().to_owned(),
                author: from.author.as_str().to_owned(),
                url: from.url.as_str().to_owned(),
                licence: from.licence.to_string(),
            }),
        },
        rating: pack.rating,
        contains: pack.content_tags.iter().copied().collect(),
        games: games.iter().map(|game| game.id().to_owned()).collect(),
        scripts: pack.rules.scripts.iter().map(script).collect(),
    }
}

fn script((name, source): (impl ToString, &String)) -> PackScript {
    PackScript {
        name: name.to_string(),
        source: source.clone(),
    }
}

fn problem(found: &Diagnostic) -> PackProblem {
    let at = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    PackProblem {
        stops: found.severity == Severity::Error,
        file: (!found.file.is_empty()).then(|| found.file.clone()),
        line: found.location.map(|place| at(place.line)),
        says: found.problem.to_string(),
    }
}

fn refusal(why: &Why) -> PackRefused {
    match why {
        Why::Broken => PackRefused::Broken,
        Why::NoGames => PackRefused::NoGames,
        Why::NameTaken => PackRefused::NameTaken,
        Why::GameTaken(game) => PackRefused::GameTaken { game: game.clone() },
        Why::LongName(setup) => PackRefused::LongName {
            setup: setup.clone(),
        },
        Why::Licence(licence) => PackRefused::Licence {
            licence: licence.to_string(),
        },
        Why::TakenDown => PackRefused::TakenDown,
        Why::Installed => PackRefused::Installed,
        Why::SameNumber => PackRefused::SameNumber,
        Why::Understated { needed, because } => PackRefused::Understated {
            needed: needed.to_string(),
            because: because.clone(),
        },
    }
}
