//! Correcting an age (safety.md section 2, ADR 0174), over the server's own routes, against a real Postgres and Valkey
//! (Docker must be running, unless `pnpm check` shares them).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
#[path = "common/club.rs"]
mod club;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
#[path = "common/spaces.rs"]
mod spaces;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
#[path = "common/team.rs"]
mod team;

use axum::http::{Method, StatusCode};
use hushfire_server::account::store;
use hushfire_server::moderation::Role;
use hushfire_server::safety::Month;
use serde_json::{Value, json};

use team::{Server, SignedIn};

const AGE: &str = "/api/account/age";

/// The birthday of someone who turned this many years old some months ago.
fn aged(years: u16) -> Value {
    let today = Month::now();
    json!({ "year": today.year - years - 1, "month": today.month })
}

fn grown(years: u16) -> hushfire_server::safety::Born {
    serde_json::from_value(aged(years)).unwrap()
}

/// What an account's owner is told of its age: the band, and what they've asked for.
async fn told(server: &Server, who: &SignedIn) -> (String, Value) {
    let (status, view) = server.get("/api/account", who).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    let band = view["age_band"].as_str().unwrap().to_owned();
    (band, view["age_asked"].clone())
}

async fn count(server: &Server, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql)
        .fetch_one(&server.owner)
        .await
        .unwrap()
}

async fn waiting(server: &Server, who: &SignedIn) -> Vec<Value> {
    let (status, desk) = server.get("/api/moderation", who).await;
    assert_eq!(status, StatusCode::OK, "{desk}");
    desk["ages"].as_array().unwrap().clone()
}

#[tokio::test]
async fn an_older_age_waits_for_a_moderator_who_never_sees_the_date() {
    let server = Server::start().await;
    let mo = server.hire("mo", Role::Moderator).await;
    let kit = server.sign_up_born("kit", grown(14)).await;

    let answer = server.done(AGE, &kit, aged(19)).await;
    assert_eq!(answer["account"]["age_band"], "13-15");
    let waits = json!({ "refused": null });
    assert_eq!(told(&server, &kit).await, ("13-15".to_owned(), waits));

    let asked = waiting(&server, &mo).await;
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["account"], json!(kit.account));
    assert_eq!(
        (&asked[0]["from"], &asked[0]["to"]),
        (&json!("13-15"), &json!("18+"))
    );
    let keys: Vec<_> = asked[0].as_object().unwrap().keys().collect();
    assert_eq!(keys, ["account", "asked", "from", "made", "name", "to"]);

    // Nobody else decides it, and not they themselves.
    let path = format!("/api/moderation/ages/{}", kit.account);
    let body = json!({ "agree": true, "reason": "They showed me." });
    let why = server.refused(&path, &kit, body.clone()).await;
    assert_eq!(why, "not-allowed");
    let (status, _) = server.stranger(Method::POST, &path, body.clone()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    server.done(&path, &mo, body.clone()).await;
    assert_eq!(told(&server, &kit).await, ("18+".to_owned(), Value::Null));
    assert_eq!(waiting(&server, &mo).await, [json!(null); 0]);
    assert_eq!(server.refused(&path, &mo, body).await, "settled");
    assert_eq!(server.log().await.last().unwrap(), "age-agreed");
}

#[tokio::test]
async fn someone_not_believed_keeps_their_age_and_is_told_why() {
    let server = Server::start().await;
    let mo = server.hire("mo", Role::Moderator).await;
    let kit = server.sign_up_born("kit", grown(14)).await;
    server.done(AGE, &kit, aged(19)).await;
    let path = format!("/api/moderation/ages/{}", kit.account);
    let no = json!({ "agree": false, "reason": "You told us you're at school." });
    server.done(&path, &mo, no).await;

    let refused = json!({ "refused": "You told us you're at school." });
    assert_eq!(told(&server, &kit).await, ("13-15".to_owned(), refused));
    assert_eq!(waiting(&server, &mo).await, [json!(null); 0]);
    let sent = server.outbox.sent();
    assert!(sent.last().unwrap().body.contains("at school"));
    // They can ask again.
    server.done(AGE, &kit, aged(17)).await;
    assert_eq!(waiting(&server, &mo).await[0]["to"], "16-17");
    // Or take it back, by giving the age they gave at first.
    server.done(AGE, &kit, aged(14)).await;
    assert_eq!(waiting(&server, &mo).await, [json!(null); 0]);
}

#[tokio::test]
async fn an_adult_who_gives_another_adults_age_waits_for_nobody() {
    let server = Server::start().await;
    let ana = server.sign_up("ana").await;
    for years in [50, 25] {
        server.done(AGE, &ana, aged(years)).await;
        assert_eq!(told(&server, &ana).await, ("18+".to_owned(), Value::Null));
    }
    assert_eq!(
        server
            .refused(AGE, &ana, json!({ "year": 1800, "month": 1 }))
            .await,
        "bad-date"
    );
}

#[tokio::test]
async fn a_moderator_cant_agree_to_their_own() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mo = server.hire("mo", Role::Moderator).await;
    // Someone set the band older than the date, as a stronger check can.
    server.sql("UPDATE accounts SET age_band = '16-17' WHERE id IN (SELECT account FROM instance_team WHERE role = 'moderator')").await;
    server.done(AGE, &mo, aged(60)).await;
    assert_eq!(waiting(&server, &mo).await, [json!(null); 0]);
    assert_eq!(waiting(&server, &op).await.len(), 1);
    let path = format!("/api/moderation/ages/{}", mo.account);
    let body = json!({ "agree": true, "reason": "I'm sure." });
    assert_eq!(server.refused(&path, &mo, body).await, "not-allowed");
}

#[tokio::test]
async fn an_adult_who_was_younger_all_along_loses_what_takes_an_adult_at_once() {
    let club = Box::pin(club::club()).await;
    let server = &club.server;
    server.sql("INSERT INTO instance_team (tenant, account, role) SELECT tenant, account, 'moderator' FROM account_methods WHERE subject = 'mo@example.org'").await;
    server.sql("INSERT INTO vetted (tenant, account, checked_on) SELECT tenant, account, '2026-01-01' FROM account_methods WHERE subject = 'mo@example.org'").await;
    let body = json!({ "name": "Late Night", "audience": "adults-only", "called": "Ana" });
    let (_, made) = server.post("/api/spaces", &club.ana, body).await;
    let late = made["space"].as_str().unwrap().to_owned();
    let link = server.link(&club.ana, &late).await;
    server.join(&club.mo, &link, "Mo").await;

    let answer = server.done(AGE, &club.mo, aged(16)).await;
    assert_eq!(answer["account"]["age_band"], "16-17");
    assert_eq!(answer["account"]["team"], Value::Null);
    // They're still in the space for everyone, without the role that reads its reports.
    let view = server.space(&club.ana, &club.space).await;
    let mo = view["members"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "Mo");
    assert_eq!(mo.unwrap()["roles"], json!([]));
    // They aren't in the one for adults.
    let (status, _) = server.get(&format!("/api/spaces/{late}"), &club.mo).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(count(server, "SELECT count(*) FROM vetted").await, 0);
    let log = server.log().await;
    for done in [
        "age-corrected",
        "team-changed",
        "role-changed",
        "member-removed",
    ] {
        assert!(log.iter().any(|entry| entry == done), "{done}");
    }
}

#[tokio::test]
async fn friends_who_may_no_longer_be_in_touch_part() {
    let club = Box::pin(club::club()).await;
    let server = &club.server;
    server.sql("INSERT INTO friends (tenant, account, friend, known_as, state)
        SELECT a.tenant, a.account, b.account, 'x', 'friends' FROM account_methods AS a
        JOIN account_methods AS b ON b.tenant = a.tenant AND b.account <> a.account
        WHERE a.subject IN ('bo@example.org', 'cai@example.org') AND b.subject IN ('bo@example.org', 'cai@example.org')").await;
    assert_eq!(count(server, "SELECT count(*) FROM friends").await, 2);
    server.done(AGE, &club.bo, aged(16)).await;
    assert_eq!(count(server, "SELECT count(*) FROM friends").await, 0);
}

#[tokio::test]
async fn an_operator_hands_the_instance_over_before_theyre_under_18() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    for years in [16, 9] {
        assert_eq!(server.refused(AGE, &op, aged(years)).await, "runs-instance");
    }
    assert_eq!(told(&server, &op).await.0, "18+");
}

#[tokio::test]
async fn someone_too_young_is_out_at_once_and_signing_in_doesnt_keep_the_account() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let kit = server.sign_up_born("kit", grown(14)).await;
    let answer = server.done(AGE, &kit, aged(11)).await;
    assert_eq!(answer["account"], Value::Null);
    let decision = answer["decision"].as_str().unwrap().to_owned();
    let (status, _) = server.get("/api/account", &kit).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // The date isn't kept, nor said.
    let (_, statement) = server
        .stranger(
            Method::GET,
            &format!("/api/actions/{decision}"),
            Value::Null,
        )
        .await;
    assert_eq!(
        (&statement["kind"], &statement["rule"]),
        (&json!("ban"), &json!("underage"))
    );
    assert!(!statement["reason"].as_str().unwrap().contains("13"));

    let tenant = &server.state.tenant.id;
    let again = async || {
        let mut tx = hushfire_server::db::begin(&server.state.db, tenant)
            .await
            .unwrap();
        let started =
            store::start_session(&mut tx, tenant, kit.account, &[7; 32], "phone", None).await;
        tx.rollback().await.unwrap();
        started.unwrap().1
    };
    assert!(!again().await, "signing in kept the account");
    // It isn't deleted while an appeal waits.
    let appeal = json!({ "words": "I typed the wrong year." });
    let path = format!("/api/actions/{decision}/appeal");
    let (status, body) = server.stranger(Method::POST, &path, appeal).await;
    assert!(status.is_success(), "{body}");
    server.sql("UPDATE accounts SET deletion_due = now() - interval '1 day' WHERE deletion_due IS NOT NULL").await;
    assert_eq!(
        store::sweep(&server.state.db, tenant)
            .await
            .unwrap()
            .accounts,
        0
    );
    let decided = json!({ "overturn": true, "reason": "It was a slip." });
    server
        .done(&format!("/api/moderation/appeals/{decision}"), &op, decided)
        .await;
    assert_eq!(
        store::sweep(&server.state.db, tenant)
            .await
            .unwrap()
            .accounts,
        0
    );
    assert_eq!(
        count(
            &server,
            "SELECT count(*) FROM accounts WHERE deletion_due IS NOT NULL"
        )
        .await,
        0
    );
}

#[tokio::test]
async fn someone_in_a_room_for_adults_plays_on_and_is_out_of_its_lobby() {
    let server = Server::start().await;
    let kit = server.sign_up("kit").await;
    let adults = json!({ "audience": "adults-only" });
    for playing in [true, false] {
        let mut table = if playing {
            server.playing_with(&adults).await
        } else {
            server.lobby_with(&adults).await
        };
        server
            .sql("UPDATE accounts SET born_year = 1990, age_band = '18+'")
            .await;
        let (status, body) = server.keep(&kit, &table.seats[2]).await;
        assert!(status.is_success(), "{body}");
        server.done(AGE, &kit, aged(16)).await;
        if playing {
            table.screens[2].settle().await;
            assert_eq!(table.screens[2].last("closed"), None);
        } else {
            assert_eq!(table.screens[2].ends().await["reason"], "refused");
            // Nobody else hears why: to them, Kit just isn't here.
            table.screens[3].settle().await;
            assert!(
                !json!(table.screens[3].heard)
                    .to_string()
                    .contains("refused")
            );
        }
    }
}
