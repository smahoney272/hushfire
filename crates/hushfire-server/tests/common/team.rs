//! A server with a team, and people on their phones in its rooms, for testing moderation over the
//! server's own routes.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

use std::net::SocketAddr;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use hushfire_engine::screen::SCREEN_FORMAT;
use hushfire_server::account::Accounts;
use hushfire_server::account::secret::Token;
use hushfire_server::account::store::{self, MethodKind};
use hushfire_server::config::{InstanceConfig, OnlineRooms};
use hushfire_server::mail::{Mailer, Outbox};
use hushfire_server::moderation::Role;
use hushfire_server::room::protocol::Admission;
use hushfire_server::room::{Rooms, Timing};
use hushfire_server::safety::{Age, Born, Month};
use hushfire_server::{AppState, db};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;
use tower::ServiceExt;
use uuid::Uuid;

use crate::common::{Database, database};

pub(crate) const ORIGIN: &str = "http://localhost:8080";
pub(crate) const PATIENCE: Duration = Duration::from_secs(30);
pub(crate) const PLAYERS: [&str; 5] = ["Ana", "Cai", "Dee", "Eli", "Fay"];

pub(crate) fn born() -> Born {
    let today = Month::now();
    Born {
        year: today.year - 31,
        month: today.month,
    }
}

/// An account signed in on a browser.
#[derive(Clone, Debug)]
pub(crate) struct SignedIn {
    pub(crate) account: Uuid,
    pub(crate) cookie: String,
}

pub(crate) struct Server {
    pub(crate) state: AppState,
    pub(crate) address: SocketAddr,
    pub(crate) owner: sqlx::PgPool,
    pub(crate) outbox: Outbox,
    pub(crate) config: InstanceConfig,
    pub(crate) _database: Database,
}

impl Server {
    pub(crate) async fn start() -> Self {
        Self::start_with(|_| {}).await
    }

    /// One whose configuration `change` has changed.
    pub(crate) async fn start_with(change: impl FnOnce(&mut InstanceConfig)) -> Self {
        Self::start_on(database().await, change).await
    }

    /// One with this database, whose configuration `change` has changed.
    pub(crate) async fn start_on(
        database: Database,
        change: impl FnOnce(&mut InstanceConfig),
    ) -> Self {
        Box::pin(Self::start_as(database, change, |_| {})).await
    }

    /// One whose rooms wait for as long as `timed` says.
    pub(crate) async fn start_timed(timed: impl FnOnce(&mut Timing)) -> Self {
        Box::pin(Self::start_as(database().await, |_| {}, timed)).await
    }

    async fn start_as(
        database: Database,
        change: impl FnOnce(&mut InstanceConfig),
        timed: impl FnOnce(&mut Timing),
    ) -> Self {
        let mut config = database.config.clone();
        config.public.rooms.online = OnlineRooms::InviteOnly;
        change(&mut config);
        let (mailer, outbox) = Mailer::outbox("Hushfire <noreply@localhost>".parse().unwrap());
        let accounts = Accounts::new(ORIGIN.parse().unwrap(), Some(mailer))
            .with_passkeys("Hushfire")
            .unwrap();
        // Every test that starts a server would hold all this otherwise.
        let state = Box::pin(hushfire_server::prepare(&config)).await.unwrap();
        let mut state = state.with_accounts(accounts);
        let mut timing = Timing::default();
        timed(&mut timing);
        if timing != Timing::default() {
            let (tenant, rules) = (config.tenant.clone(), state.rules.clone());
            state.rooms = Rooms::new(state.db.clone(), tenant, timing, rules);
        }
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let serving = hushfire_server::serve(listener, state.clone(), std::future::pending());
        tokio::spawn(serving);
        Self {
            state,
            address,
            owner: database.owner().await,
            outbox,
            config,
            _database: database,
        }
    }

    pub(crate) async fn request(
        &self,
        method: Method,
        path: &str,
        who: Option<&SignedIn>,
        origin: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json")
            .header("origin", origin);
        if let Some(who) = who {
            request = request.header("cookie", &who.cookie);
        }
        let request = request.body(Body::from(body.to_string())).unwrap();
        let response = hushfire_server::router(self.state.clone())
            .oneshot(request)
            .await
            .unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, body)
    }

    pub(crate) async fn get(&self, path: &str, who: &SignedIn) -> (StatusCode, Value) {
        self.request(Method::GET, path, Some(who), ORIGIN, Value::Null)
            .await
    }

    pub(crate) async fn post(
        &self,
        path: &str,
        who: &SignedIn,
        body: Value,
    ) -> (StatusCode, Value) {
        self.request(Method::POST, path, Some(who), ORIGIN, body)
            .await
    }

    /// Something that has to work.
    pub(crate) async fn done(&self, path: &str, who: &SignedIn, body: Value) -> Value {
        let (status, body) = self.post(path, who, body).await;
        assert!(status.is_success(), "{path}: {status} {body}");
        body
    }

    /// Why something was refused.
    pub(crate) async fn refused(&self, path: &str, who: &SignedIn, body: Value) -> String {
        let (status, body) = self.post(path, who, body).await;
        assert!(!status.is_success(), "{path}: {body}");
        body["reason"].as_str().unwrap_or("").to_owned()
    }

    /// As someone with no account, or not signed in.
    pub(crate) async fn stranger(
        &self,
        method: Method,
        path: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        self.request(method, path, None, ORIGIN, body).await
    }

    /// An account with an email address, signed in.
    pub(crate) async fn sign_up(&self, name: &str) -> SignedIn {
        self.sign_up_born(name, born()).await
    }

    /// An account for someone born then, as [`Server::sign_up`] makes it.
    pub(crate) async fn sign_up_born(&self, name: &str, born: Born) -> SignedIn {
        let tenant = &self.state.tenant.id;
        let account = Uuid::new_v4();
        let age = Age::declared(born, Month::now()).unwrap();
        let token = Token::random().unwrap();
        let mut tx = db::begin(&self.state.db, tenant).await.unwrap();
        store::create_account(&mut tx, tenant, account, born, age)
            .await
            .unwrap();
        let address = format!("{name}@example.org");
        store::add_method(&mut tx, tenant, account, MethodKind::Email, &address)
            .await
            .unwrap()
            .unwrap();
        store::start_session(&mut tx, tenant, account, &token.hash(), "phone", None)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        SignedIn {
            account,
            cookie: format!("__Host-session={}", token.expose()),
        }
    }

    /// Someone in the team.
    pub(crate) async fn hire(&self, name: &str, role: Role) -> SignedIn {
        let who = self.sign_up(name).await;
        let address = format!("{name}@example.org");
        hushfire_server::team(&self.config, Some((&address, Some(role))))
            .await
            .unwrap();
        who
    }

    pub(crate) async fn open(&self, name: &str) -> Admission {
        self.open_with(name, &json!({})).await
    }

    /// The same, with more said of the room.
    async fn open_with(&self, name: &str, more: &Value) -> Admission {
        let mut body = json!({ "who": { "name": name }, "born": born() });
        let more = more.as_object().unwrap().clone();
        body.as_object_mut().unwrap().extend(more);
        let (status, body) = self.stranger(Method::POST, "/api/rooms", body).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        serde_json::from_value(body).unwrap()
    }

    pub(crate) async fn try_join(&self, room: &str, name: &str) -> Result<Admission, String> {
        let body = json!({ "who": { "name": name }, "born": born() });
        let path = format!("/api/rooms/{room}/people");
        let (status, body) = self.stranger(Method::POST, &path, body).await;
        if status == StatusCode::CREATED {
            Ok(serde_json::from_value(body).unwrap())
        } else {
            Err(body["reason"].as_str().unwrap().to_owned())
        }
    }

    pub(crate) async fn keep(&self, who: &SignedIn, seat: &Admission) -> (StatusCode, Value) {
        let path = format!("/api/account/rooms/{}", seat.room);
        self.post(&path, who, json!({ "key": seat.key })).await
    }

    pub(crate) async fn enter(&self, seat: &Admission) -> Screen {
        let url = format!("ws://{}/rooms/{}/ws", self.address, seat.room);
        let (socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();
        let mut screen = Screen {
            socket,
            heard: Vec::new(),
            reference: 0,
        };
        screen.say(&json!({ "enter": { "key": seat.key } })).await;
        let hello = json!({ "hello": { "format": SCREEN_FORMAT, "have": null } });
        screen.say(&hello).await;
        screen.read().await;
        screen
    }

    /// A lobby with a Narrator and five players, all connected.
    pub(crate) async fn lobby(&self) -> Table {
        self.lobby_with(&json!({})).await
    }

    pub(crate) async fn lobby_with(&self, more: &Value) -> Table {
        let mut seats = vec![self.open_with("Nia", more).await];
        for name in PLAYERS {
            seats.push(self.try_join(&seats[0].room.clone(), name).await.unwrap());
        }
        let mut screens = Vec::new();
        for seat in &seats {
            screens.push(self.enter(seat).await);
        }
        Table { seats, screens }
    }

    /// The same, with a game being played.
    pub(crate) async fn playing(&self) -> Table {
        self.playing_with(&json!({})).await
    }

    /// The same, in a room opened with more said of it.
    pub(crate) async fn playing_with(&self, more: &Value) -> Table {
        let mut table = self.lobby_with(more).await;
        table.screens[0].say(&json!("start")).await;
        for screen in &mut table.screens {
            screen.until("view").await;
        }
        table
    }

    /// The cases someone in the team is shown.
    pub(crate) async fn cases(&self, who: &SignedIn) -> Vec<Value> {
        let (status, desk) = self.get("/api/moderation", who).await;
        assert_eq!(status, StatusCode::OK, "{desk}");
        desk["cases"].as_array().unwrap().clone()
    }

    /// Claims a case, and returns where to act on it.
    pub(crate) async fn claim(&self, who: &SignedIn, case: &str) -> String {
        let path = format!("/api/moderation/cases/{case}");
        self.done(&format!("{path}/claim"), who, json!({})).await;
        path
    }

    /// Takes an action in a claimed case. Returns its id.
    pub(crate) async fn act(&self, who: &SignedIn, case: &str, kind: &str, more: Value) -> String {
        let mut body = json!({ "kind": kind, "reason": format!("Because: {kind}.") });
        for (key, value) in more.as_object().unwrap() {
            body[key] = value.clone();
        }
        let view = self.done(&format!("{case}/actions"), who, body).await;
        let history = view["history"].as_array().unwrap();
        let taken = history.iter().find(|a| a["kind"] == kind).unwrap();
        taken["id"].as_str().unwrap().to_owned()
    }

    /// What the audit log says was done, the first first.
    pub(crate) async fn log(&self) -> Vec<String> {
        sqlx::query_scalar("SELECT action FROM audit_log ORDER BY entry")
            .fetch_all(&self.owner)
            .await
            .unwrap()
    }

    pub(crate) async fn sql(&self, sql: &'static str) {
        sqlx::raw_sql(sql).execute(&self.owner).await.unwrap();
    }
}

pub(crate) struct Table {
    /// The Narrator's first, then each player's.
    pub(crate) seats: Vec<Admission>,
    pub(crate) screens: Vec<Screen>,
}

pub(crate) type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

pub(crate) struct Screen {
    socket: Socket,
    pub(crate) heard: Vec<Value>,
    reference: u32,
}

impl Screen {
    pub(crate) async fn say(&mut self, message: &Value) {
        let message = Message::text(message.to_string());
        self.socket.send(message).await.unwrap();
    }

    pub(crate) async fn read(&mut self) -> Option<Value> {
        let deadline = tokio::time::Instant::now() + PATIENCE;
        loop {
            let frame = tokio::time::timeout_at(deadline, self.socket.next()).await;
            match frame.unwrap_or_else(|_| panic!("nothing came for {PATIENCE:?}")) {
                Some(Ok(Message::Text(text))) => {
                    let message: Value = serde_json::from_str(&text).unwrap();
                    self.heard.push(message.clone());
                    return Some(message);
                }
                Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => {}
                Some(Ok(Message::Binary(_) | Message::Close(_)) | Err(_)) | None => return None,
            }
        }
    }

    pub(crate) async fn until(&mut self, kind: &str) -> Value {
        while self.last(kind).is_none() {
            assert!(self.read().await.is_some(), "no `{kind}` came");
        }
        self.last(kind).unwrap()
    }

    pub(crate) fn last(&self, kind: &str) -> Option<Value> {
        self.heard.iter().rev().find_map(|m| m.get(kind)).cloned()
    }

    /// Takes in everything sent so far: the reply to a check that changes nothing comes last.
    pub(crate) async fn settle(&mut self) {
        let action = json!({ "time-up": { "deadline": "day-timer" } });
        self.say(&json!({ "act": { "reference": 99, "action": action } }))
            .await;
        while self.read().await.unwrap().get("reply").is_none() {}
        self.heard.pop();
    }

    /// How the connection ended.
    pub(crate) async fn ends(&mut self) -> Value {
        while self.read().await.is_some() {}
        self.last("closed").unwrap_or(Value::Null)
    }

    /// Reports someone, and returns the report's id.
    pub(crate) async fn report(&mut self, about: Value, category: &str) -> String {
        let answer = self.try_report(about, category).await;
        answer["report"].as_str().unwrap().to_owned()
    }

    /// Reports someone, and returns why it was refused.
    pub(crate) async fn refused(&mut self, about: Value) -> String {
        let answer = self.try_report(about, "spam").await;
        answer["refused"].as_str().unwrap().to_owned()
    }

    async fn try_report(&mut self, about: Value, category: &str) -> Value {
        self.reference += 1;
        let reference = self.reference;
        self.say(&json!({ "report": {
            "reference": reference, "about": about, "category": category, "words": "It hurt.",
        } }))
        .await;
        loop {
            let message = self.read().await.unwrap();
            if message["reported"]["reference"] == reference {
                return message["reported"].clone();
            }
        }
    }
}

pub(crate) fn person(number: u16) -> Value {
    json!({ "person": number })
}

/// An instance name nobody else has, for a test of what an instance keeps one of in Valkey, which tests share.
pub(crate) fn own_tenant() -> hushfire_server::tenant::TenantId {
    let id = uuid::Uuid::new_v4().simple().to_string();
    id[..20].parse().unwrap()
}
