//! Seats shuffled or chosen by players before a game (ADR 0183), against a real Postgres and Valkey.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

#[path = "common/team.rs"]
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod team;

use std::collections::BTreeSet;

use serde_json::{Value, json};

use team::Server;

#[tokio::test]
async fn players_choose_their_seats_only_where_theyre_let_and_a_shuffle_keeps_everyone() {
    let server = Server::start().await;
    let mut table = server.lobby().await;
    let order = |lobby: &Value| -> Vec<u64> {
        let players = lobby["players"].as_array().unwrap().iter();
        players.map(|p| p["id"].as_u64().unwrap()).collect()
    };
    for screen in &mut table.screens {
        screen.settle().await;
    }
    let lobby = table.screens[0].last("lobby").unwrap();
    let before = order(&lobby);
    assert_eq!(lobby.get("choose_seats"), None);
    let (first, last) = (before[0], before[before.len() - 1]);

    // Not until they're let, and never anyone else.
    let own = json!({ "move": { "person": first, "to": before.len() - 1 } });
    table.screens[1].say(&own).await;
    table.screens[1].say(&json!("shuffle")).await;
    table.screens[1]
        .say(&json!({ "choose-seats": { "on": true } }))
        .await;
    table.screens[1].settle().await;
    assert_eq!(order(&table.screens[1].last("lobby").unwrap()), before);
    table.screens[0]
        .say(&json!({ "choose-seats": { "on": true } }))
        .await;
    table.screens[0].settle().await;
    table.screens[1]
        .say(&json!({ "move": { "person": last, "to": 0 } }))
        .await;
    table.screens[1].settle().await;
    let lobby = table.screens[1].last("lobby").unwrap();
    assert_eq!(
        (order(&lobby), &lobby["choose_seats"]),
        (before.clone(), &json!(true))
    );
    table.screens[1].say(&own).await;
    table.screens[1].settle().await;
    assert_eq!(
        order(&table.screens[1].last("lobby").unwrap()).last(),
        Some(&first)
    );

    // One order in 120 is the same as before, so a few shuffles are all but sure to change it.
    let mut orders = BTreeSet::new();
    for _ in 0..8 {
        table.screens[0].say(&json!("shuffle")).await;
        table.screens[0].settle().await;
        let now = order(&table.screens[0].last("lobby").unwrap());
        assert_eq!(
            BTreeSet::from_iter(now.clone()),
            BTreeSet::from_iter(before.clone())
        );
        orders.insert(now);
    }
    assert!(orders.len() > 1);
}
