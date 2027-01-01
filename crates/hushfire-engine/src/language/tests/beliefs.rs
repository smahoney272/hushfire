//! What the setup feeds the language: a role a seat wrongly believes it holds, and the setup's
//! role list, which bounds the roles in and out of play.

use serde_json::json;

use crate::event::Event;
use crate::id::{Fact, SeatId};
use crate::layers::Subject;
use crate::value::Value;

use super::super::ast::PromptKind;
use super::super::store;
use super::{Table, name, role, rules, seat};

fn ability(id: &str, trigger: serde_json::Value, body: serde_json::Value) -> serde_json::Value {
    json!({ "ability": { "id": id, "trigger": trigger, "body": body } })
}

fn night() -> serde_json::Value {
    json!({ "phase": { "phase": "night" } })
}

/// A seer who looks at night, a sentinel who can't be killed, and two roles with no abilities.
fn table() -> Table {
    Table::new(seer_and_sentinel(), &["dreamer", "villager"])
}

fn seer_and_sentinel() -> super::super::rules::Rules {
    rules(json!({
        "roles": {
            "seer": role("good", "folk", &["look"]),
            "sentinel": role("good", "folk", &["bulwark"]),
            "dreamer": role("good", "odd", &[]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [
            ability("look", night(), json!([{ "tell": {
                "to": { "of": ["me"] }, "fact": "looked", "value": { "lit": { "bool": true } },
            } }])),
            ability("bulwark", json!({ "static": { "query": "defence", "value": { "int": 1 } } }), json!([])),
        ],
    }))
}

fn believes(t: &mut Table, role: &str) {
    t.set(
        Subject::Seat(SeatId(0)),
        store::BELIEVES.as_str(),
        name(role),
    );
}

#[test]
fn a_seat_runs_the_abilities_of_a_role_it_believes_it_holds_but_learns_false_things() {
    let mut t = table();
    believes(&mut t, "seer");
    t.answer([Value::Bool(false)]);
    t.enter("night");
    assert_eq!(t.prompts.len(), 1, "the Narrator picks the false answer");
    assert_eq!(t.prompts[0].kind, PromptKind::FalseInfo);
    assert_eq!(t.learned_fact(0, "looked"), vec![Value::Bool(false)]);
    assert_eq!(t.learned_fact(1, "looked"), vec![], "nobody else");
}

#[test]
fn a_believed_roles_statics_are_off() {
    let mut t = table();
    assert_eq!(t.query("defence", vec![seat(0)]), Value::Int(0));
    believes(&mut t, "sentinel");
    assert_eq!(t.query("defence", vec![seat(0)]), Value::Int(0));
    // The real holder's static does count.
    let real = Table::new(seer_and_sentinel(), &["sentinel", "villager"]);
    assert_eq!(real.query("defence", vec![seat(0)]), Value::Int(1));
}

#[test]
fn roles_in_and_out_of_play_keep_to_the_setups_role_list() {
    let pick =
        json!({ "pick": { "var": "role", "from": { "roles": { "among": "not-in-play" } } } });
    let tell =
        json!({ "tell": { "to": { "of": ["me"] }, "fact": "named", "value": { "get": "role" } } });
    let r = rules(json!({
        "roles": {
            "seer": role("good", "folk", &["name"]),
            "sentinel": role("good", "folk", &[]),
            "dreamer": role("good", "odd", &[]),
            "villager": role("good", "folk", &[]),
        },
        "abilities": [ability("name", night(), json!([pick, tell]))],
    }));
    let mut all = Table::new(r.clone(), &["seer", "villager"]);
    all.answer([name("dreamer")]);
    all.enter("night");
    assert_eq!(
        all.prompts[0].options,
        vec![name("dreamer"), name("sentinel")]
    );

    let mut listed = Table::new(r, &["seer", "villager"]);
    listed.happen(vec![Event::Announced {
        about: Subject::Game,
        fact: Fact(store::ROLE_LIST),
        value: Value::List(vec![name("seer"), name("villager"), name("sentinel")]),
    }]);
    listed.answer([name("sentinel")]);
    listed.enter("night");
    assert_eq!(listed.prompts[0].options, vec![name("sentinel")]);
}
