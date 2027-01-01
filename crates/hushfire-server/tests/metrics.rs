//! The numbers for an operator's monitoring: they count what happens, stay off the instance's own
//! address, and never say who or which room. Docker must be running, unless `pnpm check` shares its
//! services.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

#[path = "common/team.rs"]
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod team;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt as _;
use hushfire_server::metrics;
use serde_json::Value;
use tower::ServiceExt as _;

use team::*;

async fn read(server: &Server) -> String {
    let request = Request::get("/metrics").body(Body::empty()).unwrap();
    let response = metrics::router(server.state.clone())
        .oneshot(request)
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    String::from_utf8(bytes.to_vec()).unwrap()
}

/// The number on the line that starts with `name`.
fn value(page: &str, name: &str) -> u64 {
    let line = page
        .lines()
        .find_map(|line| line.strip_prefix(name)?.strip_prefix(' '));
    line.unwrap_or_else(|| panic!("no {name} in\n{page}"))
        .parse()
        .unwrap()
}

#[tokio::test]
async fn a_game_and_its_requests_are_counted_and_nobody_is_named() {
    let server = Server::start().await;
    let before = read(&server).await;
    assert_eq!(value(&before, "hushfire_people_in_rooms"), 0);
    assert_eq!(value(&before, "hushfire_database_up"), 1);
    assert_eq!(value(&before, "hushfire_valkey_up"), 1);
    assert_eq!(value(&before, "hushfire_room_update_seconds_count"), 0);

    let mut table = server.lobby().await;
    table.screens[0].say(&serde_json::json!("start")).await;
    for screen in &mut table.screens {
        screen.until("view").await;
    }
    for screen in &mut table.screens {
        screen.settle().await;
    }

    let page = read(&server).await;
    let people = u64::try_from(table.screens.len()).unwrap();
    assert_eq!(value(&page, "hushfire_people_in_rooms"), people);
    assert_eq!(value(&page, "hushfire_games"), 1);
    assert_eq!(value(&page, "hushfire_rooms_open"), 1);
    assert!(value(&page, "hushfire_room_update_seconds_count") > 0);
    let opened =
        "hushfire_http_requests_total{method=\"POST\",route=\"/api/rooms\",status=\"201\"}";
    assert_eq!(value(&page, opened), 1);

    let room = table.seats[0].room.clone();
    for private in PLAYERS.into_iter().chain(["Nia", room.as_str()]) {
        assert!(!page.contains(private), "{private} is in\n{page}");
    }
}

#[tokio::test]
async fn addresses_people_make_up_share_one_line() {
    let server = Server::start().await;
    for path in ["/tapioca", "/api/tapioca?who=me", "/metrics"] {
        let (status, _) = server.stranger(Method::GET, path, Value::Null).await;
        // The metrics have an address of their own, so the instance's doesn't serve them.
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
    let page = read(&server).await;
    let lost = "hushfire_http_requests_total{method=\"GET\",route=\"none\",status=\"404\"}";
    assert_eq!(value(&page, lost), 3);
    assert!(!page.contains("tapioca"), "{page}");
}

/// An operator isn't told of a report about them, so no number may move when one is made or dealt with.
#[tokio::test]
async fn nothing_counts_a_report_or_what_moderators_do() {
    let server = Server::start().await;
    let requests = |page: &str| -> Vec<String> {
        let ours = page.lines().filter(|line| line.contains("_http_"));
        ours.map(str::to_owned).collect()
    };
    let before = requests(&read(&server).await);
    let id = "0198c0de-0000-7000-8000-000000000000";
    for (method, path) in [
        (Method::POST, "/api/reports".to_owned()),
        (Method::GET, format!("/api/reports/{id}")),
        (Method::POST, format!("/api/photos/{id}/report")),
        (Method::GET, format!("/api/actions/{id}")),
        (Method::POST, format!("/api/actions/{id}/appeal")),
        (Method::GET, "/api/account/actions".to_owned()),
        (Method::GET, "/api/account/reports".to_owned()),
        (Method::GET, "/api/moderation".to_owned()),
        (Method::POST, format!("/api/moderation/cases/{id}/claim")),
        (Method::GET, format!("/api/spaces/{id}/moderation")),
    ] {
        server.stranger(method, &path, Value::Null).await;
        assert_eq!(requests(&read(&server).await), before, "{path}");
    }
    server
        .stranger(Method::GET, "/api/safety", Value::Null)
        .await;
    assert_ne!(requests(&read(&server).await), before);
}
