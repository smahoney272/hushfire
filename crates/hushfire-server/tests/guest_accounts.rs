//! A guest becomes an account and keeps their seat (ADR 0026), against a real Postgres and Valkey
//! (Docker must be running, unless `pnpm check` shares them).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

use std::net::SocketAddr;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use hushfire_engine::screen::SCREEN_FORMAT;
use hushfire_server::account::secret::Token;
use hushfire_server::account::store;
use hushfire_server::config::{InstanceConfig, OnlineRooms};
use hushfire_server::room::protocol::Admission;
use hushfire_server::safety::{Age, Born, Month};
use hushfire_server::{AppState, db};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tower::ServiceExt;
use uuid::Uuid;

use common::{Database, database};

/// Where the example instance lives.
const ORIGIN: &str = "http://localhost:8080";

/// How long a connection waits for a message before the test fails.
const PATIENCE: Duration = Duration::from_secs(30);

const ADULT: u16 = 30;
const PLAYERS: [&str; 5] = ["Ana", "Cai", "Dee", "Eli", "Fay"];

/// The month and year someone who is `age` was born.
fn born(age: u16) -> Born {
    let today = Month::now();
    Born {
        year: today.year - age - 1,
        month: today.month,
    }
}

/// An account signed in on some browser.
struct SignedIn {
    account: Uuid,
    cookie: String,
}

struct Server {
    state: AppState,
    address: SocketAddr,
    owner: sqlx::PgPool,
    _database: Database,
}

impl Server {
    async fn start() -> Self {
        Self::start_with(|_| {}).await
    }

    async fn start_with(adjust: impl FnOnce(&mut InstanceConfig)) -> Self {
        let database = database().await;
        let mut config = database.config.clone();
        config.public.rooms.online = OnlineRooms::InviteOnly;
        adjust(&mut config);
        let state = hushfire_server::prepare(&config).await.unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let serving = hushfire_server::serve(listener, state.clone(), std::future::pending());
        tokio::spawn(serving);
        let owner = database.owner().await;
        Self {
            state,
            address,
            owner,
            _database: database,
        }
    }

    async fn request(
        &self,
        method: Method,
        path: &str,
        cookie: Option<&str>,
        origin: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json")
            .header("origin", origin);
        if let Some(cookie) = cookie {
            request = request.header("cookie", cookie);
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

    async fn post(&self, path: &str, body: Value) -> (StatusCode, Value) {
        self.request(Method::POST, path, None, ORIGIN, body).await
    }

    async fn open(&self, extra: Value) -> Admission {
        let mut body = json!({ "who": { "name": "Nia" }, "born": born(ADULT) });
        for (key, value) in extra.as_object().unwrap() {
            body[key] = value.clone();
        }
        let (status, body) = self.post("/api/rooms", body).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        serde_json::from_value(body).unwrap()
    }

    async fn join(&self, room: &str, name: &str, age: u16) -> Admission {
        let body = json!({ "who": { "name": name }, "born": born(age) });
        let (status, body) = self.post(&format!("/api/rooms/{room}/people"), body).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        serde_json::from_value(body).unwrap()
    }

    /// Makes an account for someone who is `age`, signed in.
    async fn sign_up(&self, age: u16) -> SignedIn {
        let tenant = &self.state.tenant.id;
        let account = Uuid::new_v4();
        let known = Age::declared(born(age), Month::now()).unwrap();
        let mut tx = db::begin(&self.state.db, tenant).await.unwrap();
        store::create_account(&mut tx, tenant, account, born(age), known)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        self.sign_in(account).await
    }

    /// Signs in to an account on another browser.
    async fn sign_in(&self, account: Uuid) -> SignedIn {
        let tenant = &self.state.tenant.id;
        let token = Token::random().unwrap();
        let mut tx = db::begin(&self.state.db, tenant).await.unwrap();
        store::start_session(&mut tx, tenant, account, &token.hash(), "phone", None)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        SignedIn {
            account,
            cookie: format!("__Host-session={}", token.expose()),
        }
    }

    /// Makes a person in a room the account's: the status, and the reason if it was refused.
    async fn keep(&self, who: &SignedIn, seat: &Admission) -> (StatusCode, Value) {
        let path = format!("/api/account/rooms/{}", seat.room);
        let body = json!({ "key": seat.key });
        let (status, body) = self
            .request(Method::POST, &path, Some(&who.cookie), ORIGIN, body)
            .await;
        (status, body["reason"].clone())
    }

    /// The rooms an account is in: each one's id, and the account's name there.
    async fn rooms(&self, who: &SignedIn) -> Vec<(String, String)> {
        let (status, body) = self
            .request(
                Method::GET,
                "/api/account/rooms",
                Some(&who.cookie),
                ORIGIN,
                Value::Null,
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let text = |room: &Value, key: &str| room[key].as_str().unwrap().to_owned();
        let rooms = body.as_array().unwrap().iter();
        rooms
            .map(|room| (text(room, "room"), text(room, "name")))
            .collect()
    }

    async fn ticket(&self, who: &SignedIn) -> String {
        let (status, body) = self
            .request(
                Method::POST,
                "/api/auth/ticket",
                Some(&who.cookie),
                ORIGIN,
                json!({}),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body["ticket"].as_str().unwrap().to_owned()
    }

    /// Connects as `first` says, from a page at `origin`.
    async fn connect(&self, room: &str, origin: &str, first: Value) -> Screen {
        let url = format!("ws://{}/rooms/{room}/ws", self.address);
        let mut request = url.into_client_request().unwrap();
        request
            .headers_mut()
            .insert("origin", origin.parse().unwrap());
        let (socket, _) = tokio_tungstenite::connect_async(request).await.unwrap();
        let mut screen = Screen {
            socket,
            heard: Vec::new(),
        };
        screen.say(&first).await;
        let hello = json!({ "hello": { "format": SCREEN_FORMAT, "have": null } });
        screen.say(&hello).await;
        screen.read().await;
        screen
    }

    /// Connects with a device's key.
    async fn enter(&self, seat: &Admission) -> Screen {
        let first = json!({ "enter": { "key": seat.key } });
        self.connect(&seat.room, ORIGIN, first).await
    }

    /// Connects as a signed-in account, on a device with no key.
    async fn enter_signed_in(&self, room: &str, who: &SignedIn) -> Screen {
        let ticket = self.ticket(who).await;
        let first = json!({ "enter-signed-in": { "ticket": ticket } });
        self.connect(room, ORIGIN, first).await
    }

    /// What a person's row holds: their account, age band and seat.
    async fn row(&self, name: &str) -> (Option<Uuid>, String, Option<i32>) {
        sqlx::query_as("SELECT account, age_band, seat FROM room_people WHERE name = $1")
            .bind(name)
            .fetch_one(&self.owner)
            .await
            .unwrap()
    }

    /// A room playing a game, with a screen for the Narrator and each player. Ana is `age`.
    async fn playing(&self, age: u16) -> (Vec<Admission>, Vec<Screen>) {
        let mut seats = vec![self.open(json!({})).await];
        for name in PLAYERS {
            let age = if name == "Ana" { age } else { ADULT };
            let room = seats[0].room.clone();
            seats.push(self.join(&room, name, age).await);
        }
        let mut screens = Vec::new();
        for seat in &seats {
            screens.push(self.enter(seat).await);
        }
        screens[0].say(&json!("start")).await;
        for screen in &mut screens {
            screen.until("view").await;
        }
        (seats, screens)
    }
}

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// One browser, and what it has been sent.
struct Screen {
    socket: Socket,
    heard: Vec<Value>,
}

impl Screen {
    async fn say(&mut self, message: &Value) {
        let message = Message::text(message.to_string());
        self.socket.send(message).await.unwrap();
    }

    /// The next message, or `None` once the connection has ended.
    async fn read(&mut self) -> Option<Value> {
        // One wait for the whole message: the server's pings don't start it again.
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

    /// Reads until a message of this kind has come, and returns the last one.
    async fn until(&mut self, kind: &str) -> Value {
        while self.last(kind).is_none() {
            assert!(self.read().await.is_some(), "no `{kind}` came");
        }
        self.last(kind).unwrap()
    }

    /// The last message of a kind.
    fn last(&self, kind: &str) -> Option<Value> {
        let found = self.heard.iter().rev().find_map(|m| m.get(kind));
        found.cloned()
    }

    /// Takes in everything sent so far: the reply to a check that changes nothing comes last.
    async fn settle(&mut self) {
        let action = json!({ "time-up": { "deadline": "day-timer" } });
        self.say(&json!({ "act": { "reference": 99, "action": action } }))
            .await;
        while self.read().await.unwrap().get("reply").is_none() {}
        self.heard.pop();
    }

    /// Reads until the connection ends, and returns why the room said it did.
    async fn ends(&mut self) -> Option<String> {
        while self.read().await.is_some() {}
        self.closed()
    }

    fn closed(&self) -> Option<String> {
        self.last("closed")?["reason"].as_str().map(str::to_owned)
    }

    /// The seat its view is for.
    fn seat(&self) -> Option<u64> {
        self.last("view")?["view"]["you"]["seat"].as_u64()
    }
}

#[tokio::test]
async fn a_guest_keeps_their_seat_and_nobody_else_hears_of_it() {
    let server = Server::start().await;
    let (seats, mut screens) = server.playing(ADULT).await;
    for screen in &mut screens {
        screen.settle().await;
        screen.heard.clear();
    }
    let ana = server.sign_up(ADULT).await;
    assert_eq!(server.rooms(&ana).await, []);

    assert_eq!(server.keep(&ana, &seats[1]).await.0, StatusCode::NO_CONTENT);
    assert_eq!(
        server.row("Ana").await,
        (Some(ana.account), "18+".to_owned(), Some(0))
    );
    assert_eq!(server.row("Cai").await.0, None);
    let room = seats[0].room.clone();
    assert_eq!(server.rooms(&ana).await, [(room, "Ana".to_owned())]);

    // Nobody's screen is told anything, the Narrator's and Ana's own included.
    for screen in &mut screens {
        screen.settle().await;
        assert_eq!(screen.heard, Vec::<Value>::new());
    }
    // Ana's old device never signed in, and still comes back to the seat with its key.
    assert_eq!(
        server.enter(&seats[1]).await.until("view").await["view"]["you"]["seat"],
        0
    );
    // Doing it twice changes nothing.
    assert_eq!(server.keep(&ana, &seats[1]).await.0, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn a_signed_in_device_picks_up_only_its_own_seat() {
    let server = Server::start().await;
    let (seats, mut screens) = server.playing(ADULT).await;
    let room = &seats[0].room;
    let cai = server.sign_up(ADULT).await;
    // Signed in, but not in this room.
    let mut stranger = server.enter_signed_in(room, &cai).await;
    assert_eq!(stranger.ends().await.as_deref(), Some("not-found"));

    server.keep(&cai, &seats[2]).await;
    let phone = server.sign_in(cai.account).await;
    let mut there = server.enter_signed_in(room, &phone).await;
    there.until("view").await;
    assert_eq!(there.seat(), Some(1));
    screens[2].settle().await;
    let views = |screen: &Screen| screen.last("view").unwrap()["view"].clone();
    assert_eq!(
        views(&there),
        views(&screens[2]),
        "both show Cai's own view"
    );

    // The room is read back from the database with the seat still theirs.
    drop((there, screens));
    let again = Server {
        state: hushfire_server::AppState::new(
            server.state.db.clone(),
            server.state.valkey.clone(),
            server.state.tenant.id.clone(),
            server.state.tenant.settings.as_ref().clone(),
        )
        .with_accounts(server.state.accounts.clone()),
        ..server
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let serving = hushfire_server::serve(listener, again.state.clone(), std::future::pending());
    tokio::spawn(serving);
    let again = Server { address, ..again };
    let mut back = again.enter_signed_in(room, &phone).await;
    back.until("view").await;
    assert_eq!(back.seat(), Some(1));
}

#[tokio::test]
async fn a_ticket_works_once_and_only_from_the_instances_own_page() {
    let server = Server::start().await;
    let nia = server.open(json!({})).await;
    let who = server.sign_up(ADULT).await;
    server.keep(&who, &nia).await;

    let ticket = server.ticket(&who).await;
    let first = json!({ "enter-signed-in": { "ticket": ticket } });
    let screen = server.connect(&nia.room, ORIGIN, first.clone()).await;
    assert!(screen.last("lobby").is_some());
    let mut again = server.connect(&nia.room, ORIGIN, first).await;
    assert_eq!(again.ends().await.as_deref(), Some("not-found"));

    let ticket = server.ticket(&who).await;
    let first = json!({ "enter-signed-in": { "ticket": ticket } });
    let mut elsewhere = server
        .connect(&nia.room, "https://elsewhere.example", first)
        .await;
    assert_eq!(elsewhere.ends().await.as_deref(), Some("not-found"));
    // A guest's key isn't a ticket.
    let first = json!({ "enter-signed-in": { "ticket": nia.key } });
    let mut guess = server.connect(&nia.room, ORIGIN, first).await;
    assert_eq!(guess.ends().await.as_deref(), Some("not-found"));
}

#[tokio::test]
async fn a_seat_belongs_to_one_account_and_an_account_has_one_seat_in_a_room() {
    let server = Server::start().await;
    let nia = server.open(json!({})).await;
    let ana = server.join(&nia.room, "Ana", ADULT).await;
    let cai = server.join(&nia.room, "Cai", ADULT).await;
    let (one, two) = (server.sign_up(ADULT).await, server.sign_up(ADULT).await);

    assert_eq!(server.keep(&one, &ana).await.0, StatusCode::NO_CONTENT);
    let conflict = |reason: &str| (StatusCode::CONFLICT, json!(reason));
    assert_eq!(server.keep(&two, &ana).await, conflict("seat-taken"));
    assert_eq!(server.keep(&one, &cai).await, conflict("already-seated"));
    assert_eq!(server.row("Ana").await.0, Some(one.account));
    assert_eq!(server.row("Cai").await.0, None);

    // The key has to be one of this room's, and the room has to exist.
    let missing = (StatusCode::NOT_FOUND, json!("not-found"));
    let elsewhere = server.open(json!({})).await;
    let wrong = |room: &Admission, key: &Admission| Admission {
        room: room.room.clone(),
        key: key.key.clone(),
    };
    assert_eq!(server.keep(&two, &wrong(&nia, &elsewhere)).await, missing);
    let nowhere = Admission {
        room: "0".repeat(32),
        key: cai.key.clone(),
    };
    assert_eq!(server.keep(&two, &nowhere).await, missing);

    // Only a signed-in browser on the instance's own page can.
    let path = format!("/api/account/rooms/{}", nia.room);
    let body = json!({ "key": cai.key });
    let (status, _) = server.post(&path, body.clone()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let cookie = Some(two.cookie.as_str());
    let (status, _) = server
        .request(
            Method::POST,
            &path,
            cookie,
            "https://elsewhere.example",
            body,
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(server.row("Cai").await.0, None);
}

#[tokio::test]
async fn signing_up_never_makes_anyone_older_in_the_room() {
    let server = Server::start().await;
    let nia = server.open(json!({})).await;
    let ana = server.join(&nia.room, "Ana", 14).await;
    let cai = server.join(&nia.room, "Cai", ADULT).await;
    let (older, younger) = (server.sign_up(ADULT).await, server.sign_up(14).await);

    assert_eq!(server.keep(&older, &ana).await.0, StatusCode::NO_CONTENT);
    assert_eq!(server.row("Ana").await.1, "13-15");
    // The account's own band is its own: the room changes nothing there.
    let band: String = sqlx::query_scalar("SELECT age_band FROM accounts WHERE id = $1")
        .bind(older.account)
        .fetch_one(&server.owner)
        .await
        .unwrap();
    assert_eq!(band, "18+");
    // Giving a younger age counts at once.
    assert_eq!(server.keep(&younger, &cai).await.0, StatusCode::NO_CONTENT);
    assert_eq!(server.row("Cai").await.1, "13-15");
}

#[tokio::test]
async fn an_account_too_young_for_the_lobby_is_turned_away_quietly() {
    let server = Server::start().await;
    let nia = server.open(json!({ "audience": "adults-only" })).await;
    let ana = server.join(&nia.room, "Ana", ADULT).await;
    let mut narrator = server.enter(&nia).await;
    let mut hers = server.enter(&ana).await;
    let account = server.sign_up(14).await;

    assert_eq!(server.keep(&account, &ana).await.0, StatusCode::NO_CONTENT);
    assert_eq!(hers.ends().await.as_deref(), Some("refused"));
    let mut back = server.enter_signed_in(&nia.room, &account).await;
    assert_eq!(back.ends().await.as_deref(), Some("refused"));
    // To everyone else, she just isn't here.
    narrator.settle().await;
    let players = narrator.last("lobby").unwrap()["players"].clone();
    assert_eq!(players[0]["name"], "Ana");
    assert_eq!(players[0]["connected"], false);
    let heard = serde_json::to_string(&narrator.heard).unwrap();
    for secret in ["13-15", "18+", "refused", &account.account.to_string()] {
        assert!(!heard.contains(secret), "`{secret}` in {heard}");
    }
}

#[tokio::test]
async fn a_game_under_way_carries_on_when_an_account_turns_out_younger() {
    let server = Server::start_with(|config| {
        config.public.rooms.audience = hushfire_server::safety::Audience::AdultsOnly;
    })
    .await;
    let (seats, mut screens) = server.playing(ADULT).await;
    let account = server.sign_up(14).await;
    assert_eq!(
        server.keep(&account, &seats[1]).await.0,
        StatusCode::NO_CONTENT
    );
    screens[1].settle().await;
    assert_eq!(screens[1].closed(), None);
    let mut back = server.enter_signed_in(&seats[0].room, &account).await;
    back.until("view").await;
    assert_eq!(back.seat(), Some(0));
}

#[tokio::test]
async fn a_deleted_account_leaves_the_seat_to_its_device() {
    let server = Server::start().await;
    let nia = server.open(json!({})).await;
    let ana = server.join(&nia.room, "Ana", ADULT).await;
    let account = server.sign_up(ADULT).await;
    server.keep(&account, &ana).await;

    // As the sweep deletes one whose wait is over.
    let tenant = &server.state.tenant.id;
    sqlx::query("UPDATE accounts SET deletion_due = now() - interval '1 day' WHERE id = $1")
        .bind(account.account)
        .execute(&server.owner)
        .await
        .unwrap();
    let swept = store::sweep(&server.state.db, tenant).await.unwrap();
    assert_eq!(swept.accounts, 1);
    assert_eq!(server.row("Ana").await.0, None);
    assert!(server.enter(&ana).await.last("lobby").is_some());
}

/// The Narrator of an in-person game is its board, which holds the whole game. Another device
/// can't take that over by signing in: only the backup code restores it.
#[tokio::test]
async fn an_in_person_games_board_isnt_an_accounts_seat() {
    let server = Server::start().await;
    let proof = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
    let board = server.open(json!({ "relay": { "proof": proof } })).await;
    let ana = server.join(&board.room, "Ana", ADULT).await;
    let (one, two) = (server.sign_up(ADULT).await, server.sign_up(ADULT).await);
    assert_eq!(
        server.keep(&one, &board).await,
        (StatusCode::NOT_FOUND, json!("not-found"))
    );
    assert_eq!(server.keep(&two, &ana).await.0, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn an_instance_without_rooms_has_no_seats_to_keep() {
    let server = Server::start_with(|config| {
        config.public.rooms.online = OnlineRooms::Off;
    })
    .await;
    let who = server.sign_up(ADULT).await;
    let cookie = Some(who.cookie.as_str());
    let (status, _) = server
        .request(
            Method::GET,
            "/api/account/rooms",
            cookie,
            ORIGIN,
            Value::Null,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

impl Server {
    /// Opens a room, or joins one, in a browser signed in as `who`.
    async fn arrive(&self, room: Option<&str>, name: &str, age: u16, who: &SignedIn) -> Arrival {
        let path = room.map_or("/api/rooms".to_owned(), |r| {
            format!("/api/rooms/{r}/people")
        });
        let body = json!({ "who": { "name": name }, "born": born(age) });
        let (status, body) = self
            .request(Method::POST, &path, Some(&who.cookie), ORIGIN, body)
            .await;
        if status == StatusCode::CREATED {
            Ok(serde_json::from_value(body).unwrap())
        } else {
            Err((status, body["reason"].as_str().unwrap().to_owned()))
        }
    }

    /// Whom an account has blocked: each block's id and the name they had.
    async fn blocks(&self, who: &SignedIn) -> Vec<(String, String)> {
        let (status, body) = self
            .request(
                Method::GET,
                "/api/account/blocks",
                Some(&who.cookie),
                ORIGIN,
                Value::Null,
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let blocks = body.as_array().unwrap().iter();
        blocks
            .map(|b| {
                // The account isn't named: it would link someone across rooms.
                assert_eq!(b.as_object().unwrap().len(), 3, "{b}");
                let text = |key: &str| b[key].as_str().unwrap().to_owned();
                (text("id"), text("name"))
            })
            .collect()
    }

    async fn unblock(&self, who: &SignedIn, block: &str) -> StatusCode {
        let path = format!("/api/account/blocks/{block}");
        let (status, _) = self
            .request(Method::DELETE, &path, Some(&who.cookie), ORIGIN, json!({}))
            .await;
        status
    }
}

type Arrival = Result<Admission, (StatusCode, String)>;

/// Not allowed in the room, as someone too young for it is told too.
fn kept_out() -> Result<(), (StatusCode, String)> {
    Err((StatusCode::FORBIDDEN, "audience".to_owned()))
}

impl Screen {
    /// Blocks someone, and returns why it wasn't done, if it wasn't.
    async fn block(&mut self, about: Value) -> Value {
        self.say(&json!({ "block": { "reference": 7, "about": about } }))
            .await;
        self.heard.clear();
        let answer = self.until("blocked").await;
        assert_eq!(answer["reference"], 7);
        answer["refused"].clone()
    }
}

#[tokio::test]
async fn someone_signed_in_arrives_as_their_account() {
    let server = Server::start().await;
    let (nia, ana) = (server.sign_up(ADULT).await, server.sign_up(17).await);
    let room = server.arrive(None, "Nia", ADULT, &nia).await.unwrap().room;
    // They say they're older here than their account is, and the younger one counts.
    let seat = server
        .arrive(Some(&room), "Ana", ADULT, &ana)
        .await
        .unwrap();
    assert_eq!(server.row("Nia").await.0, Some(nia.account));
    let (account, band, _) = server.row("Ana").await;
    assert_eq!((account, band.as_str()), (Some(ana.account), "16-17"));
    assert_eq!(server.rooms(&ana).await, [(room.clone(), "Ana".to_owned())]);

    // Nobody in the room is told, and she's there once.
    let mut screen = server.enter(&seat).await;
    let lobby = screen.until("lobby").await;
    assert_eq!(
        lobby["players"],
        json!([{ "id": 1, "name": "Ana", "connected": true }])
    );
    let again = server.arrive(Some(&room), "Ana two", ADULT, &ana).await;
    let already = (StatusCode::CONFLICT, "already-here".to_owned());
    assert_eq!(again.map(|_| ()), Err(already));
}

#[tokio::test]
async fn an_accounts_age_keeps_it_out_whatever_it_says_on_the_way_in() {
    let server = Server::start().await;
    let room = server.open(json!({ "audience": "adults-only" })).await.room;
    let young = server.sign_up(17).await;
    let arrived = server.arrive(Some(&room), "Ana", ADULT, &young).await;
    assert_eq!(arrived.map(|_| ()), kept_out());
}

#[tokio::test]
async fn the_board_of_an_in_person_game_is_nobodys_account() {
    let server = Server::start().await;
    let nia = server.sign_up(ADULT).await;
    let body = json!({
        "who": { "name": "Nia" },
        "born": born(ADULT),
        "relay": { "proof": "ab".repeat(32) },
    });
    let (status, _) = server
        .request(Method::POST, "/api/rooms", Some(&nia.cookie), ORIGIN, body)
        .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(server.row("Nia").await.0, None);
}

#[tokio::test]
async fn a_block_keeps_either_of_them_out_of_the_others_room() {
    let server = Server::start().await;
    let (ana, bo) = (server.sign_up(ADULT).await, server.sign_up(ADULT).await);
    let met = server.arrive(None, "Ana", ADULT, &ana).await.unwrap();
    server
        .arrive(Some(&met.room), "Bo", ADULT, &bo)
        .await
        .unwrap();
    let mut screen = server.enter(&met).await;
    assert_eq!(screen.block(json!({ "person": 1 })).await, Value::Null);

    for (host, guest) in [(&ana, &bo), (&bo, &ana)] {
        let room = server.arrive(None, "Host", ADULT, host).await.unwrap().room;
        // What anyone would be told comes first, so it can't be told from a block.
        let taken = server.arrive(Some(&room), "Host", ADULT, guest).await;
        let first = (StatusCode::CONFLICT, "name-taken".to_owned());
        assert_eq!(taken.map(|_| ()), Err(first));
        let arrived = server.arrive(Some(&room), "Guest", ADULT, guest).await;
        assert_eq!(arrived.map(|_| ()), kept_out());

        // In as a guest, they can't then make the place their account's. Nothing else changes.
        let seat = server.join(&room, "Guest", ADULT).await;
        let kept = server.keep(guest, &seat).await;
        assert_eq!(kept, (StatusCode::FORBIDDEN, json!("not-this-room")));
        let mut screen = server.enter(&seat).await;
        assert_eq!(screen.until("lobby").await["you"], 1);
        assert!(server.rooms(guest).await.iter().all(|(id, _)| *id != room));
    }

    // It's Ana's to undo, and only hers.
    assert_eq!(server.blocks(&bo).await.len(), 0);
    let blocks = server.blocks(&ana).await;
    let [(block, name)] = blocks.as_slice() else {
        panic!("one block: {blocks:?}");
    };
    assert_eq!(name, "Bo");
    assert_eq!(server.unblock(&bo, block).await, StatusCode::NOT_FOUND);
    assert_eq!(server.unblock(&ana, block).await, StatusCode::NO_CONTENT);
    assert_eq!(server.blocks(&ana).await.len(), 0);
    let room = server.arrive(None, "Ana", ADULT, &ana).await.unwrap().room;
    assert!(server.arrive(Some(&room), "Bo", ADULT, &bo).await.is_ok());
}

#[tokio::test]
async fn a_block_is_checked_against_everyone_in_the_room() {
    let server = Server::start().await;
    let (ana, bo, cy) = (
        server.sign_up(ADULT).await,
        server.sign_up(ADULT).await,
        server.sign_up(ADULT).await,
    );
    let met = server.arrive(None, "Ana", ADULT, &ana).await.unwrap();
    server
        .arrive(Some(&met.room), "Bo", ADULT, &bo)
        .await
        .unwrap();
    let mut screen = server.enter(&met).await;
    assert_eq!(screen.block(json!({ "person": 1 })).await, Value::Null);

    // Someone else's room, where Bo is and isn't connected.
    let room = server.arrive(None, "Cy", ADULT, &cy).await.unwrap().room;
    server.arrive(Some(&room), "Bo", ADULT, &bo).await.unwrap();
    let arrived = server.arrive(Some(&room), "Ana", ADULT, &ana).await;
    assert_eq!(arrived.map(|_| ()), kept_out());
}

#[tokio::test]
async fn blocking_someone_here_tells_nobody_and_moves_nobody() {
    let server = Server::start().await;
    let (ana, bo) = (server.sign_up(ADULT).await, server.sign_up(ADULT).await);
    let nia = server.open(json!({})).await;
    let room = nia.room.clone();
    let seats = [
        server
            .arrive(Some(&room), "Ana", ADULT, &ana)
            .await
            .unwrap(),
        server.arrive(Some(&room), "Bo", ADULT, &bo).await.unwrap(),
        server.join(&room, "Cai", ADULT).await,
    ];
    let mut narrator = server.enter(&nia).await;
    let mut screens = Vec::new();
    for seat in &seats {
        screens.push(server.enter(seat).await);
    }
    let mut elsewhere = server.enter(&seats[0]).await;

    assert_eq!(screens[0].block(json!({ "person": 2 })).await, Value::Null);
    // Twice is the same as once.
    assert_eq!(screens[0].block(json!({ "person": 2 })).await, Value::Null);
    assert_eq!(server.blocks(&ana).await.len(), 1);
    // A guest has no account to block, or to block from, and nobody can block themself.
    for (screen, person, refused) in [
        (0, 3, "no-account"),
        (0, 0, "no-account"),
        (2, 1, "guest"),
        (0, 1, "not-here"),
        (0, 9, "not-here"),
    ] {
        let answer = screens[screen].block(json!({ "person": person })).await;
        assert_eq!(answer, refused, "{screen} blocks {person}");
    }

    // The next thing anyone else hears is the change that follows it.
    narrator
        .say(&json!({ "move": { "person": 1, "to": 1 } }))
        .await;
    let order = json!([2, 1, 3]);
    let [_, bos, cais] = screens.as_mut_slice() else {
        panic!("three screens");
    };
    for screen in [&mut narrator, bos, cais, &mut elsewhere] {
        loop {
            let message = screen.read().await.unwrap();
            assert!(message.get("blocked").is_none(), "{message}");
            let players = message["lobby"]["players"].as_array();
            let ids = players.map(|all| all.iter().map(|p| p["id"].clone()).collect::<Vec<_>>());
            if ids.is_some_and(|ids| json!(ids) == order) {
                break;
            }
        }
    }
    // Bo is still here, and can come back.
    let mut back = server.enter(&seats[1]).await;
    assert_eq!(back.until("lobby").await["you"], 2);
}

#[tokio::test]
async fn someone_can_be_blocked_by_their_seat_during_a_game() {
    let server = Server::start().await;
    let (seats, mut screens) = server.playing(ADULT).await;
    let (ana, cai) = (server.sign_up(ADULT).await, server.sign_up(ADULT).await);
    for (who, seat) in [(&ana, 1), (&cai, 2)] {
        assert_eq!(
            server.keep(who, &seats[seat]).await.0,
            StatusCode::NO_CONTENT
        );
    }
    let seat = server.row("Cai").await.2.unwrap();
    assert_eq!(screens[1].block(json!({ "seat": seat })).await, Value::Null);
    assert_eq!(server.blocks(&ana).await[0].1, "Cai");
    assert_eq!(server.blocks(&cai).await.len(), 0);
}

#[tokio::test]
async fn signed_in_accounts_use_their_stored_age_and_guests_must_give_one() {
    let server = Server::start().await;
    let adult = server.sign_up(ADULT).await;
    let teen = server.sign_up(15).await;

    // Guests still need to answer the age screen.
    let (status, body) = server
        .post("/api/rooms", json!({ "who": { "name": "G1" } }))
        .await;
    assert_eq!(
        (status, body["reason"].clone()),
        (StatusCode::BAD_REQUEST, json!("bad-date"))
    );

    // Signed-in adult can open an adults-only room with no `born` field.
    let (status, body) = server
        .request(
            Method::POST,
            "/api/rooms",
            Some(&adult.cookie),
            ORIGIN,
            json!({ "who": { "name": "Nia" }, "audience": "adults-only" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let room: Admission = serde_json::from_value(body).unwrap();

    // Guest joining without `born` is refused.
    let (status, body) = server
        .post(
            &format!("/api/rooms/{}/people", room.room),
            json!({ "who": { "name": "G2" } }),
        )
        .await;
    assert_eq!(
        (status, body["reason"].clone()),
        (StatusCode::BAD_REQUEST, json!("bad-date"))
    );

    // Signed-in minor is still refused by their stored account age band.
    let (status, body) = server
        .request(
            Method::POST,
            &format!("/api/rooms/{}/people", room.room),
            Some(&teen.cookie),
            ORIGIN,
            json!({ "who": { "name": "Kit" } }),
        )
        .await;
    assert_eq!(
        (status, body["reason"].clone()),
        (StatusCode::FORBIDDEN, json!("audience"))
    );

    // Signed-in adult can join a mixed room with no `born` field.
    let mixed = server.open(json!({})).await;
    let (status, body) = server
        .request(
            Method::POST,
            &format!("/api/rooms/{}/people", mixed.room),
            Some(&adult.cookie),
            ORIGIN,
            json!({ "who": { "name": "Ana" } }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
}
