//! The pictures in game packs (ADR 0109): which are kept, who sees them, and that they can't do anything.

#![allow(clippy::unwrap_used, reason = "tests may panic on setup failures")]

#[allow(dead_code, reason = "shared with tests that need more of it")]
mod common;
#[path = "common/spaces.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod spaces;
#[path = "common/team.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod team;
#[path = "common/zips.rs"]
mod zips;

use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use http_body_util::BodyExt;
use hushfire_server::moderation::Role;
use serde_json::{Value, json};
use tower::ServiceExt;

use team::{Server, SignedIn};
use zips::{GAME, lantern, pictured, send};

const PICTURE: &str = "<svg xmlns='http://www.w3.org/2000/svg'><script>alert(1)</script></svg>";
const PACKS: &str = "/api/console/packs";

/// Checks a pack at an address and adds it there. Says what the check found.
async fn add(server: &Server, who: &SignedIn, at: &str, file: Vec<u8>) -> Value {
    let check = format!("{at}/check");
    let (status, report) = send(server, Method::POST, &check, Some(who), file.clone()).await;
    assert_eq!(status, StatusCode::OK, "{report}");
    let path = format!("{at}/{}", version(&report));
    let (status, answer) = send(server, Method::PUT, &path, Some(who), file).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    report
}

fn version(report: &Value) -> &str {
    report["pack"]["fingerprint"].as_str().unwrap()
}

/// Asks for something in a pack as someone who isn't signed in.
async fn fetch(server: &Server, fingerprint: &str, what: &str) -> (StatusCode, HeaderMap, Vec<u8>) {
    let path = format!("/api/packs/{fingerprint}/{what}");
    let request = Request::get(path).body(Body::empty()).unwrap();
    let router = hushfire_server::router(server.state.clone());
    let answer = router.oneshot(request).await.unwrap();
    let (parts, body) = answer.into_parts();
    let bytes = body.collect().await.unwrap().to_bytes();
    (parts.status, parts.headers, bytes.to_vec())
}

#[tokio::test]
async fn an_operator_sees_a_packs_pictures_first_then_anyone_can_and_nothing_in_them_runs() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let check = format!("{PACKS}/check");
    let (_, report) = send(&server, Method::POST, &check, Some(&op), pictured(PICTURE)).await;
    assert_eq!(report["refused"], Value::Null, "{report}");
    assert_eq!(report["pictures"][0]["name"], "lamp.svg");
    let address = report["pictures"][0]["address"].as_str().unwrap();
    assert!(
        address.starts_with("data:image/svg+xml;base64,"),
        "{address}"
    );
    // Looking keeps nothing.
    let looked = fetch(&server, version(&report), "art/lamp.svg").await;
    assert_eq!(looked.0, StatusCode::NOT_FOUND);

    let report = add(&server, &op, PACKS, pictured(PICTURE)).await;
    let (status, headers, bytes) = fetch(&server, version(&report), "art/lamp.svg").await;
    assert_eq!(
        (status, bytes.as_slice()),
        (StatusCode::OK, PICTURE.as_bytes())
    );
    for (name, value) in [
        ("content-type", "image/svg+xml"),
        ("x-content-type-options", "nosniff"),
        (
            "content-security-policy",
            "default-src 'none'; style-src 'unsafe-inline'; sandbox",
        ),
    ] {
        assert_eq!(headers[name], value);
    }
    let (_, _, words) = fetch(&server, version(&report), "words").await;
    let words: Value = serde_json::from_slice(&words).unwrap();
    assert_eq!(words["games"][0]["id"], GAME);
    assert_eq!(words["pictures"], json!({ "watcher": "lamp.svg" }));
    let missing = fetch(&server, version(&report), "art/shade.svg").await;
    assert_eq!(missing.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_spaces_own_pack_never_has_its_pictures_kept() {
    let server = Server::start().await;
    let ana = server.sign_up("ana").await;
    let space = server.make(&ana, "Night Owls", "Ana").await;
    let at = format!("/api/spaces/{space}/packs");
    let report = add(&server, &ana, &at, pictured(PICTURE)).await;
    assert_eq!(report["pictures"], json!([]));
    let kept = fetch(&server, version(&report), "words").await;
    assert_eq!(kept.0, StatusCode::OK);
    let picture = fetch(&server, version(&report), "art/lamp.svg").await;
    assert_eq!(picture.0, StatusCode::NOT_FOUND);

    // Once an operator has looked at the same pack and installed it, they're shown.
    let op = server.hire("op", Role::Operator).await;
    add(&server, &op, PACKS, pictured(PICTURE)).await;
    let picture = fetch(&server, version(&report), "art/lamp.svg").await;
    assert_eq!(picture.0, StatusCode::OK);
}

#[tokio::test]
async fn pictures_go_when_their_pack_does() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let report = add(&server, &op, PACKS, pictured(PICTURE)).await;
    let gone = sqlx::query("DELETE FROM installed_packs").execute(&server.owner);
    gone.await.unwrap();
    let gone = sqlx::query("DELETE FROM packs").execute(&server.owner);
    assert_eq!(gone.await.unwrap().rows_affected(), 1);
    let picture = fetch(&server, version(&report), "art/lamp.svg").await;
    assert_eq!(picture.0, StatusCode::NOT_FOUND);
    // A pack with none has nothing to show.
    let report = add(&server, &op, PACKS, lantern("", "")).await;
    assert_eq!(report["pictures"], json!([]));
}
