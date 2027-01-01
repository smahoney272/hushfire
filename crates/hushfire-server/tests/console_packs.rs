//! Installing game packs in the operator console (ADR 0100): who can, what's checked, and what it changes.

#![allow(clippy::unwrap_used, reason = "tests may panic on setup failures")]

#[allow(dead_code, reason = "shared with tests that need more of it")]
mod common;
#[path = "common/team.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod team;
#[path = "common/zips.rs"]
mod zips;

use axum::http::{Method, StatusCode};
use hushfire_server::moderation::Role;
use hushfire_server::packs::{Licences, MOST_UPLOADED, PackRules};
use serde_json::{Value, json};

use team::{ORIGIN, Server, SignedIn, born};
use zips::{GAME, MANIFEST, lantern, scripted, send, zipped};

const PACKS: &str = "/api/console/packs";
const CHECK: &str = "/api/console/packs/check";
const REMOVE: &str = "/api/console/packs/remove";

async fn check(server: &Server, op: &SignedIn, file: Vec<u8>) -> Value {
    let (status, report) = send(server, Method::POST, CHECK, Some(op), file).await;
    assert_eq!(status, StatusCode::OK, "{report}");
    report
}

/// Checks a pack and installs it, as the screen does.
async fn install(server: &Server, op: &SignedIn, file: Vec<u8>) -> String {
    let report = check(server, op, file.clone()).await;
    assert_eq!(report["refused"], Value::Null, "{report}");
    let fingerprint = report["pack"]["fingerprint"].as_str().unwrap().to_owned();
    let path = format!("{PACKS}/{fingerprint}");
    let (status, answer) = send(server, Method::PUT, &path, Some(op), file).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    fingerprint
}

/// What anyone's app is told it can offer, and which packs it needs for that.
async fn told(server: &Server) -> (Value, Value) {
    let asked = server.stranger(Method::GET, "/api/instance", Value::Null);
    let content = asked.await.1["content"].clone();
    (content["enabled_games"].clone(), content["packs"].clone())
}

async fn open(server: &Server) -> StatusCode {
    open_for(server, "mixed").await.0
}

async fn open_for(server: &Server, audience: &str) -> (StatusCode, Value) {
    let who = json!({ "name": "Nia" });
    let body = json!({ "who": who, "born": born(), "game": GAME, "audience": audience });
    server.stranger(Method::POST, "/api/rooms", body).await
}

#[tokio::test]
async fn a_pack_for_adults_is_played_only_in_rooms_for_them_alone() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    install(&server, &op, lantern("rating: teen", "rating: adult")).await;
    let (status, refusal) = open_for(&server, "mixed").await;
    let why = json!("game-for-adults");
    assert_eq!(
        (status, &refusal["reason"]),
        (StatusCode::BAD_REQUEST, &why)
    );
    assert_eq!(
        open_for(&server, "adults-only").await.0,
        StatusCode::CREATED
    );
    // Nor does one opened before an update made it so.
    let next = |rating: &str| {
        let manifest = MANIFEST.replace("rating: teen", rating);
        manifest.replace("1.0.0", "1.0.1")
    };
    server.done(REMOVE, &op, json!({ "pack": "lantern" })).await;
    install(&server, &op, lantern("", "")).await;
    let (_, admission) = open_for(&server, "mixed").await;
    let admission = serde_json::from_value(admission).unwrap();
    let mut nia = server.enter(&admission).await;
    assert_eq!(nia.until("lobby").await["least"], 2);
    install(&server, &op, zipped(&next("rating: adult"))).await;
    nia.say(&json!("start")).await;
    while nia.last("lobby").unwrap()["most"] != 0 {
        assert!(nia.last("view").is_none(), "a game started");
        nia.read().await.unwrap();
    }
}

#[tokio::test]
async fn only_operators_install_packs() {
    let server = Server::start().await;
    let mo = server.hire("mo", Role::Moderator).await;
    let ben = server.sign_up("ben").await;
    let put = format!("{PACKS}/sha256:{}", "0".repeat(64));
    for (who, status) in [
        (None, StatusCode::UNAUTHORIZED),
        (Some(&ben), StatusCode::FORBIDDEN),
        (Some(&mo), StatusCode::FORBIDDEN),
    ] {
        for (method, path) in [
            (Method::GET, PACKS),
            (Method::POST, CHECK),
            (Method::PUT, &put),
        ] {
            let file = lantern("", "");
            let asked = send(&server, method, path, who, file).await;
            assert_eq!(asked.0, status, "{path}");
        }
        let body = json!({ "pack": "lantern" });
        let asked = server.request(Method::POST, REMOVE, who, ORIGIN, body);
        assert_eq!(asked.await.0, status);
    }
}

#[tokio::test]
async fn an_installed_packs_games_are_offered_at_once_and_go_with_it() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let report = check(&server, &op, lantern("", "")).await;
    let pack = &report["pack"];
    assert_eq!(pack["id"], "lantern");
    assert_eq!(pack["rating"], "teen");
    assert_eq!(pack["contains"], json!(["horror"]));
    assert_eq!(pack["games"], json!([GAME]));
    let words = report["words"]["text"]["en"].as_str().unwrap();
    assert!(words.contains("setup-vigil = Vigil"));
    // Looking installs nothing.
    assert_eq!(server.get(PACKS, &op).await.1, json!([]));
    assert_eq!(open(&server).await, StatusCode::BAD_REQUEST);
    let before = told(&server).await;
    assert_eq!(before.1, Value::Null);

    let fingerprint = install(&server, &op, lantern("", "")).await;
    assert_eq!(
        told(&server).await,
        (json!(["werewolf", GAME]), json!([fingerprint]))
    );
    assert_eq!(
        server.get(PACKS, &op).await.1[0]["fingerprint"],
        *fingerprint
    );
    assert_eq!(open(&server).await, StatusCode::CREATED);
    // It's a game like any other in the console.
    let off = json!([{ "game": GAME, "offered": false }]);
    server.done("/api/console/games", &op, off).await;
    assert_eq!(open(&server).await, StatusCode::BAD_REQUEST);

    server.done(REMOVE, &op, json!({ "pack": "lantern" })).await;
    server.done(REMOVE, &op, json!({ "pack": "lantern" })).await;
    assert_eq!(told(&server).await.1, Value::Null);
    let logged: Vec<(String, String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT action, target_thing, before ->> 'version', after ->> 'version' FROM audit_log
         WHERE action LIKE 'pack-%' ORDER BY entry",
    )
    .fetch_all(&server.owner)
    .await
    .unwrap();
    let one = || Some("1.0.0".to_owned());
    let lantern = || "lantern".to_owned();
    let expected = [
        ("pack-installed".to_owned(), lantern(), None, one()),
        ("pack-removed".to_owned(), lantern(), one(), None),
    ];
    assert_eq!(logged, expected);
}

#[tokio::test]
async fn whats_installed_is_what_was_checked() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let report = check(&server, &op, lantern("", "")).await;
    let path = format!(
        "{PACKS}/{}",
        report["pack"]["fingerprint"].as_str().unwrap()
    );
    let other = lantern("rating: teen", "rating: everyone");
    for file in [other, b"not a zip".to_vec()] {
        let (status, refusal) = send(&server, Method::PUT, &path, Some(&op), file).await;
        assert_eq!(
            (status, &refusal["reason"]),
            (StatusCode::CONFLICT, &json!("pack-changed"))
        );
    }
    assert_eq!(server.get(PACKS, &op).await.1, json!([]));

    install(&server, &op, lantern("", "")).await;
    // Again, as a second press would.
    let (status, _) = send(&server, Method::PUT, &path, Some(&op), lantern("", "")).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let next = lantern("version: 1.0.0", "version: 1.1.0");
    let report = check(&server, &op, next.clone()).await;
    assert_eq!(report["installed"], "1.0.0");
    install(&server, &op, next).await;
    assert_eq!(server.get(PACKS, &op).await.1[0]["version"], "1.1.0");
}

#[tokio::test]
async fn a_pack_that_cant_be_installed_says_why() {
    let mut server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let refused = async |server: &Server, file| check(server, &op, file).await["refused"].clone();
    let not_a_zip = b"not a zip".to_vec();
    assert_eq!(
        refused(&server, not_a_zip).await,
        json!({ "why": "unreadable" })
    );
    let taken = lantern("id: lantern", "id: werewolf");
    assert_eq!(
        refused(&server, taken).await,
        json!({ "why": "name-taken" })
    );
    let nc = || lantern("CC-BY-4.0", "CC-BY-NC-4.0");
    let licence = json!({ "why": "licence", "licence": "CC-BY-NC-4.0" });
    assert_eq!(refused(&server, nc()).await, licence);

    let broken = lantern("keepers, shades", "keepers, shads");
    let report = check(&server, &op, broken).await;
    assert_eq!(report["refused"], json!({ "why": "broken" }));
    assert_eq!(report["pack"], Value::Null);
    let problem = &report["problems"][0];
    assert_eq!(problem["stops"], true, "{report}");
    assert!(problem["file"].is_string());

    let huge = vec![0; MOST_UPLOADED + 1];
    let (status, refusal) = send(&server, Method::POST, CHECK, Some(&op), huge).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(refusal["reason"], "pack-too-large");

    // An operator can accept others at their own responsibility.
    let wider = Licences::new(&["CC-BY-NC-4.0".to_owned()]).unwrap();
    let rules = PackRules {
        licences: wider,
        ..PackRules::default()
    };
    server.state = server.state.clone().with_packs(rules);
    assert_eq!(refused(&server, nc()).await, Value::Null);
}

#[tokio::test]
async fn an_operator_reads_a_packs_scripts_before_adding_it() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let plain = check(&server, &op, lantern("", "")).await;
    assert_eq!(plain["pack"]["scripts"], json!([]));
    let report = check(&server, &op, scripted("1 + 1")).await;
    let shown = json!([{ "name": "how-many", "source": "1 + 1" }]);
    assert_eq!(report["pack"]["scripts"], shown, "{report}");
    install(&server, &op, scripted("1 + 1")).await;
    assert_eq!(open(&server).await, StatusCode::CREATED);

    let report = check(&server, &op, scripted("sleep(60)")).await;
    assert_eq!(report["refused"], json!({ "why": "broken" }));
    let problem = &report["problems"][0];
    assert_eq!(
        (&problem["file"], &problem["line"]),
        (&json!("scripts/how-many.rhai"), &json!(1))
    );
}
