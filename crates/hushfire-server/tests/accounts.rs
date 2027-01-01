//! Accounts and signing in (ADR 0026), against a real Postgres and Valkey started in containers
//! (Docker must be running). Email is caught in an outbox instead of being sent.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::header::{COOKIE, ORIGIN, SET_COOKIE};
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use std::collections::BTreeMap;

use hushfire_server::account::{self, Accounts, limit, store};
use hushfire_server::client::ClientAddressSource;
use hushfire_server::config::{DiscordConfig, Secret, SignInMethod};
use hushfire_server::limits::Limits;
use hushfire_server::mail::{Mailer, Outbox};
use hushfire_server::place::Places;
use hushfire_server::safety::Month;
use hushfire_server::seed::{DEV_ADMIN_EMAIL, DEV_ADMIN_RECOVERY_CODE};
use hushfire_server::tenant::TenantId;
use hushfire_server::{AppState, db};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use webauthn_authenticator_rs::AuthenticatorBackend;
use webauthn_authenticator_rs::softpasskey::SoftPasskey;
use webauthn_rs_proto::{
    AllowCredentials, CreationChallengeResponse, RequestChallengeResponse, ResidentKeyRequirement,
};

use common::{Database, database};

/// A tiny place database of made-up places (`fixtures/places/make.py`).
const PLACES: &[u8] = include_bytes!("../fixtures/places/test-places.mmdb");

/// Where the example instance lives.
const ORIGIN_URL: &str = "http://localhost:8080";

/// A server with an outbox for its mail, and the owner's pool, which sees every tenant.
struct Server {
    state: AppState,
    outbox: Outbox,
    owner: PgPool,
    database: Database,
}

impl Server {
    async fn start() -> Self {
        let database = database().await;
        let (mailer, outbox) = Mailer::outbox("Hushfire <noreply@localhost>".parse().unwrap());
        let discord = discord_stand_in().await;
        let app = DiscordConfig {
            client_id: DISCORD_APP.to_owned(),
            client_secret: Secret::new(DISCORD_SECRET),
            bot: None,
            commands: false,
            site: discord.clone(),
        };
        let accounts = Accounts::new(ORIGIN_URL.parse().unwrap(), Some(mailer))
            .with_passkeys("Hushfire")
            .unwrap()
            .with_discord(&app, &discord)
            .unwrap()
            .with_places(Places::from_bytes(PLACES.to_vec()).unwrap());
        let mut config = database.config.clone();
        config.public.accounts.methods.push(SignInMethod::Discord);
        let state = hushfire_server::prepare(&config)
            .await
            .unwrap()
            .with_accounts(accounts);
        let owner = database.owner().await;
        Self {
            state,
            outbox,
            owner,
            database,
        }
    }

    fn browser(&self) -> Browser {
        Browser {
            state: self.state.clone(),
            cookie: None,
            flow: None,
            from: None,
            forwarded: None,
        }
    }

    /// A browser whose requests come from `address`.
    fn browser_at(&self, address: &str) -> Browser {
        let mut browser = self.browser();
        browser.from = Some(format!("{address}:50000").parse().unwrap());
        browser
    }

    /// The code and challenge in the last email sent, from its link.
    fn last_code(&self) -> (String, String) {
        let mail = self.outbox.last().expect("an email was sent");
        let link = mail
            .body
            .lines()
            .find(|line| line.starts_with(ORIGIN_URL))
            .expect("the email has a link");
        let fragment = link.split_once('#').unwrap().1;
        let (challenge, code) = fragment.split_once('.').unwrap();
        assert!(
            mail.body.contains(&format!("Your code is {code}.")),
            "the link carries the same code as the text"
        );
        (challenge.to_owned(), code.to_owned())
    }

    /// Makes an account for an address, by email, and signs in to it.
    async fn sign_up(&self, address: &str) -> Browser {
        let mut browser = self.browser();
        let (status, sent) = browser
            .post("/api/auth/email", json!({ "address": address }))
            .await;
        assert_eq!(status, StatusCode::ACCEPTED, "{sent}");
        let (challenge, code) = self.last_code();
        let (status, verified) = browser
            .post(
                "/api/auth/email/verify",
                json!({ "challenge": challenge, "code": code }),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{verified}");
        assert_eq!(verified["outcome"], "new-account");
        let (status, signed_in) = browser
            .post(
                "/api/auth/signup",
                json!({ "signup": verified["signup"], "born": { "year": 1990, "month": 6 } }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{signed_in}");
        assert!(browser.cookie.is_some());
        browser
    }

    /// Signs in to an address's account by email, in a new browser.
    async fn sign_in(&self, address: &str) -> (Browser, Value) {
        let mut browser = self.browser();
        browser
            .post("/api/auth/email", json!({ "address": address }))
            .await;
        let (challenge, code) = self.last_code();
        let (status, verified) = browser
            .post(
                "/api/auth/email/verify",
                json!({ "challenge": challenge, "code": code }),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{verified}");
        assert_eq!(verified["outcome"], "signed-in");
        (browser, verified)
    }
}

const DISCORD_APP: &str = "1234567890";
const DISCORD_SECRET: &str = "discord-secret";

/// Discord, as far as signing in goes: its token endpoint and who a token belongs to. A code is a
/// Discord user's name; the token says who, and only a token it gave out works.
async fn discord_stand_in() -> url::Url {
    use axum::extract::Form;
    use axum::http::HeaderMap;
    use axum::routing::{get, post};

    async fn token(
        headers: HeaderMap,
        Form(form): Form<BTreeMap<String, String>>,
    ) -> axum::response::Response {
        use axum::response::IntoResponse;
        let basic = format!("{DISCORD_APP}:{DISCORD_SECRET}");
        let authorised = headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v == format!("Basic {}", base64(basic.as_bytes())));
        let pkce = form.get("code_verifier").is_some_and(|v| v.len() >= 43);
        let shown = form.get("grant_type").map(String::as_str) == Some("authorization_code")
            && form.get("redirect_uri").map(String::as_str)
                == Some(&format!("{ORIGIN_URL}/sign-in/discord"));
        match form.get("code") {
            Some(code) if authorised && pkce && shown && code != "refused" => axum::Json(json!({
                "access_token": format!("token-{code}"),
                "token_type": "Bearer",
                "expires_in": 604_800,
                "scope": "identify",
            }))
            .into_response(),
            _ => (
                StatusCode::BAD_REQUEST,
                axum::Json(json!({ "error": "invalid_grant" })),
            )
                .into_response(),
        }
    }

    async fn me(headers: HeaderMap) -> axum::response::Response {
        use axum::response::IntoResponse;
        let who = headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer token-"));
        let id = match who {
            Some("nelly") => "80351110224678912",
            Some("bo") => "80351110224678913",
            _ => return StatusCode::UNAUTHORIZED.into_response(),
        };
        let name = who.unwrap();
        axum::Json(json!({ "id": id, "username": name, "global_name": format!("{name}!") }))
            .into_response()
    }

    let app = axum::Router::new()
        .route("/api/oauth2/token", post(token))
        .route("/api/users/@me", get(me));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await });
    format!("http://{address}").parse().unwrap()
}

/// Standard base64, padded, as HTTP Basic authentication writes it.
fn base64(bytes: &[u8]) -> String {
    let url = base64url(bytes).replace('-', "+").replace('_', "/");
    let pad = (4 - url.len() % 4) % 4;
    format!("{url}{}", "=".repeat(pad))
}

/// A passkey on a device, in software. It can't find its passkeys by itself, so the test tells it
/// which to use, and adds the account it belongs to, as a real passkey would.
struct Device {
    key: SoftPasskey,
    made: Vec<(Vec<u8>, String)>,
}

impl Device {
    fn new() -> Self {
        Self {
            // Says the person unlocked it, as a phone's screen lock does.
            key: SoftPasskey::new(true),
            made: Vec::new(),
        }
    }

    /// Answers a ceremony that makes a passkey.
    fn make(&mut self, challenge: &Value) -> Value {
        let mut options: CreationChallengeResponse =
            serde_json::from_value(challenge["options"].clone()).unwrap();
        let selection = options.public_key.authenticator_selection.as_mut().unwrap();
        assert_eq!(
            selection.resident_key,
            Some(ResidentKeyRequirement::Required)
        );
        // This software passkey can't keep itself the way a phone does.
        selection.require_resident_key = false;
        let user = options.public_key.user.id.clone();
        let made = self
            .key
            .perform_register(ORIGIN_URL.parse().unwrap(), options.public_key, 60_000)
            .unwrap();
        let user = uuid::Uuid::from_slice(&user).unwrap().to_string();
        self.made.push((made.raw_id.clone(), user));
        serde_json::to_value(made).unwrap()
    }

    /// Answers a sign-in ceremony with the passkey made `which`th.
    fn sign(&mut self, challenge: &Value, which: usize) -> Value {
        let mut options: RequestChallengeResponse =
            serde_json::from_value(challenge["options"].clone()).unwrap();
        assert!(
            options.public_key.allow_credentials.is_empty(),
            "nothing to type"
        );
        let (id, user) = self.made[which].clone();
        options.public_key.allow_credentials = vec![AllowCredentials {
            type_: "public-key".to_owned(),
            id,
            transports: None,
        }];
        let mut answer = self
            .key
            .perform_auth(ORIGIN_URL.parse().unwrap(), options.public_key, 60_000)
            .unwrap();
        let user: uuid::Uuid = user.parse().unwrap();
        answer.response.user_handle = Some(user.as_bytes().to_vec());
        serde_json::to_value(answer).unwrap()
    }
}

/// A browser on the instance's page: it sends its cookie and the instance's origin.
#[derive(Clone)]
struct Browser {
    state: AppState,
    cookie: Option<String>,
    /// Any other cookie, such as the one a Discord sign-in sets.
    flow: Option<String>,
    /// The address its connection comes from, if the server is told.
    from: Option<std::net::SocketAddr>,
    /// What it sends in `X-Forwarded-For`, as a proxy in front of the server would add.
    forwarded: Option<String>,
}

impl Browser {
    async fn send(&mut self, mut request: Request<Body>) -> (StatusCode, Value) {
        if let Some(from) = self.from {
            request.extensions_mut().insert(ConnectInfo(from));
        }
        if let Some(forwarded) = &self.forwarded {
            request
                .headers_mut()
                .insert("x-forwarded-for", forwarded.parse().unwrap());
        }
        let response = hushfire_server::router(self.state.clone())
            .oneshot(request)
            .await
            .unwrap();
        let status = response.status();
        for set in response.headers().get_all(SET_COOKIE) {
            let set = set.to_str().unwrap();
            let pair = set.split(';').next().unwrap();
            let (name, value) = pair.split_once('=').unwrap();
            let kept = (!value.is_empty()).then(|| pair.to_owned());
            if name == "__Host-session" {
                self.cookie = kept;
            } else {
                self.flow = kept;
            }
        }
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        };
        (status, body)
    }

    fn request(&self, method: Method, path: &str) -> axum::http::request::Builder {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header(ORIGIN, ORIGIN_URL)
            .header("content-type", "application/json");
        let cookies: Vec<&str> = [&self.cookie, &self.flow]
            .into_iter()
            .flatten()
            .map(String::as_str)
            .collect();
        if !cookies.is_empty() {
            request = request.header(COOKIE, cookies.join("; "));
        }
        request
    }

    async fn post(&mut self, path: &str, body: Value) -> (StatusCode, Value) {
        let request = self
            .request(Method::POST, path)
            .body(Body::from(body.to_string()))
            .unwrap();
        self.send(request).await
    }

    async fn get(&mut self, path: &str) -> (StatusCode, Value) {
        let request = self.request(Method::GET, path).body(Body::empty()).unwrap();
        self.send(request).await
    }

    async fn delete(&mut self, path: &str) -> (StatusCode, Value) {
        let request = self
            .request(Method::DELETE, path)
            .body(Body::empty())
            .unwrap();
        self.send(request).await
    }
}

#[tokio::test]
async fn an_email_code_makes_an_account_and_then_signs_in_to_it() {
    let server = Server::start().await;
    let mut browser = server.sign_up("ada@example.org").await;

    let (status, me) = browser.get("/api/account").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["age_band"], "18+");
    assert_eq!(me["methods"][0]["kind"], "email");
    assert_eq!(me["methods"][0]["label"], "ada@example.org");
    // The month and year of birth are kept, but never sent to any screen.
    let text = me.to_string();
    assert!(!text.contains("born") && !text.contains("1990"), "{text}");

    let (status, _) = browser.post("/api/auth/sign-out", json!({})).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(
        browser.cookie.is_none(),
        "signing out takes the cookie away"
    );

    // The same address now signs in to the same account, however it's written.
    let (mut again, verified) = server.sign_in("  ada@EXAMPLE.org ").await;
    assert_eq!(verified["account"]["id"], me["id"]);
    assert_eq!(verified["deletion_cancelled"], false);
    assert_eq!(again.get("/api/account").await.0, StatusCode::OK);
}

#[tokio::test]
async fn a_session_ends_everywhere_at_once_when_signed_out() {
    let server = Server::start().await;
    let mut browser = server.sign_up("grace@example.org").await;
    let mut copy = browser.clone();
    browser.post("/api/auth/sign-out", json!({})).await;
    // A copy of the old cookie no longer works.
    let (status, body) = copy.get("/api/account").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["reason"], "signed-out");
}

#[tokio::test]
async fn asking_for_a_code_says_nothing_about_whether_an_address_has_an_account() {
    let server = Server::start().await;
    server.sign_up("known@example.org").await;
    let mut browser = server.browser();
    let (known_status, known) = browser
        .post("/api/auth/email", json!({ "address": "known@example.org" }))
        .await;
    let (unknown_status, unknown) = browser
        .post(
            "/api/auth/email",
            json!({ "address": "unknown@example.org" }),
        )
        .await;
    assert_eq!(known_status, unknown_status);
    let keys = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(keys(&known), keys(&unknown));
    assert_eq!(
        server.outbox.last().unwrap().to.to_string(),
        "unknown@example.org"
    );
}

#[tokio::test]
async fn a_wrong_code_counts_down_and_five_use_it_up() {
    let server = Server::start().await;
    let mut browser = server.browser();
    browser
        .post("/api/auth/email", json!({ "address": "tries@example.org" }))
        .await;
    let (challenge, code) = server.last_code();
    let wrong = if code.starts_with('A') {
        "BBBB-BBBB"
    } else {
        "AAAA-AAAA"
    };
    for left in (1..=4).rev() {
        let (status, body) = browser
            .post(
                "/api/auth/email/verify",
                json!({ "challenge": challenge, "code": wrong }),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body, json!({ "reason": "wrong-code", "tries_left": left }));
    }
    let (status, body) = browser
        .post(
            "/api/auth/email/verify",
            json!({ "challenge": challenge, "code": wrong }),
        )
        .await;
    assert_eq!(
        (status, &body["reason"]),
        (StatusCode::GONE, &json!("code-expired"))
    );
    // Even the right code doesn't work now.
    let (status, _) = browser
        .post(
            "/api/auth/email/verify",
            json!({ "challenge": challenge, "code": code }),
        )
        .await;
    assert_eq!(status, StatusCode::GONE);
}

#[tokio::test]
async fn a_code_works_once_and_typed_any_way() {
    let server = Server::start().await;
    server.sign_up("once@example.org").await;
    let mut browser = server.browser();
    browser
        .post("/api/auth/email", json!({ "address": "once@example.org" }))
        .await;
    let (challenge, code) = server.last_code();
    let typed = code.replace('-', " ").to_lowercase();
    let (status, _) = browser
        .post(
            "/api/auth/email/verify",
            json!({ "challenge": challenge, "code": typed }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = browser
        .post(
            "/api/auth/email/verify",
            json!({ "challenge": challenge, "code": code }),
        )
        .await;
    assert_eq!(status, StatusCode::GONE);
}

#[tokio::test]
async fn codes_run_out_after_fifteen_minutes() {
    let server = Server::start().await;
    let mut browser = server.browser();
    browser
        .post("/api/auth/email", json!({ "address": "late@example.org" }))
        .await;
    let (challenge, code) = server.last_code();
    sqlx::query("UPDATE email_challenges SET expires_at = now() - interval '1 second'")
        .execute(&server.owner)
        .await
        .unwrap();
    let (status, _) = browser
        .post(
            "/api/auth/email/verify",
            json!({ "challenge": challenge, "code": code }),
        )
        .await;
    assert_eq!(status, StatusCode::GONE);
}

#[tokio::test]
async fn one_address_can_be_sent_only_so_many_codes() {
    let server = Server::start().await;
    let mut browser = server.browser();
    for _ in 0..account::MAIL_LIMIT {
        let (status, _) = browser
            .post("/api/auth/email", json!({ "address": "flood@example.org" }))
            .await;
        assert_eq!(status, StatusCode::ACCEPTED);
    }
    let (status, body) = browser
        .post("/api/auth/email", json!({ "address": "flood@example.org" }))
        .await;
    assert_eq!(
        (status, &body["reason"]),
        (StatusCode::TOO_MANY_REQUESTS, &json!("too-many"))
    );
}

#[tokio::test]
async fn sign_up_asks_the_age_screen_and_keeps_out_who_the_rules_keep_out() {
    let server = Server::start().await;
    let mut browser = server.browser();
    let mut confirmed = async |address: &str| {
        browser
            .post("/api/auth/email", json!({ "address": address }))
            .await;
        let (challenge, code) = server.last_code();
        let (_, verified) = browser
            .post(
                "/api/auth/email/verify",
                json!({ "challenge": challenge, "code": code }),
            )
            .await;
        verified["signup"].clone()
    };

    let signup = confirmed("young@example.org").await;
    let ten_years_ago = Month::now().year - 10;
    let (status, body) = server
        .browser()
        .post(
            "/api/auth/signup",
            json!({ "signup": signup, "born": { "year": ten_years_ago, "month": 1 } }),
        )
        .await;
    // Said the same way as any other rule that keeps someone out.
    assert_eq!(
        (status, &body["reason"]),
        (StatusCode::FORBIDDEN, &json!("refused"))
    );
    // The sign-up was used up.
    let (status, _) = server
        .browser()
        .post(
            "/api/auth/signup",
            json!({ "signup": signup, "born": { "year": 1990, "month": 1 } }),
        )
        .await;
    assert_eq!(status, StatusCode::GONE);

    let signup = confirmed("nonsense@example.org").await;
    let (status, body) = server
        .browser()
        .post(
            "/api/auth/signup",
            json!({ "signup": signup, "born": { "year": 1990, "month": 13 } }),
        )
        .await;
    assert_eq!(
        (status, &body["reason"]),
        (StatusCode::BAD_REQUEST, &json!("bad-date"))
    );
}

#[tokio::test]
async fn requests_from_other_sites_are_refused() {
    let server = Server::start().await;
    let browser = server.sign_up("csrf@example.org").await;
    for origin in [
        None,
        Some("https://evil.example"),
        Some("http://localhost:5173"),
    ] {
        let mut request = Request::post("/api/account/deletion")
            .header(COOKIE, browser.cookie.clone().unwrap())
            .header("content-type", "application/json");
        if let Some(origin) = origin {
            request = request.header(ORIGIN, origin);
        }
        let (status, body) = browser
            .clone()
            .send(request.body(Body::from("{}")).unwrap())
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{origin:?}");
        assert_eq!(body["reason"], "wrong-origin");
    }
    // Reading needs no Origin, as a browser's GET may send none.
    let request = Request::get("/api/account")
        .header(COOKIE, browser.cookie.clone().unwrap())
        .body(Body::empty())
        .unwrap();
    assert_eq!(browser.clone().send(request).await.0, StatusCode::OK);
}

#[tokio::test]
async fn recovery_codes_sign_in_once_each_and_are_replaced_together() {
    let server = Server::start().await;
    let mut browser = server.sign_up("lost@example.org").await;
    let (status, made) = browser.post("/api/account/recovery-codes", json!({})).await;
    assert_eq!(status, StatusCode::OK);
    let codes: Vec<String> = serde_json::from_value(made["codes"].clone()).unwrap();
    assert_eq!(codes.len(), 10);
    assert_eq!(
        browser.get("/api/account").await.1["recovery_codes_left"],
        10
    );

    let mut other = server.browser();
    let (status, signed_in) = other
        .post(
            "/api/auth/recovery",
            json!({ "code": codes[0].to_lowercase() }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{signed_in}");
    assert_eq!(other.get("/api/account").await.1["recovery_codes_left"], 9);
    let (status, body) = server
        .browser()
        .post("/api/auth/recovery", json!({ "code": codes[0] }))
        .await;
    assert_eq!(
        (status, &body["reason"]),
        (StatusCode::BAD_REQUEST, &json!("wrong-recovery-code"))
    );

    // A new set replaces the old one.
    browser.post("/api/account/recovery-codes", json!({})).await;
    let (status, _) = server
        .browser()
        .post("/api/auth/recovery", json!({ "code": codes[1] }))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn sessions_are_listed_and_can_be_ended() {
    let server = Server::start().await;
    let mut phone = server.sign_up("many@example.org").await;
    let (mut laptop, _) = server.sign_in("many@example.org").await;
    let (mut tablet, _) = server.sign_in("many@example.org").await;

    let (status, list) = laptop.get("/api/account/sessions").await;
    assert_eq!(status, StatusCode::OK);
    let list = list.as_array().unwrap().clone();
    assert_eq!(list.len(), 3);
    assert_eq!(list.iter().filter(|s| s["current"] == true).count(), 1);

    // Ending one by its id.
    let tablet_id = tablet
        .get("/api/account/sessions")
        .await
        .1
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["current"] == true)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (status, _) = laptop
        .delete(&format!("/api/account/sessions/{tablet_id}"))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(tablet.get("/api/account").await.0, StatusCode::UNAUTHORIZED);

    // Ending every other.
    let (status, _) = laptop
        .post("/api/account/sessions/end-others", json!({}))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(phone.get("/api/account").await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(laptop.get("/api/account").await.0, StatusCode::OK);
}

#[tokio::test]
async fn sessions_run_out_after_thirty_days_unused() {
    let server = Server::start().await;
    let mut browser = server.sign_up("idle@example.org").await;
    sqlx::query("UPDATE sessions SET last_used_at = now() - interval '31 days'")
        .execute(&server.owner)
        .await
        .unwrap();
    assert_eq!(
        browser.get("/api/account").await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn deleting_waits_seven_days_and_signing_in_cancels_it() {
    let server = Server::start().await;
    let mut browser = server.sign_up("leaving@example.org").await;
    let id = browser.get("/api/account").await.1["id"].clone();

    let (status, started) = browser.post("/api/account/deletion", json!({})).await;
    assert_eq!(status, StatusCode::OK, "{started}");
    assert!(browser.cookie.is_none(), "signed out at once");
    let notice = server.outbox.last().unwrap();
    assert_eq!(notice.to.to_string(), "leaving@example.org");
    assert!(notice.body.contains("7 days"), "{}", notice.body);
    let due: i64 = sqlx::query_scalar(
        "SELECT extract(epoch FROM deletion_due - now())::bigint FROM accounts WHERE id::text = $1",
    )
    .bind(id.as_str().unwrap())
    .fetch_one(&server.owner)
    .await
    .unwrap();
    assert!((7 * 86_400 - 60..=7 * 86_400).contains(&due), "{due}");
    let asked: String =
        sqlx::query_scalar("SELECT target::text FROM audit_log WHERE action = 'deletion-asked'")
            .fetch_one(&server.owner)
            .await
            .unwrap();
    assert_eq!(asked, id.as_str().unwrap());

    // Signing back in cancels it.
    let (_, verified) = server.sign_in("leaving@example.org").await;
    assert_eq!(verified["deletion_cancelled"], true);
    let waiting: Option<i64> = sqlx::query_scalar(
        "SELECT extract(epoch FROM deletion_due)::bigint FROM accounts WHERE id::text = $1",
    )
    .bind(id.as_str().unwrap())
    .fetch_one(&server.owner)
    .await
    .unwrap();
    assert_eq!(waiting, None);
}

#[tokio::test]
async fn once_the_wait_is_over_the_account_and_everything_of_it_goes() {
    let server = Server::start().await;
    let mut browser = server.sign_up("gone@example.org").await;
    browser.post("/api/account/recovery-codes", json!({})).await;
    let mut keeper = server.sign_up("stays@example.org").await;
    browser.post("/api/account/deletion", json!({})).await;

    let tenant = &server.state.tenant.id;
    // Not yet.
    let swept = store::sweep(&server.state.db, tenant).await.unwrap();
    assert_eq!(swept.accounts, 0);
    sqlx::query("UPDATE accounts SET deletion_due = now() - interval '1 second' WHERE deletion_due IS NOT NULL")
        .execute(&server.owner)
        .await
        .unwrap();
    let swept = store::sweep(&server.state.db, tenant).await.unwrap();
    assert_eq!(swept.accounts, 1);

    let methods: Vec<String> = sqlx::query_scalar("SELECT subject FROM account_methods")
        .fetch_all(&server.owner)
        .await
        .unwrap();
    assert_eq!(
        methods,
        ["stays@example.org"],
        "only the other account's is left"
    );
    let codes: i64 = sqlx::query_scalar("SELECT count(*) FROM recovery_codes")
        .fetch_one(&server.owner)
        .await
        .unwrap();
    assert_eq!(codes, 0);
    assert_eq!(keeper.get("/api/account").await.0, StatusCode::OK);
    // The address is free for a new account.
    server.sign_up("gone@example.org").await;
}

#[tokio::test]
async fn a_ticket_signs_in_one_connection_once() {
    let server = Server::start().await;
    let mut browser = server.sign_up("ticket@example.org").await;
    let id = browser.get("/api/account").await.1["id"].clone();
    let (status, body) = browser.post("/api/auth/ticket", json!({})).await;
    assert_eq!(status, StatusCode::OK);
    let ticket = body["ticket"].as_str().unwrap();

    let tenant = &server.state.tenant.id;
    let redeemed = account::redeem_ticket(&server.state.valkey, tenant, ticket)
        .await
        .unwrap();
    assert_eq!(
        redeemed.map(|a| a.to_string()),
        id.as_str().map(str::to_owned)
    );
    let again = account::redeem_ticket(&server.state.valkey, tenant, ticket)
        .await
        .unwrap();
    assert_eq!(again, None, "a ticket works once");
    // Another tenant can't redeem one.
    let (_, body) = browser.post("/api/auth/ticket", json!({})).await;
    let other: TenantId = "other".parse().unwrap();
    let elsewhere = account::redeem_ticket(
        &server.state.valkey,
        &other,
        body["ticket"].as_str().unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(elsewhere, None);
    // Not signed in, no ticket.
    assert_eq!(
        server.browser().post("/api/auth/ticket", json!({})).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn adding_and_removing_a_way_in_tells_the_account() {
    let server = Server::start().await;
    let mut browser = server.sign_up("first@example.org").await;

    let (status, _) = browser
        .post(
            "/api/account/methods/email",
            json!({ "address": "second@example.org" }),
        )
        .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let (challenge, code) = server.last_code();
    // A code to add an address can't sign anyone in.
    let (status, _) = server
        .browser()
        .post(
            "/api/auth/email/verify",
            json!({ "challenge": challenge, "code": code }),
        )
        .await;
    assert_eq!(status, StatusCode::GONE);

    browser
        .post(
            "/api/account/methods/email",
            json!({ "address": "second@example.org" }),
        )
        .await;
    let (challenge, code) = server.last_code();
    let (status, me) = browser
        .post(
            "/api/account/methods/email/verify",
            json!({ "challenge": challenge, "code": code }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{me}");
    assert_eq!(me["methods"].as_array().unwrap().len(), 2);
    let notice = server.outbox.last().unwrap();
    assert_eq!(notice.to.to_string(), "first@example.org");
    assert!(notice.body.contains("second@example.org"));

    // Either address signs in to the account.
    let (_, verified) = server.sign_in("second@example.org").await;
    assert_eq!(verified["account"]["id"], me["id"]);

    let first = me["methods"][0]["id"].as_str().unwrap().to_owned();
    let second = me["methods"][1]["id"].as_str().unwrap().to_owned();
    let (status, me) = browser
        .delete(&format!("/api/account/methods/{first}"))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["methods"].as_array().unwrap().len(), 1);
    let told: Vec<String> = server
        .outbox
        .sent()
        .iter()
        .rev()
        .take(2)
        .map(|m| m.to.to_string())
        .collect();
    assert!(told.contains(&"first@example.org".to_owned()));
    assert!(told.contains(&"second@example.org".to_owned()));

    // The last way in stays.
    let (status, body) = browser
        .delete(&format!("/api/account/methods/{second}"))
        .await;
    assert_eq!(
        (status, &body["reason"]),
        (StatusCode::CONFLICT, &json!("last-method"))
    );
}

#[tokio::test]
async fn an_address_belongs_to_one_account() {
    let server = Server::start().await;
    server.sign_up("taken@example.org").await;
    let mut browser = server.sign_up("mine@example.org").await;
    browser
        .post(
            "/api/account/methods/email",
            json!({ "address": "taken@example.org" }),
        )
        .await;
    let (challenge, code) = server.last_code();
    let (status, body) = browser
        .post(
            "/api/account/methods/email/verify",
            json!({ "challenge": challenge, "code": code }),
        )
        .await;
    assert_eq!(
        (status, &body["reason"]),
        (StatusCode::CONFLICT, &json!("already-used"))
    );
}

#[tokio::test]
async fn a_session_signs_in_only_to_its_own_tenant() {
    let server = Server::start().await;
    let browser = server.sign_up("tenant@example.org").await;
    let mut config = server.state.tenant.settings.as_ref().clone();
    config.identity.name = "Other".to_owned();
    let other = AppState::new(
        server.state.db.clone(),
        server.state.valkey.clone(),
        "other".parse().unwrap(),
        config,
    )
    .with_accounts(Accounts::new(ORIGIN_URL.parse().unwrap(), None));
    let mut elsewhere = Browser {
        state: other,
        cookie: browser.cookie.clone(),
        flow: None,
        from: None,
        forwarded: None,
    };
    assert_eq!(
        elsewhere.get("/api/account").await.0,
        StatusCode::UNAUTHORIZED
    );
    // And the other tenant's transaction sees none of this one's accounts.
    let mut tx = db::begin(&server.state.db, &"other".parse().unwrap())
        .await
        .unwrap();
    let seen: i64 = sqlx::query_scalar("SELECT count(*) FROM accounts")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    assert_eq!(seen, 0);
}

#[tokio::test]
async fn the_dev_admin_signs_in_with_its_known_code_after_every_seed() {
    let server = Server::start().await;
    let config = &server.database.config;
    for _ in 0..2 {
        hushfire_server::seed_database(config).await.unwrap();
        let mut browser = server.browser();
        let (status, signed_in) = browser
            .post(
                "/api/auth/recovery",
                json!({ "code": DEV_ADMIN_RECOVERY_CODE }),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{signed_in}");
        assert_eq!(signed_in["account"]["methods"][0]["label"], DEV_ADMIN_EMAIL);
        assert_eq!(signed_in["account"]["age_band"], "18+");
        // Used once, it waits for the next seed.
        let (status, _) = server
            .browser()
            .post(
                "/api/auth/recovery",
                json!({ "code": DEV_ADMIN_RECOVERY_CODE }),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    // And by email, like anyone.
    server.sign_in(DEV_ADMIN_EMAIL).await;
}

#[tokio::test]
async fn an_instance_without_accounts_has_no_account_routes() {
    let server = Server::start().await;
    let mut settings = server.state.tenant.settings.as_ref().clone();
    settings.accounts.methods.clear();
    let state = AppState::new(
        server.state.db.clone(),
        server.state.valkey.clone(),
        server.state.tenant.id.clone(),
        settings,
    );
    let mut browser = Browser {
        state,
        cookie: None,
        flow: None,
        from: None,
        forwarded: None,
    };
    let (status, _) = browser
        .post("/api/auth/email", json!({ "address": "x@example.org" }))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_passkey_makes_an_account_with_recovery_codes_and_signs_in_to_it() {
    let server = Server::start().await;
    let mut device = Device::new();
    let mut browser = server.browser();
    let born = json!({ "born": { "year": 1990, "month": 6 } });
    let (status, challenge) = browser.post("/api/auth/passkey/signup", born).await;
    assert_eq!(status, StatusCode::OK, "{challenge}");
    let made = device.make(&challenge);
    let new = json!({ "ceremony": challenge["ceremony"], "credential": made, "name": "My phone" });
    let (status, signed_in) = browser
        .post("/api/auth/passkey/signup/verify", new.clone())
        .await;
    assert_eq!(status, StatusCode::CREATED, "{signed_in}");
    assert_eq!(signed_in["recovery_codes"].as_array().unwrap().len(), 10);
    assert_eq!(signed_in["account"]["methods"][0]["kind"], "passkey");
    assert_eq!(signed_in["account"]["methods"][0]["label"], "My phone");
    assert_eq!(signed_in["account"]["recovery_codes_left"], 10);
    assert!(server.outbox.last().is_none(), "nobody to tell");
    let account = signed_in["account"]["id"].clone();

    // The ceremony works once.
    let (status, again) = server
        .browser()
        .post("/api/auth/passkey/signup/verify", new)
        .await;
    assert_eq!(status, StatusCode::GONE, "{again}");
    assert_eq!(again["reason"], "passkey-expired");

    // A new browser signs in with nothing typed.
    let mut other = server.browser();
    let (status, challenge) = other.post("/api/auth/passkey", json!({})).await;
    assert_eq!(status, StatusCode::OK, "{challenge}");
    let answer = device.sign(&challenge, 0);
    let (status, signed_in) = other
        .post(
            "/api/auth/passkey/verify",
            json!({ "ceremony": challenge["ceremony"], "credential": answer.clone() }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{signed_in}");
    assert_eq!(signed_in["account"]["id"], account);
    assert!(signed_in["recovery_codes"].is_null());
    let (_, me) = other.get("/api/account").await;
    assert!(me["methods"][0]["last_used"].is_number());

    // The same answer can't be sent again.
    let (status, replayed) = server
        .browser()
        .post(
            "/api/auth/passkey/verify",
            json!({ "ceremony": challenge["ceremony"], "credential": answer }),
        )
        .await;
    assert_eq!(status, StatusCode::GONE, "{replayed}");
}

#[tokio::test]
async fn a_passkey_must_answer_its_own_ceremony_and_belong_to_its_account() {
    let server = Server::start().await;
    let mut device = Device::new();
    let mut browser = server.browser();
    let (_, challenge) = browser
        .post(
            "/api/auth/passkey/signup",
            json!({ "born": { "year": 1990, "month": 6 } }),
        )
        .await;
    let made = device.make(&challenge);
    let (status, _) = browser
        .post(
            "/api/auth/passkey/signup/verify",
            json!({ "ceremony": challenge["ceremony"], "credential": made, "name": "Phone" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);

    // An answer to another ceremony is refused.
    let mut other = server.browser();
    let (_, first) = other.post("/api/auth/passkey", json!({})).await;
    let (_, second) = other.post("/api/auth/passkey", json!({})).await;
    let answer = device.sign(&first, 0);
    let (status, refused) = other
        .post(
            "/api/auth/passkey/verify",
            json!({ "ceremony": second["ceremony"], "credential": answer }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");
    assert_eq!(refused["reason"], "passkey-failed");
    assert!(other.cookie.is_none());

    // A passkey that claims another account isn't found.
    let (_, challenge) = other.post("/api/auth/passkey", json!({})).await;
    let mut answer = device.sign(&challenge, 0);
    let stranger = uuid::Uuid::new_v4();
    let handle = base64url(stranger.as_bytes());
    answer["response"]["userHandle"] = json!(handle);
    let (status, refused) = other
        .post(
            "/api/auth/passkey/verify",
            json!({ "ceremony": challenge["ceremony"], "credential": answer }),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{refused}");
    assert_eq!(refused["reason"], "passkey-unknown");
}

#[tokio::test]
async fn a_passkey_account_needs_an_age_the_instance_admits() {
    let server = Server::start().await;
    let this_year = Month::now().year;
    let (status, refused) = server
        .browser()
        .post(
            "/api/auth/passkey/signup",
            json!({ "born": { "year": this_year - 10, "month": 1 } }),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{refused}");
    assert_eq!(refused["reason"], "refused");
}

#[tokio::test]
async fn a_passkey_added_to_an_account_signs_in_and_its_addresses_are_told() {
    let server = Server::start().await;
    let mut browser = server.sign_up("ada@example.org").await;
    let mut device = Device::new();

    // Signed out, a passkey can't be added.
    let (status, _) = server
        .browser()
        .post("/api/account/methods/passkey", json!({}))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, challenge) = browser
        .post("/api/account/methods/passkey", json!({}))
        .await;
    assert_eq!(status, StatusCode::OK, "{challenge}");
    let made = device.make(&challenge);
    let new = json!({ "ceremony": challenge["ceremony"], "credential": made, "name": " " });
    let (status, refused) = browser
        .post("/api/account/methods/passkey/verify", new)
        .await;
    assert_eq!(refused["reason"], "bad-name", "{status}");

    let (_, challenge) = browser
        .post("/api/account/methods/passkey", json!({}))
        .await;
    let made = device.make(&challenge);
    let new = json!({ "ceremony": challenge["ceremony"], "credential": made, "name": "Laptop" });
    // Another account can't finish it.
    let mut eve = server.sign_up("eve@example.org").await;
    let (status, refused) = eve
        .post("/api/account/methods/passkey/verify", new.clone())
        .await;
    assert_eq!(status, StatusCode::GONE, "{refused}");

    let (_, challenge) = browser
        .post("/api/account/methods/passkey", json!({}))
        .await;
    let made = device.make(&challenge);
    let new = json!({ "ceremony": challenge["ceremony"], "credential": made, "name": "Laptop" });
    let (status, me) = browser
        .post("/api/account/methods/passkey/verify", new)
        .await;
    assert_eq!(status, StatusCode::OK, "{me}");
    assert_eq!(me["methods"][1]["kind"], "passkey");
    assert_eq!(me["methods"][1]["label"], "Laptop");
    let notice = server.outbox.last().unwrap();
    assert_eq!(notice.to.to_string(), "ada@example.org");
    assert!(
        notice.body.contains("\u{201c}Laptop\u{201d}"),
        "{}",
        notice.body
    );

    // Adding again asks the device not to make a second passkey for the same account.
    let (_, challenge) = browser
        .post("/api/account/methods/passkey", json!({}))
        .await;
    let excluded = challenge["options"]["publicKey"]["excludeCredentials"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(excluded, 1);

    // It signs in to the account, which has no new recovery codes since it has email.
    let mut other = server.browser();
    let (_, challenge) = other.post("/api/auth/passkey", json!({})).await;
    let answer = device.sign(&challenge, 2);
    let (status, signed_in) = other
        .post(
            "/api/auth/passkey/verify",
            json!({ "ceremony": challenge["ceremony"], "credential": answer }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{signed_in}");
    assert_eq!(signed_in["account"]["id"], me["id"]);

    // Removing it tells the address, by name, and it no longer signs in.
    let method = me["methods"][1]["id"].as_str().unwrap();
    let (status, _) = browser
        .delete(&format!("/api/account/methods/{method}"))
        .await;
    assert_eq!(status, StatusCode::OK);
    let notice = server.outbox.last().unwrap();
    assert!(
        notice.body.contains("passkey \u{201c}Laptop\u{201d}"),
        "{}",
        notice.body
    );
    let (_, challenge) = other.post("/api/auth/passkey", json!({})).await;
    let answer = device.sign(&challenge, 2);
    let (status, _) = other
        .post(
            "/api/auth/passkey/verify",
            json!({ "ceremony": challenge["ceremony"], "credential": answer }),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0_u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..=chunk.len() {
            out.push(char::from(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize]));
        }
    }
    out
}

impl Browser {
    /// Begins a Discord sign-in, checks where it sends the browser, and comes back as Discord
    /// would for `who`.
    async fn discord(&mut self, start: &str, who: &str) -> (StatusCode, Value) {
        let (status, started) = self.post(start, json!({})).await;
        assert_eq!(status, StatusCode::OK, "{started}");
        assert!(self.flow.as_deref().unwrap().starts_with("__Host-discord="));
        let url: url::Url = started["url"].as_str().unwrap().parse().unwrap();
        assert_eq!(url.path(), "/oauth2/authorize");
        let query: BTreeMap<String, String> = url.query_pairs().into_owned().collect();
        assert_eq!(query["client_id"], DISCORD_APP);
        assert_eq!(query["response_type"], "code");
        assert_eq!(query["scope"], "identify", "nothing more than who they are");
        assert_eq!(query["code_challenge_method"], "S256");
        assert_eq!(
            query["redirect_uri"],
            format!("{ORIGIN_URL}/sign-in/discord")
        );
        self.post(
            "/api/auth/discord/verify",
            json!({ "code": who, "state": query["state"] }),
        )
        .await
    }
}

#[tokio::test]
async fn discord_makes_an_account_with_recovery_codes_and_then_signs_in_to_it() {
    let server = Server::start().await;
    let mut browser = server.browser();
    let (status, verified) = browser.discord("/api/auth/discord", "nelly").await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    assert_eq!(verified["outcome"], "new-account");
    assert!(browser.flow.is_none(), "the sign-in's cookie is gone");
    let (status, signed_in) = browser
        .post(
            "/api/auth/signup",
            json!({ "signup": verified["signup"], "born": { "year": 1990, "month": 6 } }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{signed_in}");
    assert_eq!(signed_in["recovery_codes"].as_array().unwrap().len(), 10);
    let method = &signed_in["account"]["methods"][0];
    assert_eq!(method["kind"], "discord");
    assert_eq!(method["label"], "nelly!");

    let mut other = server.browser();
    let (status, verified) = other.discord("/api/auth/discord", "nelly").await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    assert_eq!(verified["outcome"], "signed-in");
    assert_eq!(verified["account"]["id"], signed_in["account"]["id"]);
    assert!(other.cookie.is_some());
}

#[tokio::test]
async fn a_discord_sign_in_finishes_once_in_the_browser_that_began_it() {
    let server = Server::start().await;
    let mut browser = server.browser();
    let (_, started) = browser.post("/api/auth/discord", json!({})).await;
    let url: url::Url = started["url"].as_str().unwrap().parse().unwrap();
    let state = url
        .query_pairs()
        .find(|(k, _)| k == "state")
        .unwrap()
        .1
        .into_owned();
    let back = json!({ "code": "nelly", "state": state });

    // Someone else's browser, sent the address Discord came back to, can't finish it.
    let mut victim = server.browser();
    let (status, refused) = victim.post("/api/auth/discord/verify", back.clone()).await;
    assert_eq!(status, StatusCode::GONE, "{refused}");
    assert_eq!(refused["reason"], "discord-expired");
    // And trying used it up.
    let (status, _) = browser.post("/api/auth/discord/verify", back).await;
    assert_eq!(status, StatusCode::GONE);

    // A code Discord refuses.
    let (status, refused) = server
        .browser()
        .discord("/api/auth/discord", "refused")
        .await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{refused}");
    assert_eq!(refused["reason"], "discord-failed");
}

#[tokio::test]
async fn discord_added_to_an_account_signs_in_to_it_and_its_addresses_are_told() {
    let server = Server::start().await;
    let mut browser = server.sign_up("ada@example.org").await;
    let (status, refused) = server
        .browser()
        .post("/api/account/methods/discord", json!({}))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{refused}");

    let (status, added) = browser.discord("/api/account/methods/discord", "bo").await;
    assert_eq!(status, StatusCode::OK, "{added}");
    assert_eq!(added["outcome"], "added");
    assert_eq!(added["methods"][1]["kind"], "discord");
    assert_eq!(added["methods"][1]["label"], "bo!");
    let notice = server.outbox.last().unwrap();
    assert!(
        notice.body.contains("The Discord account bo!"),
        "{}",
        notice.body
    );

    // It signs in to that account, which has email, so no recovery codes.
    let (status, verified) = server.browser().discord("/api/auth/discord", "bo").await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    assert_eq!(verified["outcome"], "signed-in");
    assert_eq!(verified["account"]["id"], added["id"]);

    // The same Discord account can't be added to another account.
    let mut eve = server.sign_up("eve@example.org").await;
    let (status, refused) = eve.discord("/api/account/methods/discord", "bo").await;
    assert_eq!(status, StatusCode::CONFLICT, "{refused}");
    assert_eq!(refused["reason"], "already-used");
}

/// Sends a code to `address` from `browser`, and gives `wrong` wrong codes for it.
async fn wrong_codes(browser: &mut Browser, address: &str, wrong: u64) -> Vec<StatusCode> {
    let (status, sent) = browser
        .post("/api/auth/email", json!({ "address": address }))
        .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{sent}");
    let mut answers = Vec::new();
    for _ in 0..wrong {
        let (status, _) = browser
            .post(
                "/api/auth/email/verify",
                json!({ "challenge": sent["challenge"], "code": "AAAAAAAA" }),
            )
            .await;
        answers.push(status);
    }
    answers
}

#[tokio::test]
async fn one_connection_can_be_sent_only_so_many_codes_to_any_addresses() {
    let server = Server::start().await;
    let mut flood = server.browser_at("198.51.100.21");
    for n in 0..limit::MAIL_LIMIT {
        let (status, _) = flood
            .post(
                "/api/auth/email",
                json!({ "address": format!("spray{n}@example.org") }),
            )
            .await;
        assert_eq!(status, StatusCode::ACCEPTED);
    }
    let (status, body) = flood
        .post(
            "/api/auth/email",
            json!({ "address": "one-more@example.org" }),
        )
        .await;
    assert_eq!(
        (status, &body["reason"]),
        (StatusCode::TOO_MANY_REQUESTS, &json!("too-many"))
    );
    // The address it was refused for wasn't counted against: someone else can still get a code.
    let mut neighbour = server.browser_at("198.51.100.22");
    let (status, _) = neighbour
        .post(
            "/api/auth/email",
            json!({ "address": "one-more@example.org" }),
        )
        .await;
    assert_eq!(status, StatusCode::ACCEPTED);
}

#[tokio::test]
async fn one_connection_can_give_only_so_many_wrong_codes() {
    let server = Server::start().await;
    server.sign_up("target@example.org").await;
    let mut guesser = server.browser_at("198.51.100.31");
    // A code allows five tries, so the guesser asks for more codes, and tries recovery codes too.
    let mut answers = wrong_codes(&mut guesser, "target@example.org", 4).await;
    answers.extend(wrong_codes(&mut guesser, "target@example.org", 4).await);
    for _ in 0..(limit::TRY_LIMIT - 8) {
        let (status, _) = guesser
            .post(
                "/api/auth/recovery",
                json!({ "code": "ABCD-EFGH-JKLM-NPQR" }),
            )
            .await;
        answers.push(status);
    }
    assert!(
        answers
            .iter()
            .all(|status| *status == StatusCode::BAD_REQUEST),
        "{answers:?}"
    );

    // Now even the right code is refused from that connection, without using one of its tries.
    guesser
        .post(
            "/api/auth/email",
            json!({ "address": "target@example.org" }),
        )
        .await;
    let (challenge, code) = server.last_code();
    let right = json!({ "challenge": challenge, "code": code });
    let (status, body) = guesser.post("/api/auth/email/verify", right.clone()).await;
    assert_eq!(
        (status, &body["reason"]),
        (StatusCode::TOO_MANY_REQUESTS, &json!("too-many"))
    );
    let (status, _) = guesser
        .post(
            "/api/auth/recovery",
            json!({ "code": "ABCD-EFGH-JKLM-NPQR" }),
        )
        .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    let (status, body) = guesser
        .post(
            "/api/auth/passkey/verify",
            json!({ "ceremony": "x", "credential": {} }),
        )
        .await;
    assert_eq!(
        (status, &body["reason"]),
        (StatusCode::TOO_MANY_REQUESTS, &json!("too-many"))
    );

    // The person it belongs to, elsewhere, still signs in with it.
    let mut owner = server.browser_at("198.51.100.32");
    let (status, verified) = owner.post("/api/auth/email/verify", right).await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    assert_eq!(verified["outcome"], "signed-in");
}

#[tokio::test]
async fn signing_in_that_works_isnt_limited_so_a_whole_club_can_share_one_connection() {
    let server = Server::start().await;
    let mut venue = server.browser_at("198.51.100.41");
    for n in 0..limit::MAIL_LIMIT {
        let address = format!("club{n}@example.org");
        server.sign_up(&address).await;
        venue
            .post("/api/auth/email", json!({ "address": address }))
            .await;
        let (challenge, code) = server.last_code();
        let (status, body) = venue
            .post(
                "/api/auth/email/verify",
                json!({ "challenge": challenge, "code": code }),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    // None of those counted as a wrong try.
    for _ in 0..limit::TRY_LIMIT {
        let (status, _) = venue
            .post(
                "/api/auth/recovery",
                json!({ "code": "ABCD-EFGH-JKLM-NPQR" }),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
}

/// Confirms an address by email, and asks for an account for it.
async fn make_by_email(
    server: &Server,
    browser: &mut Browser,
    address: &str,
) -> (StatusCode, Value) {
    browser
        .post("/api/auth/email", json!({ "address": address }))
        .await;
    let (challenge, code) = server.last_code();
    let right = json!({ "challenge": challenge, "code": code });
    let (_, verified) = browser.post("/api/auth/email/verify", right).await;
    let born = json!({ "year": 1990, "month": 6 });
    let new = json!({ "signup": verified["signup"], "born": born });
    browser.post("/api/auth/signup", new).await
}

#[tokio::test]
async fn one_connection_can_make_only_so_many_accounts_however_they_sign_in() {
    let mut server = Server::start().await;
    server.state = server.state.clone().with_limits(Limits {
        accounts_a_day: 2,
        ..common::NO_LIMITS
    });
    // Test runs can share a Valkey, which counts these for a day, so each has its own address.
    let [here, there] = [(); 2].map(|()| {
        let address = std::net::Ipv6Addr::from(uuid::Uuid::new_v4().as_u128());
        format!("[{address}]")
    });
    let too_many = (StatusCode::TOO_MANY_REQUESTS, json!("too-many-accounts"));
    let mut device = Device::new();
    let born = json!({ "born": { "year": 1990, "month": 6 } });

    // Two passkeys are started before either account is made.
    let mut browser = server.browser_at(&here);
    let mut started = Vec::new();
    for _ in 0..2 {
        let (status, challenge) = browser.post("/api/auth/passkey/signup", born.clone()).await;
        assert_eq!(status, StatusCode::OK, "{challenge}");
        started.push(challenge);
    }
    let mut new = started.iter().map(|challenge| {
        let made = device.make(challenge);
        json!({ "ceremony": challenge["ceremony"], "credential": made, "name": "Phone" })
    });
    let verify = "/api/auth/passkey/signup/verify";
    let (status, _) = browser.post(verify, new.next().unwrap()).await;
    assert_eq!(status, StatusCode::CREATED);
    let mut second = server.browser_at(&here);
    let (status, _) = make_by_email(&server, &mut second, "second@example.org").await;
    assert_eq!(status, StatusCode::CREATED);

    // That's both, whichever way the third is made, and nobody is asked for a passkey first.
    let (status, body) = browser.post(verify, new.next().unwrap()).await;
    assert_eq!((status, body["reason"].clone()), too_many);
    let (status, body) = browser.post("/api/auth/passkey/signup", born.clone()).await;
    assert_eq!((status, body["reason"].clone()), too_many);
    let mut third = server.browser_at(&here);
    let (status, body) = make_by_email(&server, &mut third, "third@example.org").await;
    assert_eq!((status, body["reason"].clone()), too_many);
    assert!(third.cookie.is_none());
    let accounts: i64 = sqlx::query_scalar("SELECT count(*) FROM accounts")
        .fetch_one(&server.owner)
        .await
        .unwrap();
    assert_eq!(accounts, 2);

    // Signing in to an account there already is isn't limited, and neither is anywhere else.
    let mut again = server.browser_at(&here);
    again
        .post(
            "/api/auth/email",
            json!({ "address": "second@example.org" }),
        )
        .await;
    let (challenge, code) = server.last_code();
    let right = json!({ "challenge": challenge, "code": code });
    let (_, verified) = again.post("/api/auth/email/verify", right).await;
    assert_eq!(verified["outcome"], "signed-in");
    let mut elsewhere = server.browser_at(&there);
    let (status, _) = make_by_email(&server, &mut elsewhere, "third@example.org").await;
    assert_eq!(status, StatusCode::CREATED);
}

#[tokio::test]
async fn behind_a_proxy_people_are_told_apart_by_the_address_it_adds() {
    let mut server = Server::start().await;
    server.state = server
        .state
        .clone()
        .with_client_address(ClientAddressSource::XForwardedFor);
    // Both reach the server through the same proxy.
    let mut guesser = server.browser_at("10.0.0.2");
    guesser.forwarded = Some("198.51.100.51".to_owned());
    let mut other = server.browser_at("10.0.0.2");
    other.forwarded = Some("192.0.2.200, 198.51.100.52".to_owned());
    for _ in 0..limit::TRY_LIMIT {
        guesser
            .post(
                "/api/auth/recovery",
                json!({ "code": "ABCD-EFGH-JKLM-NPQR" }),
            )
            .await;
    }
    let (status, _) = guesser
        .post(
            "/api/auth/recovery",
            json!({ "code": "ABCD-EFGH-JKLM-NPQR" }),
        )
        .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    let (status, _) = other
        .post(
            "/api/auth/recovery",
            json!({ "code": "ABCD-EFGH-JKLM-NPQR" }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // A browser can't escape by writing its own header: the proxy's entry comes last.
    guesser.forwarded = Some("203.0.113.1, 198.51.100.51".to_owned());
    let (status, _) = guesser
        .post(
            "/api/auth/recovery",
            json!({ "code": "ABCD-EFGH-JKLM-NPQR" }),
        )
        .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
}

/// The place shown beside each of a browser's account's sessions, by whether it's current.
async fn places(browser: &mut Browser) -> (Value, Vec<Value>) {
    let (status, list) = browser.get("/api/account/sessions").await;
    assert_eq!(status, StatusCode::OK, "{list}");
    let list = list.as_array().unwrap().clone();
    let current = list.iter().find(|s| s["current"] == true).unwrap()["place"].clone();
    let others = list
        .iter()
        .filter(|s| s["current"] != true)
        .map(|s| s["place"].clone())
        .collect();
    (current, others)
}

#[tokio::test]
async fn an_account_is_refused_by_the_age_its_country_needs() {
    let server = Server::start().await;
    sqlx::query(
        "INSERT INTO country_settings (tenant, version, countries)
         SELECT tenant, 1, '{\"GB\": {\"minimum_age\": 16}}' FROM safety_settings LIMIT 1",
    )
    .execute(&server.owner)
    .await
    .unwrap();
    let year = Month::now().year - 15;
    for (from, expected) in [
        ("81.2.69.160", StatusCode::FORBIDDEN),
        ("89.160.20.112", StatusCode::CREATED),
        // Where nobody can tell, the instance's own age holds.
        ("203.0.113.5", StatusCode::CREATED),
    ] {
        let mut browser = server.browser_at(from);
        let address = format!("teen-{from}@example.org");
        browser
            .post("/api/auth/email", json!({ "address": address }))
            .await;
        let (challenge, code) = server.last_code();
        let body = json!({ "challenge": challenge, "code": code });
        let (_, verified) = browser.post("/api/auth/email/verify", body).await;
        let body = json!({ "signup": verified["signup"], "born": { "year": year, "month": 1 } });
        let (status, answer) = browser.post("/api/auth/signup", body).await;
        assert_eq!(status, expected, "{from}: {answer}");
    }
}

#[tokio::test]
async fn sessions_show_the_rough_place_they_were_last_used_from() {
    let server = Server::start().await;
    let address = "travels@example.org";
    let mut home = server.browser_at("81.2.69.160");
    home.post("/api/auth/email", json!({ "address": address }))
        .await;
    let (challenge, code) = server.last_code();
    let (_, verified) = home
        .post(
            "/api/auth/email/verify",
            json!({ "challenge": challenge, "code": code }),
        )
        .await;
    let (status, _) = home
        .post(
            "/api/auth/signup",
            json!({ "signup": verified["signup"], "born": { "year": 1990, "month": 6 } }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(places(&mut home).await.0, json!("Leeds, United Kingdom"));

    // Signed in again from somewhere the database knows only the country of.
    let mut away = server.browser_at("89.160.20.112");
    away.post("/api/auth/email", json!({ "address": address }))
        .await;
    let (challenge, code) = server.last_code();
    away.post(
        "/api/auth/email/verify",
        json!({ "challenge": challenge, "code": code }),
    )
    .await;
    let (current, others) = places(&mut away).await;
    assert_eq!(current, json!("Sweden"));
    assert_eq!(others, vec![json!("Leeds, United Kingdom")]);

    // The home session, used from Sweden, shows where it was last used.
    home.from = away.from;
    assert_eq!(places(&mut home).await.0, json!("Sweden"));
    // And from somewhere unknown, it keeps the last place known.
    home.from = Some("203.0.113.5:50000".parse().unwrap());
    assert_eq!(places(&mut home).await.0, json!("Sweden"));

    // The account keeps the country it was made in, wherever it's used from.
    let (_, view) = home.get("/api/account").await;
    assert_eq!(view["country"], json!({ "code": "GB" }));

    // Nothing in the database holds an address.
    let stored: Vec<(Option<String>,)> = sqlx::query_as("SELECT place FROM sessions")
        .fetch_all(&server.owner)
        .await
        .unwrap();
    assert_eq!(stored.len(), 2);
    let rows: Vec<(String,)> = sqlx::query_as("SELECT row_to_json(s)::text FROM sessions s")
        .fetch_all(&server.owner)
        .await
        .unwrap();
    for (row,) in rows {
        for address in ["81.2.69.160", "89.160.20.112", "203.0.113.5"] {
            assert!(!row.contains(address), "{row}");
        }
    }
}
