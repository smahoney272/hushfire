//! What operators tell everyone: an announcement, and a restart that's planned (instances.md
//! sections 5 and 7).

#![allow(clippy::unwrap_used, reason = "tests may panic on setup failures")]

#[allow(dead_code, reason = "shared with tests that need more of it")]
mod common;
#[path = "common/team.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod team;

use axum::http::{Method, StatusCode};
use hushfire_server::moderation::Role;
use serde_json::{Value, json};

use team::{ORIGIN, Server};

const TOLD: &str = "/api/notices";
const CONSOLE: &str = "/api/console/notices";
const ANNOUNCE: &str = "/api/console/announcement";
const RESTART: &str = "/api/console/restart";

/// What anyone's app is told.
async fn told(server: &Server) -> Value {
    let (status, told) = server.stranger(Method::GET, TOLD, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{told}");
    told
}

/// The same, as a server that has just started tells it.
async fn told_after_a_restart(server: &Server) -> Value {
    let state = hushfire_server::prepare(&server.config).await.unwrap();
    serde_json::to_value(state.notices.now().await).unwrap()
}

fn nothing() -> Value {
    json!({ "announcement": null, "restart": null })
}

#[tokio::test]
async fn everyone_is_told_an_announcement_until_its_removed() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    assert_eq!(told(&server).await, nothing());

    let words = json!({ "words": "  Games night\n is on Friday. ", "hours": null });
    server.done(ANNOUNCE, &op, words).await;
    let first = told(&server).await["announcement"].clone();
    assert_eq!(first["words"], "Games night is on Friday.");
    assert_eq!(first["ends"], Value::Null);
    assert_eq!(server.get(CONSOLE, &op).await.1["announcement"], first);

    // Another takes its place, with an id of its own, so people who hid the first see it.
    let words = json!({ "words": "It's on Saturday.", "hours": 24 });
    server.done(ANNOUNCE, &op, words).await;
    let second = told(&server).await["announcement"].clone();
    assert_eq!(second["words"], "It's on Saturday.");
    assert_ne!(second["id"], first["id"]);
    assert!(second["ends"].is_i64());
    assert_eq!(told_after_a_restart(&server).await["announcement"], second);

    server
        .done(ANNOUNCE, &op, json!({ "words": null, "hours": null }))
        .await;
    assert_eq!(told(&server).await, nothing());
    assert_eq!(server.log().await[1..], ["announced"; 3]);
}

#[tokio::test]
async fn an_announcement_ends_by_itself() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let words = json!({ "words": "Back soon.", "hours": 1 });
    server.done(ANNOUNCE, &op, words).await;
    server
        .sql("UPDATE notices SET until = now() - interval '1 second'")
        .await;
    assert_eq!(server.get(CONSOLE, &op).await.1, nothing());
    assert_eq!(told_after_a_restart(&server).await, nothing());
}

#[tokio::test]
async fn an_announcement_says_something_and_isnt_long() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let say = |words: String, hours: Option<u16>| json!({ "words": words, "hours": hours });
    let refused = server.refused(ANNOUNCE, &op, say(" \n ".into(), None));
    assert_eq!(refused.await, "no-words");
    let refused = server.refused(ANNOUNCE, &op, say("é".repeat(281), None));
    assert_eq!(refused.await, "too-long");
    for hours in [0, 721] {
        let refused = server.refused(ANNOUNCE, &op, say("Hello".into(), Some(hours)));
        assert_eq!(refused.await, "out-of-date");
    }
    assert_eq!(told(&server).await, nothing());
    server
        .done(ANNOUNCE, &op, say("é".repeat(280), Some(720)))
        .await;
}

#[tokio::test]
async fn everyone_is_warned_of_a_restart_until_its_over() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    server.done(RESTART, &op, json!({ "minutes": 10 })).await;
    let restart = told(&server).await["restart"].clone();
    let seconds = restart["seconds"].as_u64().unwrap();
    assert!((570..=600).contains(&seconds), "{restart}");

    // A server that starts long before then wasn't that restart.
    let still = told_after_a_restart(&server).await;
    assert_eq!(still["restart"]["id"], restart["id"]);

    // Once its time comes, it says so until the server is back.
    server
        .sql("UPDATE notices SET until = now() - interval '1 minute'")
        .await;
    assert_eq!(server.get(CONSOLE, &op).await.1["restart"]["seconds"], 0);
    assert_eq!(told_after_a_restart(&server).await, nothing());
    assert_eq!(server.get(CONSOLE, &op).await.1, nothing());

    // One an operator does a little early counts as well.
    server.done(RESTART, &op, json!({ "minutes": 5 })).await;
    assert_eq!(told_after_a_restart(&server).await, nothing());
}

#[tokio::test]
async fn a_restart_can_be_moved_or_called_off_and_is_forgotten() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    server.done(RESTART, &op, json!({ "minutes": 10 })).await;
    server.done(RESTART, &op, json!({ "minutes": 60 })).await;
    let moved = told(&server).await["restart"]["seconds"].as_u64().unwrap();
    assert!(moved > 3500);
    server.done(RESTART, &op, json!({ "minutes": null })).await;
    assert_eq!(told(&server).await, nothing());
    // Calling off nothing isn't news.
    server.done(RESTART, &op, json!({ "minutes": null })).await;
    assert_eq!(server.log().await[1..], ["restart-planned"; 3]);
    for minutes in [0, 1441] {
        let asked = json!({ "minutes": minutes });
        assert_eq!(server.refused(RESTART, &op, asked).await, "out-of-date");
    }

    // One that never happened doesn't stay up for good.
    server.done(RESTART, &op, json!({ "minutes": 10 })).await;
    server
        .sql("UPDATE notices SET until = now() - interval '16 minutes'")
        .await;
    assert_eq!(server.get(CONSOLE, &op).await.1, nothing());
}

#[tokio::test]
async fn only_operators_tell_everyone() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mo = server.hire("mo", Role::Moderator).await;
    let ada = server.hire("ada", Role::Auditor).await;
    let ben = server.sign_up("ben").await;
    let tries = [
        (None, StatusCode::UNAUTHORIZED),
        (Some(&ben), StatusCode::FORBIDDEN),
        (Some(&mo), StatusCode::FORBIDDEN),
        (Some(&ada), StatusCode::FORBIDDEN),
    ];
    for (who, status) in tries {
        for (method, path, body) in [
            (Method::GET, CONSOLE, Value::Null),
            (
                Method::POST,
                ANNOUNCE,
                json!({ "words": "Hi", "hours": null }),
            ),
            (Method::POST, RESTART, json!({ "minutes": 10 })),
        ] {
            let asked = server.request(method, path, who, ORIGIN, body).await;
            assert_eq!(asked.0, status, "{path}");
        }
    }
    let elsewhere = "https://elsewhere.example";
    let body = json!({ "minutes": 10 });
    let asked = server.request(Method::POST, RESTART, Some(&op), elsewhere, body);
    assert_eq!(asked.await.0, StatusCode::FORBIDDEN);
    assert_eq!(told(&server).await, nothing());
}
