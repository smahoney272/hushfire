//! Game modifiers: rule changes someone starting a game can add
//! ([ADR 0080](../../../docs/adr/0080-game-modifiers.md)).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use std::collections::BTreeSet;
use std::fmt::Write as _;

use common::{Files, compile_err, compile_ok, fixture, put, text};
use hushfire_engine::id::{Name, PhaseId};
use hushfire_engine::name;
use hushfire_engine::value::Value;
use hushfire_schema::modifier::Played;
use hushfire_schema::narrator::RunBy;
use hushfire_schema::pack::{CompiledPack, SetupId};
use hushfire_schema::release::{Change, Level, changes};

const QUICK: &str = "settings:\n  day:\n    vote: { length: 60 }\n";
const SECRET: &str = "settings:\n  day:\n    vote: { ballots: secret }\n";

/// The fixture with these modifiers, each named and described.
fn with(modifiers: &[(&str, &str)]) -> Files {
    let mut files = fixture();
    let mut words = text(&files, "i18n/en.ftl");
    for (id, source) in modifiers {
        put(&mut files, &format!("modifiers/{id}.yaml"), source);
        writeln!(words, "modifier-{id} = {id}\n    .help = Something.").unwrap();
    }
    put(&mut files, "i18n/en.ftl", &words);
    files
}

fn compiled(modifiers: &[(&str, &str)]) -> CompiledPack {
    compile_ok(&with(modifiers)).compiled.pack
}

fn problems(modifiers: &[(&str, &str)]) -> String {
    compile_err(&with(modifiers)).to_string()
}

fn setup(pack: &CompiledPack) -> SetupId {
    pack.setups.keys().next().unwrap().clone()
}

fn named(ids: &[&str]) -> BTreeSet<Name> {
    ids.iter().map(|id| Name::new(*id).unwrap()).collect()
}

/// A setting of the vote by day in a game with these modifiers.
fn vote_setting(pack: &CompiledPack, ids: &[&str], key: &str) -> Option<Value> {
    let played = Played {
        by: RunBy::Narrator,
        modifiers: named(ids),
        ..Played::default()
    };
    let plan = pack.plan_played(&setup(pack), &played).unwrap();
    let day = plan.phase(&PhaseId(name!("day"))).unwrap();
    let vote = day.modules.iter().find(|m| m.module.0.as_str() == "vote");
    let settings = &vote.unwrap().settings;
    settings.get(&Name::new(key).unwrap()).cloned()
}

#[test]
fn a_modifier_changes_only_the_games_that_have_it() {
    let pack = compiled(&[("quick", QUICK), ("secret", SECRET)]);
    assert_eq!(vote_setting(&pack, &[], "length"), Some(Value::Int(300)));
    assert_eq!(vote_setting(&pack, &[], "ballots"), None);
    let quick = Some(Value::Int(60));
    assert_eq!(vote_setting(&pack, &["quick"], "length"), quick);
    let both = ["quick", "secret"];
    assert_eq!(vote_setting(&pack, &both, "length"), quick);
    let secret = Some(Value::Name(name!("secret")));
    assert_eq!(vote_setting(&pack, &both, "ballots"), secret);

    // A pack with none compiles as it did before there were any.
    assert!(!compile_ok(&fixture()).compiled.json.contains("modifiers"));
}

#[test]
fn a_modifier_goes_over_the_settings_for_games_without_a_narrator() {
    let mut files = with(&[("quick", QUICK)]);
    let own = text(&files, "pack.yaml");
    let timed = "\nnarrator: optional\nwithout-narrator:\n  day:\n    vote: { length: 90 }\nplan:";
    put(&mut files, "pack.yaml", &own.replacen("\nplan:", timed, 1));
    let pack = compile_ok(&files).compiled.pack;
    let length = |modifiers| {
        let by = RunBy::Rules;
        let plan = pack.plan_played(
            &setup(&pack),
            &Played {
                by,
                modifiers,
                ..Played::default()
            },
        );
        let day = plan.unwrap().phase(&PhaseId(name!("day"))).unwrap().clone();
        let vote = day.modules.iter().find(|m| m.module.0.as_str() == "vote");
        vote.unwrap().settings.get(&name!("length")).cloned()
    };
    assert_eq!(length(named(&[])), Some(Value::Int(90)));
    assert_eq!(length(named(&["quick"])), Some(Value::Int(60)));
}

#[test]
fn a_setup_takes_the_modifiers_that_are_for_it_and_go_together() {
    let slow = format!("excludes: [quick]\n{}", QUICK.replace("60", "900"));
    let own = format!("setups: [small-circle]\n{SECRET}");
    let pack = compiled(&[("quick", QUICK), ("slow", &slow), ("secret", &own)]);
    let id = setup(&pack);
    let takes = |ids: &[&str]| pack.takes(&id, &named(ids));
    assert!(takes(&[]));
    assert!(takes(&["quick", "secret"]));
    assert!(takes(&["slow", "secret"]));
    // One naming the other is enough, whichever is asked.
    let names = (name!("quick"), name!("slow"));
    let (quick, slow) = (&pack.modifiers[&names.0], &pack.modifiers[&names.1]);
    assert!(quick.excludes(&names.0, &names.1, slow));
    assert!(slow.excludes(&names.1, &names.0, quick));
    assert!(!takes(&["quick", "slow"]));
    assert!(!takes(&["nonesuch"]));
    let elsewhere = SetupId::new("elsewhere").unwrap();
    assert!(!pack.takes(&elsewhere, &named(&["secret"])));
    let offered = |setup| {
        let found = pack.modifiers_for(setup);
        found.map(|(id, _)| id.to_string()).collect::<Vec<_>>()
    };
    assert_eq!(offered(&id), ["quick", "secret", "slow"]);
    assert_eq!(offered(&elsewhere), ["quick", "slow"]);
}

#[test]
fn a_phase_a_modifier_times_keeps_that_time() {
    let mut files = with(&[("quick", "settings:\n  day:\n    vote: { seconds: 60 }\n")]);
    let own = text(&files, "pack.yaml");
    let timers = "\ntimers:\n  day: { module: vote, least: 30, most: 600, usual: 90 }\nplan:";
    put(&mut files, "pack.yaml", &own.replacen("\nplan:", timers, 1));
    let pack = compile_ok(&files).compiled.pack;
    let timed = |ids: &[&str]| {
        let played = Played {
            by: RunBy::Narrator,
            modifiers: named(ids),
            ..Played::default()
        };
        pack.timed_by(&setup(&pack), &played)
    };
    assert_eq!(timed(&[]), [].into());
    assert_eq!(timed(&["quick"]), [PhaseId(name!("day"))].into());
}

#[test]
fn a_modifier_that_makes_no_sense_is_refused() {
    let refused = |source: &str, why: &str| {
        let found = problems(&[("odd", source)]);
        assert!(found.contains(why), "{found}");
        assert!(found.contains("modifiers/odd.yaml"), "{found}");
    };
    refused("settings: {}\n", "`odd` changes nothing");
    refused(&format!("setups: [nowhere]\n{QUICK}"), "no setup `nowhere`");
    refused(
        &format!("excludes: [nonesuch]\n{QUICK}"),
        "no modifier `nonesuch`",
    );
    refused(
        "settings:\n  dusk:\n    vote: { length: 5 }\n",
        "the phase `dusk`",
    );
    refused(
        "settings:\n  day:\n    last-shot: { length: 5 }\n",
        "`last-shot`, which `day` doesn't run",
    );
}

#[test]
fn two_that_change_one_setting_have_to_exclude_each_other() {
    let slow = QUICK.replace("60", "900");
    let found = problems(&[("quick", QUICK), ("slow", &slow)]);
    assert!(found.contains("`quick` changes too"), "{found}");
    let slow = format!("excludes: [quick]\n{slow}");
    compiled(&[("quick", QUICK), ("slow", &slow)]);
}

#[test]
fn every_modifier_is_named_and_described() {
    let mut files = fixture();
    put(&mut files, "modifiers/quick.yaml", QUICK);
    let found = compile_err(&files).to_string();
    assert!(found.contains("modifier-quick"), "{found}");
    let words = text(&files, "i18n/en.ftl");
    let named = format!("{words}modifier-quick = Quick\n");
    put(&mut files, "i18n/en.ftl", &named);
    let found = compile_err(&files).to_string();
    assert!(found.contains("modifier-quick.help"), "{found}");
    let described = format!("{named}    .help = The day is short.\n");
    put(&mut files, "i18n/en.ftl", &described);
    compile_ok(&files);
}

#[test]
fn adding_a_modifier_is_minor_and_changing_or_removing_one_is_major() {
    let none = compiled(&[]);
    let quick = compiled(&[("quick", QUICK)]);
    let quicker = compiled(&[("quick", &QUICK.replace("60", "30"))]);
    let level = |old, new, change: Change| {
        let found = changes(old, new);
        assert!(found.contains(&change), "{found:?}");
        found[0].level()
    };
    let id = name!("quick");
    let added = Change::ModifierAdded(id.clone());
    assert_eq!(level(&none, &quick, added), Level::Minor);
    let changed = Change::ModifierChanged(id.clone());
    assert_eq!(level(&quick, &quicker, changed), Level::Major);
    let removed = Change::ModifierRemoved(id);
    assert_eq!(level(&quick, &none, removed), Level::Major);
}
