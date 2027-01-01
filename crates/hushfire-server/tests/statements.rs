//! The words moderators can start a statement of reasons from, and the counts for a transparency report (ADR 0176),
//! over the server's own routes, against a real Postgres and Valkey.

#![allow(clippy::unwrap_used, reason = "tests may panic on setup failures")]

#[allow(dead_code, reason = "shared with tests that need more of it")]
mod common;
#[path = "common/team.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod team;

use axum::http::{Method, StatusCode};
use hushfire_server::db;
use hushfire_server::moderation::{Role, counts};
use serde_json::{Value, json};

use team::Server;

const CHANGE: &str = "/api/console/words";
const WORDS: &str = "/api/moderation/words?language=en";
const COUNTS: &str = "/api/console/transparency";

#[tokio::test]
async fn an_operator_changes_the_words_moderators_start_from() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mo = server.hire("mo", Role::Moderator).await;
    // Whoever moderates only a space reads them too, so anyone signed in can.
    let bo = server.sign_up("bo").await;
    let asked = |kind: Value, words: Value| json!({ "language": "en", "kind": kind, "rule": "spam", "words": words });
    for who in [&mo, &bo] {
        let refused = server
            .refused(CHANGE, who, asked(Value::Null, json!("No spam.")))
            .await;
        assert_eq!(refused, "not-allowed");
    }
    let (status, _) = server.stranger(Method::GET, WORDS, Value::Null).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let new = asked(Value::Null, json!(" No spam, please. "));
    server.done(CHANGE, &op, new.clone()).await;
    server
        .done(
            CHANGE,
            &op,
            asked(json!("ban"), json!("You sent spam again.")),
        )
        .await;
    for who in [&mo, &bo] {
        let expected = json!([
            { "kind": null, "rule": "spam", "words": "No spam, please." },
            { "kind": "ban", "rule": "spam", "words": "You sent spam again." },
        ]);
        assert_eq!(server.get(WORDS, who).await.1, expected);
    }
    // They're for one language. The app has its own words in the others.
    let french = server.get("/api/moderation/words?language=fr", &mo).await.1;
    assert_eq!(french, json!([]));

    // The same again changes nothing, and none goes back to the app's own.
    server.done(CHANGE, &op, new).await;
    server
        .done(CHANGE, &op, asked(Value::Null, Value::Null))
        .await;
    server
        .done(CHANGE, &op, asked(Value::Null, json!(" ")))
        .await;
    let left = server.get(WORDS, &mo).await.1;
    assert_eq!(left.as_array().unwrap().len(), 1);
    let logged = server.log().await;
    let logged = logged.iter().filter(|a| *a == "statement-changed").count();
    assert_eq!(logged, 3);

    let long = asked(Value::Null, json!("x".repeat(1001)));
    assert_eq!(server.refused(CHANGE, &op, long).await, "too-long");
    // Nobody is told about a note.
    let note = asked(json!("note"), json!("x"));
    assert_eq!(server.refused(CHANGE, &op, note).await, "out-of-date");
    let mut odd = asked(Value::Null, json!("x"));
    odd["language"] = json!("en'");
    assert_eq!(server.refused(CHANGE, &op, odd).await, "out-of-date");
}

/// Adds records as they'd be left by what moderators did in January 2026, and one from this month.
async fn records(server: &Server) {
    let tenant = server.state.tenant.id.as_str();
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "INSERT INTO reports (tenant, id, level, reporter_kind, about, about_id, category, words, evidence,
                              created_at, status, outcome, closed_at, part_of)
         SELECT '{tenant}', ('00000000-0000-0000-0000-00000000000' || n)::uuid, 'instance', 'visitor', about,
                about_id, category, 'words', '{{}}', closed - hours * interval '1 hour', status,
                CASE WHEN status = 'closed' THEN outcome END, CASE WHEN status = 'closed' THEN closed END,
                CASE WHEN part = 1 THEN '00000000-0000-0000-0000-000000000001'::uuid END
         FROM (VALUES
             (1, 'described', NULL, 'spam', timestamptz '2026-01-05 12:00Z', 3, 'closed', 'action', 0),
             -- One that's part of another is decided with it, whatever time zone the database is in.
             (2, 'described', NULL, 'abuse', '2026-01-31 23:30Z', 90, 'closed', 'no-action', 1),
             (3, 'described', NULL, 'spam', '2026-01-31 23:30Z', 9, 'closed', 'no-action', 0),
             (4, 'name', 'word', 'other', '2026-01-09 12:00Z', 1, 'closed', 'action', 0),
             -- Neither one still open nor one from a month that hasn't ended.
             (5, 'described', NULL, 'threats', '2026-01-09 12:00Z', 1, 'open', 'action', 0),
             (6, 'described', NULL, 'threats', now(), 1, 'closed', 'action', 0)
         ) AS r (n, about, about_id, category, closed, hours, status, outcome, part);
         INSERT INTO moderation_actions (tenant, id, level, kind, given_by_kind, reason, rule, given_at)
         SELECT '{tenant}', ('00000000-0000-0000-0000-00000000000' || n)::uuid, 'instance', kind, by, 'words',
                rule, '2026-01-20'
         FROM (VALUES (1, 'ban', 'account', 'spam'), (2, 'ban', 'account', 'spam'),
                      (3, 'ban', 'system', 'underage'), (4, 'note', 'account', NULL)) AS a (n, kind, by, rule);
         INSERT INTO appeals (tenant, action, words, outcome, decided_at, reason)
         VALUES ('{tenant}', '00000000-0000-0000-0000-000000000001', 'words', 'overturned', '2026-02-02', 'words'),
                ('{tenant}', '00000000-0000-0000-0000-000000000002', 'words', NULL, NULL, NULL);
         INSERT INTO referrals (tenant, id, report, authority, referred_at, recorded_at)
         SELECT '{tenant}', id, id, 'police', '2026-02-03', '2026-02-03' FROM reports
         WHERE id = '00000000-0000-0000-0000-000000000001'"
    )))
    .execute(&server.owner)
    .await
    .unwrap();
}

async fn count(server: &Server) -> u64 {
    let tenant = &server.state.tenant.id;
    let mut tx = db::begin(&server.state.db, tenant).await.unwrap();
    let made = counts::keep(&mut tx, tenant).await.unwrap();
    tx.commit().await.unwrap();
    made
}

#[tokio::test]
async fn each_month_is_counted_once_it_has_ended_and_kept() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mo = server.hire("mo", Role::Moderator).await;
    records(&server).await;
    count(&server).await;
    let expected = json!([
        { "month": "2026-02", "amount": 1, "counted": "appeal", "overturned": true, "second": false },
        { "month": "2026-02", "amount": 1, "counted": "referral", "authority": "police" },
        { "month": "2026-01", "amount": 2, "counted": "action", "kind": "ban", "rule": "spam", "automatic": false },
        { "month": "2026-01", "amount": 1, "counted": "action", "kind": "ban", "rule": "underage", "automatic": true },
        { "month": "2026-01", "amount": 1, "counted": "flag", "acted": true },
        // Half of the two cases took this long or less.
        { "month": "2026-01", "amount": 3, "counted": "hours" },
        { "month": "2026-01", "amount": 1, "counted": "report", "category": "abuse", "acted": true },
        { "month": "2026-01", "amount": 1, "counted": "report", "category": "spam", "acted": true },
        { "month": "2026-01", "amount": 1, "counted": "report", "category": "spam", "acted": false },
    ]);
    assert_eq!(server.get(COUNTS, &op).await.1, expected);

    // They outlast the cases, and aren't counted again.
    sqlx::raw_sql("DELETE FROM reports; DELETE FROM moderation_actions")
        .execute(&server.owner)
        .await
        .unwrap();
    assert_eq!(count(&server).await, 0);
    assert_eq!(server.get(COUNTS, &op).await.1, expected);

    // Only an operator sees them.
    let (status, _) = server.get(COUNTS, &mo).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = server.stranger(Method::GET, COUNTS, Value::Null).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
