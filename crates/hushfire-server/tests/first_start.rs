//! Opening a new instance (ADR 0053): it's closed to everyone until someone with the code from the
//! server's log becomes its operator and finishes setting it up.

#![allow(clippy::unwrap_used, reason = "tests may panic on setup failures")]

#[allow(dead_code, reason = "shared with tests that need more of it")]
mod common;
#[path = "common/team.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod team;

use axum::body::Body;
use axum::http::header::SET_COOKIE;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use hushfire_server::db;
use hushfire_server::setup::{self, COOKIE_NAME};
use serde_json::{Value, json};
use tower::ServiceExt;

use common::new_database;
use team::{ORIGIN, Server, born};

/// A browser, with the cookies it's been given.
#[derive(Default)]
struct Browser(Vec<(String, String)>);

impl Browser {
    async fn ask(
        &mut self,
        server: &Server,
        method: Method,
        path: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let cookies: Vec<_> = self.0.iter().map(|(n, v)| format!("{n}={v}")).collect();
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json")
            .header("origin", ORIGIN)
            .header("cookie", cookies.join("; "))
            .body(Body::from(body.to_string()))
            .unwrap();
        let app = hushfire_server::router(server.state.clone());
        let response = app.oneshot(request).await.unwrap();
        for cookie in response.headers().get_all(SET_COOKIE) {
            let (pair, rest) = cookie.to_str().unwrap().split_once(';').unwrap();
            let (name, value) = pair.split_once('=').unwrap();
            self.0.retain(|(kept, _)| kept != name);
            if !rest.contains("Max-Age=0") {
                self.0.push((name.to_owned(), value.to_owned()));
            }
        }
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn post(&mut self, server: &Server, path: &str, body: Value) -> (StatusCode, Value) {
        self.ask(server, Method::POST, path, body).await
    }

    async fn progress(&mut self, server: &Server) -> Value {
        let (status, body) = self
            .ask(server, Method::GET, "/api/setup", Value::Null)
            .await;
        assert_eq!(status, StatusCode::OK);
        body
    }

    async fn give_code(&mut self, server: &Server) {
        let code = code(server).await;
        let given = self
            .post(server, "/api/setup/code", json!({ "code": code }))
            .await;
        assert_eq!(given.0, StatusCode::NO_CONTENT, "{given:?}");
    }

    /// Makes an account by email, or returns why not.
    async fn sign_up(&mut self, server: &Server, address: &str) -> Result<(), Value> {
        let (_, sent) = self
            .post(server, "/api/auth/email", json!({ "address": address }))
            .await;
        let mail = server.outbox.last().unwrap();
        let link = mail
            .body
            .split_whitespace()
            .find(|word| word.contains('#'))
            .unwrap();
        let code = link.rsplit('.').next().unwrap();
        let body = json!({ "challenge": sent["challenge"], "code": code });
        let (status, verified) = self.post(server, "/api/auth/email/verify", body).await;
        if status != StatusCode::OK {
            return Err(verified["reason"].clone());
        }
        let body = json!({ "signup": verified["signup"], "born": born() });
        let (status, made) = self.post(server, "/api/auth/signup", body).await;
        if status == StatusCode::CREATED {
            Ok(())
        } else {
            Err(made["reason"].clone())
        }
    }

    /// Gets as far as being the instance's operator.
    async fn operator(server: &Server) -> Self {
        let mut browser = Self::default();
        browser.give_code(server).await;
        browser.sign_up(server, "op@example.org").await.unwrap();
        let made = browser
            .post(server, "/api/setup/operator", Value::Null)
            .await;
        assert_eq!(made.0, StatusCode::NO_CONTENT, "{made:?}");
        browser
    }

    async fn choices(&mut self, server: &Server) -> (StatusCode, Value) {
        self.ask(server, Method::GET, "/api/setup/choices", Value::Null)
            .await
    }
}

async fn new_instance() -> Server {
    Server::start_on(new_database().await, |_| {}).await
}

async fn code(server: &Server) -> String {
    let state = &server.state;
    setup::new_code(&state.db, &state.tenant.id)
        .await
        .unwrap()
        .display()
}

fn opening() -> Value {
    json!({ "who": { "name": "Nia" }, "born": born() })
}

fn reason(answer: &(StatusCode, Value)) -> (u16, &str) {
    (
        answer.0.as_u16(),
        answer.1["reason"].as_str().unwrap_or_default(),
    )
}

#[tokio::test]
async fn nobody_can_open_a_room_or_make_an_account_until_its_set_up() {
    let server = new_instance().await;
    let mut anyone = Browser::default();
    let closed = json!({ "open": false, "code_given": false, "operator": false });
    assert_eq!(anyone.progress(&server).await, closed);
    let room = anyone.post(&server, "/api/rooms", opening()).await;
    assert_eq!(reason(&room), (403, "not-open"));
    assert_eq!(
        anyone.sign_up(&server, "ana@example.org").await,
        Err(json!("not-open"))
    );
    let passkey = json!({ "born": born() });
    let made = anyone
        .post(&server, "/api/auth/passkey/signup", passkey)
        .await;
    assert_eq!(reason(&made), (403, "not-open"));

    let mut op = Browser::operator(&server).await;
    let version = op.choices(&server).await.1["version"].clone();
    // Being an operator opens nothing by itself.
    let room = anyone.post(&server, "/api/rooms", opening()).await;
    assert_eq!(reason(&room), (403, "not-open"));
    let done = op
        .post(&server, "/api/setup/finish", json!({ "version": version }))
        .await;
    assert_eq!(done.0, StatusCode::NO_CONTENT, "{done:?}");

    let open = json!({ "open": true, "code_given": false, "operator": false });
    assert_eq!(anyone.progress(&server).await, open);
    let room = anyone.post(&server, "/api/rooms", opening()).await;
    assert_eq!(room.0, StatusCode::CREATED, "{room:?}");
    assert_eq!(anyone.sign_up(&server, "ana@example.org").await, Ok(()));
    let desk = op
        .ask(&server, Method::GET, "/api/moderation", Value::Null)
        .await;
    assert_eq!(desk.1["role"], "operator");
}

#[tokio::test]
async fn only_a_code_that_works_makes_an_operator() {
    let server = new_instance().await;
    let mut wrong = Browser::default();
    for typed in ["", "ABCD-EFGH-JKMN-PQRS", "nonsense"] {
        let given = wrong
            .post(&server, "/api/setup/code", json!({ "code": typed }))
            .await;
        assert_eq!(reason(&given), (400, "wrong-code"));
    }
    // A pass nobody was given is no use either.
    wrong.0.push((COOKIE_NAME.to_owned(), "0".repeat(64)));
    assert_eq!(
        wrong.sign_up(&server, "bad@example.org").await,
        Err(json!("not-open"))
    );

    // Someone signed in who hasn't given the code isn't made one, and can't finish.
    let mut op = Browser::default();
    op.give_code(&server).await;
    let early = op.post(&server, "/api/setup/operator", Value::Null).await;
    assert_eq!(reason(&early), (401, "signed-out"));
    op.sign_up(&server, "op@example.org").await.unwrap();
    let pass =
        op.0.iter()
            .position(|(name, _)| name == COOKIE_NAME)
            .unwrap();
    let pass = op.0.remove(pass);
    let refused = op.post(&server, "/api/setup/operator", Value::Null).await;
    assert_eq!(reason(&refused), (400, "wrong-code"));
    assert_eq!(reason(&op.choices(&server).await), (403, "not-allowed"));
    let finishing = json!({ "version": 1 });
    let refused = op.post(&server, "/api/setup/finish", finishing).await;
    assert_eq!(reason(&refused), (403, "not-allowed"));

    // A code stops working after a day, even for a browser that gave it before.
    op.0.push(pass);
    let seen = op.progress(&server).await;
    assert_eq!(seen["code_given"], true);
    sqlx::query("UPDATE setup_codes SET made_at = now() - interval '25 hours'")
        .execute(&server.owner)
        .await
        .unwrap();
    assert_eq!(op.progress(&server).await["code_given"], false);
    let refused = op.post(&server, "/api/setup/operator", Value::Null).await;
    assert_eq!(reason(&refused), (400, "wrong-code"));
}

#[tokio::test]
async fn a_preset_is_chosen_and_a_looser_one_has_to_be_agreed_to() {
    let server = Server::start_on(new_database().await, |config| {
        config.public.safety.minimum_age = 16.try_into().unwrap();
    })
    .await;
    let mut op = Browser::operator(&server).await;
    let (_, choices) = op.choices(&server).await;
    assert_eq!(choices["now"]["minimum_age"], 16);
    assert_eq!(choices["presets"][0]["preset"], "flagship");
    assert_eq!(choices["presets"][0]["loosens"], json!(["minimum_age"]));
    assert_eq!(choices["presets"][1]["loosens"], json!([]));

    let mut choose = json!({ "preset": "flagship", "version": choices["version"] });
    let refused = op.post(&server, "/api/setup/finish", choose.clone()).await;
    assert_eq!(reason(&refused), (409, "loosens"));
    assert_eq!(op.progress(&server).await["open"], false);
    let stale = json!({ "version": 99 });
    let refused = op.post(&server, "/api/setup/finish", stale).await;
    assert_eq!(reason(&refused), (409, "stale"));

    choose["loosen"] = json!(true);
    let done = op.post(&server, "/api/setup/finish", choose.clone()).await;
    assert_eq!(done.0, StatusCode::NO_CONTENT, "{done:?}");
    let (_, page) = op
        .ask(&server, Method::GET, "/api/safety", Value::Null)
        .await;
    assert_eq!(page["settings"]["minimum_age"], 13);
    let again = op.post(&server, "/api/setup/finish", choose).await;
    assert_eq!(reason(&again), (409, "already-open"));

    let logged: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT action, actor_role FROM audit_log
         WHERE action IN ('team-changed', 'safety-changed', 'instance-opened') ORDER BY entry",
    )
    .fetch_all(&server.owner)
    .await
    .unwrap();
    let actions: Vec<_> = logged.iter().map(|(action, _)| action.as_str()).collect();
    assert_eq!(
        actions,
        // The first is the instance file's own departure from the defaults.
        [
            "safety-changed",
            "team-changed",
            "safety-changed",
            "instance-opened"
        ]
    );
}

#[tokio::test]
async fn once_its_open_no_code_makes_an_operator() {
    let server = new_instance().await;
    let mut late = Browser::default();
    late.give_code(&server).await;
    late.sign_up(&server, "late@example.org").await.unwrap();
    let mut op = Browser::operator(&server).await;
    let version = op.choices(&server).await.1["version"].clone();
    op.post(&server, "/api/setup/finish", json!({ "version": version }))
        .await;
    let refused = late.post(&server, "/api/setup/operator", Value::Null).await;
    assert_eq!(reason(&refused), (409, "already-open"));

    // Even the server itself can't: not with a code it made, and not by writing to the team.
    let tenant = &server.state.tenant.id;
    let code = setup::new_code(&server.state.db, tenant).await.unwrap();
    let account: uuid::Uuid = sqlx::query_scalar(
        "SELECT account FROM account_methods WHERE subject = 'late@example.org'",
    )
    .fetch_one(&server.owner)
    .await
    .unwrap();
    let mut tx = db::begin(&server.state.db, tenant).await.unwrap();
    let made: bool = sqlx::query_scalar("SELECT make_first_operator($1, $2)")
        .bind(account)
        .bind(code.hash())
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    assert!(!made);
    let closing = sqlx::query("DELETE FROM instance_setup WHERE tenant = $1")
        .bind(tenant.as_str())
        .execute(&mut *tx)
        .await;
    assert!(closing.is_err());
}

/// An upgrade doesn't close an instance someone already runs.
#[tokio::test]
async fn an_instance_with_an_operator_already_stays_open() {
    let database = new_database().await;
    let owner = database.owner().await;
    let before = sqlx::migrate::Migrator {
        migrations: db::MIGRATOR
            .iter()
            .filter(|m| m.version < 22)
            .cloned()
            .collect::<Vec<_>>()
            .into(),
        ..sqlx::migrate::Migrator::DEFAULT
    };
    before.run(&owner).await.unwrap();
    for (tenant, role) in [("main", "operator"), ("night-owls", "moderator")] {
        let account: uuid::Uuid = sqlx::query_scalar(
            "INSERT INTO accounts (tenant, id, born_year, born_month, age_band, age_given)
             VALUES ($1, gen_random_uuid(), 1990, 1, '18+', 'declared') RETURNING id",
        )
        .bind(tenant)
        .fetch_one(&owner)
        .await
        .unwrap();
        sqlx::query("INSERT INTO instance_team (tenant, account, role) VALUES ($1, $2, $3)")
            .bind(tenant)
            .bind(account)
            .bind(role)
            .execute(&owner)
            .await
            .unwrap();
    }
    let server = Server::start_on(database, |_| {}).await;
    assert_eq!(Browser::default().progress(&server).await["open"], true);
    let open: Vec<String> = sqlx::query_scalar("SELECT tenant FROM instance_setup")
        .fetch_all(&owner)
        .await
        .unwrap();
    assert_eq!(open, ["main"]);
}

#[tokio::test]
async fn an_instance_without_accounts_has_nothing_to_set_up() {
    let server = Server::start_on(new_database().await, |config| {
        config.public.accounts.methods.clear();
    })
    .await;
    let mut anyone = Browser::default();
    assert_eq!(anyone.progress(&server).await["open"], true);
    let room = anyone.post(&server, "/api/rooms", opening()).await;
    assert_eq!(room.0, StatusCode::CREATED, "{room:?}");
}
