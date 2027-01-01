//! The instance's team and its audit log, in the operator console (ADR 0054).

#![allow(clippy::unwrap_used, reason = "tests may panic on setup failures")]

#[allow(dead_code, reason = "shared with tests that need more of it")]
mod common;
#[path = "common/team.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod team;

use axum::http::{Method, StatusCode};
use hushfire_server::db;
use hushfire_server::moderation::Role;
use hushfire_server::safety::Born;
use serde_json::{Value, json};
use uuid::Uuid;

use team::{ORIGIN, Server, SignedIn, born, person};

const TEAM: &str = "/api/console/team";
const LOG: &str = "/api/console/log";

/// Who changed the team and in what role, whom, and what they were and are.
type Logged = (
    Option<Uuid>,
    Option<String>,
    Uuid,
    Option<Value>,
    Option<Value>,
);

fn role(who: impl std::fmt::Display, role: impl Into<Value>) -> Value {
    json!({ "who": format!("{who}"), "role": role.into() })
}

/// Everyone in the team, as an operator sees them.
async fn members(server: &Server, op: &SignedIn) -> Vec<(String, String)> {
    let (status, team) = server.get(TEAM, op).await;
    assert_eq!(status, StatusCode::OK, "{team}");
    let said = |member: &Value, key: &str| member[key].as_str().unwrap().to_owned();
    let team = team.as_array().unwrap().iter();
    team.map(|m| (said(m, "address"), said(m, "role")))
        .collect()
}

/// The entries of the log someone is shown, latest first.
async fn entries(server: &Server, who: &SignedIn) -> Vec<Value> {
    let (status, page) = server.get(LOG, who).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    page["entries"].as_array().unwrap().clone()
}

#[tokio::test]
async fn an_operator_adds_and_removes_moderators_and_auditors() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let (mo, ada) = (server.sign_up("mo").await, server.sign_up("ada").await);
    assert_eq!(
        server.get("/api/moderation", &mo).await.0,
        StatusCode::FORBIDDEN
    );

    // By address, however it's written, or by account.
    server
        .done(TEAM, &op, role(" mo@EXAMPLE.org ", "moderator"))
        .await;
    server.done(TEAM, &op, role(ada.account, "auditor")).await;
    let named = |name: &str, role: &str| (format!("{name}@example.org"), role.to_owned());
    assert_eq!(
        members(&server, &op).await,
        [
            named("op", "operator"),
            named("mo", "moderator"),
            named("ada", "auditor")
        ]
    );
    assert_eq!(server.get("/api/moderation", &mo).await.0, StatusCode::OK);
    assert_eq!(server.get("/api/account", &ada).await.1["team"], "auditor");

    server.done(TEAM, &op, role(mo.account, Value::Null)).await;
    // Again changes nothing.
    server.done(TEAM, &op, role(mo.account, Value::Null)).await;
    assert_eq!(
        server.get("/api/moderation", &mo).await.0,
        StatusCode::FORBIDDEN
    );

    let logged: Vec<Logged> = sqlx::query_as(
        "SELECT actor, actor_role, target, before, after FROM audit_log
             WHERE action = 'team-changed' AND actor IS NOT NULL ORDER BY entry",
    )
    .fetch_all(&server.owner)
    .await
    .unwrap();
    let was = |role: &str| Some(json!({ "role": role }));
    let by = || (Some(op.account), Some("operator".to_owned()));
    let entry = |who: &SignedIn, before, after| (by().0, by().1, who.account, before, after);
    assert_eq!(
        logged,
        [
            entry(&mo, None, was("moderator")),
            entry(&ada, None, was("auditor")),
            entry(&mo, was("moderator"), None),
        ]
    );
}

#[tokio::test]
async fn the_console_cant_make_or_change_an_operator() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let other = server.hire("other", Role::Operator).await;
    let ben = server.sign_up("ben").await;
    let (status, _) = server.post(TEAM, &op, role(ben.account, "operator")).await;
    assert!(status.is_client_error());
    for to in [json!("moderator"), json!("auditor"), json!(null)] {
        for who in [&op, &other] {
            let refused = server
                .refused(TEAM, &op, role(who.account, to.clone()))
                .await;
            assert_eq!(refused, "operator-by-command");
        }
    }
    let nobody = role("nobody@example.org", "moderator");
    assert_eq!(server.refused(TEAM, &op, nobody).await, "no-account");
    let nobody = role(Uuid::new_v4(), "moderator");
    assert_eq!(server.refused(TEAM, &op, nobody).await, "no-account");
    let team = members(&server, &op).await;
    assert!(team.len() == 2 && team.iter().all(|(_, role)| role == "operator"));
}

/// Reports can be about abuse, and a moderator reads them all.
#[tokio::test]
async fn a_moderator_is_18_or_over() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let years_ago = |years| Born {
        year: born().year + 31 - years,
        ..born()
    };
    // Someone turning 18 this month may not be yet.
    let teen = server.sign_up_born("teen", years_ago(18)).await;
    let younger = server.sign_up_born("younger", years_ago(14)).await;
    for who in [&teen, &younger] {
        let refused = server.refused(TEAM, &op, role(who.account, "moderator"));
        assert_eq!(refused.await, "under-18");
    }
    let command = async |role| {
        let change = Some(("teen@example.org", role));
        hushfire_server::team(&server.config, change).await
    };
    let refused = command(Some(Role::Moderator)).await.unwrap_err();
    assert!(refused.to_string().contains("18"), "{refused}");
    assert_eq!(members(&server, &op).await.len(), 1);

    // An auditor sees no reports, so can be younger, but that's no way in.
    server.done(TEAM, &op, role(teen.account, "auditor")).await;
    let again = role(teen.account, "moderator");
    assert_eq!(server.refused(TEAM, &op, again).await, "under-18");
    assert!(command(Some(Role::Moderator)).await.is_err());
    let team = members(&server, &op).await;
    assert_eq!(team[1].1, "auditor");

    // One from before this rule can be taken out.
    server
        .sql("UPDATE instance_team SET role = 'moderator' WHERE role = 'auditor'")
        .await;
    server
        .done(TEAM, &op, role(teen.account, Value::Null))
        .await;

    // Once the server has them down as 18, they can be one.
    server.sql("UPDATE accounts SET age_band = '18+'").await;
    server
        .done(TEAM, &op, role(teen.account, "moderator"))
        .await;
    command(None).await.unwrap();
    command(Some(Role::Moderator)).await.unwrap();
}

#[tokio::test]
async fn only_operators_see_or_change_the_team() {
    let server = Server::start().await;
    let mo = server.hire("mo", Role::Moderator).await;
    let ada = server.hire("ada", Role::Auditor).await;
    let ben = server.sign_up("ben").await;
    let tries = [
        (None, StatusCode::UNAUTHORIZED),
        (Some(&ben), StatusCode::FORBIDDEN),
        (Some(&mo), StatusCode::FORBIDDEN),
        (Some(&ada), StatusCode::FORBIDDEN),
    ];
    for (who, status) in tries {
        for (method, body) in [
            (Method::GET, Value::Null),
            (Method::POST, role(ben.account, "moderator")),
        ] {
            let asked = server.request(method, TEAM, who, ORIGIN, body).await;
            assert_eq!(asked.0, status);
        }
    }
}

/// What the database allows whoever has the server's own login, which is all that's left if the
/// server is taken over.
#[tokio::test]
async fn the_database_refuses_the_server_an_operator() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mo = server.hire("mo", Role::Moderator).await;
    let ben = server.sign_up("ben").await;
    let ask = async |by: Uuid, who: Uuid, role: Option<&str>| {
        let mut tx = db::begin(&server.state.db, &server.state.tenant.id)
            .await
            .unwrap();
        let said = sqlx::query_scalar::<_, String>("SELECT change_team($1, $2, $3)")
            .bind(by)
            .bind(who)
            .bind(role)
            .fetch_one(&mut *tx)
            .await;
        tx.commit().await.unwrap();
        said.unwrap_or_else(|_| "failed".to_owned())
    };
    assert_eq!(
        ask(op.account, ben.account, Some("operator")).await,
        "failed"
    );
    assert_eq!(ask(op.account, op.account, None).await, "operator");
    assert_eq!(
        ask(op.account, op.account, Some("moderator")).await,
        "operator"
    );
    assert_eq!(
        ask(mo.account, ben.account, Some("moderator")).await,
        "not-allowed"
    );
    assert_eq!(
        ask(op.account, Uuid::new_v4(), Some("auditor")).await,
        "no-account"
    );
    let team = members(&server, &op).await;
    assert_eq!(team.len(), 2, "{team:?}");
}

#[tokio::test]
async fn an_auditor_reads_the_log_and_nothing_else() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let ada = server.hire("ada", Role::Auditor).await;
    let mo = server.hire("mo", Role::Moderator).await;
    let ben = server.sign_up("ben").await;
    for path in [
        "/api/moderation",
        "/api/console",
        "/api/console/safety",
        "/api/console/games",
    ] {
        assert_eq!(
            server.get(path, &ada).await.0,
            StatusCode::FORBIDDEN,
            "{path}"
        );
    }
    assert_eq!(
        server.stranger(Method::GET, LOG, Value::Null).await.0,
        StatusCode::UNAUTHORIZED
    );
    for who in [&mo, &ben] {
        assert_eq!(server.get(LOG, who).await.0, StatusCode::FORBIDDEN);
    }

    server.done(TEAM, &op, role(ben.account, "moderator")).await;
    let latest = entries(&server, &ada).await[0]["says"].clone();
    assert_eq!(latest["action"], "team-changed");
    assert_eq!(latest["by"]["address"], "op@example.org");
    assert_eq!(latest["by"]["role"], "operator");
    assert_eq!(latest["target"]["account"], ben.account.to_string());
    // Reading it is in it.
    let latest = entries(&server, &op).await[0]["says"].clone();
    assert_eq!(latest["action"], "log-read");
    assert_eq!(latest["by"]["role"], "auditor");
}

#[tokio::test]
async fn the_log_comes_a_page_at_a_time() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    server
        .sql(
            "INSERT INTO audit_log (tenant, level, actor_kind, action, target_thing)
             SELECT 'main', 'instance', 'system', 'name-allowed', n::text
             FROM generate_series(1, 60) AS n",
        )
        .await;
    let (_, first) = server.get(LOG, &op).await;
    let earlier = first["earlier"].as_i64().unwrap();
    assert_eq!(first["entries"].as_array().unwrap().len(), 50);
    let (_, second) = server.get(&format!("{LOG}?before={earlier}"), &op).await;
    let second_entries = second["entries"].as_array().unwrap();
    assert_eq!(second_entries[0]["number"], earlier - 1);
    assert_eq!(second_entries.last().unwrap()["number"], 1);
    assert_eq!(second["earlier"], Value::Null);
}

/// Whoever a case is about isn't told of it by the log, though they can see something's there.
#[tokio::test]
async fn the_log_keeps_a_case_from_whoever_is_part_of_it() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let ada = server.hire("ada", Role::Auditor).await;
    let mo = server.hire("mo", Role::Moderator).await;
    let mut table = server.lobby().await;
    server.keep(&op, &table.seats[5]).await;
    table.screens[1].report(person(5), "abuse").await;
    let id = server.cases(&mo).await[0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let case = server.claim(&mo, &id).await;
    server.get(&case, &mo).await;

    let of_the_case = |all: &[Value]| {
        let found = all.iter().filter(|e| e["says"]["report"] == *id);
        found.map(|e| e["number"].clone()).collect::<Vec<_>>()
    };
    let shown = of_the_case(&entries(&server, &ada).await);
    assert_ne!(shown, [] as [Value; 0]);
    let theirs = entries(&server, &op).await;
    assert_eq!(of_the_case(&theirs), [] as [Value; 0]);
    for number in shown {
        let kept = theirs.iter().find(|e| e["number"] == number).unwrap();
        assert_eq!(kept["says"], Value::Null);
    }
    // A room's id lets people into it, so nobody is told it here.
    let (_, page) = server.get(LOG, &ada).await;
    assert!(!page.to_string().contains(&table.seats[0].room));
}
