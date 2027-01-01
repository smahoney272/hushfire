//! The load-time checks, and the parts of the run the presets don't reach.

use serde_json::json;

use crate::event::Event;
use crate::id::{Name, SeatId};
use crate::layers::Subject;
use crate::name;
use crate::value::Value;
use crate::visibility::Viewer;

use super::super::check::CheckError;
use super::super::events::{self, CORE};
use super::super::rules::{Rules, RulesDef};
use super::{Table, name, presets, role, rules, seat};

fn compile(def: serde_json::Value) -> Result<Rules, Vec<CheckError>> {
    let mut def: RulesDef = serde_json::from_value(def).unwrap();
    def.presets.extend(presets());
    Rules::compile(def)
}

fn errors(def: serde_json::Value) -> Vec<CheckError> {
    compile(def).unwrap_err()
}

fn ability(id: &str, trigger: serde_json::Value, body: serde_json::Value) -> serde_json::Value {
    json!({ "ability": { "id": id, "trigger": trigger, "body": body } })
}

fn night() -> serde_json::Value {
    json!({ "phase": { "phase": "night" } })
}

#[test]
fn every_preset_compiles_on_its_own() {
    let def: RulesDef = serde_json::from_value(json!({})).unwrap();
    let mut def = def;
    def.presets = presets();
    assert!(Rules::compile(def).is_ok());
}

#[test]
fn presets_that_expand_into_each_other_are_refused() {
    let def = json!({
        "presets": [
            { "name": "a", "template": { "id": "t", "trigger": { "phase": { "phase": "night" } },
                "body": [{ "preset": { "preset": "b" } }] } },
            { "name": "b", "template": { "id": "t", "trigger": { "phase": { "phase": "night" } },
                "body": [{ "preset": { "preset": "a" } }] } },
        ],
    });
    assert!(matches!(errors(def)[..], [CheckError::PresetCycle(_)]));
}

#[test]
fn presets_used_as_steps_expand_in_place() {
    let def = json!({
        "presets": [
            { "name": "warn", "params": { "who": { "kind": "set" } }, "template": { "id": "t",
                "trigger": { "phase": { "phase": "night" } },
                "body": [{ "tell": { "to": { "param": "who" }, "fact": "warned", "value": { "int": 1 } } }] } },
        ],
        "roles": { "crier": role("good", "folk", &["cry"]) },
        "abilities": [ability("cry", night(), json!([
            { "preset": { "preset": "warn", "args": { "who": { "set": { "of": ["me"] } } } } },
            { "preset": { "preset": "warn", "args": { "who": { "set": { "of": ["me"] } } } } },
        ]))],
    });
    let rules = compile(def).unwrap();
    assert_eq!(rules.ability(&name!("cry")).unwrap().body.len(), 2);
    let mut t = Table::new(rules, &["crier"]);
    t.enter("night");
    assert_eq!(t.learned_fact(0, "warned").len(), 2);
}

#[test]
fn preset_arguments_are_checked() {
    let missing =
        errors(json!({ "abilities": [super::preset("x", "learn-one-of-two", json!({}))] }));
    assert!(
        matches!(missing[..], [CheckError::MissingArg(..)]),
        "{missing:?}"
    );
    let wrong = errors(json!({ "abilities": [super::preset("x", "learn-one-of-two",
        json!({ "kind": { "set": { "of": [] } } }))] }));
    assert!(
        matches!(wrong[..], [CheckError::WrongArgKind(..)]),
        "{wrong:?}"
    );
    let extra = errors(
        json!({ "abilities": [super::preset("x", "shield", json!({ "nope": { "expr": "me" } }))] }),
    );
    assert!(
        matches!(extra[..], [CheckError::UnexpectedArg(..)]),
        "{extra:?}"
    );
    let unknown = errors(json!({ "abilities": [super::preset("x", "nothing", json!({}))] }));
    assert!(
        matches!(unknown[..], [CheckError::UnknownPreset(..)]),
        "{unknown:?}"
    );
}

#[test]
fn cancel_and_rewrite_are_only_for_intercepts() {
    let e = errors(json!({ "abilities": [ability("x", night(), json!(["cancel"]))] }));
    assert!(
        matches!(e[..], [CheckError::RewriteOutsideIntercept(_)]),
        "{e:?}"
    );
}

#[test]
fn statics_have_no_steps() {
    let e = errors(json!({ "abilities": [ability(
        "x",
        json!({ "static": { "query": "defence", "value": { "int": 1 } } }),
        json!([{ "set": { "name": "n", "value": { "int": 1 } } }]),
    )] }));
    assert!(matches!(e[..], [CheckError::StaticWithBody(_)]), "{e:?}");
}

#[test]
fn a_used_ability_cant_use_another() {
    let e = errors(json!({ "abilities": [
        ability("outer", night(), json!([{ "use": { "ability": "inner", "actor": "me" } }])),
        ability("inner", night(), json!([{ "use": { "ability": "leaf", "actor": "me" } }])),
        ability("leaf", night(), json!([])),
    ] }));
    assert!(
        e.contains(&CheckError::NestedUse(name!("inner"), name!("outer"))),
        "{e:?}"
    );
}

#[test]
fn variables_must_be_bound_somewhere() {
    let e = errors(json!({ "abilities": [ability("x", night(), json!([
        { "kill": { "target": { "get": "nobody" } } }
    ]))] }));
    assert!(matches!(e[..], [CheckError::UnboundVariable(..)]), "{e:?}");
}

#[test]
fn raised_events_must_be_declared_and_not_shadow_language_events() {
    let e = errors(
        json!({ "abilities": [ability("x", night(), json!([{ "emit": { "event": "shout" } }]))] }),
    );
    assert!(matches!(e[..], [CheckError::UndeclaredEvent(..)]), "{e:?}");
    let e = errors(json!({ "decls": { "events": { "death": "public" } } }));
    assert!(matches!(e[..], [CheckError::ReservedEvent(_)]), "{e:?}");
}

#[test]
fn names_of_abilities_are_checked_everywhere() {
    let e = errors(json!({
        "roles": { "r": { "abilities": ["ghost"] } },
        "game-abilities": ["phantom"],
        "overrides": [{ "ability": "spectre", "when": "true", "patch": { "body": [] } }],
        "abilities": [
            ability("dup", night(), json!([])),
            ability("dup", night(), json!([])),
            ability("x", night(), json!([{ "grant": { "target": "me", "ability": { "name": "wraith" } } }])),
        ],
    }));
    assert_eq!(e.len(), 5, "{e:?}");
}

#[test]
fn trigger_loops_are_reported_but_allowed() {
    let r = compile(json!({ "abilities": [
        ability("raise", json!({ "event": { "event": "death" } }), json!([
            { "become": { "target": { "field": { "of": "event", "field": "victim" } },
                          "set": { "alive": { "lit": { "bool": true } } } } }
        ])),
        ability("strike", json!({ "event": { "event": "revived" } }), json!([
            { "kill": { "target": { "field": { "of": "event", "field": "seat" } } } }
        ])),
    ] }))
    .unwrap();
    let loops = &r.report().may_cascade;
    assert!(
        loops
            .iter()
            .any(|l| l.contains(&name!("death")) && l.contains(&name!("revived"))),
        "{loops:?}"
    );
}

#[test]
fn abilities_that_need_a_narrator_are_listed() {
    let r = compile(json!({ "abilities": [{ "ability": {
        "id": "judge", "trigger": { "phase": { "phase": "night" } },
        "options": { "requires-facilitator": true },
    } }] }))
    .unwrap();
    assert_eq!(r.report().needs_facilitator, vec![name!("judge")]);
}

/// Who sees each language event, by class.
#[test]
fn who_sees_each_language_event() {
    insta::assert_debug_snapshot!(
        CORE.iter()
            .map(|(n, c)| (n.as_str(), *c))
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_declared_falsifier_decides_the_false_values() {
    let r = rules(json!({
        "roles": { "counter": role("good", "folk", &["count"]), "villager": role("good", "folk", &[]) },
        "abilities": [ability("count", night(), json!([{ "tell": {
            "to": { "of": ["me"] }, "fact": "evil-count", "value": { "int": 1 }, "truth": "false",
        } }]))],
        "decls": { "falsifiers": { "evil-count": { "number": { "min": 5, "max": 6 } } } },
    }));
    let mut t = Table::new(r, &["counter", "villager"]);
    t.answer([Value::Int(6)]);
    t.enter("night");
    assert_eq!(t.prompts[0].options, vec![Value::Int(5), Value::Int(6)]);
    assert_eq!(t.prompts[0].kind, super::super::ast::PromptKind::FalseInfo);
    assert_eq!(t.learned_fact(0, "evil-count"), vec![Value::Int(6)]);
    assert_eq!(t.prompts[0].asked, super::super::run::Asked::Facilitator);
}

#[test]
fn a_new_role_entering_play_can_run_its_first_night_abilities() {
    let r = rules(json!({
        "roles": {
            "changer": role("good", "folk", &["change"]),
            "seer": role("good", "folk", &["first-look"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [
            ability("change", json!({ "act": { "window": "night" } }), json!([
                { "become": { "target": "me", "set": { "role": { "name": "seer" } }, "on-enter": "apply" } }
            ])),
            ability("first-look", json!({ "phase": { "phase": "night", "n": "first" } }), json!([
                { "tell": { "to": { "of": ["me"] }, "fact": "looked", "value": { "lit": { "bool": true } } } }
            ])),
        ],
    }));
    let mut t = Table::new(r, &["changer", "villager"]);
    t.enter("night");
    t.act(0, "change").unwrap();
    assert_eq!(t.learned_fact(0, "looked"), vec![Value::Bool(true)]);
}

#[test]
fn a_new_role_entering_play_is_owed_its_first_night_by_default() {
    let r = rules(json!({
        "roles": {
            "changer": role("good", "folk", &["change"]),
            "seer": role("good", "folk", &["first-look"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [
            ability("change", json!({ "act": { "window": "night" } }), json!([
                { "become": { "target": "me", "set": { "role": { "name": "seer" } } } }
            ])),
            ability("first-look", json!({ "phase": { "phase": "night", "n": "first" } }), json!([
                { "tell": { "to": { "of": ["me"] }, "fact": "looked", "value": { "lit": { "bool": true } } } }
            ])),
        ],
    }));
    let mut t = Table::new(r, &["changer", "villager"]);
    t.enter("night");
    t.act(0, "change").unwrap();
    assert_eq!(t.learned_fact(0, "looked"), Vec::<Value>::new());
    assert_eq!(
        t.fact(Subject::Seat(SeatId(0)), "first-nights"),
        Value::List(vec![name("seer")])
    );
    super::check_declared_visibility(&t);
}

#[test]
fn a_seat_that_keeps_its_role_or_skips_its_entry_is_owed_nothing() {
    let r = rules(json!({
        "roles": {
            "seer": role("good", "folk", &["stay", "first-look"]),
            "changer": role("good", "folk", &["skip"]),
        },
        "abilities": [
            ability("stay", json!({ "act": { "window": "night" } }), json!([
                { "become": { "target": "me", "set": { "role": { "name": "seer" } } } }
            ])),
            ability("skip", json!({ "act": { "window": "night" } }), json!([
                { "become": { "target": "me", "set": { "role": { "name": "seer" } }, "on-enter": "skip" } }
            ])),
            ability("first-look", json!({ "phase": { "phase": "night", "n": "first" } }), json!([])),
        ],
    }));
    let mut t = Table::new(r, &["seer", "changer"]);
    t.enter("night");
    t.act(0, "stay").unwrap();
    t.act(1, "skip").unwrap();
    for s in [0, 1] {
        assert_eq!(
            t.fact(Subject::Seat(SeatId(s)), "first-nights"),
            Value::Unit
        );
    }
}

/// A swapper that swaps roles with seat 1 at night, with `on-enter` as given.
fn swapping(on_enter: Option<&str>) -> Table {
    let mut swap = json!({ "a": "me", "b": { "lit": { "seat": 1 } }, "facets": ["role"] });
    if let Some(on_enter) = on_enter {
        swap["on-enter"] = json!(on_enter);
    }
    let r = rules(json!({
        "roles": {
            "swapper": role("good", "folk", &["trade"]),
            "seer": role("good", "folk", &["first-look"]),
        },
        "abilities": [
            ability("trade", json!({ "act": { "window": "night" } }), json!([{ "swap": swap }])),
            ability("first-look", json!({ "phase": { "phase": "night", "n": "first" } }), json!([])),
        ],
    }));
    Table::new(r, &["swapper", "seer"])
}

#[test]
fn a_swap_owes_no_first_night_by_default() {
    let mut t = swapping(None);
    t.enter("night");
    t.act(0, "trade").unwrap();
    assert_eq!(t.fact(Subject::Seat(SeatId(0)), "role"), name("seer"));
    for s in [0, 1] {
        assert_eq!(
            t.fact(Subject::Seat(SeatId(s)), "first-nights"),
            Value::Unit
        );
    }
}

#[test]
fn a_swap_can_owe_each_seat_a_first_night_as_its_new_role() {
    let mut t = swapping(Some("night"));
    t.enter("night");
    t.act(0, "trade").unwrap();
    assert_eq!(
        t.fact(Subject::Seat(SeatId(0)), "first-nights"),
        Value::List(vec![name("seer")])
    );
    assert_eq!(
        t.fact(Subject::Seat(SeatId(1)), "first-nights"),
        Value::List(vec![name("swapper")])
    );
    super::check_declared_visibility(&t);
}

#[test]
fn a_borrowed_copy_can_act_as_its_source() {
    let r = rules(json!({
        "roles": { "giver": role("evil", "fiend", &["give"]), "villager": role("good", "folk", &[]) },
        "abilities": [
            ability("give", json!({ "phase": { "phase": "setup" } }), json!([
                { "grant": { "target": { "lit": { "seat": 1 } }, "ability": { "name": "whoami" },
                             "context": { "borrowed": "as-source" } } }
            ])),
            ability("whoami", night(), json!([
                { "tell": { "to": { "of": [{ "lit": { "seat": 1 } }] }, "fact": "me", "value": "me" } }
            ])),
        ],
    }));
    let mut t = Table::new(r, &["giver", "villager"]);
    t.enter("setup");
    t.enter("night");
    assert_eq!(t.learned_fact(1, "me"), vec![seat(0)]);
}

#[test]
fn markers_on_dead_holders_expire_and_cards_moved_face_up_are_public() {
    let r = rules(json!({
        "roles": { "dealer": role("good", "folk", &["deal", "doom"]), "villager": role("good", "folk", &[]) },
        "abilities": [
            ability("deal", json!({ "phase": { "phase": "setup" } }), json!([
                { "move": { "items": { "zone": { "zone": "deck", "top": { "int": 1 } } },
                            "from": { "zone": "deck" }, "to": { "zone": "table" }, "face": "up" } }
            ])),
            ability("doom", night(), json!([
                { "mark": { "on": { "lit": { "seat": 1 } }, "kind": "watched", "until": "holder-dead" } },
                { "kill": { "target": { "lit": { "seat": 1 } } } }
            ])),
        ],
    }));
    let mut t = Table::new(r, &["dealer", "villager"]);
    t.set(
        Subject::Game,
        "zones",
        Value::Map([(name!("deck"), Value::List(vec![name("ace"), name("two")]))].into()),
    );
    t.enter("setup");
    let shown = t.raised(&events::CARD_SHOWN)[0].clone();
    assert!(shown.project(Viewer::Public).is_some());
    assert_eq!(
        t.fact(Subject::Game, "zones").get(&name!("table")),
        Some(&Value::List(vec![name("ace")]))
    );
    t.enter("night");
    assert!(!t.alive(1));
    assert!(!t.has_marker(1, "watched"), "it ended when its holder died");
}

#[test]
fn language_state_is_truth_only() {
    let r = rules(json!({
        "roles": { "warden": role("good", "folk", &["shield"]), "villager": role("good", "folk", &[]) },
        "abilities": [super::preset("shield", "shield", json!({}))],
    }));
    let mut t = Table::new(r, &["warden", "villager"]);
    t.answer([seat(1)]);
    t.enter("night");
    for e in &t.history {
        if let Event::TruthSet { .. } = e {
            for s in [0, 1] {
                assert!(e.project(Viewer::Seat(SeatId(s))).is_none());
            }
        }
    }
    let _ = Name::new("unused");
}

/// A judged ability: the Narrator does what its words say, then the holder is marked as judged.
fn judged(trigger: serde_json::Value) -> serde_json::Value {
    json!({
        "roles": { "oracle": role("good", "folk", &["read-the-bones"]), "villager": role("good", "folk", &[]) },
        "abilities": [ability("read-the-bones", trigger, json!([
            "judge",
            { "mark": { "on": "me", "kind": "judged" } },
        ]))],
    })
}

#[test]
fn judge_asks_the_narrator_to_carry_out_an_ability_and_waits_for_them() {
    let mut t = Table::new(rules(judged(night())), &["oracle", "villager"]);
    t.answer([Value::Unit]);
    t.enter("night");
    assert_eq!(t.prompts.len(), 1);
    assert_eq!(t.prompts[0].asked, super::super::run::Asked::Facilitator);
    assert_eq!(t.prompts[0].kind, super::super::ast::PromptKind::Judge);
    assert_eq!(t.prompts[0].options, vec![Value::Unit]);
    assert_eq!(t.prompts[0].key.ability, name!("read-the-bones"));
    assert!(t.has_marker(0, "judged"));
}

/// At night the oracle spares two of the others, chosen by the Narrator, and singes the rest.
fn spares_two() -> serde_json::Value {
    let others = json!({ "players": { "cmp": ["it", "ne", "me"] } });
    json!({
        "roles": { "oracle": role("good", "folk", &["blast"]), "villager": role("good", "folk", &[]) },
        "abilities": [ability("blast", night(), json!([
            { "let": { "var": "others", "value": { "set": others } } },
            { "pick": { "var": "spared", "from": { "value": { "get": "others" } }, "by": "fac", "n": 2 } },
            { "each": {
                "var": "s",
                "set": { "minus": [{ "value": { "get": "others" } }, { "value": { "get": "spared" } }] },
                "body": [{ "mark": { "on": { "get": "s" }, "kind": "singed" } }],
            } },
        ]))],
    })
}

#[test]
fn the_narrator_is_asked_with_the_pick_an_unattended_table_would_make() {
    let seats = ["oracle", "villager", "villager", "villager"];
    let mut alone = Table::new(rules(spares_two()), &seats);
    alone.facilitator = false;
    alone.enter("night");
    let drawn: Vec<Value> = (1..4)
        .filter(|s| !alone.has_marker(*s, "singed"))
        .map(seat)
        .collect();
    assert_eq!(drawn.len(), 2);

    let mut t = Table::new(rules(spares_two()), &seats);
    t.answer([Value::List(vec![seat(1), seat(2)])]);
    t.enter("night");
    assert_eq!(t.prompts[0].default, Value::List(drawn));
    assert!(
        t.has_marker(3, "singed"),
        "the Narrator's answer, not the default, counts"
    );
}

#[test]
fn judges_prompt_says_whether_the_narrator_writes_a_note() {
    use super::super::ast::Note;
    let mut t = Table::new(rules(judged(night())), &["oracle", "villager"]);
    t.answer([Value::Unit]);
    t.enter("night");
    assert_eq!(
        t.prompts[0].note,
        Some(Note::Optional),
        "a note is optional by default"
    );

    let mut required = judged(night());
    required["abilities"][0]["ability"]["body"][0] = json!({ "judge": { "note": "required" } });
    let mut t = Table::new(rules(required), &["oracle", "villager"]);
    t.answer([Value::Unit]);
    t.enter("night");
    assert_eq!(t.prompts[0].note, Some(Note::Required));
    assert_eq!(
        t.prompts[0].options,
        vec![Value::Unit],
        "the answer is still just done"
    );
    assert!(t.has_marker(0, "judged"));
}

#[test]
fn only_judge_asks_with_a_note() {
    let mut t = Table::new(rules(game_rule()), &["villager", "villager"]);
    t.enter("night");
    t.answer([seat(1)]);
    t.fire(super::super::run::Fire::GameTurn {
        ability: name!("omen"),
    })
    .unwrap();
    assert_eq!(t.prompts[0].note, None);
}

#[test]
fn judge_reads_and_writes_as_the_bare_word_unless_a_note_is_required() {
    use super::super::ast::{Note, Step};
    let read = |v: serde_json::Value| serde_json::from_value::<Step>(v);
    let bare = Step::Judge {
        note: Note::Optional,
    };
    let required = Step::Judge {
        note: Note::Required,
    };
    assert_eq!(read(json!("judge")).unwrap(), bare);
    assert_eq!(read(json!({ "judge": {} })).unwrap(), bare);
    assert_eq!(
        read(json!({ "judge": { "note": "optional" } })).unwrap(),
        bare
    );
    assert_eq!(
        read(json!({ "judge": { "note": "required" } })).unwrap(),
        required
    );
    // The canonical form of a judge with every default is unchanged.
    assert_eq!(serde_json::to_value(&bare).unwrap(), json!("judge"));
    assert_eq!(
        serde_json::to_value(&required).unwrap(),
        json!({ "judge": { "note": "required" } })
    );
    // Other steps read as they always did.
    assert_eq!(read(json!("cancel")).unwrap(), Step::Cancel);
    for wrong in [
        json!({ "judge": { "note": "sometimes" } }),
        json!({ "judge": { "notes": "required" } }),
        json!({ "judge": {}, "cancel": null }),
        json!("judges"),
        json!(true),
    ] {
        assert!(read(wrong.clone()).is_err(), "{wrong} was read");
    }
}

#[test]
fn judge_with_no_narrator_to_ask_passes_without_a_prompt() {
    let mut t = Table::new(rules(judged(night())), &["oracle", "villager"]);
    t.facilitator = false;
    t.enter("night");
    assert_eq!(t.prompts.len(), 0);
    assert!(t.has_marker(0, "judged"));
}

#[test]
fn a_judged_ability_needs_a_narrator() {
    let r = compile(judged(night())).unwrap();
    assert_eq!(r.report().needs_facilitator, vec![name!("read-the-bones")]);
    let r = compile(judged(json!({ "act": { "window": "day" } }))).unwrap();
    assert_eq!(r.report().needs_facilitator, vec![name!("read-the-bones")]);
}

#[test]
fn judge_is_refused_where_nobody_asks_the_narrator() {
    let heard = json!({ "event": { "event": "death" } });
    assert_eq!(
        errors(judged(heard)),
        vec![CheckError::JudgeOutsideTurn(name!("read-the-bones"))]
    );
    let intercept = json!({ "intercept": { "event": "death" } });
    assert_eq!(
        errors(judged(intercept)),
        vec![CheckError::JudgeOutsideTurn(name!("read-the-bones"))]
    );
}

/// A rule the game holds, which the night runs as the game's own turn: the Narrator picks a
/// player, who is marked.
fn game_rule() -> serde_json::Value {
    json!({
        "roles": { "villager": role("good", "folk", &[]) },
        "abilities": [ability("omen", json!({ "act": { "window": "night" } }), json!([
            { "pick": { "var": "seat", "from": { "players": null } } },
            { "mark": { "on": { "get": "seat" }, "kind": "omened" } },
        ]))],
        "game-abilities": ["omen"],
    })
}

#[test]
fn the_game_takes_a_turn_with_its_own_rule_and_the_narrator_answers_for_it() {
    let mut t = Table::new(rules(game_rule()), &["villager", "villager"]);
    t.enter("night");
    assert_eq!(t.prompts.len(), 0, "an act rule doesn't run by itself");
    t.answer([seat(1)]);
    t.fire(super::super::run::Fire::GameTurn {
        ability: name!("omen"),
    })
    .unwrap();
    assert_eq!(t.prompts[0].asked, super::super::run::Asked::Facilitator);
    assert_eq!(t.prompts[0].key.holder, None);
    assert!(t.has_marker(1, "omened"));
}

#[test]
fn the_game_takes_no_turn_outside_its_rules_window() {
    let mut t = Table::new(rules(game_rule()), &["villager", "villager"]);
    t.enter("day");
    t.fire(super::super::run::Fire::GameTurn {
        ability: name!("omen"),
    })
    .unwrap();
    assert_eq!(t.prompts.len(), 0);
    assert!(!t.has_marker(1, "omened"));
}

/// A role that marks the player sitting clockwise of it.
fn nudger() -> serde_json::Value {
    json!({
        "roles": { "villager": role("good", "folk", &["nudge"]) },
        "abilities": [ability("nudge", json!({ "act": { "window": "any" } }), json!([
            { "each": {
                "var": "next",
                "set": { "ring": { "from": "me", "dir": "cw", "k": { "int": 1 } } },
                "body": [{ "mark": { "on": { "get": "next" }, "kind": "nudged" } }],
            } },
        ]))],
    })
}

#[test]
fn a_newcomer_sits_in_the_ring_where_they_were_seated() {
    let mut t = Table::new(rules(nudger()), &["villager", "villager", "villager"]);
    t.enter("day");
    t.commit(vec![Event::SeatJoined {
        seat: SeatId(3),
        after: Some(SeatId(0)),
    }]);
    t.act(0, "nudge").unwrap();
    assert!(
        t.has_marker(3, "nudged"),
        "the newcomer sits clockwise of seat 0"
    );
    assert!(!t.has_marker(1, "nudged"));

    // Once they leave, the ring closes over their place.
    t.commit(vec![Event::SeatLeft { seat: SeatId(3) }]);
    t.act(0, "nudge").unwrap();
    assert!(t.has_marker(1, "nudged"));
}
