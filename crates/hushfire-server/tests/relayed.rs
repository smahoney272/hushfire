//! Rooms that relay an in-person game run on the Narrator's own device (ADR 0037): the board's
//! updates reach only whoever holds each seat, answers go back to the board, phones catch up while
//! it's away, and backups are kept for the Narrator alone and restored with the backup code.
//! Against a real Postgres (Docker must be running, unless `pnpm check` shares one).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

use std::net::SocketAddr;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use hushfire_board::{Action, Board, Relay};
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::screen::SCREEN_FORMAT;
use hushfire_engine::screen::message::{Outcome, PromptAnswer, ViewUpdate};
use hushfire_engine::screen::phone::PhoneUse;
use hushfire_engine::screen::prompt::Answer;
use hushfire_engine::screen::view::View;
use hushfire_engine::visibility::Viewer;
use hushfire_server::AppState;
use hushfire_server::config::{InstanceConfig, OnlineRooms};
use hushfire_server::room::protocol::{Admission, Closed, Restored};
use hushfire_server::room::socket::MAX_MESSAGE_BYTES;
use hushfire_server::room::{Rooms, Timing};
use hushfire_server::safety::Month;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;
use tower::ServiceExt;

use common::database;

const NOON: u32 = 1_800_000_000;
const ROLES: [&str; 5] = ["werewolf", "seer", "protector", "hunter", "villager"];

/// The proof from a backup code: 32 bytes in hexadecimal.
const PROOF: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

/// How long a connection waits for a message before the test fails.
const PATIENCE: Duration = Duration::from_secs(30);

struct Server {
    state: AppState,
    address: SocketAddr,
}

impl Server {
    async fn start(config: &InstanceConfig) -> Self {
        let mut config = config.clone();
        config.public.rooms.online = OnlineRooms::InviteOnly;
        let mut state = hushfire_server::prepare(&config).await.unwrap();
        let timing = Timing {
            grace: Duration::ZERO,
            ..Timing::default()
        };
        state.rooms = Rooms::new(
            state.db.clone(),
            config.tenant.clone(),
            timing,
            state.rules.clone(),
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let serving = hushfire_server::serve(listener, state.clone(), std::future::pending());
        tokio::spawn(serving);
        Self { state, address }
    }

    async fn request(&self, request: Request<Body>) -> (StatusCode, Vec<u8>) {
        let response = hushfire_server::router(self.state.clone())
            .oneshot(request)
            .await
            .unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, bytes.to_vec())
    }

    async fn post(&self, path: &str, body: &Value) -> (StatusCode, Value) {
        let request = Request::post(path)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let (status, bytes) = self.request(request).await;
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    /// Opens a room that relays an in-person game.
    async fn open(&self) -> Admission {
        let mut body = person("Nell");
        body["relay"] = json!({ "proof": PROOF });
        let (status, body) = self.post("/api/rooms", &body).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        serde_json::from_value(body).unwrap()
    }

    /// Opens a room that relays an in-person game with this said about it, such as its modifiers.
    async fn open_with(&self, what: &str, said: Value) -> Admission {
        let mut body = person("Nell");
        body["relay"] = json!({ "proof": PROOF });
        body[what] = said;
        let (status, body) = self.post("/api/rooms", &body).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        serde_json::from_value(body).unwrap()
    }

    async fn join(&self, room: &str, name: &str) -> Admission {
        let path = format!("/api/rooms/{room}/people");
        let (status, body) = self.post(&path, &person(name)).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        serde_json::from_value(body).unwrap()
    }

    async fn back_up(&self, who: &Admission, bytes: &[u8]) -> StatusCode {
        let request = Request::put(format!("/api/rooms/{}/backup", who.room))
            .header("authorization", format!("Bearer {}", who.key))
            .body(Body::from(bytes.to_vec()))
            .unwrap();
        self.request(request).await.0
    }

    async fn backup(&self, who: &Admission) -> (StatusCode, Vec<u8>) {
        let request = Request::get(format!("/api/rooms/{}/backup", who.room))
            .header("authorization", format!("Bearer {}", who.key))
            .body(Body::empty())
            .unwrap();
        self.request(request).await
    }

    async fn restore(&self, room: &str, proof: &str) -> (StatusCode, Value) {
        let path = format!("/api/rooms/{room}/restore");
        self.post(&path, &json!({ "proof": proof })).await
    }

    /// Connects and says who this is.
    async fn enter(&self, who: &Admission) -> Phone {
        let url = format!("ws://{}/rooms/{}/ws", self.address, who.room);
        let (socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();
        let mut phone = Phone {
            socket,
            view: None,
            lines: 0,
            narrator: None,
            closed: None,
            waiting: Vec::new(),
            people: Vec::new(),
            received: Vec::new(),
            ended: false,
        };
        phone.say(json!({ "enter": { "key": who.key } })).await;
        phone
            .say(json!({ "hello": { "format": SCREEN_FORMAT } }))
            .await;
        phone
    }
}

fn person(name: &str) -> Value {
    let today = Month::now();
    let born = json!({ "year": today.year - 31, "month": today.month });
    json!({ "who": { "name": name }, "born": born })
}

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// A connection, the board's or a phone's, and what it has been sent.
struct Phone {
    socket: Socket,
    view: Option<View>,
    lines: usize,
    narrator: Option<bool>,
    closed: Option<Closed>,
    /// Who's waiting to be seated, by name.
    waiting: Vec<String>,
    /// Who holds which seat, by name.
    people: Vec<(u16, String)>,
    /// Everything it was sent, as JSON.
    received: Vec<Value>,
    ended: bool,
}

impl Phone {
    async fn say(&mut self, message: Value) {
        self.socket
            .send(Message::text(message.to_string()))
            .await
            .unwrap();
    }

    /// The next message, taken in. `None` once the connection has ended.
    async fn read(&mut self) -> Option<Value> {
        if self.ended {
            return None;
        }
        loop {
            let frame = tokio::time::timeout(PATIENCE, self.socket.next()).await;
            let frame = frame.unwrap_or_else(|_| panic!("nothing came for {PATIENCE:?}"));
            match frame {
                Some(Ok(Message::Text(text))) => {
                    let message: Value = serde_json::from_str(&text).unwrap();
                    self.take_in(&message);
                    self.received.push(message.clone());
                    return Some(message);
                }
                Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => {}
                Some(Ok(Message::Binary(_) | Message::Close(_)) | Err(_)) | None => {
                    self.ended = true;
                    return None;
                }
            }
        }
    }

    fn take_in(&mut self, message: &Value) {
        if let Some(update) = message.get("view") {
            let update: ViewUpdate = serde_json::from_value(update.clone()).unwrap();
            let before = usize::try_from(update.lines_before).unwrap();
            assert!(before <= self.lines, "lines arrived out of turn");
            self.lines = before + update.lines.len();
            self.view = Some(update.view);
        }
        if let Some(connected) = message["narrator"]["connected"].as_bool() {
            self.narrator = Some(connected);
        }
        if let Some(reason) = message["closed"].get("reason") {
            self.closed = Some(serde_json::from_value(reason.clone()).unwrap());
        }
        if let Some(people) = message["waiting"]["people"].as_array() {
            self.waiting = people
                .iter()
                .map(|p| p["name"].as_str().unwrap().to_owned())
                .collect();
        }
        if let Some(people) = message["room"]["people"].as_array() {
            self.people = people
                .iter()
                .map(|p| {
                    let seat = u16::try_from(p["seat"].as_u64().unwrap()).unwrap();
                    (seat, p["name"].as_str().unwrap().to_owned())
                })
                .collect();
        }
    }

    /// Reads until a message matches, and returns it.
    async fn until(&mut self, wanted: impl Fn(&Self, &Value) -> bool) -> Value {
        loop {
            let Some(message) = self.read().await else {
                panic!("the connection ended");
            };
            if wanted(self, &message) {
                return message;
            }
        }
    }

    /// Reads until the connection ends.
    async fn ends(&mut self) {
        while self.read().await.is_some() {}
    }

    /// The seat this phone's screen is for, if it shows one.
    fn seat(&self) -> Option<u16> {
        let you = self.view.as_ref()?.you.as_ref()?;
        Some(you.seat.0)
    }

    fn views(&self) -> usize {
        self.received
            .iter()
            .filter(|m| m.get("view").is_some())
            .count()
    }
}

/// The board: the game on the Narrator's device, its relay, and its connection.
struct Narrator {
    board: Board,
    relay: Relay,
    phone: Phone,
    references: u32,
}

impl Narrator {
    async fn connect(server: &Server, who: &Admission) -> Self {
        let mut phone = server.enter(who).await;
        phone.until(|p, _| p.narrator == Some(true)).await;
        Self {
            board: Board::start("werewolf", 5, [7; 32], NOON).unwrap(),
            relay: Relay::new([3; 32], PhoneUse::ALL.into()),
            phone,
            references: 0,
        }
    }

    /// Sends what's changed, as the board does after each step.
    async fn send(&mut self) {
        let updates = self.relay.update(&self.board).unwrap();
        self.send_updates(updates).await;
    }

    async fn send_updates(&mut self, updates: Vec<(Viewer, ViewUpdate)>) {
        let updates: Vec<Value> = updates
            .into_iter()
            .map(|(viewer, update)| match viewer {
                Viewer::Seat(seat) => json!({ "seat": seat, "update": update }),
                _ => json!({ "update": update }),
            })
            .collect();
        let seats: Vec<u16> = (0..5).collect();
        let relay = json!({ "relay": {
            "updates": updates, "seats": seats, "night": false, "deadlines": [],
        } });
        self.phone.say(relay).await;
    }

    async fn act(&mut self, action: Action) {
        assert_eq!(self.board.act(action, NOON).unwrap(), Outcome::Accepted);
        self.send().await;
    }

    /// Deals the roles, as the Narrator does on the board.
    async fn deal(&mut self) {
        for (seat, role) in ROLES.iter().enumerate() {
            let narrator = self.board.show().unwrap().update.view.narrator.unwrap();
            let id = format!("assign-{seat}");
            let prompt = narrator.prompts.into_iter().find(|p| p.id.0 == id).unwrap();
            let answer = PromptAnswer {
                prompt: prompt.id,
                for_seat: None,
                answer: Answer::Options(vec![Name::new(*role).unwrap()]),
            };
            self.board.act(Action::Answer(answer), NOON).unwrap();
        }
        let narrator = self.board.show().unwrap().update.view.narrator.unwrap();
        let reveal = narrator
            .prompts
            .into_iter()
            .find(|p| p.label.as_str() == "reveal");
        let answer = PromptAnswer {
            prompt: reveal.unwrap().id,
            for_seat: None,
            answer: Answer::Acknowledge,
        };
        self.act(Action::Answer(answer)).await;
    }

    /// Gives someone a seat, and returns what became of it.
    async fn give(&mut self, person: u16, seat: Option<u16>) -> String {
        self.references += 1;
        let reference = self.references;
        let give = json!({ "give": { "reference": reference, "person": person, "seat": seat } });
        self.phone.say(give).await;
        let reply = self
            .phone
            .until(|_, m| m["reply"]["reference"] == json!(reference))
            .await;
        reply["reply"]["outcome"]["refused"]["reason"]
            .as_str()
            .unwrap_or("accepted")
            .to_owned()
    }

    /// Takes the next answer passed from a phone, answers it on the board for its seat, and sends
    /// what changed.
    async fn take_answer(&mut self) {
        let passed = self.phone.until(|_, m| m.get("answer").is_some()).await;
        let to = passed["answer"]["to"].clone();
        let seat = SeatId(u16::try_from(passed["answer"]["seat"].as_u64().unwrap()).unwrap());
        let answer: PromptAnswer =
            serde_json::from_value(passed["answer"]["answer"].clone()).unwrap();
        let outcome = self
            .board
            .answer(Viewer::Seat(seat), &answer, NOON)
            .unwrap();
        self.phone
            .say(json!({ "replied": { "to": to, "outcome": outcome } }))
            .await;
        self.send().await;
    }
}

/// A server, a relaying room with its board connected and three players: Ana and Cai seated in
/// seats 0 and 1, and Dee waiting.
struct Table {
    server: Server,
    narrator_key: Admission,
    ana_key: Admission,
    cai_key: Admission,
    narrator: Narrator,
    ana: Phone,
    cai: Phone,
    dee: Phone,
    database: common::Database,
}

async fn table() -> Table {
    let database = database().await;
    let server = Box::pin(Server::start(&database.config)).await;
    let opened = server.open().await;
    let mut phones = Vec::new();
    let mut keys = Vec::new();
    for name in ["Ana", "Cai", "Dee"] {
        let joined = server.join(&opened.room, name).await;
        phones.push(server.enter(&joined).await);
        keys.push(joined);
    }
    let mut narrator = Narrator::connect(&server, &opened).await;
    narrator.send().await;
    // People are numbered in the order they came: the Narrator is 0.
    assert_eq!(narrator.give(1, Some(0)).await, "accepted");
    assert_eq!(narrator.give(2, Some(1)).await, "accepted");
    let [mut ana, mut cai, mut dee] = <[Phone; 3]>::try_from(phones).ok().unwrap();
    ana.until(|p, _| p.seat() == Some(0)).await;
    cai.until(|p, _| p.seat() == Some(1)).await;
    dee.until(|p, _| p.view.is_some() && p.waiting == ["Dee"])
        .await;
    let mut keys = keys.into_iter();
    Table {
        server,
        narrator_key: opened,
        ana_key: keys.next().unwrap(),
        cai_key: keys.next().unwrap(),
        narrator,
        ana,
        cai,
        dee,
        database,
    }
}

#[tokio::test]
async fn phones_are_told_an_in_person_games_rule_changes_that_the_server_knows() {
    let database = database().await;
    let server = Server::start(&database.config).await;
    for (given, told) in [
        ("teams-only", json!(["teams-only"])),
        ("nonesuch", Value::Null),
    ] {
        let opened = server.open_with("modifiers", json!([given])).await;
        let ana = server.join(&opened.room, "Ana").await;
        let mut ana = server.enter(&ana).await;
        let mut narrator = Narrator::connect(&server, &opened).await;
        narrator.send().await;
        let room = ana.until(|_, m| m.get("room").is_some()).await;
        assert_eq!(room["room"]["modifiers"], told);
    }
}

#[tokio::test]
async fn phones_are_told_which_roles_an_in_person_games_setup_leaves_out() {
    let database = database().await;
    let server = Server::start(&database.config).await;
    for (given, told) in [("seer", json!(["seer"])), ("nonesuch", Value::Null)] {
        let changes = json!({ "without": [given] });
        let opened = server.open_with("changes", changes).await;
        let ana = server.join(&opened.room, "Ana").await;
        let mut ana = server.enter(&ana).await;
        let mut narrator = Narrator::connect(&server, &opened).await;
        narrator.send().await;
        let room = ana.until(|_, m| m.get("room").is_some()).await;
        assert_eq!(room["room"]["leftOut"], told);
    }
}

#[tokio::test]
async fn phones_are_told_which_aids_an_in_person_game_is_without() {
    let database = database().await;
    let server = Server::start(&database.config).await;
    let opened = server.open_with("without", json!(["notes"])).await;
    let ana = server.join(&opened.room, "Ana").await;
    let mut ana = server.enter(&ana).await;
    let mut narrator = Narrator::connect(&server, &opened).await;
    narrator.send().await;
    let room = ana.until(|_, m| m.get("room").is_some()).await;
    assert_eq!(room["room"]["without"], json!(["notes"]));
}

#[tokio::test]
async fn each_seats_screen_reaches_only_whoever_holds_it() {
    let mut t = table().await;
    assert_eq!(t.dee.seat(), None, "Dee waits on the public view");
    assert!(t.dee.view.as_ref().unwrap().narrator.is_none());
    assert_eq!(
        t.narrator.phone.people,
        [(0, "Ana".to_owned()), (1, "Cai".to_owned())],
        "the board knows who holds which seat"
    );

    t.narrator.deal().await;
    t.ana
        .until(|p, _| {
            !p.view
                .as_ref()
                .unwrap()
                .you
                .as_ref()
                .unwrap()
                .told
                .is_empty()
        })
        .await;
    t.cai
        .until(|p, _| {
            !p.view
                .as_ref()
                .unwrap()
                .you
                .as_ref()
                .unwrap()
                .told
                .is_empty()
        })
        .await;
    for (phone, seat) in [(&t.ana, 0), (&t.cai, 1)] {
        let you = phone.view.as_ref().unwrap().you.as_ref().unwrap();
        assert_eq!(you.seat, SeatId(seat));
        let said = serde_json::to_string(&you.told).unwrap();
        assert!(said.contains(ROLES[usize::from(seat)]), "{said}");
        // Nothing for any other seat ever reached this phone.
        for message in &phone.received {
            if let Some(you) = message["view"]["view"].get("you") {
                assert_eq!(you["seat"], json!(seat), "{message}");
            }
            assert!(
                message["view"]["view"].get("narrator").is_none(),
                "{message}"
            );
        }
    }

    // The Narrator tells Cai something: only Cai hears.
    let (ana_views, dee_views) = (t.ana.views(), t.dee.views());
    let tell = Action::TellRole {
        seat: SeatId(1),
        about: SeatId(0),
        role: Name::new("werewolf").unwrap(),
    };
    t.narrator.act(tell).await;
    t.cai
        .until(|p, _| p.view.as_ref().unwrap().you.as_ref().unwrap().told.len() > 2)
        .await;
    // A seat change after it reaches everyone it concerns, so anything sent before it has come.
    assert_eq!(t.narrator.give(3, Some(2)).await, "accepted");
    t.dee.until(|p, _| p.seat() == Some(2)).await;
    t.ana.until(|p, _| p.people.len() == 3).await;
    assert_eq!(t.ana.views(), ana_views, "Ana wasn't sent Cai's news");
    assert!(
        t.dee.received[dee_views..]
            .iter()
            .filter_map(|m| m["view"]["view"].get("you"))
            .all(|you| you["seat"] == json!(2)),
        "Dee was sent only her own seat's screen"
    );
}

#[tokio::test]
async fn a_seat_taken_away_leaves_nothing_of_it_on_the_screen() {
    let mut t = table().await;
    t.narrator.deal().await;
    t.ana
        .until(|p, _| {
            !p.view
                .as_ref()
                .unwrap()
                .you
                .as_ref()
                .unwrap()
                .told
                .is_empty()
        })
        .await;
    assert_eq!(t.narrator.give(1, None).await, "accepted");
    let update = t.ana.until(|p, _| p.seat().is_none()).await;
    assert_eq!(update["view"]["linesBefore"], json!(0), "a whole new story");
    t.ana
        .until(|p, _| p.waiting.contains(&"Ana".to_owned()))
        .await;
    // Someone the board doesn't have, or a seat it doesn't, can't be given.
    assert_eq!(t.narrator.give(0, Some(0)).await, "bad-answer");
    assert_eq!(t.narrator.give(1, Some(9)).await, "bad-answer");
    // Only the board gives seats.
    t.cai
        .say(json!({ "give": { "reference": 5, "person": 3, "seat": 0 } }))
        .await;
    let reply = t.cai.until(|_, m| m.get("reply").is_some()).await;
    assert_eq!(
        reply["reply"]["outcome"]["refused"]["reason"],
        "not-allowed"
    );
}

#[tokio::test]
async fn answers_go_to_the_board_and_phones_ask_the_narrator_while_its_away() {
    let mut t = table().await;
    t.narrator.deal().await;
    t.cai
        .until(|p, _| {
            !p.view
                .as_ref()
                .unwrap()
                .you
                .as_ref()
                .unwrap()
                .told
                .is_empty()
        })
        .await;
    let prompt = |phone: &Phone| {
        let you = phone.view.as_ref().unwrap().you.as_ref().unwrap();
        you.prompts
            .iter()
            .find(|p| p.label.as_str() == "see-role" && p.current.is_none())
            .cloned()
    };
    let see = prompt(&t.cai).unwrap();
    // Cai says it's for Ana's seat: it still counts for Cai's own.
    let answer = json!({ "prompt": see.id, "forSeat": 0, "answer": "acknowledge" });
    t.cai
        .say(json!({ "answer": { "reference": 1, "answer": answer } }))
        .await;
    t.narrator.take_answer().await;
    let reply = t.cai.until(|_, m| m.get("reply").is_some()).await;
    assert_eq!(reply["reply"]["outcome"], json!("accepted"));
    t.cai.until(|p, _| prompt(p).is_none()).await;
    let authority = t.narrator.board.authority().unwrap();
    let ana = authority.view(Viewer::Seat(SeatId(0))).you.unwrap();
    assert!(
        ana.prompts
            .iter()
            .any(|p| p.id == see.id && p.current.is_none()),
        "Ana's role is still to be seen"
    );

    // Dee holds no seat, so has nothing to answer.
    t.dee
        .say(json!({ "answer": { "reference": 1, "answer": answer } }))
        .await;
    let reply = t.dee.until(|_, m| m.get("reply").is_some()).await;
    assert_eq!(
        reply["reply"]["outcome"]["refused"]["reason"],
        "not-allowed"
    );

    // The board goes. Phones are told, and an answer comes back at once.
    t.narrator.phone.socket.close(None).await.unwrap();
    t.ana.until(|p, _| p.narrator == Some(false)).await;
    let see = prompt(&t.ana).unwrap();
    let answer = json!({ "prompt": see.id, "answer": "acknowledge" });
    t.ana
        .say(json!({ "answer": { "reference": 2, "answer": answer } }))
        .await;
    let reply = t.ana.until(|_, m| m.get("reply").is_some()).await;
    assert_eq!(
        reply["reply"]["outcome"]["refused"]["reason"],
        "narrator-away"
    );

    // A phone that comes back while the board is away gets its screen from the server's copy.
    let lines = t.cai.lines;
    let seat = t.cai.seat();
    t.cai.socket.close(None).await.unwrap();
    let mut back = t.server.enter(&t.cai_key).await;
    back.until(|p, _| p.view.is_some()).await;
    assert_eq!((back.seat(), back.lines), (seat, lines));
    assert_eq!(back.narrator, Some(false));
}

#[tokio::test]
async fn a_players_messages_stay_small_but_the_boards_can_carry_whole_stories() {
    let mut t = table().await;
    let big = "x".repeat(MAX_MESSAGE_BYTES * 2);
    // The board's relay can be far longer than a player's message.
    let mut updates = t.narrator.relay.update(&t.narrator.board).unwrap();
    let mut catch_up = t
        .narrator
        .relay
        .catch_up(&t.narrator.board, Viewer::Seat(SeatId(0)), None)
        .unwrap()
        .unwrap();
    catch_up.texts.insert("1".to_owned(), big.clone());
    updates.push((Viewer::Seat(SeatId(0)), catch_up));
    t.narrator.send_updates(updates).await;
    assert_eq!(
        t.narrator.give(1, Some(0)).await,
        "accepted",
        "still connected"
    );

    t.ana
        .say(json!({ "answer": { "reference": 1, "answer": big } }))
        .await;
    t.ana.ends().await;
}

#[tokio::test]
async fn a_backup_is_kept_for_the_narrator_and_restored_with_the_code() {
    let mut t = table().await;
    let ana = t.ana_key.clone();
    let narrator = t.narrator_key.clone();
    let (status, _) = t.server.backup(&narrator).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "nothing kept yet");
    let secret = b"encrypted on the board".to_vec();
    assert_eq!(
        t.server.back_up(&narrator, &secret).await,
        StatusCode::NO_CONTENT
    );
    // A player's key can't keep or read one.
    assert_eq!(t.server.back_up(&ana, b"no").await, StatusCode::NOT_FOUND);
    assert_eq!(t.server.backup(&ana).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        t.server.backup(&narrator).await,
        (StatusCode::OK, secret.clone())
    );

    // The wrong code restores nothing.
    let wrong = PROOF.replace('0', "1");
    // Asking whether a code would restore it restores nothing either.
    let check = format!("/api/rooms/{}/restore/check", narrator.room);
    let asks = [
        (PROOF, StatusCode::NO_CONTENT),
        (wrong.as_str(), StatusCode::NOT_FOUND),
        ("not hex", StatusCode::NOT_FOUND),
    ];
    for (proof, says) in asks {
        let (status, _) = t.server.post(&check, &json!({ "proof": proof })).await;
        assert_eq!(status, says);
    }
    assert_eq!(t.server.backup(&narrator).await.0, StatusCode::OK);
    let (status, _) = t.server.restore(&narrator.room, &wrong).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = t.server.restore(&narrator.room, "not hex").await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, body) = t.server.restore(&narrator.room, PROOF).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let restored: Restored = serde_json::from_value(body).unwrap();
    // The old board is told it's been replaced, and its key no longer works.
    t.narrator.phone.ends().await;
    assert_eq!(t.narrator.phone.closed, Some(Closed::Replaced));
    t.ana.until(|p, _| p.narrator == Some(false)).await;
    assert_eq!(
        t.server.back_up(&narrator, b"old").await,
        StatusCode::NOT_FOUND
    );
    let new = Admission {
        room: narrator.room.clone(),
        key: restored.key,
    };
    assert_eq!(t.server.backup(&new).await, (StatusCode::OK, secret));
    let mut board = Narrator::connect(&t.server, &new).await;
    t.ana.until(|p, _| p.narrator == Some(true)).await;
    assert_eq!(board.give(3, Some(2)).await, "accepted");
}

#[tokio::test]
async fn an_online_room_has_no_backup_and_cant_be_restored() {
    let database = database().await;
    let server = Server::start(&database.config).await;
    let (status, body) = server.post("/api/rooms", &person("Nell")).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let opened: Admission = serde_json::from_value(body).unwrap();
    assert_eq!(server.back_up(&opened, b"no").await, StatusCode::NOT_FOUND);
    assert_eq!(server.backup(&opened).await.0, StatusCode::NOT_FOUND);
    let (status, _) = server.restore(&opened.room, PROOF).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let check = format!("/api/rooms/{}/restore/check", opened.room);
    let (status, _) = server.post(&check, &json!({ "proof": PROOF })).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    // A proof that isn't 32 bytes of hexadecimal can't open a relaying room either.
    let mut body = person("Nell");
    body["relay"] = json!({ "proof": "short" });
    let (status, _) = server.post("/api/rooms", &body).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// The room has no game of its own to look in, only its copy of what each phone was sent.
#[tokio::test]
async fn a_report_from_a_phone_keeps_what_that_phone_shows() {
    let mut table = table().await;
    let report = json!({ "report": {
        "reference": 1, "about": { "seat": 1 }, "category": "abuse", "words": "",
    } });
    table.ana.say(report).await;
    let answer = table.ana.until(|_, m| m.get("reported").is_some()).await;
    assert_eq!(answer["reported"]["reference"], 1);
    assert!(answer["reported"]["report"].is_string());
    let owner = table.database.owner().await;
    let (subject, evidence): (Option<i32>, Value) =
        sqlx::query_as("SELECT subject_person, evidence FROM reports")
            .fetch_one(&owner)
            .await
            .unwrap();
    assert_eq!(subject, Some(2));
    let seen = serde_json::to_value(table.ana.view.as_ref().unwrap()).unwrap();
    assert_eq!(evidence["screen"]["view"], seen);
    assert_eq!(evidence["screen"]["view"]["you"]["seat"], 0);
}
