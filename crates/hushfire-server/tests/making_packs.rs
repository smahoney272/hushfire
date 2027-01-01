//! A pack made from a form is added and played like any other (ADR 0104).

#![allow(clippy::unwrap_used, reason = "tests may panic on setup failures")]

#[path = "common/club.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod club;
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod common;
#[path = "common/spaces.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod spaces;
#[path = "common/team.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod team;
#[path = "common/zips.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod zips;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use club::club;
use team::{ORIGIN, Server, SignedIn, born};
use zips::send;

const MAKE: &str = "/api/packs/make";

fn recipe(release: u32) -> Value {
    json!({
        "id": "river-night", "name": "River Night", "base": "werewolf", "release": release, "rating": "everyone",
        "roles": [{
            "id": "ferryman", "name": "Ferryman", "card": "Each night, learn who someone is.",
            "team": "village", "always": true, "asks": "Who crosses tonight?",
            "abilities": [{ "is": "learn-role", "once": false }],
        }],
    })
}

/// The zip that's made, as someone's browser gets it.
async fn make(server: &Server, who: &SignedIn, recipe: &Value) -> Vec<u8> {
    let request = Request::post(MAKE)
        .header("content-type", "application/json")
        .header("origin", ORIGIN)
        .header("cookie", &who.cookie)
        .body(Body::from(recipe.to_string()))
        .unwrap();
    let router = hushfire_server::router(server.state.clone());
    let response = router.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["content-type"], "application/zip");
    let body = response.into_body().collect().await.unwrap();
    body.to_bytes().to_vec()
}

#[tokio::test]
async fn a_made_pack_is_added_to_a_space_played_there_and_made_again() {
    let club = club().await;
    let at = format!("/api/spaces/{}/packs", club.space);
    for release in [1, 2] {
        let zip = make(&club.server, &club.ana, &recipe(release)).await;
        let check = format!("{at}/check");
        let (status, report) = send(
            &club.server,
            Method::POST,
            &check,
            Some(&club.ana),
            zip.clone(),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{report}");
        assert_eq!(
            (&report["refused"], &report["problems"]),
            (&Value::Null, &json!([]))
        );
        assert_eq!(report["pack"]["version"], format!("{release}.0.0"));
        let fingerprint = report["pack"]["fingerprint"].as_str().unwrap();
        let add = format!("{at}/{fingerprint}");
        let added = send(&club.server, Method::PUT, &add, Some(&club.ana), zip).await;
        assert_eq!(added.0, StatusCode::NO_CONTENT, "{added:?}");
    }
    let room = json!({
        "who": { "name": "Nia" }, "born": born(), "game": "river-night-river-night",
        "place": { "space": club.space },
    });
    let (status, opened) = club.server.post("/api/rooms", &club.nia, room).await;
    assert_eq!(status, StatusCode::CREATED, "{opened}");
}

#[tokio::test]
async fn whoever_is_signed_in_is_told_what_cant_be_made_and_nobody_else_is() {
    let club = club().await;
    let mut wrong = recipe(1);
    wrong["roles"][0]["team"] = json!("mafia");
    let (status, why) = club.server.post(MAKE, &club.bo, wrong.clone()).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(why, json!({ "why": "unknown-team", "role": 0 }));
    let (status, _) = club.server.stranger(Method::POST, MAKE, wrong).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    // What there is to start from is no secret.
    let (status, from) = club.server.stranger(Method::GET, MAKE, Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let werewolf = json!({ "game": "werewolf", "teams": ["village", "werewolves"] });
    assert_eq!(from[0], werewolf);
    assert!(from.as_array().unwrap().len() > 1, "{from}");
}
