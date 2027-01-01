//! Fenlight's pack: its scripts, and what a setup's plan and settings can do.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod packs;

use std::collections::BTreeMap;

use hushfire_engine::id::{BatchIndex, PhaseId};
use hushfire_engine::language::information::Policy;
use hushfire_engine::name;
use hushfire_engine::rng::{DetRng, Seed};
use hushfire_stdlib::setup::composition::draw;
use hushfire_stdlib::setup::config::{Category, RoleId};

use hushfire_games::pack::{self, setup_config};
use hushfire_schema::compile::Output;
use hushfire_schema::diagnostic::Diagnostics;
use packs::game;

const LOW_TIDE: &str = "low-tide";
const LONG_NIGHT: &str = "long-night";

fn files() -> BTreeMap<String, Vec<u8>> {
    packs::files("conformance/fenlight")
}

fn compile_pack() -> Result<Output, Diagnostics> {
    pack::compile_files(&files())
}

#[test]
fn a_game_plays_the_phases_its_setup_adds_and_no_other_setups() {
    let pack = compile_pack().unwrap().compiled.pack;
    let powder = PhaseId(name!("powder"));
    let long_night = pack::build(&pack, LONG_NIGHT, 7).unwrap();
    assert!(long_night.plan().phase(&powder).is_some());
    let low_tide = pack::build(&pack, LOW_TIDE, 7).unwrap();
    assert!(low_tide.plan().phase(&powder).is_none());
    assert_eq!(low_tide.plan().phases.len(), pack.plan.phases.len());
}

#[test]
fn a_game_uses_its_setups_information_policies() {
    let mut files = files();
    let setup = files.get_mut("setups/low-tide.yaml").unwrap();
    setup.extend_from_slice(b"\ninformation: { policy: most-misleading }\n");
    let pack = pack::compile_files(&files).unwrap().compiled.pack;
    for (setup, policy) in [
        (LOW_TIDE, Policy::MostMisleading),
        (LONG_NIGHT, Policy::Random),
    ] {
        let rules = pack::rules_for(&pack, setup).unwrap();
        assert_eq!(rules.policy_for(&name!("anything")), policy, "{setup}");
    }
}

#[test]
fn an_ability_can_hear_what_the_narrators_secret_choices_decide() {
    let mut files = files();
    let role = "team: mire\ncategory: thrall\nabilities:\n  - ability:\n      id: hear-the-hands\n      trigger: { event: { event: duel-result } }\n      body: [{ set: { name: heard, scope: game, value: { lit: { bool: true } } } }]\n";
    files.insert("roles/listener.yaml".to_owned(), role.as_bytes().to_vec());
    let mut text = files["i18n/en.ftl"].clone();
    text.extend_from_slice(b"role-listener = Listener\n");
    files.insert("i18n/en.ftl".to_owned(), text);
    if let Err(problems) = pack::compile_files(&files) {
        panic!("{problems}");
    }
}

/// The Powder-keg's three are the Narrator's to choose, which only a phase whose secret
/// choices ask the Narrator can let them do.
#[test]
fn the_powder_kegs_three_need_a_narrator_asked_after_the_game_of_hands() {
    let asks = "      modules:\n        - module: choices\n          settings: { narrator-choices: ask }\n";
    for unasked in [
        "",
        "      modules:\n        - module: choices\n          settings: { narrator-choices: defaults }\n",
    ] {
        let mut files = files();
        let path = "setups/long-night.yaml";
        let text = String::from_utf8(files[path].clone()).unwrap();
        assert!(text.contains(asks));
        files.insert(
            path.to_owned(),
            text.replacen(asks, unasked, 1).into_bytes(),
        );
        let problems = pack::compile_files(&files).unwrap_err().to_string();
        assert!(
            problems
                .contains("the-powder-blows can't be played: it asks for a choice outside a turn"),
            "{problems}"
        );
    }
}

#[test]
fn a_games_plan_can_wait_on_what_its_abilities_raise() {
    let mut files = files();
    let mut setup = files["setups/low-tide.yaml"].clone();
    setup.extend_from_slice(b"plan:\n  phases:\n    - id: lull\n      exits:\n        - when: advance\n          then: { to: dusk }\n  exits:\n    day:\n      - when: { event: { module: abilities, name: death } }\n        then: { to: lull }\n");
    files.insert("setups/low-tide.yaml".to_owned(), setup);
    let pack = pack::compile_files(&files).unwrap().compiled.pack;
    let game = pack::build(&pack, LOW_TIDE, 7).unwrap();
    assert!(game.plan().phase(&PhaseId(name!("lull"))).is_some());
}

#[test]
fn low_tide_reads_its_counts_and_what_players_learn() {
    let pack = compile_pack().unwrap().compiled.pack;
    let config = setup_config(&pack, LOW_TIDE).unwrap();
    assert_eq!(config.roles.len(), 14);
    assert_eq!(config.counts.0.len(), 6);
    assert_eq!(config.knows.len(), 2);
    assert_eq!(config.knows[0].players_at_least, Some(7));
    assert_eq!(config.bluffs.as_ref().map(|b| b.count), Some(3));
    assert_eq!(
        config.believes.get(&RoleId(name!("sleepwalker"))),
        Some(&Category(name!("warden")))
    );
    assert_eq!(config.marks[0].mark, name!("decoy"));
    config.check().unwrap();
}

#[test]
fn the_tide_caller_brings_two_more_wanderers_and_two_fewer_wardens() {
    let pack = compile_pack().unwrap().compiled.pack;
    let config = setup_config(&pack, LOW_TIDE).unwrap();
    let category = |id: &RoleId| {
        config
            .roles
            .iter()
            .find(|r| &r.id == id)
            .map(|r| r.category.0.clone())
            .unwrap()
    };
    let mut seen = 0;
    for players in 5..=10_u16 {
        let row = config.counts.row(players).unwrap().clone();
        for seed in 0..64 {
            let mut rng = DetRng::for_batch(&Seed::from_u64(seed), BatchIndex(0));
            let drawn = draw(&config, players, &[], &BTreeMap::new(), &mut rng).unwrap();
            let count = |c: &str| {
                drawn
                    .roles
                    .iter()
                    .filter(|r| category(r).as_str() == c)
                    .count()
            };
            let tide = drawn.roles.iter().any(|r| r.0.as_str() == "tide-caller");
            let change = if tide { 2 } else { 0 };
            let expected =
                |c: &str| usize::from(row[&Category(hushfire_engine::id::Name::new(c).unwrap())]);
            assert_eq!(
                count("wanderer"),
                expected("wanderer") + change,
                "{players}: {drawn:?}"
            );
            assert_eq!(
                count("warden") + change,
                expected("warden"),
                "{players}: {drawn:?}"
            );
            seen += usize::from(tide);
        }
    }
    assert!(seen > 0, "no draw had the tide-caller");
}

#[test]
fn the_pack_compiles_without_warnings() {
    let output = compile_pack().unwrap_or_else(|errors| panic!("{errors}"));
    assert!(output.warnings.0.is_empty(), "{}", output.warnings);
}

#[test]
fn low_tide_builds_for_every_table_size_it_allows() {
    for seats in 5..=10 {
        game(LOW_TIDE, seats);
    }
}

#[test]
fn long_night_reads_its_roles_and_counts() {
    let pack = compile_pack().unwrap().compiled.pack;
    let config = setup_config(&pack, LONG_NIGHT).unwrap();
    assert_eq!(config.roles.len(), 15);
    assert_eq!(config.counts.0.len(), 6);
    assert_eq!(config.knows.len(), 2);
    assert_eq!(config.bluffs.as_ref().map(|b| b.count), Some(3));
    config.check().unwrap();
}

#[test]
fn long_night_offers_two_travellers_that_are_never_dealt() {
    let pack = compile_pack().unwrap().compiled.pack;
    let setup = &pack.setups[&hushfire_schema::pack::SetupId::new(LONG_NIGHT).unwrap()];
    let travellers: Vec<String> = setup.drop_ins.iter().map(ToString::to_string).collect();
    assert_eq!(travellers, ["peddler", "hangmans-mate"]);
    let config = setup_config(&pack, LONG_NIGHT).unwrap();
    assert!(
        config
            .roles
            .iter()
            .all(|role| !travellers.contains(&role.id.to_string())),
        "never dealt"
    );
}

#[test]
fn long_night_builds_for_every_table_size_it_allows() {
    for seats in 5..=10 {
        game(LONG_NIGHT, seats);
    }
}
