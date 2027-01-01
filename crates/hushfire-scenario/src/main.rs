//! Runs scenario files and reports each one:
//! `hushfire-scenario [--pack <folder or zip>]... <file or folder>...`.
//!
//! A folder runs every `.yaml` file in it except `vocabulary.yaml`, recursively. Exits with 1 if
//! any scenario fails, and 2 if a file can't be read or a pack doesn't compile.
//!
//! `--pack` adds a pack's games, read as the pack is now, in place of any built in with the same
//! ids. Their scenarios use the `vocabulary.yaml` beside them or in the folder above, or else the
//! built-in game's.

use std::error::Error;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

use hushfire_games::catalog::{Catalog, InstallError};
use hushfire_scenario::game::{self, GameDef};
use hushfire_scenario::phrase::Vocabulary;
use hushfire_scenario::run::run_text;
use hushfire_schema::compile::Limits;

fn main() -> ExitCode {
    let mut out = io::stdout().lock();
    match Asked::parse(env::args_os().skip(1)).and_then(|asked| run_all(&asked, &mut out)) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(error) => {
            let _ = writeln!(io::stderr(), "error: {error}");
            ExitCode::from(2)
        }
    }
}

/// What to run.
struct Asked {
    /// Folders and zips of packs.
    packs: Vec<PathBuf>,
    /// Scenario files and folders of them.
    scenarios: Vec<PathBuf>,
}

impl Asked {
    fn parse(args: impl Iterator<Item = OsString>) -> Result<Self, Box<dyn Error>> {
        let mut asked = Self {
            packs: Vec::new(),
            scenarios: Vec::new(),
        };
        let mut args = args;
        while let Some(arg) = args.next() {
            if arg == "--pack" {
                let pack = args.next().ok_or("--pack needs a pack's folder or zip")?;
                asked.packs.push(pack.into());
            } else {
                asked.scenarios.push(arg.into());
            }
        }
        if asked.scenarios.is_empty() {
            return Err("give at least one scenario file or folder".into());
        }
        Ok(asked)
    }
}

/// Runs every scenario asked for, writing a line for each. Returns whether all passed.
fn run_all(asked: &Asked, out: &mut impl Write) -> Result<bool, Box<dyn Error>> {
    let builtin = game::builtin()?;
    let loaded = load(&asked.packs, &builtin)?;
    let mut files = Vec::new();
    for path in &asked.scenarios {
        collect(path, &mut files)?;
    }
    let (mut passed, mut failed) = (0_usize, 0_usize);
    for file in &files {
        let text = fs::read_to_string(file)?;
        let mut games = loaded.clone();
        if !games.is_empty()
            && let Some(vocabulary) = vocabulary_near(file)?
        {
            for game in &mut games {
                game.vocabulary = vocabulary.clone();
            }
        }
        // The first with a name is the one played.
        games.extend(builtin.iter().cloned());
        match run_text(&text, &games) {
            Ok(report) => {
                passed += 1;
                writeln!(
                    out,
                    "ok    {}: {} (seed {}, {} actions, {} checks)",
                    file.display(),
                    report.name,
                    report.seed,
                    report.actions,
                    report.checks
                )?;
            }
            Err(error) => {
                failed += 1;
                writeln!(out, "FAIL  {}: {error}", file.display())?;
            }
        }
    }
    writeln!(out, "\n{passed} passed, {failed} failed")?;
    Ok(failed == 0)
}

/// The games of the packs at these paths, with the vocabularies of any built in they replace.
fn load(packs: &[PathBuf], builtin: &[GameDef]) -> Result<Vec<GameDef>, Box<dyn Error>> {
    let mut catalog = Catalog::default();
    for path in packs {
        let files = hushfire_packs::read(path, &Limits::default())
            .map_err(|error| format!("{}: {error}", path.display()))?;
        catalog.install(&files).map_err(|error| match error {
            InstallError::Pack(problems) => {
                format!("{}:\n{}", path.display(), problems.render(&files))
            }
            other => format!("{}: {other}", path.display()),
        })?;
    }
    let mut games = game::of_catalog(&catalog);
    for game in &mut games {
        if let Some(same) = builtin.iter().find(|b| b.name == game.name) {
            game.vocabulary = same.vocabulary.clone();
        }
    }
    Ok(games)
}

/// The vocabulary beside a scenario or in the folder above it, if there is one.
fn vocabulary_near(scenario: &Path) -> Result<Option<Vocabulary>, Box<dyn Error>> {
    let scenario = fs::canonicalize(scenario)?;
    for folder in scenario.ancestors().skip(1).take(2) {
        let path = folder.join("vocabulary.yaml");
        if path.is_file() {
            let vocabulary = Vocabulary::from_yaml(&fs::read_to_string(&path)?)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            return Ok(Some(vocabulary));
        }
    }
    Ok(None)
}

fn collect(path: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    if path.is_dir() {
        let mut entries: Vec<PathBuf> = fs::read_dir(path)?
            .map(|entry| entry.map(|e| e.path()))
            .collect::<Result<_, _>>()?;
        entries.sort();
        for entry in entries {
            let is_scenario = entry.extension().is_some_and(|e| e == "yaml")
                && entry.file_name().is_some_and(|n| n != "vocabulary.yaml");
            if entry.is_dir() || is_scenario {
                collect(&entry, files)?;
            }
        }
    } else {
        files.push(path.to_owned());
    }
    Ok(())
}
