//! Compiling whole packs: the canonical form, fingerprints, dependencies and every kind of error.

mod common;

use common::{
    compile_err, compile_ok, compile_with, expansion, fixture, modules, put, role, text,
    with_version,
};
use hushfire_engine::id::{ModuleId, PhaseId};
use hushfire_engine::name;
use hushfire_engine::value::Value;
use hushfire_schema::compile::{Catalogue, Compiled, Completeness, Limits, compile};
use hushfire_schema::diagnostic::{Problem, Severity};
use hushfire_schema::pack::{Language, PackId, Provenance, SetupId};

#[test]
fn a_sound_pack_compiles_to_canonical_json() {
    let output = compile_ok(&fixture());
    insta::assert_snapshot!("lantern_vigil_json", output.compiled.json);
    insta::assert_snapshot!(
        "lantern_vigil_fingerprint",
        output.compiled.fingerprint.as_str()
    );
    assert!(output.warnings.0.is_empty(), "{}", output.warnings);
}

#[test]
fn defaults_are_filled_in() {
    let pack = compile_ok(&fixture()).compiled.pack;
    let shade = &pack.roles[&role("shade")];
    assert_eq!(shade.icon, None);
    assert_eq!(shade.abilities, []);
    assert!(pack.dependencies.is_empty());
    let pause = pack.plan.phase(&PhaseId::new("pause").unwrap()).unwrap();
    assert_eq!(pause.modules, []);
    assert_eq!(
        pack.modules
            .iter()
            .map(ModuleId::as_str)
            .collect::<Vec<_>>(),
        ["night-order", "vote"]
    );
}

#[test]
fn another_spelling_of_the_same_pack_has_the_same_fingerprint() {
    let mut files = fixture();
    // JSON instead of YAML, keys in another order, flow style instead of block style.
    files.remove("roles/watcher.yaml");
    put(
        &mut files,
        "roles/watcher.json",
        r#"{"abilities": [{"ability": {"trigger": {"act": {"window": "night"}}, "id": "watch", "body": [
                {"pick": {"var": "t", "from": {"players": null}}},
                {"tell": {"to": {"of": ["me"]}, "about": {"get": "t"}, "fact": "team",
                    "value": {"attr": {"of": {"get": "t"}, "facet": "team"}}}}]}}], "team": "keepers"}"#,
    );
    put(
        &mut files,
        "setups/small-circle.yaml",
        "settings: {counts: {shade: 1}}\nroles: [lamplighter, watcher, shade]\n\
         players:\n  max: 7\n  min: 5\n",
    );
    put(
        &mut files,
        "i18n/fr.ftl",
        "role-shade =    Ombre\n\n# a comment\npack-name = Veillée des lanternes\n",
    );
    files.remove("README.md");
    assert_eq!(
        compile_ok(&files).compiled.fingerprint,
        compile_ok(&fixture()).compiled.fingerprint
    );
}

#[test]
fn a_change_that_matters_changes_the_fingerprint() {
    let mut files = fixture();
    put(
        &mut files,
        "setups/small-circle.yaml",
        "players: { min: 5, max: 8 }\nroles: [shade]\n",
    );
    assert_ne!(
        compile_ok(&files).compiled.fingerprint,
        compile_ok(&fixture()).compiled.fingerprint
    );
}

#[test]
fn a_compiled_pack_reads_back_from_its_json() {
    let compiled = compile_ok(&fixture()).compiled;
    let read = Compiled::from_json(&compiled.json).unwrap();
    assert_eq!(read, compiled);

    let pretty = serde_json::to_string_pretty(&compiled.pack).unwrap();
    assert!(Compiled::from_json(&pretty).is_err());
}

#[test]
fn translations_report_how_complete_they_are() {
    let output = compile_ok(&fixture());
    assert_eq!(
        output.languages[&Language::new("fr").unwrap()],
        Completeness {
            translated: 2,
            total: 8
        }
    );
    assert_eq!(
        output.languages[&Language::new("en").unwrap()],
        Completeness {
            translated: 8,
            total: 8
        }
    );
}

#[test]
fn a_broken_pack_reports_every_problem_with_its_place() {
    let mut files = fixture();
    put(
        &mut files,
        "roles/watcher.yaml",
        "team: keeprs\nicon: watcher.svg\n",
    );
    put(
        &mut files,
        "roles/shade.yaml",
        "team: shades\nabilities:\n  - hide: yes\n  - The Shade hides\n",
    );
    put(
        &mut files,
        "setups/small-circle.yaml",
        "players: { min: 5, max: 3 }\nroles: [lamplighter, wathcer, shade, shade]\n",
    );
    put(
        &mut files,
        "setups/big.yaml",
        "players: { min: 8, max: '12' }\nroles: []\n",
    );
    put(
        &mut files,
        "i18n/en.ftl",
        "pack-name = Lantern Vigil\nteam-keepers = Keepers\nrole-shade Shade\n",
    );
    put(&mut files, "scripts/hide.rhai", "1");
    put(&mut files, "notes.txt", "hello");
    let errors = compile_err(&files);
    insta::assert_snapshot!("broken_pack", errors.render(&files));
}

#[test]
fn yaml_traps_are_refused() {
    let mut files = fixture();
    let manifest =
        text(&files, "pack.yaml").replace("rating: everyone", "rating: &r everyone\nrating: *r");
    put(&mut files, "pack.yaml", &manifest);
    let errors = compile_err(&files);
    insta::assert_snapshot!("yaml_traps", errors.render(&files));
}

#[test]
fn plan_problems_point_at_the_phase() {
    let mut files = fixture();
    let manifest = text(&files, "pack.yaml")
        .replace("then: { to: day }", "then: { to: dusk }")
        .replace("module: vote\n", "module: votes\n");
    put(&mut files, "pack.yaml", &manifest);
    let errors = compile_err(&files);
    insta::assert_snapshot!("plan_problems", errors.render(&files));
}

#[test]
fn a_misspelt_module_setting_is_refused_where_the_module_is_used() {
    let mut files = fixture();
    let manifest = text(&files, "pack.yaml").replace("{ length: 300 }", "{ lenght: 300 }");
    put(&mut files, "pack.yaml", &manifest);
    let errors: Vec<String> = compile_err(&files)
        .0
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        errors,
        [
            "pack.yaml:24:19: error: vote's settings in phase day are wrong: there's no setting lenght"
        ]
    );
}

#[test]
fn a_game_that_can_never_end_is_refused() {
    let mut files = fixture();
    let manifest = text(&files, "pack.yaml").replace(
        "        - when: { event: { module: vote, name: team-won } }\n          then: end\n",
        "",
    );
    put(&mut files, "pack.yaml", &manifest);
    let errors = compile_err(&files);
    let problems: Vec<String> = errors.0.iter().map(ToString::to_string).collect();
    assert_eq!(
        problems,
        [
            "pack.yaml:13:7: error: the game can't end from phase night",
            "pack.yaml:22:7: error: the game can't end from phase day",
            "pack.yaml:33:7: error: the game can't end from phase pause",
        ]
    );
}

#[test]
fn licence_and_provenance_are_required() {
    let mut files = fixture();
    let manifest = text(&files, "pack.yaml")
        .replace("licence: CC-BY-4.0\n", "")
        .replace("provenance: original\n", "");
    put(&mut files, "pack.yaml", &manifest);
    assert_eq!(
        compile_err(&files).to_string(),
        "pack.yaml:2:1: error: missing field `licence`\n"
    );

    let mut files = fixture();
    let manifest = text(&files, "pack.yaml").replace("CC-BY-4.0", "my own terms");
    put(&mut files, "pack.yaml", &manifest);
    assert_eq!(
        compile_err(&files).to_string(),
        "pack.yaml:4:10: error: `my own terms` isn't an SPDX licence expression such as \
         `CC-BY-4.0` or `MIT OR Apache-2.0`\n"
    );
}

#[test]
fn adapted_content_names_its_source() {
    let mut files = fixture();
    let manifest = text(&files, "pack.yaml").replace(
        "provenance: original",
        "provenance:\n  adapted:\n    title: Night Games\n    author: A. Writer\n    \
         url: https://example.org/night-games\n    licence: CC-BY-SA-4.0",
    );
    put(&mut files, "pack.yaml", &manifest);
    let pack = compile_ok(&files).compiled.pack;
    assert!(matches!(pack.provenance, Provenance::Adapted(_)));
}

#[test]
fn a_missing_manifest_still_reports_other_files() {
    let mut files = fixture();
    files.remove("pack.yaml");
    put(&mut files, "roles/shade.yaml", "team: [shades]\n");
    let problems: Vec<String> = compile_err(&files)
        .0
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        problems,
        [
            "pack: error: the pack has no pack.yaml",
            "roles/shade.yaml:1:7: error: expected text, found a list",
        ]
    );
}

#[test]
fn paths_and_names_are_checked() {
    let mut files = fixture();
    put(&mut files, "../escape.yaml", "a: 1");
    put(&mut files, "roles/Night Owl.yaml", "team: keepers");
    put(&mut files, "roles/shade.json", "{\"team\": \"shades\"}");
    put(&mut files, "i18n/english.ftl", "a = b");
    put(&mut files, "art/Moon.gif", "x");
    put(&mut files, ".DS_Store", "ignored");
    put(&mut files, "__MACOSX/art/._x.svg", "ignored");
    let problems: Vec<String> = compile_err(&files)
        .0
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        problems,
        [
            "pack: error: role `shade` is defined more than once",
            "../escape.yaml: error: this path isn't allowed: paths are relative, use `/`, and \
             never contain `..`",
            "art/Moon.gif: error: `Moon.gif` isn't an image name: use a name such as `seer-icon` \
             and an extension of .svg, .png, .webp or .jpg",
            "i18n/english.ftl: error: translation files are named by language, such as `en.ftl` \
             or `pt-BR.ftl`",
            "roles/Night Owl.yaml: error: the file name must be a name such as `night-watch` \
             followed by .yaml, .yml or .json",
        ]
    );
}

#[test]
fn size_limits_are_enforced() {
    let limits = Limits {
        max_files: 3,
        max_text_bytes: 600,
        max_art_bytes: 10,
        max_pack_bytes: 1000,
    };
    let [night, vote] = modules();
    let catalogue = Catalogue {
        modules: &[&night, &vote],
        packs: &[],
    };
    let problems: Vec<String> = compile(&fixture(), &catalogue, &limits)
        .unwrap_err()
        .0
        .iter()
        .filter(|d| {
            matches!(
                d.problem,
                Problem::TooManyFiles { .. }
                    | Problem::PackTooLarge { .. }
                    | Problem::FileTooLarge { .. }
            )
        })
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        problems,
        [
            "pack: error: the pack is 1957 bytes; the most allowed is 1000",
            "pack: error: the pack has 9 files; the most allowed is 3",
            "art/lamplighter.svg: error: this file is 98 bytes; the most allowed is 10",
            "pack.yaml: error: this file is 982 bytes; the most allowed is 600",
        ]
    );
}

#[test]
fn unused_teams_art_and_translations_are_warnings() {
    let mut files = fixture();
    put(&mut files, "roles/lamplighter.yaml", "team: shades\n");
    put(
        &mut files,
        "i18n/fr.ftl",
        "pack-name = Veillée des lanternes\nrole-ghost = Fantôme\n",
    );
    let output = compile_ok(&files);
    let warnings: Vec<String> = output.warnings.0.iter().map(ToString::to_string).collect();
    assert!(
        output
            .warnings
            .0
            .iter()
            .all(|d| d.severity == Severity::Warning),
        "{warnings:?}"
    );
    assert_eq!(
        warnings,
        [
            "art/lamplighter.svg: warning: nothing uses `lamplighter.svg`",
            "i18n/fr.ftl: warning: message `role-ghost` isn't in the base language, so it's \
             never used",
        ]
    );

    let mut files = fixture();
    put(&mut files, "roles/watcher.yaml", "team: shades\n");
    put(
        &mut files,
        "roles/lamplighter.yaml",
        "team: shades\nicon: lamplighter.svg\n",
    );
    let warnings = compile_ok(&files).warnings.to_string();
    assert_eq!(
        warnings,
        "pack.yaml:9:8: warning: no role plays for team `keepers`\n"
    );
}

#[test]
fn the_base_language_must_name_everything_and_describe_every_image() {
    let mut files = fixture();
    put(&mut files, "i18n/en.ftl", "pack-name = Lantern Vigil\n");
    let problems: Vec<String> = compile_err(&files)
        .0
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        problems,
        [
            "i18n/en.ftl: error: the base language has no message `art-lamplighter`, to describe \
             art/lamplighter.svg for people who can't see it",
            "i18n/en.ftl: error: the base language has no message `role-lamplighter`, to name \
             role `lamplighter`",
            "i18n/en.ftl: error: the base language has no message `role-shade`, to name role \
             `shade`",
            "i18n/en.ftl: error: the base language has no message `role-watcher`, to name role \
             `watcher`",
            "i18n/en.ftl: error: the base language has no message `setup-small-circle`, to name \
             setup `small-circle`",
            "i18n/en.ftl: error: the base language has no message `team-keepers`, to name team \
             `keepers`",
            "i18n/en.ftl: error: the base language has no message `team-shades`, to name team \
             `shades`",
            "i18n/fr.ftl: warning: message `role-shade` isn't in the base language, so it's \
             never used",
        ]
    );

    let mut files = fixture();
    files.remove("i18n/en.ftl");
    assert_eq!(
        compile_err(&files).to_string(),
        "pack.yaml:8:16: error: the base language `en` needs a translation file, i18n/en.ftl\n"
    );
}

// Dependencies.

#[test]
fn dependencies_are_pinned_to_the_newest_matching_version() {
    let base_1_0 = compile_ok(&fixture()).compiled;
    let base_1_2 = compile_ok(&with_version(&fixture(), "1.2.0")).compiled;
    let base_2_0 = compile_ok(&with_version(&fixture(), "2.0.0")).compiled;
    let installed = [base_1_0, base_1_2.clone(), base_2_0];

    let pack = compile_with(&expansion("^1.0"), &installed)
        .unwrap()
        .compiled
        .pack;
    let pinned = &pack.dependencies[&PackId::new("lantern-vigil").unwrap()];
    assert_eq!(pinned.version.to_string(), "1.2.0");
    assert_eq!(pinned.fingerprint, base_1_2.fingerprint);
    assert_eq!(pinned.requires.to_string(), "^1.0");
}

#[test]
fn an_expansion_uses_its_dependency_s_teams_and_roles() {
    let installed = [compile_ok(&fixture()).compiled];
    let pack = compile_with(&expansion("^1"), &installed)
        .unwrap()
        .compiled
        .pack;
    assert_eq!(pack.roles[&role("lantern-thief")].team.as_str(), "shades");
    let setup = &pack.setups[&SetupId::new("thieves-night").unwrap()];
    assert!(setup.roles.contains(&role("watcher")));
}

#[test]
fn missing_and_unmatched_dependencies_are_reported() {
    let installed = [compile_ok(&fixture()).compiled];
    assert_eq!(
        compile_with(&expansion("^2"), &installed)
            .unwrap_err()
            .0
            .first()
            .unwrap()
            .to_string(),
        "pack.yaml:8:18: error: no installed version of `lantern-vigil` matches `^2` \
         (installed: 1.0.0)"
    );
    assert_eq!(
        compile_with(&expansion("^1"), &[])
            .unwrap_err()
            .0
            .first()
            .unwrap()
            .to_string(),
        "pack.yaml:8:18: error: pack `lantern-vigil` isn't installed"
    );
}

#[test]
fn a_pack_can_t_redefine_its_dependency_s_roles() {
    let installed = [compile_ok(&fixture()).compiled];
    let mut files = expansion("^1");
    put(&mut files, "roles/watcher.yaml", "team: shades\n");
    let text = text(&files, "i18n/en.ftl") + "role-watcher = Watcher\n";
    put(&mut files, "i18n/en.ftl", &text);
    assert_eq!(
        compile_with(&files, &installed).unwrap_err().to_string(),
        "roles/watcher.yaml: error: role `watcher` is already defined by `lantern-vigil`; a pack \
         can't silently change another pack's roles, so choose another name\n"
    );
}

/// Rules a pack shares: a preset, an ability the game holds, and a marker.
const SHARED: &str = "
presets:
  - name: veil
    params: { kind: { kind: expr } }
    template:
      id: template
      trigger: { act: { window: night } }
      body:
        - mark: { on: me, kind: veiled, value: { param: kind }, until: dawn }
game-abilities:
  - ability:
      id: veils-hide
      trigger:
        static:
          query: defence
          filter: { has: { on: { field: { of: arg, field: '0' } }, kind: veiled } }
          value: { int: 1 }
decls:
  markers: { veiled: { stacks: false } }
";

const HIDE: &str = "
team: shades
abilities:
  - preset: { id: hide, preset: veil, args: { kind: { expr: { name: mist } } } }
";

#[test]
fn abilities_compile_with_their_presets_written_out() {
    let mut files = fixture();
    put(&mut files, "rules/veils.yaml", SHARED);
    put(&mut files, "roles/shade.yaml", HIDE);
    let pack = compile_ok(&files).compiled.pack;

    assert_eq!(pack.roles[&role("shade")].abilities, [name!("hide")]);
    let ids: Vec<&str> = pack.rules.abilities.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, ["hide", "veils-hide", "watch"]);
    assert_eq!(pack.rules.game_abilities, [name!("veils-hide")]);
    assert!(
        pack.rules.decls.markers.contains_key(&name!("veiled")),
        "{:?}",
        pack.rules.decls
    );

    let rules = pack.rules().unwrap();
    let shade = rules.role(&name!("shade")).unwrap();
    assert_eq!(shade.abilities, [name!("hide")]);
    assert_eq!(
        shade.facets[&name!("team")],
        Value::Name(name!("shades")),
        "abilities can read a role's team"
    );
}

#[test]
fn a_preset_and_the_same_ability_written_out_have_the_same_fingerprint() {
    let mut preset = fixture();
    put(&mut preset, "rules/veils.yaml", SHARED);
    put(&mut preset, "roles/shade.yaml", HIDE);
    let mut written = preset.clone();
    put(
        &mut written,
        "roles/shade.yaml",
        "team: shades\nabilities:\n  - ability:\n      id: hide\n      \
         trigger: { act: { window: night } }\n      \
         body: [{ mark: { on: me, kind: veiled, value: { name: mist }, until: dawn } }]\n",
    );
    assert_eq!(
        compile_ok(&preset).compiled.fingerprint,
        compile_ok(&written).compiled.fingerprint
    );
}

#[test]
fn a_mistake_in_an_ability_is_refused_where_the_ability_is() {
    let mut files = fixture();
    put(&mut files, "rules/veils.yaml", SHARED);
    put(&mut files, "rules/more-veils.yaml", SHARED);
    put(
        &mut files,
        "roles/shade.yaml",
        &HIDE.replace("preset: veil", "preset: viel"),
    );
    let watcher = text(&files, "roles/watcher.yaml");
    put(
        &mut files,
        "roles/watcher.yaml",
        &watcher.replace("about: { get: t }", "about: { get: who }"),
    );
    let errors = compile_err(&files);
    insta::assert_snapshot!("broken_abilities", errors.render(&files));
}

#[test]
fn an_ability_that_isnt_in_the_language_is_refused_at_its_line() {
    let mut files = fixture();
    let watcher = text(&files, "roles/watcher.yaml");
    put(
        &mut files,
        "roles/watcher.yaml",
        &watcher.replace("- tell:", "- whisper:"),
    );
    let errors = compile_err(&files).render(&files);
    assert!(errors.contains("whisper"), "{errors}");
    assert!(errors.contains("roles/watcher.yaml:8"), "{errors}");
}

/// The watcher's card in `lantern-vigil`, saying this instead, with these choices in its ability.
fn watcher(card: &str, pick: &str) -> String {
    let mut files = fixture();
    let said = "Each night, learns which team one player is on.";
    let words = text(&files, "i18n/en.ftl").replace(said, card);
    put(&mut files, "i18n/en.ftl", &words);
    let role = text(&files, "roles/watcher.yaml").replace("var: t,", pick);
    put(&mut files, "roles/watcher.yaml", &role);
    compile_ok(&files).warnings.to_string()
}

#[test]
fn a_card_that_says_might_of_information_that_must_be_is_a_warning() {
    let warned = watcher("Learns a player's team, which might be wrong.", "var: t,");
    assert!(warned.contains("card says \"might be wrong\""), "{warned}");
    assert!(warned.contains("i18n/en.ftl"), "{warned}");

    // Any other use of the word is only English.
    let warned = watcher("Learns a team. You might be glad of it.", "var: t,");
    assert!(!warned.contains("card says"), "{warned}");
}

#[test]
fn a_card_that_leaves_out_a_number_is_a_warning() {
    let two = "var: t, n: 2,";
    let warned = watcher("Learns the teams of some players.", two);
    assert!(warned.contains("the number 2"), "{warned}");
    for card in ["Learns the teams of two players.", "Pick 2, and learn."] {
        let warned = watcher(card, two);
        assert!(!warned.contains("the number"), "{warned}");
    }
}
