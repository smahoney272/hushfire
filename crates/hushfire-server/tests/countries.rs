//! Stricter settings for the people from some countries (safety.md section 3, ADR 0175), over the server's own routes,
//! against a real Postgres and Valkey (Docker must be running, unless `pnpm check` shares them).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
#[path = "common/team.rs"]
mod team;

use axum::http::{Method, StatusCode};
use hushfire_server::moderation::Role;
use hushfire_server::safety::{Born, Month};
use serde_json::{Value, json};

use team::{Server, SignedIn};

const COUNTRIES: &str = "/api/console/countries";
const MINE: &str = "/api/account/country";

fn aged(years: u16) -> Born {
    let today = Month::now();
    let born = json!({ "year": today.year - years - 1, "month": today.month });
    serde_json::from_value(born).unwrap()
}

/// Asks for these settings for a country's people, as whoever looked last.
async fn stricter(server: &Server, op: &SignedIn, country: &str, settings: Value) {
    let now = server.get(COUNTRIES, op).await.1;
    let body = json!({
        "version": now["version"], "country": country, "settings": settings, "loosen": true,
    });
    server.done(COUNTRIES, op, body).await;
}

async fn moves(server: &Server, who: &SignedIn, country: Value) -> Value {
    let view = server.done(MINE, who, json!({ "country": country })).await;
    view["country"].clone()
}

#[tokio::test]
async fn an_operator_makes_a_country_stricter_and_everyone_can_read_it() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mo = server.hire("mo", Role::Moderator).await;
    let asked = json!({
        "version": 0, "country": "GB", "settings": { "direct_messages": "friends", "minimum_age": 16 },
    });
    let (status, _) = server.get(COUNTRIES, &mo).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(
        server.refused(COUNTRIES, &mo, asked.clone()).await,
        "not-allowed"
    );
    let (status, _) = server
        .stranger(Method::POST, COUNTRIES, asked.clone())
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    server.done(COUNTRIES, &op, asked.clone()).await;
    let now = server.get(COUNTRIES, &op).await.1;
    assert_eq!(now["countries"], json!({ "GB": asked["settings"] }));
    assert_eq!(
        (&now["version"], &now["looks_up"]),
        (&json!(1), &json!(false))
    );
    let page = server
        .stranger(Method::GET, "/api/safety", Value::Null)
        .await
        .1;
    assert_eq!(page["countries"], now["countries"]);
    // The same again was looking at what isn't in force any more.
    assert_eq!(server.refused(COUNTRIES, &op, asked).await, "stale");

    // Settings about places are the same for everyone there.
    let place = json!({ "version": 1, "country": "GB", "settings": { "names": "strict" } });
    assert_eq!(server.refused(COUNTRIES, &op, place).await, "out-of-date");

    // Once everyone's are as strict, the country's own aren't listed.
    let mut all = server.get("/api/console/safety", &op).await.1;
    all["settings"]["minimum_age"] = json!(18);
    all["settings"]["audiences"] = json!(["adults-only"]);
    let everyone =
        json!({ "version": all["version"], "settings": all["settings"], "loosen": false });
    server.done("/api/console/safety", &op, everyone).await;
    let listed = json!({ "GB": { "direct_messages": "friends" } });
    assert_eq!(server.get(COUNTRIES, &op).await.1["countries"], listed);
    let page = server
        .stranger(Method::GET, "/api/safety", Value::Null)
        .await
        .1;
    assert_eq!(page["countries"], listed);

    // Leaving it with the instance's settings again loosens them, so it waits for a yes.
    let mut none = json!({ "version": 1, "country": "GB", "settings": {} });
    let (status, answer) = server.post(COUNTRIES, &op, none.clone()).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(answer["loosens"], json!(["direct_messages"]));
    none["loosen"] = json!(true);
    server.done(COUNTRIES, &op, none).await;
    assert_eq!(server.get(COUNTRIES, &op).await.1["countries"], json!({}));

    let logged: Vec<(String, Value)> = sqlx::query_as(
        "SELECT target_thing, after FROM audit_log
         WHERE action = 'safety-changed' AND actor_kind = 'account' AND after ? 'country' ORDER BY entry",
    )
    .fetch_all(&server.owner)
    .await
    .unwrap();
    assert_eq!(logged.len(), 4);
    assert_eq!(logged[0].0, "minimum_age");
    let says = json!({ "country": "GB", "loosened": false, "value": 16 });
    assert_eq!(logged[0].1, says);
    assert_eq!(logged[3].1["loosened"], true);
}

#[tokio::test]
async fn only_its_owner_is_told_an_accounts_country_and_can_correct_it() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let ana = server.sign_up("ana").await;
    // Nothing keeps one or needs one yet, so nobody is asked.
    let view = server.get("/api/account", &ana).await.1;
    assert_eq!(view["country"], Value::Null);
    stricter(&server, &op, "GB", json!({ "video": "off" })).await;
    let view = server.get("/api/account", &ana).await.1;
    assert_eq!(view["country"], json!({ "code": null }));

    assert_eq!(moves(&server, &ana, json!("GB")).await["code"], "GB");
    let (status, _) = server
        .post(MINE, &ana, json!({ "country": "Britain" }))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _) = server
        .stranger(Method::POST, MINE, json!({ "country": "SE" }))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        server.get("/api/account", &op).await.1["country"]["code"],
        Value::Null
    );

    // The log says that they changed it, and not to what.
    assert_eq!(server.log().await.last().unwrap(), "country-changed");
    let log = server.get("/api/console/log", &op).await.1;
    let entry = &log["entries"][0]["says"];
    assert_eq!(entry["action"], "country-changed");
    assert_eq!(
        (&entry["before"], &entry["after"]),
        (&Value::Null, &Value::Null)
    );

    // Saying the same again changes nothing, and it can be cleared.
    moves(&server, &ana, json!("GB")).await;
    assert_eq!(moves(&server, &ana, Value::Null).await["code"], Value::Null);
    let changes = server.log().await;
    let changes = changes.iter().filter(|a| *a == "country-changed").count();
    assert_eq!(changes, 2);
}

#[tokio::test]
async fn someone_too_young_for_their_country_is_out_of_a_lobby_and_no_game() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    stricter(&server, &op, "GB", json!({ "minimum_age": 16 })).await;
    let kit = server.sign_up_born("kit", aged(14)).await;
    for playing in [true, false] {
        moves(&server, &kit, Value::Null).await;
        let mut table = if playing {
            server.playing().await
        } else {
            server.lobby().await
        };
        let (status, body) = server.keep(&kit, &table.seats[2]).await;
        assert!(status.is_success(), "{body}");
        moves(&server, &kit, json!("GB")).await;
        if playing {
            table.screens[2].settle().await;
            assert_eq!(table.screens[2].last("closed"), None);
        } else {
            assert_eq!(table.screens[2].ends().await["reason"], "refused");
        }
    }
    // Nobody else in a room is ever told where anyone is from.
    let heard = json!(server.lobby().await.screens[0].heard).to_string();
    assert!(!heard.contains("country"), "{heard}");
}
