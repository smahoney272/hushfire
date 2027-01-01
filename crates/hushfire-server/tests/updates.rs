//! Looking for a newer release ([ADR 0173](../../../docs/adr/0173-releases-and-update-checks.md)): who's told, and
//! what the project's site is told, which is nothing.

#![allow(clippy::unwrap_used, reason = "tests may panic on setup failures")]

#[allow(dead_code, reason = "shared with tests that need more of it")]
mod common;
#[path = "common/team.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod team;

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::Request;
use axum::http::{Method, StatusCode};
use hushfire_server::moderation::Role;
use hushfire_server::updates::UpdatesConfig;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use url::Url;

use team::{ORIGIN, Server};

const UPDATE: &str = "/api/console/update";

/// Everything the project's site was told, one string a request.
type Asked = Arc<Mutex<Vec<String>>>;

/// A site that answers everything with `body`.
async fn site(body: String) -> (Url, Asked) {
    let asked = Asked::default();
    let log = asked.clone();
    let app = Router::new().fallback(move |request: Request| async move {
        let said = format!("{} {:?}", request.uri(), request.headers());
        log.lock().unwrap().push(said);
        body
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await });
    let feed = format!("http://{address}/release.json").parse().unwrap();
    (feed, asked)
}

async fn server(check: bool, feed: Url) -> Server {
    Server::start_with(|config| *config.updates = UpdatesConfig { check, feed }).await
}

#[tokio::test]
async fn operators_hear_of_a_newer_release_and_nobody_else_can_ask() {
    let release = json!({ "version": "999.0.0", "security": "998.0.0" });
    let (feed, asked) = site(release.to_string()).await;
    let server = server(true, feed).await;
    let mo = server.hire("mo", Role::Moderator).await;
    let ben = server.sign_up("ben").await;
    for (who, status) in [
        (None, StatusCode::UNAUTHORIZED),
        (Some(&ben), StatusCode::FORBIDDEN),
        (Some(&mo), StatusCode::FORBIDDEN),
    ] {
        let answer = server.request(Method::GET, UPDATE, who, ORIGIN, Value::Null);
        assert_eq!(answer.await.0, status);
    }
    assert!(
        asked.lock().unwrap().is_empty(),
        "only an operator's look asks"
    );

    let op = server.hire("op", Role::Operator).await;
    for _ in 0..3 {
        let (status, found) = server.get(UPDATE, &op).await;
        assert_eq!(status, StatusCode::OK);
        let expected =
            json!({ "state": "newer", "version": "999.0.0", "security": true, "notes": null });
        assert_eq!(found, expected);
    }
    let asked = asked.lock().unwrap();
    assert_eq!(asked.len(), 1, "an answer is kept");
    // Neither whose instance it is, nor what it runs.
    for private in [hushfire_server::VERSION, "Hushfire/", "cookie", "referer"] {
        assert!(!asked[0].contains(private), "{private}: {}", asked[0]);
    }
}

#[tokio::test]
async fn an_instance_that_says_not_to_look_asks_nobody() {
    let (feed, asked) = site(json!({ "version": "999.0.0" }).to_string()).await;
    let server = server(false, feed).await;
    let op = server.hire("op", Role::Operator).await;
    let (_, found) = server.get(UPDATE, &op).await;
    assert_eq!(found, json!({ "state": "off" }));
    assert!(asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn an_answer_that_isnt_a_release_is_no_answer() {
    for body in ["<html>Not found</html>".to_owned(), " ".repeat(100_000)] {
        let (feed, asked) = site(body).await;
        let server = server(true, feed).await;
        let op = server.hire("op", Role::Operator).await;
        for _ in 0..2 {
            let (status, found) = server.get(UPDATE, &op).await;
            assert_eq!(status, StatusCode::OK);
            assert_eq!(found, json!({ "state": "unknown" }));
        }
        assert_eq!(
            asked.lock().unwrap().len(),
            1,
            "it isn't asked at each look"
        );
    }
}
