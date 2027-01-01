//! Rooms whose players do without some aids
//! ([ADR 0098](../../../docs/adr/0098-rooms-without-aids.md)). Docker must be running.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
#[path = "common/team.rs"]
mod team;

use axum::http::StatusCode;
use hushfire_server::room::protocol::Admission;
use serde_json::{Value, json};
use team::{Screen, Server, born};

const NAMES: [&str; 5] = ["ana", "bo", "cy", "dee", "eli"];

/// Five people's screens in the lobby of a new room the rules run, opened with `without`.
async fn room(server: &Server, without: Value) -> Vec<Screen> {
    let mut seats: Vec<Admission> = Vec::new();
    for name in NAMES {
        let mut body = json!({ "who": { "name": name }, "born": born() });
        let path = if let Some(first) = seats.first() {
            format!("/api/rooms/{}/people", first.room)
        } else {
            body["game"] = json!("werewolf");
            body["rules"] = json!(true);
            body["without"] = without.clone();
            "/api/rooms".to_owned()
        };
        let who = server.sign_up(name).await;
        let (status, body) = server.post(&path, &who, body).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        seats.push(serde_json::from_value(body).unwrap());
    }
    let mut screens = Vec::new();
    for seat in &seats {
        screens.push(server.enter(seat).await);
    }
    screens
}

#[tokio::test]
async fn everyone_is_told_which_aids_a_room_is_without() {
    let server = Server::start().await;
    let mut screens = Box::pin(room(&server, json!(["claims", "notes"]))).await;
    for screen in &mut screens {
        screen.settle().await;
        let lobby = screen.last("lobby").unwrap();
        assert_eq!(lobby["without"], json!(["notes", "claims"]));
    }
    screens[0].say(&json!("start")).await;
    for screen in &mut screens {
        screen.until("room").await;
        let playing = screen.last("room").unwrap();
        assert_eq!(playing["without"], json!(["notes", "claims"]));
    }
}

#[tokio::test]
async fn a_room_has_every_aid_unless_it_was_opened_without() {
    let server = Server::start().await;
    let mut screens = Box::pin(room(&server, json!([]))).await;
    screens[1].settle().await;
    assert_eq!(screens[1].last("lobby").unwrap().get("without"), None);
}

#[tokio::test]
async fn an_aid_there_isnt_cant_be_left_out() {
    let server = Server::start().await;
    let ana = server.sign_up("ana").await;
    let body = json!({ "who": { "name": "Ana" }, "born": born(), "without": ["dice"] });
    let (status, _) = server.post("/api/rooms", &ana, body).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}
