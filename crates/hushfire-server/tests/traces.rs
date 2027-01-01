//! The traces for an operator's monitoring: requests and what they waited for are sent, and reports and moderation
//! leave none. `tests/logs.rs` checks that nothing private is in them. Docker must be running, unless `pnpm check`
//! shares its services.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

#[path = "common/collector.rs"]
mod collector;

#[path = "common/team.rs"]
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod team;

use std::io;

use axum::http::{Method, StatusCode};
use hushfire_server::logging;
use hushfire_server::traces::Traces;
use serde_json::Value;
use tracing_subscriber::util::SubscriberInitExt as _;

use team::*;

fn spans(sent: &str) -> Vec<Value> {
    let messages = sent
        .lines()
        .map(|m| serde_json::from_str::<Value>(m).unwrap());
    messages
        .flat_map(|m| {
            m["resourceSpans"][0]["scopeSpans"][0]["spans"]
                .as_array()
                .unwrap()
                .clone()
        })
        .collect()
}

#[tokio::test]
async fn requests_are_traced_and_reports_and_moderation_arent() {
    let traces = Traces::default();
    // Whatever the log is told to leave out.
    logging::subscriber(Some("error"), io::sink, &traces).init();
    let server = Server::start().await;
    let (address, sent) = collector::start().await;
    traces.send(&address).unwrap();

    let id = "0198c0de-0000-7000-8000-000000000000";
    for path in [
        "/api/account/reports".to_owned(),
        "/api/moderation".to_owned(),
        format!("/api/reports/{id}"),
        format!("/api/actions/{id}"),
    ] {
        server.stranger(Method::GET, &path, Value::Null).await;
    }
    server
        .stranger(Method::POST, "/api/reports", Value::Null)
        .await;
    let table = server.lobby().await;
    let gone = format!("/api/rooms/{}/tapioca", table.seats[0].room);
    let (status, _) = server.stranger(Method::GET, &gone, Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let sent = sent.settled().await;
    for private in ["report", "moderation", "actions", "tapioca", id] {
        assert!(!sent.contains(private), "{private} is in\n{sent}");
    }
    let spans = spans(&sent);
    let named = |name: &str| {
        spans
            .iter()
            .filter(|s| s["name"] == name)
            .collect::<Vec<_>>()
    };
    let opened = named("POST /api/rooms");
    assert_eq!(opened.len(), 1);
    assert_eq!(named("GET none").len(), 1);

    // Each wait for the database is part of a request that was sent too.
    let waits = named("wait for the database");
    assert!(
        waits
            .iter()
            .any(|w| w["parentSpanId"] == opened[0]["spanId"])
    );
    for wait in waits {
        let within =
            |s: &&Value| s["spanId"] == wait["parentSpanId"] && s["traceId"] == wait["traceId"];
        let request = spans.iter().find(within).unwrap();
        assert_eq!(request["kind"], 2);
    }

    // Nothing ties a room's updates to each other.
    let updates = named("room update");
    assert!(updates.len() > 1);
    let mut apart: Vec<_> = updates
        .iter()
        .map(|u| u["traceId"].as_str().unwrap())
        .collect();
    apart.sort_unstable();
    apart.dedup();
    assert_eq!(apart.len(), updates.len());
    assert!(
        updates
            .iter()
            .all(|u| u["attributes"] == serde_json::json!([]))
    );
}
