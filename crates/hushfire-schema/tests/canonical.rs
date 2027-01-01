//! Properties of the canonical form: one pack, however it's spelt, has one fingerprint.
#![allow(
    clippy::unwrap_used,
    reason = "test strategies and helpers outside #[test] functions"
)]

mod common;

use std::collections::BTreeMap;

use common::{compile_ok, fixture, put};
use hushfire_engine::id::Name;
use hushfire_engine::value::Value;
use hushfire_schema::pack::SetupId;
use proptest::prelude::*;

/// Names that read the same plain or quoted: they start with a letter and aren't YAML's words.
fn name() -> impl Strategy<Value = Name> {
    "[a-z][a-z0-9]{0,6}(-[a-z0-9]{1,4})?"
        .prop_filter("YAML words", |s| {
            !matches!(s.as_str(), "true" | "false" | "null")
        })
        .prop_map(|s| Name::new(s).unwrap())
}

/// The values an author can write in settings.
fn value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Unit),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(Value::Int),
        name().prop_map(Value::Name),
    ];
    leaf.prop_recursive(3, 24, 4, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..4).prop_map(Value::List),
            prop::collection::btree_map(name(), inner, 0..4).prop_map(Value::Map),
        ]
    })
}

/// YAML flow style, plain scalars, keys in the order given.
fn yaml(value: &Value) -> String {
    match value {
        Value::Unit => "~".to_owned(),
        Value::Bool(b) => b.to_string(),
        Value::Int(n) => n.to_string(),
        Value::Name(n) => n.to_string(),
        Value::List(items) => format!(
            "[{}]",
            items.iter().map(yaml).collect::<Vec<_>>().join(", ")
        ),
        Value::Map(map) => format!(
            "{{{}}}",
            map.iter()
                .map(|(k, v)| format!("{k}: {}", yaml(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Value::Seat(_) | Value::Text(_) => unreachable!("not generated"),
    }
}

/// JSON, quoted names, keys in reverse order.
fn json(value: &Value) -> String {
    match value {
        Value::Unit => "null".to_owned(),
        Value::Name(n) => format!("\"{n}\""),
        Value::List(items) => format!("[{}]", items.iter().map(json).collect::<Vec<_>>().join(",")),
        Value::Map(map) => format!(
            "{{{}}}",
            map.iter()
                .rev()
                .map(|(k, v)| format!("\"{k}\": {}", json(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        other => yaml(other),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn two_spellings_of_the_same_settings_have_one_fingerprint(settings in value()) {
        let mut as_yaml = fixture();
        put(
            &mut as_yaml,
            "setups/small-circle.yaml",
            &format!("players: {{min: 5, max: 7}}\nroles: [shade]\nsettings: {}\n", yaml(&settings)),
        );
        let mut as_json = fixture();
        put(
            &mut as_json,
            "setups/small-circle.json",
            &format!(r#"{{"settings": {}, "roles": ["shade"], "players": {{"max": 7, "min": 5}}}}"#, json(&settings)),
        );
        as_json.remove("setups/small-circle.yaml");

        let a = compile_ok(&as_yaml).compiled;
        let b = compile_ok(&as_json).compiled;
        prop_assert_eq!(&a.fingerprint, &b.fingerprint);
        let setup = &a.pack.setups[&SetupId::new("small-circle").unwrap()];
        prop_assert_eq!(&setup.settings, &settings);
    }

    #[test]
    fn compiling_is_deterministic_and_reads_back(settings in value()) {
        let mut files = fixture();
        put(
            &mut files,
            "setups/small-circle.yaml",
            &format!("players: {{min: 5, max: 7}}\nroles: [shade]\nsettings: {}\n", yaml(&settings)),
        );
        let first = compile_ok(&files).compiled;
        let second = compile_ok(&files).compiled;
        prop_assert_eq!(&first, &second);
        let read = hushfire_schema::compile::Compiled::from_json(&first.json).unwrap();
        prop_assert_eq!(read, first);
    }
}

#[test]
fn map_keys_in_any_order_give_one_value() {
    let mut a = fixture();
    put(
        &mut a,
        "setups/small-circle.yaml",
        "players: {min: 5, max: 7}\nroles: [shade]\nsettings: {b: 1, a: 2}\n",
    );
    let mut b = fixture();
    put(
        &mut b,
        "setups/small-circle.yaml",
        "settings:\n  a: 2\n  b: 1\nroles: [shade]\nplayers: {max: 7, min: 5}\n",
    );
    let a = compile_ok(&a).compiled;
    assert_eq!(a.fingerprint, compile_ok(&b).compiled.fingerprint);
    let expected: BTreeMap<_, _> = [("a", 2), ("b", 1)]
        .into_iter()
        .map(|(k, v)| (Name::new(k).unwrap(), Value::Int(v)))
        .collect();
    assert_eq!(
        a.pack.setups[&SetupId::new("small-circle").unwrap()].settings,
        Value::Map(expected)
    );
}
