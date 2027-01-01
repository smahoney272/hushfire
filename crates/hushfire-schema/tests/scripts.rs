//! Scripts in packs (`docs/adr/0105-scripts-calculate.md`).

mod common;

use common::{Files, compile_err, compile_ok, fixture, put, text, with_version};
use hushfire_schema::compile::Compiled;
use hushfire_schema::diagnostic::Problem;
use hushfire_schema::release::{Change, check};

/// The test pack, whose watcher also counts with this script.
fn counting(source: &str) -> Files {
    let mut files = fixture();
    let watcher = text(&files, "roles/watcher.yaml")
        + "  - ability:\n      id: count\n      trigger: { phase: { phase: night } }\n      body:\n        \
           - tell:\n            to: { of: [me] }\n            fact: count\n            \
             value: { script: { script: how-many, with: { the-living: { set: { players: null } } } } }\n";
    put(&mut files, "roles/watcher.yaml", &watcher);
    put(&mut files, "scripts/how-many.rhai", source);
    files
}

#[test]
fn a_script_is_kept_as_its_written() {
    let compiled = compile_ok(&counting("// Everyone.\nthe_living.len()\n")).compiled;
    let scripts = &compiled.pack.rules.scripts;
    let (name, source) = scripts.first_key_value().unwrap();
    assert_eq!(name.as_str(), "how-many");
    assert_eq!(source, "// Everyone.\nthe_living.len()\n");
    assert_eq!(Compiled::from_json(&compiled.json).unwrap(), compiled);
    assert!(compiled.pack.rules().unwrap().scripts().can_run());
    // How the lines end doesn't make it another pack.
    let windows = compile_ok(&counting("// Everyone.\r\nthe_living.len()\r\n")).compiled;
    assert_eq!(windows.fingerprint, compiled.fingerprint);
    // A pack with none is written as it always was.
    assert!(!compile_ok(&fixture()).compiled.json.contains("scripts"));
}

#[test]
fn whats_wrong_is_shown_in_the_script() {
    let files = counting("let n = 0;\nfor p in the_livng { n += 1; }\nn");
    insta::assert_snapshot!(compile_err(&files).render(&files), @r"
    error: nothing here is called `the_livng`; did you mean `the_living`?
      --> scripts/how-many.rhai:2:10
      |
    2 | for p in the_livng { n += 1; }
      |          ^

    1 error, 0 warnings
    ");
    let missing = {
        let mut files = counting("1");
        files.remove("scripts/how-many.rhai");
        files
    };
    let spare = {
        let mut files = fixture();
        put(&mut files, "scripts/how-many.rhai", "1");
        files
    };
    let misnamed = {
        let mut files = counting("1");
        put(&mut files, "scripts/how_many.lua", "1");
        files
    };
    for (files, says) in [
        (missing, "count uses script how-many, which doesn't exist"),
        (spare, "no ability uses script how-many"),
        (misnamed, "script files are named by what they work out"),
    ] {
        let found = compile_err(&files);
        assert!(found.to_string().contains(says), "{found}");
    }
    let deep = format!("{}1{}", "(".repeat(5000), ")".repeat(5000));
    let found = compile_err(&counting(&deep));
    assert!(matches!(found.0[0].problem, Problem::Script(_)), "{found}");
}

#[test]
fn a_changed_script_is_a_major_release() {
    let old = compile_ok(&counting("1")).compiled.pack;
    let new = |version| {
        compile_ok(&with_version(&counting("2"), version))
            .compiled
            .pack
    };
    assert!(check(&old, &new("1.1.0")).is_err());
    let changes = check(&old, &new("2.0.0")).unwrap();
    assert!(changes.contains(&Change::RulesChanged), "{changes:?}");
}
