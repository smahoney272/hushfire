//! Who can reach someone under 18 (safety.md sections 5 and 7, ADR 0049): the protective hold on a
//! child-safety report, over the server's own rooms and routes, against a real Postgres and Valkey
//! (Docker must be running, unless `pnpm check` shares them). The rules themselves are in
//! `policy.rs`.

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
use hushfire_server::account::{person as person_of, store};
use hushfire_server::db;
use hushfire_server::moderation::Role;
use hushfire_server::safety::{
    AgeBand, Capacity, Decision, Other, Permit, Person, ProtectiveHold, Question, Refusal,
    SafetySettings, Tie,
};
use serde_json::{Value, json};
use uuid::Uuid;

use team::*;

/// Changes the instance's settings.
async fn set(server: &Server, change: impl FnOnce(&mut SafetySettings)) {
    let rules = &server.state.rules;
    let now = rules.stored().await.unwrap();
    let mut settings = now.settings;
    change(&mut settings);
    let operator = Uuid::from_u128(7);
    rules
        .change(operator, now.version, settings, true)
        .await
        .unwrap();
}

/// An instance where adults may contact minors, so only a hold can stop them.
async fn open_instance() -> Server {
    let server = Server::start().await;
    set(&server, |s| s.minors_and_adults = Permit::Allowed).await;
    server
}

/// An account as the rules see it.
async fn seen(server: &Server, account: Uuid) -> Person {
    let tenant = &server.state.tenant.id;
    let mut tx = db::begin(&server.state.db, tenant).await.unwrap();
    let row = store::account(&mut tx, tenant, account).await.unwrap();
    person_of(&mut tx, tenant, &row.unwrap()).await.unwrap()
}

/// Whether an account can message and befriend someone of this age they share a space with. Both
/// have the same answer, which gives no reason if it's no.
async fn reaches(server: &Server, account: Uuid, band: AgeBand) -> bool {
    let whom = Other {
        band,
        tie: Tie::ShareSpace,
        country: None,
        blocked: false,
    };
    let message = Question::Message {
        to: whom,
        capacity: Capacity::Themselves,
    };
    let who = seen(server, account).await;
    let policy = server.state.rules.read().await.unwrap();
    let answer = policy.decide(who, message);
    assert_eq!(answer, policy.decide(who, Question::Befriend { whom }));
    match answer {
        Decision::Allow => true,
        Decision::Refuse(Refusal::Private) => false,
        other => panic!("{other:?}"),
    }
}

/// A lobby where person 2 is signed in as `name`, and `name`.
async fn with_account(server: &Server, name: &str) -> (Table, SignedIn) {
    let table = server.lobby().await;
    let who = server.sign_up(name).await;
    let (status, _) = server.keep(&who, &table.seats[2]).await;
    assert!(status.is_success(), "{status}");
    (table, who)
}

async fn told(server: &Server, who: &SignedIn) -> Vec<Value> {
    let (status, told) = server.get("/api/account/actions", who).await;
    assert_eq!(status, StatusCode::OK);
    told.as_array().unwrap().clone()
}

#[tokio::test]
async fn an_adult_reported_for_child_safety_cant_reach_minors_until_the_case_closes() {
    let server = open_instance().await;
    let op = server.hire("op", Role::Operator).await;
    let (mut table, cai) = with_account(&server, "cai").await;
    let minor = AgeBand::From13To15;
    assert!(reaches(&server, cai.account, minor).await);

    let id = table.screens[1].report(person(2), "child-safety").await;
    assert!(!reaches(&server, cai.account, minor).await);
    assert!(!reaches(&server, cai.account, AgeBand::From16To17).await);
    assert!(reaches(&server, cai.account, AgeBand::Adult).await);

    // They're told, with how to appeal, and not who reported them. Nobody else is.
    let statements = told(&server, &cai).await;
    assert_eq!(statements.len(), 1);
    let statement = &statements[0];
    assert_eq!(statement["kind"], "protective-hold");
    assert_eq!(statement["automatic"], true);
    assert_eq!(statement["lifted"], Value::Null);
    assert!(!statement.to_string().contains(&id));
    let reason = statement["reason"].as_str().unwrap();
    assert!(!reason.contains("Ana"), "{reason}");
    assert_eq!(told(&server, &op).await.len(), 0);

    // They can still play, and nobody in the room hears of it.
    for screen in &mut table.screens {
        screen.settle().await;
        let heard = format!("{:?}", screen.heard);
        assert!(!heard.contains("protective-hold"), "{heard}");
    }
    server.open("Dee").await;
    assert_eq!(
        server.keep(&cai, &table.seats[2]).await.0,
        StatusCode::NO_CONTENT
    );

    // A second report in the case adds no second hold.
    table.screens[3].report(person(2), "child-safety").await;
    assert_eq!(told(&server, &cai).await.len(), 1);

    let case = server.claim(&op, &id).await;
    let close = json!({ "reason": "Nothing here breaks the rules." });
    let view = server.done(&format!("{case}/close"), &op, close).await;
    assert!(reaches(&server, cai.account, minor).await);
    assert!(told(&server, &cai).await[0]["lifted"].is_i64());
    // Being held isn't something that was decided about them.
    assert_eq!(view["decision"]["acted"], false);
    let log = server.log().await;
    let placed = log.iter().position(|a| a == "action-taken").unwrap();
    assert!(log[placed..].ends_with(&["action-lifted".into(), "case-closed".into()]));
}

#[tokio::test]
async fn a_hold_a_moderator_or_an_appeal_lifts_stays_lifted() {
    let server = open_instance().await;
    let op = server.hire("op", Role::Operator).await;
    let (mut table, cai) = with_account(&server, "cai").await;
    let minor = AgeBand::From13To15;
    let id = table.screens[1].report(person(2), "child-safety").await;
    let action = told(&server, &cai).await[0]["action"].clone();
    let action = action.as_str().unwrap();
    let case = server.claim(&op, &id).await;
    let (_, view) = server.get(&case, &op).await;
    assert_eq!(view["history"][0]["kind"], "protective-hold");
    assert_eq!(view["history"][0]["active"], true);

    let lift = format!("/api/moderation/actions/{action}/lift");
    let because = json!({ "reason": "It was a joke between adults." });
    server.done(&lift, &op, because).await;
    assert!(reaches(&server, cai.account, minor).await);
    table.screens[3].report(person(2), "child-safety").await;
    assert!(reaches(&server, cai.account, minor).await);

    // An appeal does the same, in another case.
    let (mut table, dee) = with_account(&server, "dee").await;
    table.screens[1].report(person(2), "child-safety").await;
    assert!(!reaches(&server, dee.account, minor).await);
    let action = told(&server, &dee).await[0]["action"].clone();
    let action = action.as_str().unwrap();
    let words = json!({ "words": "I never spoke to them." });
    let path = format!("/api/actions/{action}/appeal");
    let (status, _) = server.stranger(Method::POST, &path, words).await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(!reaches(&server, dee.account, minor).await);
    let verdict = json!({ "overturn": true, "reason": "You didn't." });
    let decide = format!("/api/moderation/appeals/{action}");
    server.done(&decide, &op, verdict).await;
    assert!(reaches(&server, dee.account, minor).await);
}

#[tokio::test]
async fn nobody_else_is_held() {
    let server = open_instance().await;
    // Another kind of report, however urgent.
    let (mut table, cai) = with_account(&server, "cai").await;
    table.screens[1].report(person(2), "threats").await;
    assert_eq!(told(&server, &cai).await.len(), 0);
    // A guest, who has no messages or friends to lose.
    table.screens[1].report(person(3), "child-safety").await;
    // Someone under 18.
    let (mut table, dee) = with_account(&server, "dee").await;
    server
        .sql(
            "UPDATE accounts SET age_band = '16-17' FROM account_methods AS m
              WHERE m.account = accounts.id AND m.subject = 'dee@example.org'",
        )
        .await;
    table.screens[1].report(person(2), "child-safety").await;
    assert_eq!(told(&server, &dee).await.len(), 0);
    // Anyone, where the operator has turned holds off.
    set(&server, |s| s.protective_hold = ProtectiveHold::Off).await;
    let (mut table, eli) = with_account(&server, "eli").await;
    table.screens[1].report(person(2), "child-safety").await;
    assert_eq!(told(&server, &eli).await.len(), 0);
    assert!(reaches(&server, eli.account, AgeBand::From13To15).await);
    assert!(!server.log().await.contains(&"action-taken".to_owned()));
}
