//! Folk Werewolf's pack: its setups, and the mistakes the compiler finds in packs like it.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod packs;

use std::collections::BTreeMap;

use hushfire_engine::id::Name;
use hushfire_engine::name;
use hushfire_stdlib::setup::config::{Category, Constraint, RoleId};
use hushfire_stdlib::setup::seating::Shape;

use hushfire_games::pack::{self, setup_config};
use hushfire_schema::compile::Output;
use hushfire_schema::diagnostic::Diagnostics;
use hushfire_schema::narrator::RunBy;
use packs::game;

const SETUP: &str = "village-green";
const WISE_WOMAN: &str = "wise-woman";

fn files() -> BTreeMap<String, Vec<u8>> {
    packs::files("official/werewolf")
}

fn compile_pack() -> Result<Output, Diagnostics> {
    pack::compile_files(&files())
}

#[test]
fn the_pack_compiles_without_warnings() {
    let output = compile_pack().unwrap_or_else(|errors| panic!("{errors}"));
    assert!(output.warnings.0.is_empty(), "{}", output.warnings);
}

#[test]
fn the_game_builds_for_every_table_size_the_setup_allows() {
    for seats in 5..=15 {
        game("werewolf", seats);
        game("werewolf-wise-woman", seats);
    }
}

#[test]
fn the_wise_woman_is_dealt_only_in_her_own_setup() {
    let pack = compile_pack().unwrap().compiled.pack;
    let wise = RoleId(name!("wise-woman"));
    let usual = setup_config(&pack, SETUP).unwrap();
    assert!(
        usual.role(&wise).is_none(),
        "the village green is as it was"
    );
    let config = setup_config(&pack, WISE_WOMAN).unwrap();
    assert_eq!(config.roles.len(), 6);
    assert_eq!(
        config.role(&wise).unwrap().category,
        Category(name!("village"))
    );
    config.check().unwrap();
}

#[test]
fn the_setup_reads_every_row_and_role() {
    let pack = compile_pack().unwrap().compiled.pack;
    let config = setup_config(&pack, SETUP).unwrap();
    assert_eq!(config.roles.len(), 5);
    assert_eq!(config.counts.0.len(), 11);
    assert_eq!(
        config.counts.row(7).unwrap()[&Category(name!("werewolves"))],
        2
    );
    config.check().unwrap();
}

#[test]
fn a_setup_can_set_constraints_seating_and_what_players_learn() {
    let mut files = files();
    files.insert(
        "setups/village-green.yaml".to_owned(),
        b"players: { min: 5, max: 5 }\nroles: [villager, werewolf, seer, protector, hunter]\n\
          settings:\n  max-copies: { villager: 3 }\n  \
          counts: [{ players: 5, village: 4, werewolves: 1 }]\n  \
          constraints: [{ required: seer }, { excludes: [protector, hunter] }]\n  \
          shape: row\n  \
          seat-rules: [{ not-at-end: { role: werewolf } }]\n  \
          knows: [{ who: { team: werewolves }, learns: { role: seer }, fact: team, \
          players-at-least: 5 }]\n  \
          bluffs: { to: { team: werewolves }, count: 2, from: [village] }\n  \
          believes: { villager: village }\n  \
          marks: [{ role: seer, mark: decoy, on: { team: village } }]\n"
            .to_vec(),
    );
    let pack = pack::compile_files(&files)
        .unwrap_or_else(|errors| panic!("{errors}"))
        .compiled
        .pack;
    let config = setup_config(&pack, SETUP).unwrap();
    assert_eq!(config.constraints.len(), 2);
    assert_eq!(config.shape, Shape::Row);
    assert_eq!(config.seat_rules.len(), 1);
    assert_eq!(config.knows[0].players_at_least, Some(5));
    assert_eq!(config.bluffs.as_ref().map(|b| b.count), Some(2));
    assert_eq!(
        config.believes.get(&RoleId(name!("villager"))),
        Some(&Category(name!("village")))
    );
    assert_eq!(config.marks[0].mark, name!("decoy"));
    config.check().unwrap();
}

#[test]
fn a_mistake_in_a_setups_knowledge_stops_the_pack_compiling() {
    let path = "setups/village-green.yaml";
    for (to, problem) in [
        (
            "constraints: [{ required: ghost }]",
            "role ghost isn't in the role list",
        ),
        ("constraints: [{ require: seer }]", "constraints"),
        ("knows: [{ who: { team: werewolves } }]", "knows"),
    ] {
        let problems = broken(path, "max-copies", &format!("{to}\n  max-copies"));
        assert!(problems[0].contains(problem), "{to}: {problems:?}");
    }
}

#[test]
fn a_mistake_in_a_channel_stops_the_pack_compiling() {
    let path = "rules/channels.yaml";
    for (from, to, problem) in [
        (
            "team: werewolves",
            "team: ghosts",
            "channel werewolves is wrong: there's no team `ghosts`",
        ),
        (
            "who: [the-dead]",
            "who: [{ role: ghost }]",
            "channel dead is wrong: there's no role `ghost`",
        ),
        (
            "when: night",
            "when: { phases: [night, witching-hour] }",
            "channel werewolves is wrong: there's no phase `witching-hour`",
        ),
        ("dead: {", "ghosts: {", "channel-ghosts"),
        ("the-dead", "the-ded", "the-ded"),
    ] {
        let problems = broken(path, from, to);
        assert!(problems[0].contains(problem), "{to}: {problems:?}");
    }
}

#[test]
fn a_setup_turns_off_only_channels_the_game_has_and_never_a_line_to_the_narrator() {
    let path = "setups/village-green.yaml";
    let with = |channels: &str| format!("channels: {channels}\nsettings:");
    for channel in ["narrator", "attic"] {
        let problems = broken(path, "settings:", &with(&format!("{{ {channel}: false }}")));
        let problem = format!("can't turn channel `{channel}` on or off");
        assert!(problems[0].contains(&problem), "{problems:?}");
    }
    let mut files = files();
    let own = String::from_utf8(files[path].clone()).unwrap();
    let off = own.replacen("settings:", &with("{ dead: false }"), 1);
    files.insert(path.to_owned(), off.into_bytes());
    let pack = pack::compile_files(&files).unwrap().compiled.pack;
    let rules = pack::rules_for(&pack, SETUP).unwrap();
    assert_eq!(rules.turns(&name!("dead")), Some(false));
    assert_eq!(rules.turns(&name!("square")), None);
}

#[test]
fn the_setup_takes_each_role_s_category_and_count_changes_from_the_pack() {
    let mut files = files();
    let edit = |files: &mut BTreeMap<String, Vec<u8>>, path: &str, from: &str, to: &str| {
        let text = String::from_utf8(files[path].clone()).unwrap();
        assert!(text.contains(from), "{path}");
        files.insert(path.to_owned(), text.replacen(from, to, 1).into_bytes());
    };
    edit(
        &mut files,
        "pack.yaml",
        "teams: [village, werewolves]",
        "teams: [village, werewolves]\ncategories: [folk, watchers]",
    );
    edit(
        &mut files,
        "roles/villager.yaml",
        "team: village",
        "team: village\ncategory: folk",
    );
    for role in ["seer", "protector"] {
        let path = format!("roles/{role}.yaml");
        edit(
            &mut files,
            &path,
            "team: village",
            "team: village\ncategory: watchers",
        );
    }
    edit(
        &mut files,
        "roles/hunter.yaml",
        "team: village",
        "team: village\ncategory: folk\nadjusts:\n  - { folk: 1, watchers: -1 }\n  \
         - { folk: -1, watchers: 1 }",
    );
    edit(
        &mut files,
        "i18n/en.ftl",
        "setup-village-green",
        "category-folk = Folk\ncategory-watchers = Watchers\nsetup-village-green",
    );
    files.insert(
        "setups/village-green.yaml".to_owned(),
        b"players: { min: 5, max: 5 }\nroles: [villager, werewolf, seer, protector, hunter]\n\
          settings:\n  max-copies: { villager: 3 }\n  \
          counts: [{ players: 5, folk: 2, watchers: 2, werewolves: 1 }]\n"
            .to_vec(),
    );
    let pack = pack::compile_files(&files)
        .unwrap_or_else(|errors| panic!("{errors}"))
        .compiled
        .pack;
    let config = setup_config(&pack, SETUP).unwrap();
    let role = |id: &str| config.roles.iter().find(|r| r.id.0.as_str() == id).unwrap();
    assert_eq!(role("seer").category, Category(name!("watchers")));
    assert_eq!(role("werewolf").category, Category(name!("werewolves")));
    assert!(role("hunter").needs_a_pick());
    assert_eq!(
        role("hunter").adjusts[0],
        BTreeMap::from([
            (Category(name!("folk")), 1),
            (Category(name!("watchers")), -1)
        ])
    );
}

/// The problems found in the pack after a change to one of its files.
fn broken(path: &str, from: &str, to: &str) -> Vec<String> {
    let mut files = files();
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from));
    files.insert(path.to_owned(), text.replacen(from, to, 1).into_bytes());
    let problems = pack::compile_files(&files).unwrap_err();
    problems.0.iter().map(ToString::to_string).collect()
}

/// A pack whose games the rules can run says how each phase ends without a Narrator.
#[test]
fn a_game_that_could_stall_without_a_narrator_is_refused() {
    let stalls = |from, to, phase: &str| {
        let problems = broken("pack.yaml", from, to);
        let named = format!("nothing is sure to end `{phase}`");
        assert!(
            problems.iter().any(|p| p.contains(&named)),
            "{phase}: {problems:?}"
        );
        // The wise woman's games always have a Narrator, so nothing is wrong with them.
        assert!(problems.iter().all(|p| p.contains("village-green")));
    };
    stalls("    vote: { seconds: 90 }", "    vote: {}", "voting");
    stalls(
        "    night-order: { seconds: 30, parallel: true }",
        "    night-order: {}",
        "night",
    );
    stalls(
        ", review: false, seconds: 60 }",
        ", review: false }",
        "setup",
    );
    // The day's clock is what ends the discussion.
    let day = "          settings: { deadline: day-timer, seconds: 300 }";
    stalls(day, "          settings: {}", "discussion");

    let reviewed = broken(
        "pack.yaml",
        "review: false, seconds",
        "review: true, seconds",
    );
    assert!(
        reviewed.iter().any(|p| p.contains("reviews the deal")),
        "{reviewed:?}"
    );
    let asked = broken(
        "setups/wise-woman.yaml",
        "narrator: needed",
        "narrator: optional",
    );
    assert!(
        asked
            .iter()
            .any(|p| p.contains("needs a Narrator's judgement")),
        "{asked:?}"
    );
}

/// A modifier is checked with every setup, alone and with each other, and blamed for what it breaks.
#[test]
fn a_modifier_that_breaks_a_game_is_refused() {
    let broken = |modifiers: &[(&str, &str)]| {
        let mut files = files();
        let mut words = String::from_utf8(files["i18n/en.ftl"].clone()).unwrap();
        for (id, settings) in modifiers {
            let source = format!("settings:\n  {settings}\n");
            files.insert(format!("modifiers/{id}.yaml"), source.into_bytes());
            words = format!("{words}modifier-{id} = {id}\n    .help = Something.\n");
        }
        files.insert("i18n/en.ftl".to_owned(), words.into_bytes());
        let problems = pack::compile_files(&files).unwrap_err();
        let problems = problems.0.into_iter();
        problems
            .map(|p| (p.file.clone(), p.to_string()))
            .collect::<Vec<_>>()
    };
    let blamed = |found: &[(String, String)], file: &str, why: &str| {
        let right = |(at, what): &(String, String)| at == file && what.contains(why);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(right(&found[0]), "{found:?}");
    };
    // The Narrator could look over the deal, but a game without one would wait for ever.
    let found = broken(&[("reviewed", "setup: { setup: { review: true } }")]);
    blamed(&found, "modifiers/reviewed.yaml", "reviews the deal");
    let found = broken(&[("odd", "voting: { vote: { order: sideways } }")]);
    blamed(&found, "modifiers/odd.yaml", "order");
}

/// A setup can name two roles that work badly together, and the pack can say why.
#[test]
fn a_setup_can_warn_about_roles_that_clash() {
    let path = "setups/village-green.yaml";
    let mut files = files();
    let setup = String::from_utf8(files[path].clone()).unwrap();
    let clashes = "settings:\n  constraints: [{ clashes: [protector, hunter] }]\n";
    let setup = setup.replacen("settings:\n", clashes, 1);
    files.insert(path.to_owned(), setup.into_bytes());
    let words = String::from_utf8(files["i18n/en.ftl"].clone()).unwrap();
    let words = format!("{words}clash-protector-hunter = The Hunter seldom gets a shot.\n");
    files.insert("i18n/en.ftl".to_owned(), words.into_bytes());
    let output = pack::compile_files(&files).unwrap_or_else(|errors| panic!("{errors}"));
    assert_eq!(output.warnings.to_string(), "");
    let config = setup_config(&output.compiled.pack, SETUP).unwrap();
    let [protector, hunter] = ["protector", "hunter"].map(|r| RoleId(Name::new(r).unwrap()));
    assert_eq!(config.constraints, [Constraint::Clashes(protector, hunter)]);
    // A role the setup doesn't have is refused.
    let wrong = "constraints: [{ clashes: [protector, ghost] }]\n  max-copies";
    let problems = broken(path, "max-copies", wrong);
    assert!(problems.iter().any(|p| p.contains("ghost")), "{problems:?}");
}

/// The table is told of every state, so each needs its words.
#[test]
fn a_state_a_pack_declares_needs_its_words() {
    let path = "rules/channels.yaml";
    let states = "decls:\n  states:\n    hoarse: { withholds: [write] }";
    let problems = broken(path, "decls:", states);
    let missing = |key: &str| problems.iter().any(|p| p.contains(&format!("`{key}`")));
    assert!(missing("state-hoarse"), "{problems:?}");
    assert!(missing("announced-state-hoarse"), "{problems:?}");
    let wrong = "decls:\n  states:\n    hoarse: { withholds: [breathing] }";
    assert_ne!(broken(path, "decls:", wrong), [] as [String; 0]);
}

/// Games are built only the ways their setup allows.
#[test]
fn a_setup_says_whether_its_games_have_a_narrator() {
    let pack = compile_pack().unwrap().compiled.pack;
    let builds = |setup, by: RunBy| pack::build_played(&pack, setup, 6, &by.into()).is_ok();
    assert!(builds(SETUP, RunBy::Narrator));
    assert!(builds(SETUP, RunBy::Rules));
    assert!(builds(WISE_WOMAN, RunBy::Narrator));
    assert!(!builds(WISE_WOMAN, RunBy::Rules));

    let mut files = files();
    let text = String::from_utf8(files["pack.yaml"].clone()).unwrap();
    let never = text.replace("narrator: optional", "narrator: never");
    files.insert("pack.yaml".to_owned(), never.into_bytes());
    let pack = pack::compile_files(&files).unwrap().compiled.pack;
    assert!(pack::build_played(&pack, SETUP, 6, &RunBy::Rules.into()).is_ok());
    assert!(pack::build_played(&pack, SETUP, 6, &RunBy::Narrator.into()).is_err());
}

/// An ability may listen to what the vote raises, and intercept a vote's result.
#[test]
fn abilities_can_hear_the_vote() {
    const SHOT: &str = "roles/hunter.yaml";
    let fine = "      body:\n        - kill: { target: { field: { of: event, field: by } }, cause: execution }\n";
    for trigger in [
        "{ event: { event: nomination } }",
        "{ event: { event: ballot } }",
        "{ event: { event: voting-ended } }",
        "{ intercept: { event: vote-closed } }",
    ] {
        let mut files = files();
        let text = String::from_utf8(files[SHOT].clone()).unwrap();
        let start = text.find("      trigger:").unwrap();
        let changed = format!("{}      trigger: {trigger}\n{fine}", &text[..start]);
        files.insert(SHOT.to_owned(), changed.into_bytes());
        let problems: Vec<String> = match pack::compile_files(&files) {
            Ok(_) => Vec::new(),
            Err(problems) => problems.0.iter().map(ToString::to_string).collect(),
        };
        assert!(
            !problems.iter().any(|p| p.contains("nothing raises")),
            "{trigger}: {problems:?}"
        );
    }
}

#[test]
fn abilities_can_end_the_game_and_change_who_won() {
    const SHOT: &str = "roles/hunter.yaml";
    for (trigger, body) in [
        (
            "{ event: { event: death } }",
            "- win: { who: { of: [{ name: pack }] }, result: win }",
        ),
        ("{ intercept: { event: team-won } }", "- cancel"),
    ] {
        let mut files = files();
        let text = String::from_utf8(files[SHOT].clone()).unwrap();
        let start = text.find("      trigger:").unwrap();
        let changed = format!(
            "{}      trigger: {trigger}\n      body:\n        {body}\n",
            &text[..start]
        );
        files.insert(SHOT.to_owned(), changed.into_bytes());
        let problems: Vec<String> = match pack::compile_files(&files) {
            Ok(_) => Vec::new(),
            Err(problems) => problems.0.iter().map(ToString::to_string).collect(),
        };
        assert!(
            !problems
                .iter()
                .any(|p| p.contains("nothing raises") || p.contains("no module")),
            "{trigger}: {problems:?}"
        );
    }
}

#[test]
fn a_role_can_act_by_day() {
    let mut files = files();
    let hunter = String::from_utf8(files["roles/hunter.yaml"].clone()).unwrap();
    let aim = "  # Once, by day, takes aim in front of everyone. Anyone may claim to.
  - ability:
      id: take-aim
      trigger: { act: { window: voting, claim: hunter } }
      options: { limit: { uses: 1 } }
      body:
        - pick: { var: player, from: { players: null } }
        - kill: { target: { get: player }, cause: hunter }
";
    files.insert(
        "roles/hunter.yaml".to_owned(),
        format!("{hunter}{aim}").into_bytes(),
    );
    let unused = match pack::compile_files(&files) {
        Ok(_) => Vec::new(),
        Err(problems) => problems.0.iter().map(ToString::to_string).collect(),
    };
    assert!(
        unused
            .iter()
            .any(|p| p.contains("no phase gives anyone a turn")),
        "{unused:?}"
    );
    let plan = String::from_utf8(files["pack.yaml"].clone()).unwrap();
    let actions = "        - module: day-actions
          settings: { actions: [{ ability: take-aim }], reveal: role }
        - module: vote
";
    let plan = plan.replacen("        - module: vote\n", actions, 1);
    files.insert("pack.yaml".to_owned(), plan.into_bytes());
    let output = pack::compile_files(&files).unwrap_or_else(|errors| panic!("{errors}"));
    assert!(output.warnings.0.is_empty(), "{}", output.warnings);
}

#[test]
fn a_mistake_in_any_modules_settings_stops_the_pack_compiling() {
    for (from, to, problem) in [
        (
            "needed: plurality",
            "neded: plurality",
            "neded isn't a setting",
        ),
        (
            "seconds: 300",
            "seconds: soon",
            "seconds must be a whole number",
        ),
        ("when: none-left", "when: none", "when must be"),
        ("acts: together", "acts: all", "setting acts can't be all"),
        (
            "{ ability: parting-shot, reveal: role }",
            "{ reveal: role }",
            "ability must be set",
        ),
        ("review: true", "review: false", "deal needs review"),
    ] {
        let problems = broken("pack.yaml", from, to);
        assert!(problems[0].contains(problem), "{problems:?}");
    }
}

#[test]
fn a_mistake_in_a_setups_settings_stops_the_pack_compiling() {
    let path = "setups/village-green.yaml";
    let problems = broken(path, "max-copies", "max-copy");
    assert_eq!(
        problems,
        [
            "setups/village-green.yaml: error: the setup's settings are wrong: \
          there's no setting max-copy"
        ]
    );
}

#[test]
fn an_ability_the_modules_cant_play_stops_the_pack_compiling() {
    const HUNT: &str = "roles/werewolf.yaml";
    const SHOT: &str = "roles/hunter.yaml";
    for (path, from, to, problem) in [
        (
            HUNT,
            "window: night",
            "window: noon",
            "hunt can't be played: no phase gives",
        ),
        (
            HUNT,
            "visit: true",
            "by: { team: { name: werewolves } }",
            "hunt asks someone other than its holder or the Narrator",
        ),
        (
            SHOT,
            "from: { players: null }",
            "from: { roles: {} }",
            "parting-shot asks for something other than one seat",
        ),
        (
            HUNT,
            "      body:",
            "      options: { limit: { uses: 1 } }\n      body:",
            "hunt has a limit on its uses",
        ),
        (
            HUNT,
            "- kill:",
            "- after: { when: { step: late }, body: [] }\n        - kill:",
            "no module runs `after` yet",
        ),
        (
            SHOT,
            "window: any",
            "window: night",
            "parting-shot can't be used in this phase",
        ),
        (
            SHOT,
            "id: parting-shot",
            "id: last-words",
            "there's no ability parting-shot",
        ),
        (
            SHOT,
            "trigger: { act: { window: any } }",
            "trigger: { event: { event: eclipse } }",
            "nothing raises eclipse",
        ),
        (
            HUNT,
            "trigger: { act: { window: night } }",
            "trigger: { event: { event: death } }",
            "it asks for a choice outside a turn",
        ),
    ] {
        let problems = broken(path, from, to);
        assert!(problems.iter().any(|p| p.contains(problem)), "{problems:?}");
    }
}
