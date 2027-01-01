//! Helpers shared by the compiler's integration tests.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    dead_code,
    reason = "test helpers outside #[test] functions, not all used by every test file"
)]

use std::collections::BTreeMap;
use std::path::Path;

use hushfire_engine::event::Event;
use hushfire_engine::id::{ModuleId, Name, PhaseId};
use hushfire_engine::input::Command;
use hushfire_engine::module::{EventDecl, Module, ModuleContext, Refusal};
use hushfire_engine::name;
use hushfire_engine::rng::DetRng;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::VisibilityClass;
use hushfire_schema::compile::{Catalogue, Compiled, Limits, Output, compile};
use hushfire_schema::diagnostic::Diagnostics;
use hushfire_schema::pack::RoleId;

/// A pack's files by path.
pub(crate) type Files = BTreeMap<String, Vec<u8>>;

/// The test pack in `tests/packs/lantern-vigil`.
pub(crate) fn fixture() -> Files {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/packs/lantern-vigil");
    let mut files = Files::new();
    read_dir(&root, &root, &mut files);
    files
}

fn read_dir(root: &Path, dir: &Path, files: &mut Files) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            read_dir(root, &path, files);
        } else {
            let relative = path.strip_prefix(root).unwrap().to_str().unwrap();
            files.insert(relative.replace('\\', "/"), std::fs::read(&path).unwrap());
        }
    }
}

/// A pack that adds a role and a setup to `lantern-vigil`.
pub(crate) fn expansion(requires: &str) -> Files {
    let mut files = Files::new();
    put(
        &mut files,
        "pack.yaml",
        &format!(
            "id: lantern-thieves\nversion: 0.1.0\nlicence: CC-BY-4.0\nprovenance: original\n\
             rating: everyone\nbase-language: en\ndependencies:\n  lantern-vigil: \"{requires}\"\n\
             plan:\n  start: day\n  phases:\n    - id: day\n      exits:\n        \
             - when: advance\n          then: end\n"
        ),
    );
    put(&mut files, "roles/lantern-thief.yaml", "team: shades\n");
    put(
        &mut files,
        "setups/thieves-night.yaml",
        "players: { min: 4, max: 6 }\nroles: [lantern-thief, watcher]\n",
    );
    put(
        &mut files,
        "i18n/en.ftl",
        "pack-name = Lantern Thieves\nrole-lantern-thief = Lantern thief\n\
         setup-thieves-night = Thieves' night\n",
    );
    files
}

/// The files with `pack.yaml`'s version changed.
pub(crate) fn with_version(files: &Files, version: &str) -> Files {
    let mut files = files.clone();
    let manifest =
        text(&files, "pack.yaml").replace("version: 1.0.0", &format!("version: {version}"));
    put(&mut files, "pack.yaml", &manifest);
    files
}

/// A module that only says what it publishes and which settings it takes.
#[derive(Debug)]
pub(crate) struct Stub {
    id: ModuleId,
    events: Vec<Name>,
    settings: Vec<Name>,
}

impl Module for Stub {
    fn id(&self) -> ModuleId {
        self.id.clone()
    }

    fn events(&self) -> Vec<EventDecl> {
        self.events
            .iter()
            .map(|e| EventDecl::new(e.clone(), VisibilityClass::Public))
            .collect()
    }

    fn check_settings(&self, _: &PhaseId, settings: &Value) -> Result<(), String> {
        let given = settings.as_map().into_iter().flatten().map(|(key, _)| key);
        given
            .filter(|key| !self.settings.contains(key))
            .map(|key| Err(format!("there's no setting {key}")))
            .next()
            .unwrap_or(Ok(()))
    }

    fn handle(
        &self,
        _: &ModuleContext<'_>,
        _: &Command,
        _: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        Ok(Vec::new())
    }
}

/// The modules the tests offer, as in the engine's own plan tests.
pub(crate) fn modules() -> [Stub; 2] {
    [
        Stub {
            id: ModuleId(name!("night-order")),
            events: vec![name!("dawn")],
            settings: vec![name!("first-night"), name!("wake")],
        },
        Stub {
            id: ModuleId(name!("vote")),
            events: vec![name!("executed"), name!("team-won"), name!("voting-ended")],
            settings: vec![name!("length"), name!("seconds")],
        },
    ]
}

/// Compiles with the test modules and these packs installed.
pub(crate) fn compile_with(files: &Files, installed: &[Compiled]) -> Result<Output, Diagnostics> {
    let [night, vote] = modules();
    let catalogue = Catalogue {
        modules: &[&night, &vote],
        packs: installed,
    };
    compile(files, &catalogue, &Limits::default())
}

/// Compiles a pack that should compile.
pub(crate) fn compile_ok(files: &Files) -> Output {
    compile_with(files, &[]).unwrap_or_else(|errors| panic!("{errors}"))
}

/// Compiles a pack that shouldn't compile.
pub(crate) fn compile_err(files: &Files) -> Diagnostics {
    compile_with(files, &[]).expect_err("the pack should not compile")
}

/// Adds or replaces a file.
pub(crate) fn put(files: &mut Files, path: &str, text: &str) {
    files.insert(path.to_owned(), text.as_bytes().to_vec());
}

/// A file's text.
pub(crate) fn text(files: &Files, path: &str) -> String {
    String::from_utf8(files[path].clone()).unwrap()
}

/// A role identifier.
pub(crate) fn role(id: &str) -> RoleId {
    RoleId::new(id).unwrap()
}
