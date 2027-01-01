//! The operator console (instances.md section 5): who can use it, and changing the safety settings.

#![allow(clippy::unwrap_used, reason = "tests may panic on setup failures")]

#[allow(dead_code, reason = "shared with tests that need more of it")]
mod common;
#[path = "common/team.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod team;

use axum::http::{Method, StatusCode};
use hushfire_server::moderation::Role;
use serde_json::{Value, json};

use team::{ORIGIN, PATIENCE, Server, SignedIn};

const SAFETY: &str = "/api/console/safety";

async fn look(server: &Server, who: Option<&SignedIn>) -> (StatusCode, Value) {
    server
        .request(Method::GET, SAFETY, who, ORIGIN, Value::Null)
        .await
}

async fn change(server: &Server, who: Option<&SignedIn>, body: Value) -> (StatusCode, Value) {
    server
        .request(Method::POST, SAFETY, who, ORIGIN, body)
        .await
}

/// A change to one setting of those in force.
async fn with(server: &Server, op: &SignedIn, name: &str, value: Value) -> Value {
    let (status, seen) = look(server, Some(op)).await;
    assert_eq!(status, StatusCode::OK, "{seen}");
    let mut settings = seen["settings"].clone();
    settings[name] = value;
    json!({ "version": seen["version"], "settings": settings })
}

async fn public(server: &Server) -> Value {
    let page = server
        .request(Method::GET, "/api/safety", None, ORIGIN, Value::Null)
        .await;
    page.1["settings"].clone()
}

#[tokio::test]
async fn only_operators_see_or_change_the_settings() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mo = server.hire("mo", Role::Moderator).await;
    let ben = server.sign_up("ben").await;
    let before = public(&server).await;
    let stricter = with(&server, &op, "minimum_age", json!(16)).await;

    for (who, status, reason) in [
        (None, StatusCode::UNAUTHORIZED, "signed-out"),
        (Some(&ben), StatusCode::FORBIDDEN, "not-allowed"),
        (Some(&mo), StatusCode::FORBIDDEN, "not-allowed"),
    ] {
        let refused = json!({ "reason": reason, "loosens": [] });
        assert_eq!(look(&server, who).await, (status, refused.clone()));
        let answer = change(&server, who, stricter.clone()).await;
        assert_eq!(answer, (status, refused));
    }
    let elsewhere = server
        .request(
            Method::POST,
            SAFETY,
            Some(&op),
            "https://elsewhere.example",
            stricter.clone(),
        )
        .await;
    assert_eq!(elsewhere.0, StatusCode::FORBIDDEN);
    assert_eq!(public(&server).await, before);

    let done = change(&server, Some(&op), stricter).await;
    assert_eq!(done.0, StatusCode::NO_CONTENT, "{done:?}");
    assert_eq!(public(&server).await["minimum_age"], 16);
    let seen = look(&server, Some(&op)).await.1;
    assert_eq!(seen["from_file"], false);
    assert_eq!(seen["presets"][1]["preset"], "adults-only");
}

#[tokio::test]
async fn loosening_says_what_and_waits_for_a_yes() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mut asked = with(&server, &op, "minors_and_adults", json!("allowed")).await;
    asked["settings"]["names"] = json!("strict");
    let refused = change(&server, Some(&op), asked.clone()).await;
    let loosens = json!({ "reason": "loosens", "loosens": ["minors_and_adults"] });
    assert_eq!(refused, (StatusCode::CONFLICT, loosens));
    assert_eq!(public(&server).await["names"], "standard");

    asked["loosen"] = json!(true);
    let done = change(&server, Some(&op), asked.clone()).await;
    assert_eq!(done.0, StatusCode::NO_CONTENT, "{done:?}");
    assert_eq!(public(&server).await["minors_and_adults"], "allowed");

    // The same request again was looking at settings that aren't in force any more.
    let again = change(&server, Some(&op), asked).await;
    assert_eq!(
        (again.0, &again.1["reason"]),
        (StatusCode::CONFLICT, &json!("stale"))
    );

    let logged: Vec<(uuid::Uuid, String, Value)> = sqlx::query_as(
        "SELECT actor, target_thing, after FROM audit_log
         WHERE action = 'safety-changed' AND actor_kind = 'account' ORDER BY entry",
    )
    .fetch_all(&server.owner)
    .await
    .unwrap();
    let logged: Vec<_> = logged
        .iter()
        .map(|(by, thing, after)| (*by, thing.as_str(), after["loosened"].as_bool().unwrap()))
        .collect();
    assert_eq!(
        logged,
        [
            (op.account, "minors_and_adults", true),
            (op.account, "names", false)
        ]
    );
}

#[tokio::test]
async fn settings_that_cant_be_used_change_nothing() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let before = public(&server).await;
    for (name, value, reason) in [
        ("audiences", json!([]), "no-audience"),
        ("audiences", json!(["mixed", "teens-only"]), "teens-only"),
        ("minimum_age", json!(18), "mixed-adults"),
        // Fixed for everyone: nobody under 13.
        ("minimum_age", json!(12), "out-of-date"),
        ("video", json!("sometimes"), "out-of-date"),
        ("a_setting_from_the_future", json!("off"), "out-of-date"),
    ] {
        let mut asked = with(&server, &op, name, value).await;
        asked["loosen"] = json!(true);
        let (_, refused) = change(&server, Some(&op), asked).await;
        assert_eq!(refused["reason"], reason, "{name}");
    }
    // An app from before a setting existed leaves it out. It isn't quietly put back to the default.
    let mut asked = with(&server, &op, "names", json!("strict")).await;
    asked["settings"].as_object_mut().unwrap().remove("video");
    let (_, refused) = change(&server, Some(&op), asked).await;
    assert_eq!(refused["reason"], "out-of-date");
    assert_eq!(public(&server).await, before);
}

const DASHBOARD: &str = "/api/console";

async fn dashboard(server: &Server, op: &SignedIn) -> Value {
    let (status, body) = server.get(DASHBOARD, op).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

/// Asks until the usage is this, because leaving a room takes a moment to arrive.
async fn usage_becomes(server: &Server, op: &SignedIn, people: u64, games: u64) {
    let expected = json!({ "people": people, "games": games });
    let waiting = async {
        while dashboard(server, op).await["usage"] != expected {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    };
    let became = tokio::time::timeout(PATIENCE, waiting).await;
    let last = &dashboard(server, op).await["usage"];
    assert!(became.is_ok(), "{last} isn't {expected}");
}

#[tokio::test]
async fn only_operators_see_the_dashboard() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mo = server.hire("mo", Role::Moderator).await;
    let ben = server.sign_up("ben").await;
    for (who, status) in [
        (None, StatusCode::UNAUTHORIZED),
        (Some(&ben), StatusCode::FORBIDDEN),
        (Some(&mo), StatusCode::FORBIDDEN),
    ] {
        let asked = server.request(Method::GET, DASHBOARD, who, ORIGIN, Value::Null);
        assert_eq!(asked.await.0, status);
    }
    let nothing = json!({ "waiting": 0, "late": 0, "oldest": null });
    let expected = json!({
        "version": hushfire_server::VERSION,
        "valkey": true,
        "mail": null,
        "usage": { "people": 0, "games": 0 },
        "urgent": nothing,
        "reports": nothing,
        "claimed": 0,
        "appeals": nothing,
        "ownerless": 0,
        "packs": 0,
    });
    assert_eq!(dashboard(&server, &op).await, expected);
}

#[tokio::test]
async fn usage_counts_people_and_games_and_says_nothing_else() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let lobby = server.lobby().await;
    usage_becomes(&server, &op, 6, 0).await;
    let mut game = server.playing().await;
    usage_becomes(&server, &op, 12, 1).await;
    // The same person on a second device is still one person.
    let again = server.enter(&game.seats[1]).await;
    usage_becomes(&server, &op, 12, 1).await;
    // Which rooms, and who's in them, is never said.
    let shown = dashboard(&server, &op).await.to_string();
    for private in [&game.seats[0].room, &lobby.seats[0].room, "Nia", "Ana"] {
        assert!(!shown.contains(private), "{shown}");
    }
    drop(again);
    game.screens.truncate(4);
    drop(lobby);
    usage_becomes(&server, &op, 4, 1).await;
}

#[tokio::test]
async fn what_waits_is_counted_with_the_oldest_and_the_late() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mut table = server.lobby().await;
    // Two ordinary reports, one of them claimed, and an urgent one.
    for (player, category) in [(1, "abuse"), (2, "abuse"), (3, "threats")] {
        table.screens[0]
            .report(json!({ "person": player }), category)
            .await;
    }
    let cases = server.cases(&op).await;
    let ordinary: Vec<_> = cases.iter().filter(|c| c["urgent"] == false).collect();
    let case = server.claim(&op, ordinary[0]["id"].as_str().unwrap()).await;
    let seen = dashboard(&server, &op).await;
    let left = &ordinary[1]["opened"];
    let waiting =
        |oldest: &Value, late: u64| json!({ "waiting": 1, "late": late, "oldest": oldest });
    assert_eq!(seen["reports"], waiting(left, 0));
    assert_eq!(seen["urgent"]["waiting"], 1);
    assert_eq!(seen["claimed"], 1);

    // Two days on, only the urgent one is late.
    server
        .sql("UPDATE reports SET created_at = created_at - interval '2 days'")
        .await;
    let seen = dashboard(&server, &op).await;
    assert_eq!(seen["urgent"]["late"], 1);
    assert_eq!(seen["reports"]["late"], 0);

    let warning = server.act(&op, &case, "warning", json!({})).await;
    let appeal = format!("/api/actions/{warning}/appeal");
    let words = json!({ "words": "It wasn't me." });
    server.stranger(Method::POST, &appeal, words).await;
    let seen = dashboard(&server, &op).await;
    assert_eq!(
        (&seen["appeals"]["waiting"], &seen["appeals"]["late"]),
        (&json!(1), &json!(0))
    );
}

/// An operator isn't told about a report made about them, even by a number going up.
#[tokio::test]
async fn an_operator_isnt_shown_a_report_about_themself() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let other = server.hire("other", Role::Operator).await;
    let mut table = server.lobby().await;
    assert_eq!(
        server.keep(&op, &table.seats[1]).await.0,
        StatusCode::NO_CONTENT
    );
    table.screens[0]
        .report(json!({ "person": 1 }), "abuse")
        .await;
    assert_eq!(dashboard(&server, &op).await["reports"]["waiting"], 0);
    assert_eq!(dashboard(&server, &other).await["reports"]["waiting"], 1);
}
