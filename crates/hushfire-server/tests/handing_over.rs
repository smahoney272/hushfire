//! An operator handing a case over to the police or a reporting centre, and what a hold keeps
//! (safety.md section 5, ADR 0052), over the server's own routes and rooms, against a real Postgres
//! and Valkey (Docker must be running, unless `pnpm check` shares them).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

#[path = "common/team.rs"]
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod team;

use axum::http::{Method, StatusCode};
use hushfire_server::account::store::sweep;
use hushfire_server::moderation::Role;
use serde_json::{Value, json};

use team::*;

const WHY: &str = "For the police.";

/// A game in which someone signed in has been reported for child safety: them, and the case.
async fn reported(server: &Server) -> (SignedIn, Table, String) {
    let mut table = server.lobby().await;
    let ben = server.sign_up("ben").await;
    assert!(server.keep(&ben, &table.seats[2]).await.0.is_success());
    let case = table.screens[1].report(person(2), "child-safety").await;
    (ben, table, format!("/api/moderation/cases/{case}"))
}

async fn hold(server: &Server, op: &SignedIn, case: &str, hold: bool) {
    let body = json!({ "hold": hold, "reason": WHY });
    server.done(&format!("{case}/hold"), op, body).await;
}

async fn evidence(server: &Server, op: &SignedIn, case: &str) -> Value {
    let why = json!({ "reason": WHY });
    server.done(&format!("{case}/evidence"), op, why).await
}

async fn deleted(server: &Server, who: &SignedIn) {
    sqlx::query("UPDATE accounts SET deletion_due = now() - interval '1 day' WHERE id = $1")
        .bind(who.account)
        .execute(&server.owner)
        .await
        .unwrap();
    let tenant = &server.state.tenant.id;
    assert_eq!(sweep(&server.state.db, tenant).await.unwrap().accounts, 1);
}

async fn kept(server: &Server) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM held_accounts")
        .fetch_one(&server.owner)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_held_case_keeps_the_accounts_details_after_the_account_is_deleted() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let (ben, _table, case) = reported(&server).await;
    // What a Discord account goes by helps to say whose it is.
    server
        .sql("UPDATE account_methods SET display = 'ben#1' WHERE subject = 'ben@example.org'")
        .await;
    hold(&server, &op, &case, true).await;
    deleted(&server, &ben).await;

    let file = evidence(&server, &op, &case).await;
    assert_eq!(file["account"]["now"], Value::Null);
    let held = &file["account"]["when_held"];
    assert_eq!(held["id"], json!(ben.account));
    assert_eq!(held["sign_in_methods"][0]["subject"], "ben@example.org");
    assert_eq!(held["sign_in_methods"][0]["name"], "ben#1");
    assert_eq!(held["age_band"], "18+");
    assert!(held["sessions"][0]["last_used"].is_string());

    // Ending the hold deletes them, because nothing needs them any more.
    hold(&server, &op, &case, false).await;
    assert_eq!(kept(&server).await, 0);
    let file = evidence(&server, &op, &case).await;
    assert_eq!(file["account"], json!({ "when_held": null, "now": null }));
}

#[tokio::test]
async fn without_a_hold_the_details_go_with_the_account() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let (ben, _table, case) = reported(&server).await;
    let file = evidence(&server, &op, &case).await;
    assert_eq!(file["account"]["when_held"], Value::Null);
    assert_eq!(file["account"]["now"]["id"], json!(ben.account));
    deleted(&server, &ben).await;
    assert_eq!(kept(&server).await, 0);
    let file = evidence(&server, &op, &case).await;
    assert_eq!(file["account"]["now"], Value::Null);
}

#[tokio::test]
async fn what_a_hold_kept_cant_be_changed_by_the_server_or_by_the_account() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let (ben, _table, case) = reported(&server).await;
    hold(&server, &op, &case, true).await;
    // They change their address, and someone presses the button again.
    sqlx::query("UPDATE account_methods SET subject = 'new@example.org' WHERE account = $1")
        .bind(ben.account)
        .execute(&server.owner)
        .await
        .unwrap();
    hold(&server, &op, &case, true).await;
    let file = evidence(&server, &op, &case).await;
    let address = |which: &str| file["account"][which]["sign_in_methods"][0]["subject"].clone();
    assert_eq!(address("when_held"), "ben@example.org");
    assert_eq!(address("now"), "new@example.org");

    for sql in [
        "UPDATE held_accounts SET details = '{}'",
        "DELETE FROM held_accounts",
        "UPDATE referrals SET reference = 'x'",
        "DELETE FROM referrals",
    ] {
        let tenant = &server.state.tenant.id;
        let mut tx = hushfire_server::db::begin(&server.state.db, tenant)
            .await
            .unwrap();
        let refused = sqlx::query(sql).execute(&mut *tx).await;
        assert!(refused.is_err(), "{sql}");
    }
}

#[tokio::test]
async fn the_evidence_has_the_whole_case_and_only_that() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let (ben, mut table, case) = reported(&server).await;
    let id = case.rsplit('/').next().unwrap().to_owned();
    table.screens[3].report(person(2), "abuse").await;
    server.claim(&op, &id).await;
    server.act(&op, &case, "note", json!({})).await;
    server.act(&op, &case, "ban", json!({})).await;

    let file = evidence(&server, &op, &case).await;
    assert_eq!(file["format"], 1);
    assert_eq!(file["case"], json!(id));
    let reports = file["reports"].as_array().unwrap();
    assert_eq!(reports.len(), 2);
    assert_eq!(reports[0]["category"], "child-safety");
    assert_eq!(reports[0]["evidence"]["version"], 1);
    // Times are for people to read.
    let made = reports[0]["made"].as_str().unwrap();
    assert!(made.starts_with("20") && made.ends_with('Z'), "{made}");
    let mut kinds: Vec<_> = file["actions"].as_array().unwrap().iter().collect();
    kinds.sort_by_key(|a| a["kind"].to_string());
    let kinds: Vec<_> = kinds.iter().map(|a| &a["kind"]).collect();
    assert_eq!(kinds, ["ban", "note", "protective-hold"]);
    assert_eq!(file["room"], json!(table.seats[0].room));

    // It names the person reported, and nobody who reported them, by account.
    assert!(file.to_string().contains(&ben.account.to_string()));
    assert!(!file.to_string().contains(&op.account.to_string()));
}

#[tokio::test]
async fn only_an_operator_hands_a_case_over_and_only_one_they_may_handle() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mo = server.hire("mo", Role::Moderator).await;
    let player = server.hire("player", Role::Operator).await;
    let (ben, table, case) = reported(&server).await;
    server.keep(&player, &table.seats[4]).await;
    let refer = json!({ "to": "police", "reference": "CAD 12" });
    let why = json!({ "reason": WHY });
    for (path, body) in [("evidence", why), ("referrals", refer)] {
        let path = format!("{case}/{path}");
        for (who, refused) in [
            (&mo, "not-allowed"),
            (&ben, "not-allowed"),
            (&player, "not-found"),
        ] {
            assert_eq!(server.refused(&path, who, body.clone()).await, refused);
        }
        let (status, _) = server.stranger(Method::POST, &path, body.clone()).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    let blank = json!({ "reason": " " });
    let path = format!("{case}/evidence");
    assert_eq!(server.refused(&path, &op, blank).await, "no-reason");

    // A moderator can see the case, but not that anyone outside was told.
    let told = json!({ "to": "nca", "reference": "NCA-1" });
    let shown = server.done(&format!("{case}/referrals"), &op, told).await;
    assert_eq!(shown["referrals"].as_array().unwrap().len(), 1);
    let (_, seen) = server.get(&case, &mo).await;
    assert_eq!(seen["referrals"], Value::Null);
    assert!(!seen.to_string().contains("NCA-1"));
    // Nor can the person it's about, in anything they can ask for.
    let (_, data) = server.get("/api/account/data", &ben).await;
    assert!(!data.to_string().contains("NCA-1"));
    assert!(!data.to_string().contains("nca"));
}

#[tokio::test]
async fn reporting_a_case_to_someone_holds_it_and_is_logged() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let (_ben, _table, case) = reported(&server).await;
    let path = format!("{case}/referrals");
    let first = json!({ "to": "ncmec", "reference": " 1234 ", "at": 1_700_000_000 });
    let shown = server.done(&path, &op, first).await;
    assert_eq!(shown["hold"], true);
    assert_eq!(kept(&server).await, 1);
    // The latest first, and with no reference if there isn't one yet.
    let shown = server.done(&path, &op, json!({ "to": "police" })).await;
    let brief: Vec<Value> = shown["referrals"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| json!([r["to"], r["reference"]]))
        .collect();
    assert_eq!(brief, [json!(["police", null]), json!(["ncmec", "1234"])]);
    assert_eq!(shown["referrals"][1]["at"], 1_700_000_000);

    evidence(&server, &op, &case).await;
    let log: Vec<(String, Option<Value>, Option<String>)> = sqlx::query_as(
        "SELECT action, after, reason FROM audit_log
         WHERE action IN ('hold-changed', 'case-referred', 'evidence-exported') ORDER BY entry",
    )
    .fetch_all(&server.owner)
    .await
    .unwrap();
    let actions: Vec<&str> = log.iter().map(|e| e.0.as_str()).collect();
    // It's held once, not each time.
    assert_eq!(
        actions,
        [
            "hold-changed",
            "case-referred",
            "case-referred",
            "evidence-exported"
        ]
    );
    let after = log[1].1.as_ref().unwrap();
    assert_eq!(
        (&after["to"], &after["reference"]),
        (&json!("ncmec"), &json!("1234"))
    );
    assert_eq!(log[3].2.as_deref(), Some(WHY));

    let wordy = json!({ "to": "police", "reference": "x".repeat(201) });
    assert_eq!(server.refused(&path, &op, wordy).await, "too-long");
    let later = json!({ "to": "police", "at": 99_999_999_999_i64 });
    assert_eq!(server.refused(&path, &op, later).await, "not-yet");
}

#[tokio::test]
async fn an_operator_can_find_a_held_case_once_its_closed() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mo = server.hire("mo", Role::Moderator).await;
    let (_ben, mut table, case) = reported(&server).await;
    let id = case.rsplit('/').next().unwrap().to_owned();
    let other = table.screens[1].report(person(3), "abuse").await;
    let held = |desk: &Value| -> Vec<Value> {
        let held = desk["held"].as_array().unwrap();
        held.iter().map(|c| c["id"].clone()).collect()
    };
    hold(&server, &op, &case, true).await;
    // While it's open it's in the queue, and not listed twice.
    let (_, desk) = server.get("/api/moderation", &op).await;
    assert_eq!(held(&desk), [] as [Value; 0]);
    for id in [&id, &other] {
        let case = server.claim(&op, id).await;
        let why = json!({ "reason": "Done." });
        server.done(&format!("{case}/close"), &op, why).await;
    }
    let (_, desk) = server.get("/api/moderation", &op).await;
    assert_eq!(held(&desk), [json!(id)]);
    let (_, desk) = server.get("/api/moderation", &mo).await;
    assert_eq!(held(&desk), [] as [Value; 0]);
    // It can still be handed over.
    evidence(&server, &op, &case).await;
}
