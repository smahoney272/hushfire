//! One scenario or more for each preset in `presets.json`, with who can and can't see what
//! it produces.

use std::collections::BTreeSet;

use serde_json::json;

use crate::event::Event;
use crate::id::{Name, SeatId};
use crate::layers::{Chooser, Subject};
use crate::name;
use crate::value::Value;
use crate::visibility::{Viewer, Visibility};

use super::super::check;
use super::super::events::{self, ABILITIES};
use super::super::run::{Fire, LangError};
use super::super::store::Boundary;
use super::{Table, check_declared_visibility, name, preset, presets, role, rules, seat};

/// No values, for asserting someone learned nothing.
const NOTHING: Vec<Value> = Vec::new();

fn stmt(template: &str, slots: &[(&str, Value)]) -> Value {
    let mut m: std::collections::BTreeMap<Name, Value> = slots
        .iter()
        .map(|(k, v)| (Name::new(*k).unwrap(), v.clone()))
        .collect();
    m.insert(name!("template"), name(template));
    Value::Map(m)
}

fn death(victim: u16) -> Event {
    Event::Module {
        module: ABILITIES,
        name: events::DEATH,
        data: Value::Map([(name!("victim"), seat(victim))].into()),
        visibility: Visibility::TruthOnly,
    }
}

#[test]
fn learn_one_of_two_names_a_holder_and_a_decoy_on_the_first_night_only() {
    let r = rules(json!({
        "roles": {
            "oracle": role("good", "folk", &["learn"]),
            "drifter": role("good", "wanderer", &[]),
            "fiend": role("evil", "fiend", &[]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [preset("learn", "learn-one-of-two", json!({ "kind": { "expr": { "name": "wanderer" } } }))],
    }));
    let mut t = Table::new(r, &["oracle", "drifter", "fiend", "villager"]);
    t.answer([name("drifter"), seat(1), seat(3)]);
    t.enter("night");
    let want = stmt(
        "one-is",
        &[
            ("seats", Value::List(vec![seat(1), seat(3)])),
            ("what", name("drifter")),
        ],
    );
    assert_eq!(t.learned_fact(0, "one-of-two"), vec![want]);
    assert_eq!(
        t.learned_fact(1, "one-of-two"),
        NOTHING,
        "only the holder learns it"
    );
    assert_eq!(t.learned_fact(3, "one-of-two"), NOTHING);
    t.enter("night");
    assert_eq!(t.learned_fact(0, "one-of-two").len(), 1, "first night only");
    check_declared_visibility(&t);
}

#[test]
fn learn_one_of_two_says_none_when_no_seat_has_the_kind() {
    let r = rules(json!({
        "roles": {
            "oracle": role("good", "folk", &["learn"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [preset("learn", "learn-one-of-two", json!({ "kind": { "expr": { "name": "wanderer" } } }))],
    }));
    let mut t = Table::new(r, &["oracle", "villager"]);
    t.enter("night");
    assert_eq!(
        t.learned_fact(0, "one-of-two"),
        vec![stmt("none", &[("what", name("wanderer"))])]
    );
}

#[test]
fn a_malfunctioning_holder_is_told_a_false_statement_and_the_log_keeps_the_truth() {
    let r = rules(json!({
        "roles": {
            "oracle": role("good", "folk", &["learn"]),
            "drifter": role("good", "wanderer", &[]),
            "fiend": role("evil", "fiend", &[]),
        },
        "abilities": [preset("learn", "learn-one-of-two", json!({ "kind": { "expr": { "name": "wanderer" } } }))],
    }));
    let mut t = Table::new(r, &["oracle", "drifter", "fiend"]);
    t.set(
        Subject::Seat(SeatId(0)),
        "markers",
        Value::List(vec![Value::Map(
            [
                (name!("kind"), name("malfunction")),
                (name!("stacks"), Value::Int(1)),
            ]
            .into(),
        )]),
    );
    t.facilitator = false;
    t.enter("night");
    let told = t
        .history
        .iter()
        .find_map(|e| match e {
            Event::Told { look, .. } => Some(look.clone()),
            _ => None,
        })
        .unwrap();
    assert_ne!(
        told.shown, told.truth,
        "the holder is shown something false"
    );
    assert_eq!(
        told.chosen_by,
        Chooser::Random,
        "no Narrator, so the seeded source chose"
    );
    let resolved = t.raised(&events::ABILITY_RESOLVED);
    let Event::Module { data, .. } = resolved.last().unwrap() else {
        unreachable!()
    };
    assert_eq!(data.get(&name!("abnormal")), Some(&Value::Bool(true)));
    // The player sees only the shown value, never the truth or who chose it.
    let seen = t.learned_fact(0, "one-of-two");
    assert_eq!(seen, vec![told.shown]);
}

fn neighbours_rules() -> serde_json::Value {
    json!({
        "roles": {
            "counter": role("good", "folk", &["count"]),
            "fiend": role("evil", "fiend", &[]),
            "framer": role("evil", "servant", &["frame"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [
            preset("count", "count-neighbours", json!({
                "team": { "expr": { "name": "evil" } },
                "kind": { "expr": { "name": "fiend" } },
            })),
            preset("frame", "frame", json!({})),
        ],
    })
}

#[test]
fn count_neighbours_counts_living_neighbours_as_they_appear() {
    let mut t = Table::new(
        rules(neighbours_rules()),
        &["counter", "fiend", "villager", "framer", "villager"],
    );
    // The framer acts first (order 5) and frames seat 4, the counter's other neighbour.
    t.answer([seat(4)]);
    t.enter("night");
    assert_eq!(t.learned_fact(0, "neighbours"), vec![Value::Int(2)]);
    assert_eq!(t.learned_fact(0, "nearest"), vec![Value::Int(1)]);
    let told = t
        .history
        .iter()
        .find_map(|e| match e {
            Event::Told { fact, look, .. } if fact.0.as_str() == "neighbours" => Some(look.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        told.truth,
        Value::Int(1),
        "the truth is logged beside what was shown"
    );
    assert_eq!(told.chosen_by, Chooser::Appearance);
    // The frame also shows to modules through the appearance layer, until dawn.
    assert!(t.history.iter().any(|e| matches!(
        e,
        Event::AppearanceSet {
            appears_as: Some(_),
            ..
        }
    )));
    t.expire(Boundary::Dawn);
    assert!(
        t.state
            .appearance
            .seats
            .get(&SeatId(4))
            .is_none_or(std::collections::BTreeMap::is_empty)
    );
}

#[test]
fn count_neighbours_passes_over_dead_seats() {
    let mut t = Table::new(
        rules(neighbours_rules()),
        &["counter", "villager", "fiend", "villager", "framer"],
    );
    t.set(Subject::Seat(SeatId(1)), "alive", Value::Bool(false));
    t.answer([seat(3)]);
    t.enter("night");
    // Seat 1 is dead, so the neighbours are seats 2 (the fiend) and 4 (the framer).
    assert_eq!(t.learned_fact(0, "neighbours"), vec![Value::Int(2)]);
    assert_eq!(t.learned_fact(0, "nearest"), vec![Value::Int(1)]);
}

fn strike() -> serde_json::Value {
    preset("strike", "night-strike", json!({}))
}

#[test]
fn watch_visitors_learns_who_else_visited_at_the_react_step() {
    let r = rules(json!({
        "roles": {
            "watcher": role("good", "folk", &["watch"]),
            "fiend": role("evil", "fiend", &["strike"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [preset("watch", "watch-visitors", json!({})), strike()],
    }));
    let mut t = Table::new(r, &["watcher", "fiend", "villager"]);
    // The strike goes first (slot 50), then the watcher.
    t.answer([seat(2), seat(2)]);
    t.enter("night");
    assert_eq!(
        t.learned_fact(0, "visitors"),
        NOTHING,
        "nothing until the react step"
    );
    t.at_step("react");
    assert_eq!(
        t.learned_fact(0, "visitors"),
        vec![Value::List(vec![seat(1)])]
    );
    // Visits are truth-only.
    for e in t.raised(&events::VISIT) {
        assert!(e.project(Viewer::Seat(SeatId(0))).is_none());
        assert!(e.project(Viewer::Public).is_none());
    }
}

fn shield_rules() -> serde_json::Value {
    json!({
        "roles": {
            "warden": role("good", "folk", &["shield"]),
            "fiend": role("evil", "fiend", &["strike"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [preset("shield", "shield", json!({})), preset("protected", "protect-markers", json!({})), strike()],
        "game-abilities": ["protected"],
    })
}

#[test]
fn shield_protects_its_target_until_dawn_and_not_the_same_seat_twice() {
    let mut t = Table::new(rules(shield_rules()), &["warden", "fiend", "villager"]);
    t.answer([seat(2), seat(2)]);
    t.enter("night");
    assert!(t.alive(2), "protected");
    let attempt = t.raised(&events::KILL_ATTEMPT);
    let Event::Module { data, .. } = attempt.last().unwrap() else {
        unreachable!()
    };
    assert_eq!(data.get(&name!("blocked")), Some(&Value::Bool(true)));
    t.expire(Boundary::Dawn);
    assert!(!t.has_marker(2, "protect"), "the marker ends at dawn");
    t.answer([seat(2)]);
    let err = t.fire(Fire::Phase {
        phase: crate::id::PhaseId(name!("night")),
        edge: super::super::ast::Edge::Start,
    });
    assert!(matches!(err, Err(LangError::BadChoice(_))), "{err:?}");
}

#[test]
fn bodyguard_takes_the_hit_and_strikes_back() {
    let r = rules(json!({
        "roles": {
            "guard": role("good", "folk", &["watch", "bodyguard"]),
            "fiend": role("evil", "fiend", &["strike"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [
            { "ability": {
                "id": "watch",
                "trigger": { "phase": { "phase": "night" } },
                "body": [
                    { "pick": { "var": "t", "from": { "players": { "cmp": ["it", "ne", "me"] } }, "visit": true } },
                    { "mark": { "on": { "get": "t" }, "kind": "guarded", "until": "dawn" } }
                ],
                "options": { "order": { "first": 10 } }
            } },
            preset("bodyguard", "bodyguard", json!({})),
            strike(),
        ],
    }));
    let mut t = Table::new(r, &["guard", "fiend", "villager"]);
    t.answer([seat(2), seat(2)]);
    t.enter("night");
    assert!(t.alive(2), "the guarded seat lives");
    assert!(!t.alive(0), "the guard died in its place");
    assert!(!t.alive(1), "the attacker was struck back");
    let deaths = t.raised(&events::DEATH);
    assert_eq!(deaths.len(), 2);
    check_declared_visibility(&t);
}

#[test]
fn slow_curse_kills_at_the_next_night_unless_cured() {
    let r = rules(json!({
        "roles": {
            "hexer": role("evil", "fiend", &["curse"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [preset("curse", "slow-curse", json!({}))],
    }));
    let mut t = Table::new(r.clone(), &["hexer", "villager", "villager"]);
    t.answer([seat(1)]);
    t.enter("night");
    assert!(t.alive(1));
    t.enter("day");
    t.answer([seat(2)]);
    t.enter("night");
    assert!(!t.alive(1), "the curse landed");
    assert!(t.alive(2));

    let mut cured = Table::new(r, &["hexer", "villager", "villager"]);
    cured.answer([seat(1)]);
    cured.enter("night");
    cured.set(Subject::Seat(SeatId(1)), "markers", Value::List(Vec::new()));
    cured.answer([seat(2)]);
    cured.enter("night");
    assert!(cured.alive(1), "a removed marker stops it");
}

#[test]
fn gather_then_strike_kills_every_marked_seat_at_once() {
    let r = rules(json!({
        "roles": {
            "gatherer": role("evil", "fiend", &["gather"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [preset("gather", "gather-then-strike", json!({}))],
    }));
    let mut t = Table::new(r, &["gatherer", "villager", "villager", "villager"]);
    t.enter("night");
    t.answer([name("add"), seat(1)]);
    t.act(0, "gather").unwrap();
    t.answer([name("add"), seat(2)]);
    t.act(0, "gather").unwrap();
    t.answer([name("release")]);
    t.act(0, "gather").unwrap();
    assert!(!t.alive(1) && !t.alive(2) && t.alive(3));
    assert!(!t.has_marker(1, "fuel"));
    t.enter("day");
    assert!(
        matches!(t.act(0, "gather"), Err(LangError::NotUsable(_))),
        "only in its window"
    );
}

#[test]
fn a_team_token_passes_to_a_living_teammate_with_its_power() {
    let r = rules(json!({
        "roles": {
            "fiend": role("evil", "fiend", &[]),
            "lackey": role("evil", "servant", &[]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [
            strike(),
            preset("succession", "token-succession", json!({
                "token": { "expr": { "name": "blade" } },
                "power": { "expr": { "name": "strike" } },
            })),
        ],
        "game-abilities": ["succession"],
    }));
    let mut t = Table::new(r, &["villager", "fiend", "lackey"]);
    t.set(
        Subject::Seat(SeatId(1)),
        "zones",
        Value::Map([(name!("hand"), Value::List(vec![name("blade")]))].into()),
    );
    t.answer([seat(2)]);
    t.happen(vec![death(1)]);
    assert_eq!(t.prompts.len(), 1);
    assert_eq!(
        t.prompts[0].asked,
        super::super::run::Asked::Team(name("evil"))
    );
    assert_eq!(
        t.fact(Subject::Seat(SeatId(2)), "zones"),
        Value::Map([(name!("hand"), Value::List(vec![name("blade")]))].into())
    );
    let granted = t.fact(Subject::Seat(SeatId(2)), "granted");
    assert_eq!(
        granted.as_list().unwrap()[0].get(&name!("team")),
        Some(&name("evil")),
        "the copy acts for the token's team"
    );
    let team_vars = t.fact(Subject::Game, "team-vars");
    assert_eq!(
        team_vars
            .get(&name!("evil"))
            .and_then(|m| m.get(&name!("passes"))),
        Some(&Value::Int(1))
    );
    // The token's move is seen by the two seats whose hands changed, and nobody else.
    let moved = t.raised(&events::CARD_MOVED)[0].clone();
    assert!(moved.project(Viewer::Seat(SeatId(1))).is_some());
    assert!(moved.project(Viewer::Seat(SeatId(2))).is_some());
    assert!(moved.project(Viewer::Seat(SeatId(0))).is_none());
    assert!(moved.project(Viewer::Public).is_none());
    // The new holder can use the power.
    t.answer([seat(0)]);
    t.enter("night");
    assert!(!t.alive(0));
}

#[test]
fn a_card_moved_unseen_is_seen_only_by_the_truth() {
    for (face, whose) in [("down", true), ("unseen", false)] {
        let r = rules(json!({
            "roles": { "swapper": role("good", "folk", &["swap"]), "villager": role("good", "folk", &[]) },
            "abilities": [{ "ability": {
                "id": "swap",
                "trigger": { "act": { "window": "night" } },
                "body": [{ "move": {
                    "items": { "of": [{ "name": "blade" }] },
                    "from": { "zone": "hand", "owner": "me" },
                    "to": { "zone": "hand", "owner": { "lit": { "seat": 1 } } },
                    "face": face,
                } }],
            } }],
        }));
        let mut t = Table::new(r, &["swapper", "villager", "villager"]);
        let hand = Value::Map([(name!("hand"), Value::List(vec![name("blade")]))].into());
        t.set(Subject::Seat(SeatId(0)), "zones", hand.clone());
        t.enter("night");
        t.act(0, "swap").unwrap();
        assert_eq!(t.fact(Subject::Seat(SeatId(1)), "zones"), hand, "{face}");
        let moved = t.raised(&events::CARD_MOVED)[0].clone();
        for owner in [0, 1] {
            assert_eq!(
                moved.project(Viewer::Seat(SeatId(owner))).is_some(),
                whose,
                "{face}"
            );
        }
        assert!(moved.project(Viewer::Seat(SeatId(2))).is_none());
        assert!(moved.project(Viewer::Public).is_none());
    }
}

fn oddity_rules() -> serde_json::Value {
    json!({
        "roles": {
            "counter": role("good", "folk", &["count"]),
            "plague": role("evil", "servant", &["sickly"]),
            "auditor": role("good", "folk", &["oddities"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [
            preset("count", "count-neighbours", json!({
                "team": { "expr": { "name": "evil" } },
                "kind": { "expr": { "name": "fiend" } },
            })),
            preset("sickly", "sickly-neighbours", json!({ "kind": { "expr": { "name": "folk" } } })),
            preset("oddities", "oddity-count", json!({})),
        ],
    })
}

#[test]
fn a_static_health_effect_makes_a_neighbour_malfunction_and_an_auditor_counts_it() {
    let mut t = Table::new(
        rules(oddity_rules()),
        &["counter", "plague", "villager", "auditor"],
    );
    t.prompts_mode = super::super::run::Prompts::Defaults;
    t.enter("night");
    let looks: Vec<_> = t
        .history
        .iter()
        .filter_map(|e| match e {
            Event::Told {
                seat: s,
                fact,
                look,
                ..
            } if *s == SeatId(0) && fact.0.as_str() == "neighbours" => Some(look.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(looks.len(), 1);
    assert_ne!(looks[0].shown, looks[0].truth, "seat 0 sits by the plague");
    assert_eq!(t.learned_fact(3, "oddities"), vec![Value::Int(0)]);
    t.enter("night");
    // The auditor (slot 90) reads before the counter runs again: one abnormal result so far.
    assert_eq!(
        t.learned_fact(3, "oddities"),
        vec![Value::Int(0), Value::Int(1)]
    );
    // Health flags are logged for truth viewers only.
    for e in t.raised(&events::ABILITY_RESOLVED) {
        assert!(e.project(Viewer::Seat(SeatId(0))).is_none());
    }
}

#[test]
fn a_false_self_believes_another_role_and_its_borrowed_abilities_misfire() {
    let r = rules(json!({
        "roles": {
            "dreamer": role("good", "wanderer", &["dream", "self-check"]),
            "seer": role("good", "folk", &["count"]),
            "fiend": role("evil", "fiend", &[]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [
            preset("dream", "false-self", json!({ "kind": { "expr": { "name": "folk" } } })),
            preset("count", "count-neighbours", json!({
                "team": { "expr": { "name": "evil" } },
                "kind": { "expr": { "name": "fiend" } },
            })),
            { "ability": {
                "id": "self-check",
                "trigger": { "phase": { "phase": "night" } },
                "body": [{ "tell": {
                    "to": { "of": ["me"] },
                    "fact": "believed-role",
                    "value": { "attr": { "of": "me", "facet": "role", "lens": "believed" } },
                    "truth": "true",
                } }],
            } },
        ],
    }));
    let mut t = Table::new(r, &["dreamer", "fiend", "fiend"]);
    t.answer([name("seer")]);
    t.enter("setup");
    assert!(t.has_marker(0, "malfunction"));
    t.facilitator = false;
    t.enter("night");
    assert_eq!(t.learned_fact(0, "believed-role"), vec![name("seer")]);
    let looks: Vec<_> = t
        .history
        .iter()
        .filter_map(|e| match e {
            Event::Told { fact, look, .. } if fact.0.as_str() == "neighbours" => Some(look.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(looks.len(), 1, "the borrowed ability ran");
    assert_eq!(looks[0].truth, Value::Int(2));
    assert_ne!(looks[0].shown, Value::Int(2), "and gave a false result");
}

#[test]
fn a_cleaner_hides_a_death_reveal_and_learns_the_truth() {
    let r = rules(json!({
        "roles": {
            "cleaner": role("evil", "servant", &["clean", "cleaner"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [
            { "ability": {
                "id": "clean",
                "trigger": { "phase": { "phase": "night" } },
                "body": [
                    { "pick": { "var": "t", "from": { "players": { "cmp": ["it", "ne", "me"] } } } },
                    { "mark": { "on": { "get": "t" }, "kind": "cleaned", "until": "dawn" } }
                ]
            } },
            preset("cleaner", "cleaner", json!({})),
        ],
    }));
    let mut t = Table::new(r, &["cleaner", "villager", "villager"]);
    t.answer([seat(1)]);
    t.enter("night");
    let reveal = |victim: u16| Fire::Pending {
        event: name!("death-reveal"),
        data: Value::Map(
            [
                (name!("victim"), seat(victim)),
                (name!("role"), name("villager")),
            ]
            .into(),
        ),
    };
    let done = t.fire(reveal(1)).unwrap();
    assert_eq!(
        done.pending.unwrap().get(&name!("role")),
        Some(&name("hidden"))
    );
    assert_eq!(t.learned_fact(0, "role"), vec![name("villager")]);
    assert_eq!(t.learned_fact(2, "role"), NOTHING);
    let done = t.fire(reveal(2)).unwrap();
    assert_eq!(
        done.pending.unwrap().get(&name!("role")),
        Some(&name("villager"))
    );
}

#[test]
fn extra_of_kind_adds_to_setup_counts() {
    let r = rules(json!({
        "roles": {
            "baron": role("evil", "servant", &["extra"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [preset("extra", "extra-of-kind", json!({
            "kind": { "expr": { "name": "wanderer" } },
            "extra": { "expr": { "int": 2 } },
        }))],
        "decls": { "queries": { "setup-counts": { "combine": "sum", "base": { "int": 0 } } } },
    }));
    let t = Table::new(r, &["baron", "villager"]);
    assert_eq!(
        t.query("setup-counts", vec![name("wanderer")]),
        Value::Int(2)
    );
    assert_eq!(t.query("setup-counts", vec![name("folk")]), Value::Int(0));
}

#[test]
fn vote_shield_cancels_an_execution_only_evil_seats_voted_for() {
    let r = rules(json!({
        "roles": {
            "shield": role("good", "folk", &["shield"]),
            "fiend": role("evil", "fiend", &[]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [preset("shield", "vote-shield", json!({}))],
    }));
    let mut t = Table::new(r, &["shield", "fiend", "fiend", "villager"]);
    let vote = |nomination: i64, voter: u16| Event::Module {
        module: crate::id::ModuleId(name!("nominate")),
        name: name!("vote"),
        data: Value::Map(
            [
                (name!("nomination"), Value::Int(nomination)),
                (name!("voter"), seat(voter)),
            ]
            .into(),
        ),
        visibility: Visibility::Public,
    };
    t.history
        .extend([vote(1, 1), vote(1, 2), vote(2, 1), vote(2, 3)]);
    let execution = |nomination: i64| Fire::Pending {
        event: name!("execution"),
        data: Value::Map(
            [
                (name!("nomination"), Value::Int(nomination)),
                (name!("target"), seat(0)),
            ]
            .into(),
        ),
    };
    assert_eq!(
        t.fire(execution(1)).unwrap().pending,
        None,
        "only evil votes"
    );
    assert!(
        t.fire(execution(2)).unwrap().pending.is_some(),
        "a good seat voted"
    );
}

fn heir_rules() -> serde_json::Value {
    json!({
        "roles": {
            "fiend": role("evil", "fiend", &["strike"]),
            "lackey": role("evil", "servant", &["heir"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [preset("heir", "heir", json!({})), strike()],
        "decls": { "tables": { "heir-minimum": { "rows": [{ "keys": [], "value": { "int": 5 } }] } } },
    })
}

#[test]
fn an_heir_takes_the_fiends_role_when_enough_seats_live() {
    let mut t = Table::new(
        rules(heir_rules()),
        &[
            "fiend", "lackey", "villager", "villager", "villager", "villager",
        ],
    );
    t.set(Subject::Seat(SeatId(0)), "alive", Value::Bool(false));
    t.happen(vec![death(0)]);
    assert_eq!(t.fact(Subject::Seat(SeatId(1)), "role"), name("fiend"));
    assert_eq!(t.fact(Subject::Seat(SeatId(1)), "type"), name("fiend"));
    assert_eq!(
        t.learned_fact(1, "role"),
        vec![name("fiend")],
        "told its new role"
    );
    assert_eq!(t.learned_fact(2, "role"), NOTHING, "nobody else is told");
    check_declared_visibility(&t);
}

#[test]
fn no_heir_takes_over_below_the_table_minimum() {
    let mut t = Table::new(
        rules(heir_rules()),
        &["fiend", "lackey", "villager", "villager", "villager"],
    );
    t.set(Subject::Seat(SeatId(0)), "alive", Value::Bool(false));
    t.happen(vec![death(0)]);
    assert_eq!(t.fact(Subject::Seat(SeatId(1)), "role"), name("lackey"));
}

#[test]
fn switch_swaps_roles_and_role_scoped_state_moves_with_the_role() {
    let r = rules(json!({
        "roles": {
            "switcher": role("good", "folk", &["switch"]),
            "fiend": role("evil", "fiend", &[]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [preset("switch", "switch", json!({}))],
        "decls": { "markers": { "charge": { "scope": "role" } } },
    }));
    let mut t = Table::new(r, &["switcher", "fiend", "villager"]);
    let charge = Value::Map(
        [
            (name!("kind"), name("charge")),
            (name!("scope"), name("role")),
            (name!("stacks"), Value::Int(1)),
        ]
        .into(),
    );
    t.set(
        Subject::Seat(SeatId(1)),
        "markers",
        Value::List(vec![charge]),
    );
    t.enter("night");
    t.answer([Value::List(vec![seat(1), seat(2)])]);
    t.act(0, "switch").unwrap();
    assert_eq!(t.fact(Subject::Seat(SeatId(1)), "role"), name("villager"));
    assert_eq!(t.fact(Subject::Seat(SeatId(2)), "role"), name("fiend"));
    assert_eq!(t.fact(Subject::Seat(SeatId(2)), "team"), name("evil"));
    assert!(t.has_marker(2, "charge") && !t.has_marker(1, "charge"));
    t.answer([Value::List(vec![seat(1), seat(1)])]);
    assert!(
        matches!(t.act(0, "switch"), Err(LangError::BadChoice(_))),
        "two distinct seats"
    );
}

#[test]
fn a_cell_opens_a_private_channel_the_next_night_and_closes_at_dawn() {
    let r = rules(json!({
        "roles": {
            "jailer": role("good", "folk", &["cell"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [preset("cell", "cell", json!({}))],
        "decls": { "channels": { "cell": { "members": { "of": [] } } } },
    }));
    let mut t = Table::new(r, &["jailer", "villager", "villager"]);
    t.enter("day");
    t.answer([seat(1)]);
    t.act(0, "cell").unwrap();
    assert_eq!(t.raised(&events::CHANNEL_CHANGED).len(), 0);
    assert_eq!(t.channel("cell").unwrap().members, [], "nobody's in it yet");
    t.enter("night");
    assert_eq!(t.channel("cell").unwrap().members, [SeatId(0), SeatId(1)]);
    let opened = t.raised(&events::CHANNEL_CHANGED)[0].clone();
    assert!(opened.project(Viewer::Seat(SeatId(0))).is_some());
    assert!(opened.project(Viewer::Seat(SeatId(1))).is_some());
    assert!(
        opened.project(Viewer::Seat(SeatId(2))).is_none(),
        "outsiders don't see it"
    );
    assert!(opened.project(Viewer::Public).is_none());
    assert!(t.has_marker(1, "blocked") && t.has_marker(1, "protect"));
    t.expire(Boundary::Dawn);
    assert_eq!(t.channel("cell"), None, "it's closed");
    let changes = t.raised(&events::CHANNEL_CHANGED);
    assert_eq!(changes.len(), 2);
    let Event::Module { data, .. } = changes[1] else {
        unreachable!()
    };
    assert_eq!(data.get(&name!("open")), Some(&Value::Bool(false)));
    assert!(!t.has_marker(1, "blocked"));
}

#[test]
fn last_stand_cancels_the_end_and_wins_at_the_next_day_if_still_alive() {
    let r = rules(json!({
        "roles": {
            "stander": role("good", "folk", &["stand"]),
            "fiend": role("evil", "fiend", &[]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [preset("stand", "last-stand", json!({}))],
    }));
    let mut t = Table::new(r, &["stander", "fiend", "villager"]);
    t.enter("night");
    let end = Fire::Pending {
        event: name!("game-end"),
        data: Value::Map([(name!("cause"), name("fiend-executed"))].into()),
    };
    assert_eq!(t.fire(end).unwrap().pending, None);
    t.enter("day");
    let result = t.raised(&events::RESULT);
    assert_eq!(result.len(), 1);
    let Event::Module { data, .. } = result[0] else {
        unreachable!()
    };
    assert_eq!(
        data.get(&name!("who")),
        Some(&Value::List(vec![seat(0), seat(2)]))
    );
    assert!(
        result[0].project(Viewer::Public).is_none(),
        "the end check announces it"
    );
}

#[test]
fn crossed_wires_redirects_a_declared_target() {
    let r = rules(json!({
        "roles": {
            "wirer": role("evil", "servant", &["wire", "rewire"]),
            "fiend": role("evil", "fiend", &["strike"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [
            { "ability": {
                "id": "wire",
                "trigger": { "phase": { "phase": "night" } },
                "body": [
                    { "pick": { "var": "pair", "from": { "players": null }, "n": 2, "visit": true } },
                    { "each": { "var": "x", "set": { "value": { "get": "pair" } }, "body": [
                        { "mark": { "on": { "get": "x" }, "kind": "swap-with", "until": "dawn" } }
                    ] } }
                ],
                "options": { "order": { "first": 1 } }
            } },
            preset("rewire", "crossed-wires", json!({})),
            strike(),
        ],
    }));
    let mut t = Table::new(r, &["wirer", "fiend", "villager", "villager"]);
    t.answer([Value::List(vec![seat(2), seat(3)]), seat(2)]);
    t.enter("night");
    assert!(t.alive(2), "the declared target was swapped away");
    assert!(!t.alive(3), "for the other wired seat");
    let visits = t.raised(&events::VISIT);
    assert_eq!(visits.len(), 3, "the wirer's two, and the fiend's one");
    let Event::Module { data, .. } = visits[2] else {
        panic!("a visit is a language event")
    };
    let to = data.as_map().unwrap().get(&name!("target"));
    assert_eq!(to, Some(&seat(3)), "nobody came to the door they left");
}

#[test]
fn an_action_that_was_stopped_visits_nobody() {
    let r = rules(json!({
        "roles": {
            "guard": role("good", "folk", &["bar"]),
            "fiend": role("evil", "fiend", &["strike"]),
        },
        "abilities": [
            { "ability": {
                "id": "bar",
                "trigger": { "intercept": { "event": "action-declared" } },
                "body": ["cancel"]
            } },
            strike(),
        ],
    }));
    let mut t = Table::new(r, &["guard", "fiend"]);
    t.answer([seat(0)]);
    t.enter("night");
    assert!(t.alive(0));
    assert_eq!(t.raised(&events::VISIT), [] as [&Event; 0]);
}

#[test]
fn a_dead_seance_holder_reads_the_death_record() {
    let r = rules(json!({
        "roles": {
            "medium": role("good", "folk", &["seance"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [preset("seance", "seance", json!({}))],
    }));
    let mut t = Table::new(r, &["medium", "villager"]);
    t.enter("night");
    assert_eq!(t.learned_fact(0, "deaths"), NOTHING, "only once dead");
    t.set(Subject::Seat(SeatId(0)), "alive", Value::Bool(false));
    t.history.push(death(0));
    t.enter("night");
    let deaths = t.learned_fact(0, "deaths");
    assert_eq!(deaths.len(), 1);
    assert_eq!(deaths[0].as_list().unwrap().len(), 1);
}

#[test]
fn kinship_learns_whether_two_seats_are_friendly() {
    let r = rules(json!({
        "roles": {
            "kin": role("good", "folk", &["kin"]),
            "fiend": role("evil", "fiend", &[]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [preset("kin", "kinship", json!({}))],
        "decls": { "relations": { "friendly": { "facet": "team", "pairs": [], "reflexive": true } } },
    }));
    let mut t = Table::new(r, &["kin", "villager", "villager", "fiend"]);
    t.answer([Value::List(vec![seat(1), seat(2)])]);
    t.enter("night");
    t.answer([Value::List(vec![seat(1), seat(3)])]);
    t.enter("night");
    assert_eq!(
        t.learned_fact(0, "friendly"),
        vec![Value::Bool(true), Value::Bool(false)]
    );
}

#[test]
fn rally_calls_a_module_and_raises_a_public_event_once() {
    let r = rules(json!({
        "roles": { "rouser": role("good", "folk", &["rally"]), "villager": role("good", "folk", &[]) },
        "abilities": [preset("rally", "rally", json!({}))],
        "decls": { "events": { "rallied": "public" } },
    }));
    let mut t = Table::new(r, &["rouser", "villager"]);
    t.enter("day");
    t.answer([seat(1)]);
    t.act(0, "rally").unwrap();
    let call = t.raised(&events::CALL)[0].clone();
    assert!(
        call.project(Viewer::Seat(SeatId(0))).is_none(),
        "calls are truth-only"
    );
    let rallied = t.raised(&name!("rallied"))[0].clone();
    assert!(rallied.project(Viewer::Public).is_some());
    assert!(
        matches!(t.act(0, "rally"), Err(LangError::NotUsable(_))),
        "one use"
    );
}

#[test]
fn kin_sight_shows_a_team_its_members_and_keeps_the_view_current() {
    let r = rules(json!({
        "roles": {
            "fiend": role("evil", "fiend", &[]),
            "lackey": role("evil", "servant", &[]),
            "switcher": role("good", "folk", &["switch"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [
            preset("sight", "kin-sight", json!({ "team": { "expr": { "name": "evil" } } })),
            preset("switch", "switch", json!({})),
        ],
        "game-abilities": ["sight"],
    }));
    let mut t = Table::new(r, &["fiend", "lackey", "switcher", "villager"]);
    t.enter("setup");
    let about = |s: u16, who: u16| -> Vec<Value> {
        t.learned(s)
            .into_iter()
            .filter(|(a, f, _)| *a == Subject::Seat(SeatId(who)) && f == "role")
            .map(|(_, _, v)| v)
            .collect()
    };
    assert_eq!(about(0, 1), vec![name("lackey")]);
    assert_eq!(about(1, 0), vec![name("fiend")]);
    assert!(
        about(2, 0).is_empty() && about(3, 1).is_empty(),
        "the good seats learn nothing"
    );
    t.enter("night");
    t.answer([Value::List(vec![seat(1), seat(3)])]);
    t.act(2, "switch").unwrap();
    let about = |s: u16, who: u16| -> Vec<Value> {
        t.learned(s)
            .into_iter()
            .filter(|(a, f, _)| *a == Subject::Seat(SeatId(who)) && f == "role")
            .map(|(_, _, v)| v)
            .collect()
    };
    assert_eq!(
        about(0, 1),
        vec![name("lackey"), name("villager")],
        "the view stays current"
    );
}

#[test]
fn puppeteer_makes_another_seat_use_an_ability() {
    let r = rules(json!({
        "roles": {
            "puppeteer": role("evil", "servant", &["pull"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [preset("pull", "puppeteer", json!({})), strike()],
    }));
    let mut t = Table::new(r, &["puppeteer", "villager", "villager"]);
    t.enter("night");
    t.answer([seat(1), seat(2)]);
    t.act(0, "pull").unwrap();
    assert!(!t.alive(2));
    let Event::Module { data, .. } = t.raised(&events::DEATH)[0] else {
        unreachable!()
    };
    assert_eq!(
        data.get(&name!("attacker")),
        Some(&seat(1)),
        "the puppet struck"
    );
}

#[test]
fn hex_all_wins_once_when_every_living_opponent_is_hexed() {
    let r = rules(json!({
        "roles": {
            "witch": role("evil", "fiend", &["hex", "win"]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [
            { "ability": {
                "id": "hex",
                "trigger": { "act": { "window": "night" } },
                "body": [
                    { "pick": { "var": "t", "from": { "players": { "cmp": ["it", "ne", "me"] } } } },
                    { "mark": { "on": { "get": "t" }, "kind": "hex" } }
                ]
            } },
            preset("win", "hex-all", json!({})),
        ],
    }));
    let mut t = Table::new(r, &["witch", "villager", "villager"]);
    t.enter("night");
    t.answer([seat(1)]);
    t.act(0, "hex").unwrap();
    assert_eq!(t.raised(&events::RESULT).len(), 0);
    t.answer([seat(2)]);
    t.act(0, "hex").unwrap();
    assert_eq!(t.raised(&events::RESULT).len(), 1);
    t.answer([seat(2)]);
    t.act(0, "hex").unwrap();
    assert_eq!(
        t.raised(&events::RESULT).len(),
        1,
        "a `when` fires on the change only"
    );
}

#[test]
fn a_remembered_decision_is_asked_once_per_phase() {
    let r = rules(json!({
        "roles": { "waverer": role("good", "folk", &["waver"]), "villager": role("good", "folk", &[]) },
        "abilities": [preset("waver", "wavering", json!({}))],
    }));
    let mut t = Table::new(r, &["waverer", "villager"]);
    t.answer([name("evil")]);
    t.enter("night");
    t.fire(Fire::Phase {
        phase: crate::id::PhaseId(name!("night")),
        edge: super::super::ast::Edge::Start,
    })
    .unwrap();
    assert_eq!(t.prompts.len(), 1, "the second run reuses the decision");
    t.answer([name("good")]);
    t.enter("night");
    assert_eq!(t.prompts.len(), 2, "a new phase asks again");
}

#[test]
fn a_narrator_judged_ability_waits_each_night_for_the_narrator_to_carry_it_out() {
    let r = rules(json!({
        "roles": { "dreamer": role("good", "folk", &["dream"]), "villager": role("good", "folk", &[]) },
        "abilities": [preset("dream", "narrator-judged", json!({}))],
    }));
    let mut t = Table::new(r, &["dreamer", "villager"]);
    t.answer([Value::Unit, Value::Unit]);
    t.enter("night");
    t.enter("day");
    t.enter("night");
    assert_eq!(t.prompts.len(), 2);
    assert!(
        t.prompts
            .iter()
            .all(|p| p.kind == super::super::ast::PromptKind::Judge
                && p.asked == super::super::run::Asked::Facilitator
                && p.key.holder == Some(SeatId(0)))
    );
}

#[test]
fn a_poll_asks_every_living_seat_and_announces_the_count() {
    let r = rules(json!({
        "roles": { "caller": role("good", "folk", &["poll"]), "villager": role("good", "folk", &[]) },
        "abilities": [preset("poll", "poll", json!({}))],
    }));
    let mut t = Table::new(r, &["caller", "villager", "villager"]);
    t.enter("day");
    t.answer([name("yes"), name("no"), name("yes")]);
    t.act(0, "poll").unwrap();
    let asked: BTreeSet<_> = t.prompts.iter().map(|p| p.key.member).collect();
    assert_eq!(
        asked,
        BTreeSet::from([Some(SeatId(0)), Some(SeatId(1)), Some(SeatId(2))])
    );
    let announced = t.history.iter().find_map(|e| match e {
        Event::Announced { value, .. } => Some(value.clone()),
        _ => None,
    });
    assert_eq!(announced, Some(Value::Int(2)));
}

#[test]
fn an_override_patches_an_ability_while_its_condition_holds() {
    let mut def = shield_rules();
    def["roles"]["jinx"] = role("evil", "servant", &[]);
    def["overrides"] = json!([{
        "ability": "shield",
        "when": { "in": [{ "name": "jinx" }, { "roles": { "among": "in-play" } }] },
        "patch": { "body": [] },
    }]);
    let mut t = Table::new(rules(def), &["warden", "fiend", "villager", "jinx"]);
    t.answer([seat(2)]);
    t.enter("night");
    assert!(!t.alive(2), "with the jinx in play the shield does nothing");
}

#[test]
fn without_a_narrator_the_narrators_choices_use_their_defaults() {
    let r = rules(json!({
        "roles": {
            "oracle": role("good", "folk", &["learn"]),
            "drifter": role("good", "wanderer", &[]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [preset("learn", "learn-one-of-two", json!({ "kind": { "expr": { "name": "wanderer" } } }))],
    }));
    let mut t = Table::new(r, &["oracle", "drifter", "villager"]);
    t.facilitator = false;
    t.enter("night");
    assert_eq!(t.prompts.len(), 0);
    assert_eq!(t.learned_fact(0, "one-of-two").len(), 1);
}

#[test]
fn a_seat_holding_an_ability_twice_fires_it_once_by_default() {
    let mut t = Table::new(rules(shield_rules()), &["warden", "villager", "villager"]);
    t.set(
        Subject::Seat(SeatId(0)),
        "granted",
        Value::List(vec![Value::Map(
            [(name!("ability"), name("shield"))].into(),
        )]),
    );
    t.answer([seat(1)]);
    t.enter("night");
    assert_eq!(t.prompts.len(), 1);
}

/// The presets, and the abilities the scenarios build from them, use every part and construct
/// of version 1.
#[test]
fn the_presets_cover_every_part_of_the_language() {
    let mut used = BTreeSet::new();
    for p in presets() {
        used.extend(check::parts(&p.template));
    }
    let parts = [
        // 6 triggers
        "phase",
        "event",
        "act",
        "when",
        "intercept",
        "static",
        // 6 selectors
        "players",
        "ring",
        "roles",
        "log",
        "zone",
        "marks",
        // 6 conditions
        "is",
        "has",
        "rel",
        "in",
        "cmp",
        "qnt",
        // 8 value expressions
        "attr",
        "agg",
        "dist",
        "var",
        "table",
        "stmt",
        "view",
        "op",
        // 17 effects
        "kill",
        "become",
        "swap",
        "mark",
        "set",
        "grant",
        "use",
        "tell",
        "reveal",
        "present",
        "channel",
        "move",
        "emit",
        "call",
        "win",
        "cancel",
        "rewrite",
        // 12 constructs, less override and preset, which are pack-level (tested above and by
        // every scenario here)
        "seq",
        "if",
        "pick",
        "each",
        "let",
        "after",
        "limit",
        "until",
        "order",
        "flags",
        // the additions that live in abilities
        "memo",
        "on-enter",
        "context",
        "signature",
        // added by the amendment to ADR 0007
        "judge",
        // added by ADR 0040
        "hidden",
        "reveal-deaths",
    ];
    let missing: Vec<_> = parts.iter().filter(|p| !used.contains(*p)).collect();
    assert!(missing.is_empty(), "no preset uses {missing:?}");
    assert_eq!(parts.len() - 7, 6 + 6 + 6 + 8 + 17 + 10);
}

#[test]
fn presets_round_trip_through_their_file_format() {
    for p in presets() {
        let json = serde_json::to_value(&p).unwrap();
        let back: super::super::rules::Preset = serde_json::from_value(json).unwrap();
        assert_eq!(back, p);
    }
}
