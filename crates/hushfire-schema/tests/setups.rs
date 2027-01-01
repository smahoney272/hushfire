//! A setup can add phases and exits to its pack's plan, and list the rules it shows
//! ([ADR 0031](../../../docs/adr/0031-setups-add-to-the-plan.md)), set module settings on the
//! pack's phases ([ADR 0036](../../../docs/adr/0036-setup-phase-settings.md)), and keep a pool of drop-in
//! roles for players who join mid-game
//! ([ADR 0034](../../../docs/adr/0034-drop-in-roles.md)).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] functions may panic too"
)]

mod common;

use common::{Files, compile_err, compile_ok, fixture, put, text, with_version};
use hushfire_engine::id::{Name, PhaseId};
use hushfire_engine::plan::{PhasePlan, Transition, Trigger};
use hushfire_engine::value::Value;
use hushfire_schema::pack::{CompiledPack, RoleId, SetupId};
use hushfire_schema::release::{Change, check};

fn phase(id: &str) -> PhaseId {
    PhaseId(Name::new(id).unwrap())
}

fn setup(id: &str) -> SetupId {
    SetupId::new(id).unwrap()
}

/// The fixture with a second setup, `long-watch`, written as `body`, and its name.
fn with_setup(body: &str) -> Files {
    let mut files = fixture();
    put(
        &mut files,
        "setups/long-watch.yaml",
        &format!("players: {{ min: 5, max: 7 }}\nroles: [lamplighter, watcher, shade]\n{body}"),
    );
    let en = text(&files, "i18n/en.ftl") + "setup-long-watch = Long watch\n";
    put(&mut files, "i18n/en.ftl", &en);
    files
}

/// A phase of the setup's own after each execution, and back to night from it.
const VIGIL: &str = "\
plan:
  phases:
    - id: vigil
      modules: [{ module: vote }]
      exits:
        - when: advance
          then: { to: night }
  exits:
    day:
      - when: { event: { module: vote, name: executed } }
        then: { to: vigil }
";

fn compiled(files: &Files) -> CompiledPack {
    compile_ok(files).compiled.pack
}

fn problems(files: &Files) -> String {
    compile_err(files).to_string()
}

#[test]
fn a_setup_plays_its_packs_plan_with_its_own_phases_and_exits() {
    let pack = compiled(&with_setup(VIGIL));
    let plan = pack.plan_for(&setup("long-watch")).unwrap();
    let vigil = plan.phase(&phase("vigil")).unwrap();
    assert_eq!(vigil.exits[0].to, Transition::To(phase("night")));
    // The setup's exit comes before the pack's own on the same event, so it's the one taken.
    let day = plan.phase(&phase("day")).unwrap();
    assert_eq!(day.exits[0].to, Transition::To(phase("vigil")));
    assert_eq!(
        day.exits.len(),
        pack.plan.phase(&phase("day")).unwrap().exits.len() + 1
    );

    // The pack's plan, and every other setup's, are as they were.
    assert!(pack.plan.phase(&phase("vigil")).is_none());
    assert_eq!(pack.plan_for(&setup("small-circle")).unwrap(), pack.plan);
    assert_eq!(pack.plan_for(&setup("no-such-setup")), None);
}

#[test]
fn a_setups_plan_is_checked_as_a_packs_is() {
    let unknown_event = VIGIL.replace("name: executed", "name: exploded");
    assert!(
        problems(&with_setup(&unknown_event)).contains("exploded"),
        "{}",
        problems(&with_setup(&unknown_event))
    );
    let unreachable = VIGIL.replace("then: { to: vigil }", "then: { to: night }");
    assert!(problems(&with_setup(&unreachable)).contains("vigil"));
    let clash = VIGIL.replace("- id: vigil", "- id: pause");
    assert!(
        problems(&with_setup(&clash)).contains("phase `pause` is already in the pack's plan"),
        "{}",
        problems(&with_setup(&clash))
    );
    let no_such_phase = VIGIL.replace("    day:\n", "    dusk:\n");
    assert!(
        problems(&with_setup(&no_such_phase))
            .contains("there's no phase `dusk` in the pack's plan"),
        "{}",
        problems(&with_setup(&no_such_phase))
    );
}

/// A game ability that rings a bell, which the pack declares as one of its events.
fn with_bell(files: &mut Files) {
    put(
        files,
        "rules/bell.yaml",
        "game-abilities:
  - ability:
      id: ring-the-bell
      trigger: { event: { event: death } }
      body: [{ emit: { event: bell } }]
decls:
  events: { bell: public }
",
    );
}

#[test]
fn an_exit_can_follow_an_event_the_packs_abilities_declare() {
    let ring = VIGIL.replace(
        "{ module: vote, name: executed }",
        "{ module: abilities, name: bell }",
    );
    let mut files = with_setup(&ring);
    with_bell(&mut files);
    let pack = compiled(&files);
    let plan = pack.plan_for(&setup("long-watch")).unwrap();
    let day = plan.phase(&phase("day")).unwrap();
    assert!(matches!(&day.exits[0].when, Trigger::Event { name, .. } if name.as_str() == "bell"));

    let undeclared = ring.replace("name: bell", "name: gong");
    let mut files = with_setup(&undeclared);
    with_bell(&mut files);
    assert!(problems(&files).contains("gong"));
}

#[test]
fn a_setup_lists_the_rules_it_shows_and_each_needs_its_text() {
    let mut files = with_setup("rules: [ring-the-bell]\n");
    with_bell(&mut files);
    let missing = problems(&files);
    assert!(
        missing.contains("rule-ring-the-bell") && missing.contains("to show rule `ring-the-bell`"),
        "{missing}"
    );
    let en = text(&files, "i18n/en.ftl") + "rule-ring-the-bell = A bell rings at each death.\n";
    put(&mut files, "i18n/en.ftl", &en);
    let pack = compiled(&files);
    let rules = &pack.setups[&setup("long-watch")].rules;
    assert_eq!(
        rules.iter().map(Name::as_str).collect::<Vec<_>>(),
        ["ring-the-bell"]
    );
    assert_eq!(
        pack.setups[&setup("small-circle")].rules,
        Vec::<Name>::new()
    );

    let mut files = with_setup("rules: [ring-the-gong]\n");
    with_bell(&mut files);
    assert!(
        problems(&files).contains("rule `ring-the-gong` isn't one of the game's abilities"),
        "{}",
        problems(&files)
    );
}

#[test]
fn changing_a_setups_phases_is_major_and_its_rules_minor() {
    let old = compiled(&with_setup(""));
    let new = compiled(&with_version(&with_setup(VIGIL), "2.0.0"));
    assert_eq!(
        check(&old, &new),
        Ok(vec![Change::SetupPlanChanged(setup("long-watch"))])
    );

    let mut files = with_version(&with_setup("rules: [ring-the-bell]\n"), "1.1.0");
    with_bell(&mut files);
    let en = text(&files, "i18n/en.ftl") + "rule-ring-the-bell = A bell rings at each death.\n";
    put(&mut files, "i18n/en.ftl", &en);
    let mut before = with_setup("");
    with_bell(&mut before);
    let changes = check(&compiled(&before), &compiled(&files)).unwrap();
    assert!(
        changes.contains(&Change::SetupChanged(setup("long-watch"))),
        "{changes:?}"
    );
}

#[test]
fn a_setup_without_additions_compiles_as_before() {
    let pack = compiled(&fixture());
    let json = serde_json::to_value(&pack.setups[&setup("small-circle")]).unwrap();
    assert!(
        json.get("plan").is_none() && json.get("rules").is_none() && json.get("drop-ins").is_none(),
        "{json}"
    );
}

/// The fixture with a `wayfarer` role that no setup deals, and `long-watch` written as `body`.
fn with_wayfarer(body: &str) -> Files {
    let mut files = with_setup(body);
    put(&mut files, "roles/wayfarer.yaml", "team: keepers\n");
    let en = text(&files, "i18n/en.ftl") + "role-wayfarer = Wayfarer\n";
    put(&mut files, "i18n/en.ftl", &en);
    files
}

fn ids(roles: &[RoleId]) -> Vec<&str> {
    roles.iter().map(RoleId::as_str).collect()
}

#[test]
fn a_setup_keeps_a_pool_of_drop_in_roles_apart_from_those_it_deals() {
    let pack = compiled(&with_wayfarer("drop-ins: [wayfarer]\n"));
    let watch = &pack.setups[&setup("long-watch")];
    assert_eq!(ids(&watch.drop_ins), ["wayfarer"]);
    assert_eq!(ids(&watch.roles), ["lamplighter", "watcher", "shade"]);
    assert_eq!(
        pack.setups[&setup("small-circle")].drop_ins,
        Vec::<RoleId>::new()
    );
}

#[test]
fn each_drop_in_is_a_known_role_listed_once_and_never_dealt() {
    let unknown = problems(&with_wayfarer("drop-ins: [wayfaring]\n"));
    assert!(
        unknown.contains("wayfaring") && unknown.contains("wayfarer"),
        "{unknown}"
    );
    let twice = problems(&with_wayfarer("drop-ins: [wayfarer, wayfarer]\n"));
    assert!(twice.contains("wayfarer"), "{twice}");
    let dealt = problems(&with_wayfarer("drop-ins: [watcher]\n"));
    assert!(
        dealt.contains("`watcher` is dealt at the start, so it can't also be a drop-in role"),
        "{dealt}"
    );
}

#[test]
fn changing_a_setups_drop_ins_is_minor() {
    let old = compiled(&with_wayfarer(""));
    let new = compiled(&with_version(
        &with_wayfarer("drop-ins: [wayfarer]\n"),
        "1.1.0",
    ));
    assert_eq!(
        check(&old, &new),
        Ok(vec![Change::SetupChanged(setup("long-watch"))])
    );
}

#[test]
fn changing_which_channels_a_setup_turns_off_is_minor() {
    let old = compiled(&with_wayfarer(""));
    let new = with_version(&with_wayfarer("channels: { dead: false }\n"), "1.1.0");
    assert_eq!(
        check(&old, &compiled(&new)),
        Ok(vec![Change::SetupChanged(setup("long-watch"))])
    );
}

#[test]
fn changing_how_a_setups_players_talk_in_private_is_minor_and_none_a_day_is_refused() {
    let old = compiled(&with_wayfarer(""));
    let new = "private-talk: { side-rooms-a-day: 2, narrator-reads: true }\n";
    let new = with_version(&with_wayfarer(new), "1.1.0");
    assert_eq!(
        check(&old, &compiled(&new)),
        Ok(vec![Change::SetupChanged(setup("long-watch"))])
    );
    // Turning side rooms off is how a setup has none.
    let none = problems(&with_wayfarer("private-talk: { side-rooms-a-day: 0 }\n"));
    assert!(none.contains("nonzero"), "{none}");
}

#[test]
fn changing_where_a_setup_lets_players_have_cameras_is_minor() {
    let old = compiled(&with_wayfarer(""));
    let new = "cameras: { not-in-square: true, paused-for-private-talk: true }\n";
    let new = compiled(&with_version(&with_wayfarer(new), "1.1.0"));
    assert_eq!(
        check(&old, &new),
        Ok(vec![Change::SetupChanged(setup("long-watch"))])
    );
    let wrong = problems(&with_wayfarer("cameras: { not-anywhere: true }\n"));
    assert!(wrong.contains("not-anywhere"), "{wrong}");
}

#[test]
fn changing_when_a_setup_offers_a_gone_players_seat_is_minor() {
    let old = compiled(&with_wayfarer(""));
    let new = with_version(&with_wayfarer("offers-seats-after: 5\n"), "1.1.0");
    assert_eq!(
        check(&old, &compiled(&new)),
        Ok(vec![Change::SetupChanged(setup("long-watch"))])
    );
    let at_once = problems(&with_wayfarer("offers-seats-after: 0\n"));
    assert!(at_once.contains("nonzero"), "{at_once}");
}

/// The pack's first night turned off, for this setup's games only.
const NO_FIRST_NIGHT: &str = "\
plan:
  settings:
    night:
      night-order: { first-night: false }
";

/// The settings `module` runs with in `phase` of `plan`, by name.
fn settings_of(plan: &PhasePlan, phase_id: &str, module: &str) -> Vec<(String, Value)> {
    let found = plan.phase(&phase(phase_id)).unwrap();
    let used = found
        .modules
        .iter()
        .find(|m| m.module.0.as_str() == module)
        .unwrap();
    used.settings
        .as_map()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.as_str().to_owned(), v.clone()))
        .collect()
}

#[test]
fn a_setup_sets_module_settings_on_the_packs_phases_over_the_packs_own() {
    let pack = compiled(&with_setup(NO_FIRST_NIGHT));
    let watch = pack.plan_for(&setup("long-watch")).unwrap();
    let wake = Value::List(vec![
        Value::Name(Name::new("shade").unwrap()),
        Value::Name(Name::new("watcher").unwrap()),
    ]);
    // Its own setting, and the pack's that it didn't give.
    assert_eq!(
        settings_of(&watch, "night", "night-order"),
        [
            ("first-night".to_owned(), Value::Bool(false)),
            ("wake".to_owned(), wake.clone()),
        ]
    );
    // The pack's plan, and every other setup's, are as they were.
    assert_eq!(
        settings_of(&pack.plan, "night", "night-order"),
        [
            ("first-night".to_owned(), Value::Bool(true)),
            ("wake".to_owned(), wake),
        ]
    );
    assert_eq!(pack.plan_for(&setup("small-circle")).unwrap(), pack.plan);
}

#[test]
fn a_setup_sets_settings_only_for_modules_the_packs_phases_run_and_each_is_checked() {
    let no_such_phase = problems(&with_setup(
        &NO_FIRST_NIGHT.replace("    night:", "    dusk:"),
    ));
    assert!(
        no_such_phase.contains("there's no phase `dusk` in the pack's plan"),
        "{no_such_phase}"
    );
    let not_run = problems(&with_setup(
        &NO_FIRST_NIGHT.replace("    night:", "    day:"),
    ));
    assert!(
        not_run.contains("`day` doesn't run the module `night-order`"),
        "{not_run}"
    );
    let unknown = problems(&with_setup(
        &NO_FIRST_NIGHT.replace("first-night", "first-nite"),
    ));
    assert!(
        unknown.contains("there's no setting first-nite"),
        "{unknown}"
    );
}

#[test]
fn a_setup_with_settings_keeps_them_in_its_canonical_form() {
    let pack = compiled(&with_setup(NO_FIRST_NIGHT));
    let json = serde_json::to_value(&pack.setups[&setup("long-watch")]).unwrap();
    assert!(json["plan"].get("settings").is_some(), "{json}");
}

#[test]
fn changing_a_setups_settings_is_major() {
    let old = compiled(&with_setup(""));
    let new = compiled(&with_version(&with_setup(NO_FIRST_NIGHT), "2.0.0"));
    assert_eq!(
        check(&old, &new),
        Ok(vec![Change::SetupPlanChanged(setup("long-watch"))])
    );
}

/// The day ends only when the day's voting ends, by its timer or by the
/// Narrator: an execution no longer ends it.
const LONG_DAY: &str = "\
plan:
  replace-exits:
    day:
      - when: { event: { module: vote, name: team-won } }
        then: end
      - when: { event: { module: vote, name: voting-ended } }
        then: { to: night }
      - when: { deadline: day-timer }
        then: { to: night }
      - when: advance
        then: { interrupt: pause }
";

fn waits_on(plan: &PhasePlan, phase_id: &str) -> Vec<String> {
    let found = plan.phase(&phase(phase_id)).unwrap();
    found
        .exits
        .iter()
        .map(|exit| match &exit.when {
            Trigger::Event { name, .. } => name.as_str().to_owned(),
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn a_setup_can_replace_a_packs_phase_exits() {
    let pack = compiled(&with_setup(LONG_DAY));
    let watch = pack.plan_for(&setup("long-watch")).unwrap();
    let day = waits_on(&watch, "day");
    assert_eq!(day.len(), 4, "{day:?}");
    assert_eq!(day[..2], ["team-won", "voting-ended"]);
    assert!(!day.contains(&"executed".to_owned()), "{day:?}");
    // The pack's plan, and every other setup's, are as they were.
    assert!(waits_on(&pack.plan, "day").contains(&"executed".to_owned()));
    assert_eq!(pack.plan_for(&setup("small-circle")).unwrap(), pack.plan);
    // It's kept in the setup's canonical form.
    let json = serde_json::to_value(&pack.setups[&setup("long-watch")]).unwrap();
    assert!(json["plan"].get("replace-exits").is_some(), "{json}");
}

#[test]
fn a_setups_replacing_exits_are_checked_as_a_packs_are() {
    let no_such_phase = problems(&with_setup(&LONG_DAY.replace("    day:", "    dusk:")));
    assert!(
        no_such_phase
            .contains("there's no phase `dusk` in the pack's plan to replace the exits of"),
        "{no_such_phase}"
    );
    let unknown_event = problems(&with_setup(&LONG_DAY.replace("voting-ended", "exploded")));
    assert!(unknown_event.contains("exploded"), "{unknown_event}");
    // With no way out of the day but the Narrator's pause, the game can never end.
    let stuck = "plan:\n  replace-exits:\n    day:\n      - when: advance\n        then: { interrupt: pause }\n";
    let stuck = problems(&with_setup(stuck));
    assert!(
        stuck.contains("the game can't end from phase day"),
        "{stuck}"
    );
    // A phase's exits are added to or replaced, not both.
    let both = format!(
        "{LONG_DAY}  exits:\n    day:\n      - when: {{ event: {{ module: vote, name: executed }} }}\n        then: {{ to: night }}\n"
    );
    let both = problems(&with_setup(&both));
    assert!(
        both.contains("`day` has exits added and replaced"),
        "{both}"
    );
}

#[test]
fn changing_a_setups_replacing_exits_is_major() {
    let old = compiled(&with_setup(""));
    let new = compiled(&with_version(&with_setup(LONG_DAY), "2.0.0"));
    assert_eq!(
        check(&old, &new),
        Ok(vec![Change::SetupPlanChanged(setup("long-watch"))])
    );
}
