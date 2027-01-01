//! Fuzzing how the server reads what browsers send it
//! ([testing.md](../../../docs/design/testing.md#soak-tests-fuzzing-and-chaos)).
//! Anyone can send a room's WebSocket anything, so reading a message returns a message or
//! nothing, never panics, whatever it's given.
//!
//! Inputs are real messages with random edits, which reach further into the reader than random
//! text does, and random text. Every `cargo test` tries a few; the nightly run tries many more:
//!
//! ```sh
//! HUSHFIRE_FUZZ_CASES=20000 cargo test -p hushfire-server --test fuzz --locked --release
//! ```
//!
//! A failure is shrunk and kept in `proptest-regressions/`, which is committed, so it's tried first
//! from then on: a crash found by fuzzing becomes a normal test before it's fixed.

#![allow(
    clippy::unwrap_used,
    reason = "a test panics on setup failures, which aren't what it's testing"
)]

use hushfire_server::room::protocol::Incoming;
use proptest::prelude::*;
use serde_json::{Value, json};

/// How many inputs each property tries: a few unless the nightly run asks for more.
fn config() -> ProptestConfig {
    let cases = std::env::var("HUSHFIRE_FUZZ_CASES")
        .ok()
        .and_then(|cases| cases.parse().ok())
        .unwrap_or(64);
    ProptestConfig {
        cases,
        ..ProptestConfig::default()
    }
}

/// One of each kind of message a browser sends.
fn messages() -> Vec<Value> {
    let answer = json!({ "prompt": "night-choice", "forSeat": 2, "answer": { "seats": [1] } });
    let advance = json!({ "prompt": "advance", "answer": "acknowledge" });
    let alive = json!({ "set-alive": { "seat": 1, "alive": false } });
    let role = json!({ "set-role": { "seat": 0, "role": "villager", "tell": false } });
    vec![
        json!({ "enter": { "key": "a-room-key" } }),
        json!({ "hello": { "format": 1 } }),
        json!({ "hello": { "format": 1, "have": { "edition": 7, "step": 12 } } }),
        json!({ "answer": { "reference": 3, "answer": answer } }),
        json!({ "answer": { "reference": 4, "answer": advance } }),
        json!("start"),
        json!({ "fill": { "players": 5 } }),
        json!({ "move": { "person": 2, "to": 0 } }),
        json!({ "remove": { "person": 2 } }),
        json!("leave"),
        json!({ "act": { "reference": 5, "action": "undo" } }),
        json!({ "act": { "reference": 6, "action": alive } }),
        json!({ "act": { "reference": 7, "action": role } }),
        json!("lobby"),
        json!("close"),
    ]
}

/// Reads a message as the room's WebSocket does.
fn read(text: &str) -> Option<Incoming> {
    serde_json::from_str(text).ok()
}

/// A JSON value with random edits: a key, a number or a string changed, or a part nested again.
fn edited(value: Value) -> BoxedStrategy<Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(Value::from),
        any::<u64>().prop_map(Value::from),
        any::<f64>().prop_map(Value::from),
        ".{0,12}".prop_map(Value::from),
        Just(json!({})),
        Just(json!([])),
    ];
    match value {
        Value::Object(map) if !map.is_empty() => {
            let entries: Vec<(String, Value)> = map.into_iter().collect();
            (any::<prop::sample::Index>(), 0..4_u8, leaf, ".{0,8}")
                .prop_flat_map(move |(which, how, leaf, key)| {
                    let mut entries = entries.clone();
                    let at = which.index(entries.len());
                    let (name, inner) = entries.remove(at);
                    let rebuilt = move |name: String, inner: Value| {
                        let mut map = serde_json::Map::new();
                        for (k, v) in entries.iter().cloned() {
                            map.insert(k, v);
                        }
                        map.insert(name, inner);
                        Value::Object(map)
                    };
                    match how {
                        0 => Just(rebuilt(name, leaf)).boxed(),
                        1 => Just(rebuilt(key, inner)).boxed(),
                        2 => Just(rebuilt(name, json!([inner]))).boxed(),
                        _ => edited(inner)
                            .prop_map(move |inner| rebuilt(name.clone(), inner))
                            .boxed(),
                    }
                })
                .boxed()
        }
        Value::Array(items) if !items.is_empty() => (any::<prop::sample::Index>(), leaf)
            .prop_map(move |(which, leaf)| {
                let mut items = items.clone();
                let at = which.index(items.len());
                items[at] = leaf;
                Value::Array(items)
            })
            .boxed(),
        _ => leaf.boxed(),
    }
}

fn an_edited_message() -> impl Strategy<Value = Value> {
    proptest::sample::select(messages()).prop_flat_map(edited)
}

/// A message's text with bytes changed, kept as text since a WebSocket text frame is UTF-8.
fn garbled() -> impl Strategy<Value = String> {
    (
        proptest::sample::select(messages()),
        proptest::collection::vec((any::<prop::sample::Index>(), any::<char>()), 1..6),
    )
        .prop_map(|(message, changes)| {
            let mut chars: Vec<char> = message.to_string().chars().collect();
            for (at, c) in changes {
                let at = at.index(chars.len());
                chars[at] = c;
            }
            chars.into_iter().collect()
        })
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn reading_an_edited_message_never_panics(message in an_edited_message()) {
        let _ = read(&message.to_string());
    }

    #[test]
    fn reading_a_garbled_message_never_panics(text in garbled()) {
        let _ = read(&text);
    }

    #[test]
    fn reading_random_text_never_panics(text in "\\PC{0,300}") {
        let _ = read(&text);
    }

    #[test]
    fn reading_deeply_nested_json_never_panics(depth in 0..20_000_usize, open in "[\\[{]") {
        let opening = if open == "[" { "[" } else { "{\"enter\":" };
        let _ = read(&opening.repeat(depth));
    }
}

#[test]
fn every_message_the_edits_start_from_is_one_the_server_reads() {
    for message in messages() {
        assert!(read(&message.to_string()).is_some(), "{message}");
    }
}
