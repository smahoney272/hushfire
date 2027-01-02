//! Online rooms, from several browsers' side of the connection, against a real Postgres started in
//! a container (Docker must be running).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use hushfire_engine::name;
use hushfire_engine::screen::SCREEN_FORMAT;
use hushfire_engine::screen::message::{Place, Room, Side, ToScreen};
use hushfire_engine::screen::prompt::Prompt;
use hushfire_engine::screen::text::Detail;
use hushfire_engine::screen::view::{Line, Status, View};
use hushfire_server::config::{InstanceConfig, OnlineRooms};
use hushfire_server::room::identity::RoomId;
use hushfire_server::room::protocol::{Admission, Closed, Lobby, LobbyPerson, RoomMessage};
use hushfire_server::room::socket::MAX_MESSAGE_BYTES;
use hushfire_server::room::{MAX_CONNECTIONS, Record, Rooms, Timing};
use hushfire_server::safety::{Audience, MinimumAge, Month, SafetySettings};
use hushfire_server::{AppState, db};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;
use tower::ServiceExt;

use common::{Database, config_with_database, database};

const PLAYERS: [&str; 5] = ["Ana", "Cai", "Dee", "Eli", "Fay"];
const ROLES: [&str; 5] = ["werewolf", "seer", "protector", "hunter", "villager"];

/// How long a browser waits for the next message before the test fails. It only bounds a test
/// that would otherwise hang: tests wait for what they expect, not for time to pass.
const PATIENCE: Duration = Duration::from_secs(60);

/// The reference on a check that everything sent before it has arrived. Tests' own requests count
/// up from 1, so they never use it.
const CHECK: u32 = u32::MAX;

/// A server with rooms on.
#[derive(Clone)]
struct Server {
    state: AppState,
    address: SocketAddr,
    /// The owner of the tables, which sees every tenant's rows.
    owner: sqlx::PgPool,
}

impl Server {
    /// `adjust` changes how long things take.
    async fn start(config: &InstanceConfig, adjust: impl FnOnce(&mut Timing)) -> Self {
        let mut config = config.clone();
        config.public.rooms.online = OnlineRooms::InviteOnly;
        let mut state = hushfire_server::prepare(&config).await.unwrap();
        let mut timing = Timing {
            grace: Duration::ZERO,
            ..Timing::default()
        };
        adjust(&mut timing);
        let tenant = config.tenant.clone();
        state.rooms = Rooms::new(state.db.clone(), tenant, timing, state.rules.clone());
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let serving = hushfire_server::serve(listener, state.clone(), std::future::pending());
        tokio::spawn(serving);
        let owner = config.database.migration_url.as_ref().unwrap().expose();
        let owner = sqlx::postgres::PgPoolOptions::new()
            .max_connections(2)
            .connect(owner)
            .await
            .unwrap();
        Self {
            state,
            address,
            owner,
        }
    }

    async fn post(&self, path: &str, body: Value) -> (StatusCode, Value) {
        post(&self.state, path, body).await
    }

    async fn open(&self, narrator: &str) -> Admission {
        let (status, body) = self
            .post("/api/rooms", opening(narrator, ADULT, None))
            .await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        serde_json::from_value(body).unwrap()
    }

    async fn join(&self, room: &str, name: &str) -> Admission {
        self.join_aged(room, name, ADULT).await
    }

    async fn join_aged(&self, room: &str, name: &str, age: u16) -> Admission {
        let (status, body) = self.post(&people(room), joining(name, age)).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        serde_json::from_value(body).unwrap()
    }

    /// A raw connection that hasn't said anything.
    async fn dial(&self, room: &str) -> Browser {
        let url = format!("ws://{}/rooms/{room}/ws", self.address);
        let (socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();
        Browser {
            socket,
            lobby: None,
            view: None,
            place: None,
            lines: Vec::new(),
            texts: BTreeMap::new(),
            room: None,
            waiting: None,
            narrators: Vec::new(),
            decided: Vec::new(),
            closed: None,
            received: Vec::new(),
            references: 0,
            ended: false,
        }
    }

    /// Connects and says who this is. The room's first message says whether they're in: anyone
    /// it lets in is sent the lobby or the game straight away.
    async fn enter(&self, who: &Admission, have: Option<Place>) -> Browser {
        let mut browser = self.dial(&who.room).await;
        browser.say(json!({ "enter": { "key": who.key } })).await;
        let hello = json!({ "hello": { "format": SCREEN_FORMAT, "have": have } });
        browser.say(hello).await;
        assert!(matches!(browser.read().await, Read::Message));
        if browser.closed.is_some() {
            browser.ends().await;
        } else {
            browser.settle().await;
        }
        browser
    }

    /// Waits for every room to close.
    async fn rooms_close(&self) {
        let closed = async {
            while self.state.rooms.open_rooms() > 0 {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        tokio::time::timeout(PATIENCE, closed).await.unwrap();
    }
}

/// An age that any room lets in.
const ADULT: u16 = 30;

/// The month and year of birth of someone who is `age` today.
fn born(age: u16) -> Value {
    let today = Month::now();
    // Their birthday is this month. Only the month is given, so it counts as still to come.
    json!({ "year": today.year - age - 1, "month": today.month })
}

/// What someone sends to join a room.
fn joining(name: &str, age: u16) -> Value {
    json!({ "who": { "name": name }, "born": born(age) })
}

/// What someone sends to open a room.
fn opening(name: &str, age: u16, audience: Option<&str>) -> Value {
    let mut body = joining(name, age);
    if let Some(audience) = audience {
        body["audience"] = json!(audience);
    }
    body
}

fn people(room: &str) -> String {
    format!("/api/rooms/{room}/people")
}

async fn post(state: &AppState, path: &str, body: Value) -> (StatusCode, Value) {
    let request = Request::post(path)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = hushfire_server::router(state.clone())
        .oneshot(request)
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

#[derive(Deserialize)]
#[serde(untagged)]
enum Received {
    Screen(ToScreen),
    Room(RoomMessage),
}

/// One browser, and what it has been sent.
struct Browser {
    socket: Socket,
    lobby: Option<Lobby>,
    view: Option<View>,
    place: Option<Place>,
    lines: Vec<Line>,
    /// The words of the texts it has been sent, by identifier.
    texts: BTreeMap<String, String>,
    room: Option<Room>,
    /// Who's waiting to be seated in the game being played.
    waiting: Option<Vec<LobbyPerson>>,
    /// Who runs the game, the lead first.
    narrators: Vec<LobbyPerson>,
    /// Who else that runs the game did something in it, each time.
    decided: Vec<u16>,
    closed: Option<Closed>,
    /// Everything sent to it, except the answers to [`Browser::settle`]'s checks.
    received: Vec<String>,
    references: u32,
    /// Whether the connection has ended.
    ended: bool,
}

/// What came in on a connection.
enum Read {
    /// A message, now taken in.
    Message,
    /// The answer to a request: `accepted` or the reason it was refused.
    Reply(u32, String),
    /// The connection has ended.
    Ended,
}

impl Browser {
    async fn say(&mut self, message: Value) {
        self.socket
            .send(Message::text(message.to_string()))
            .await
            .unwrap();
    }

    /// Takes in the next message, waiting as long as it takes.
    async fn read(&mut self) -> Read {
        if self.ended {
            return Read::Ended;
        }
        loop {
            let frame = tokio::time::timeout(PATIENCE, self.socket.next()).await;
            let frame = frame.unwrap_or_else(|_| panic!("nothing came for {PATIENCE:?}"));
            match frame {
                Some(Ok(Message::Text(text))) => return self.take_in(&text),
                Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => {}
                Some(Ok(Message::Binary(_) | Message::Close(_)) | Err(_)) | None => {
                    self.ended = true;
                    return Read::Ended;
                }
            }
        }
    }

    fn take_in(&mut self, text: &str) -> Read {
        let message = serde_json::from_str(text).unwrap();
        if let Received::Screen(ToScreen::Reply { reference, outcome }) = message {
            let outcome = serde_json::to_value(outcome).unwrap();
            let reason = outcome["refused"]["reason"].as_str();
            if reference != CHECK {
                self.received.push(text.to_owned());
            }
            return Read::Reply(reference, reason.unwrap_or("accepted").to_owned());
        }
        self.received.push(text.to_owned());
        match message {
            Received::Screen(ToScreen::View(update)) => {
                self.lobby = None;
                self.lines
                    .truncate(usize::try_from(update.lines_before).unwrap());
                self.lines.extend(update.lines);
                self.texts.extend(update.texts);
                self.place = Some(update.place);
                self.view = Some(update.view);
            }
            Received::Screen(ToScreen::Room(room)) => self.room = Some(room),
            Received::Screen(ToScreen::Reply { .. }) => unreachable!("taken in above"),
            Received::Screen(ToScreen::Update { who }) => assert_eq!(who, Side::Screen),
            Received::Room(RoomMessage::Lobby(lobby)) => {
                self.view = None;
                self.lobby = Some(*lobby);
            }
            Received::Room(RoomMessage::Closed { reason, .. }) => self.closed = Some(reason),
            Received::Room(RoomMessage::Waiting { people }) => self.waiting = Some(people),
            Received::Room(RoomMessage::Narrators { people, .. }) => self.narrators = people,
            Received::Room(RoomMessage::Decided { by }) => self.decided.push(by.0),
            Received::Room(RoomMessage::Handed { reference, refused }) => {
                let refused = serde_json::to_value(refused).unwrap();
                return Read::Reply(reference, refused.as_str().unwrap_or("done").to_owned());
            }
            Received::Room(RoomMessage::Reported {
                reference,
                refused,
                report,
            }) => {
                assert_eq!(report.is_some(), refused.is_none());
                let refused = serde_json::to_value(refused).unwrap();
                let outcome = refused.as_str().unwrap_or("kept").to_owned();
                return Read::Reply(reference, outcome);
            }
            // Only moderators and a Narrator's lock bring these: `moderating.rs` tests them.
            Received::Room(RoomMessage::Told { .. } | RoomMessage::Locked { .. }) => {
                panic!("nobody was moderated here: {text}")
            }
            Received::Room(
                RoomMessage::Caption(_)
                | RoomMessage::Voice(_)
                | RoomMessage::VoicePass(_)
                | RoomMessage::VoiceRefused { .. },
            ) => {
                panic!("there's no voice server here: `voice.rs` tests that")
            }
            Received::Room(
                RoomMessage::Discord(_)
                | RoomMessage::DiscordServers(_)
                | RoomMessage::DiscordRefused { .. },
            ) => {
                panic!("there's no Discord bot here: `discord.rs` tests that")
            }
            Received::Room(RoomMessage::Blocked { .. }) => {
                panic!("nobody blocked anyone here: `guest_accounts.rs` tests that")
            }
            Received::Room(RoomMessage::Thanked { .. }) => {
                panic!("nobody thanked anyone here: `kudos.rs` tests that")
            }
            Received::Room(RoomMessage::Asks { .. }) => {
                panic!("these games have a Narrator: `by_rules.rs` tests asking to pause")
            }
            Received::Room(
                RoomMessage::Offered { .. }
                | RoomMessage::PutsRight { .. }
                | RoomMessage::Corrected(_),
            ) => panic!("these games have a Narrator: `gone_wrong.rs` tests the others"),
            // `chat.rs` tests these.
            Received::Room(
                RoomMessage::Chat(_)
                | RoomMessage::Channels { .. }
                | RoomMessage::SideRooms(_)
                | RoomMessage::Watching(_)
                | RoomMessage::Whispering { .. }
                | RoomMessage::Message(_)
                | RoomMessage::Edited(_)
                | RoomMessage::Reacted { .. }
                | RoomMessage::Unsaid { .. }
                | RoomMessage::Earlier { .. }
                | RoomMessage::Sent { .. },
            ) => {}
            // Only a room that relays an in-person game sends these: `relayed.rs` tests them.
            Received::Room(
                RoomMessage::Narrator { .. }
                | RoomMessage::Renamed { .. }
                | RoomMessage::Answer { .. }
                | RoomMessage::CatchUp { .. },
            ) => panic!("an online room sent {text}"),
        }
        Read::Message
    }

    /// Takes in everything the room had sent this connection when it read this connection's
    /// last message, and anything since. Waits for the answer to a check that changes nothing,
    /// for anyone: the Narrator can't end a deadline and nobody else can act, so the room only
    /// replies. A room takes its messages in turn, and a connection's arrive in order, so the
    /// reply comes after everything before it.
    ///
    /// Only for a connection the room keeps. Writing to one the server has closed can reset it,
    /// and lose what it was sent last: use [`Browser::ends`] for those.
    async fn settle(&mut self) {
        let check = json!({ "act": {
            "reference": CHECK,
            "action": { "time-up": { "deadline": "day-timer" } },
        } });
        self.say(check).await;
        loop {
            match self.read().await {
                Read::Message => {}
                Read::Reply(CHECK, _) => return,
                Read::Reply(reference, outcome) => panic!("an answer to {reference}: {outcome}"),
                Read::Ended => panic!("the connection ended: use `ends` if it should"),
            }
        }
    }

    /// Takes in everything up to the end of a connection the server ends. Heartbeats go on arriving
    /// if it doesn't, so the wait is for the end and not for the next message.
    async fn ends(&mut self) {
        let end = async {
            loop {
                match self.read().await {
                    Read::Message => {}
                    Read::Reply(reference, outcome) => {
                        panic!("an answer to {reference}: {outcome}")
                    }
                    Read::Ended => return,
                }
            }
        };
        let ended = tokio::time::timeout(PATIENCE, end).await;
        assert!(ended.is_ok(), "the server didn't end the connection");
    }

    /// Takes in messages until `done` holds. For what the room does by itself, such as ending a
    /// deadline or noticing a dropped connection, where there's no request to wait on.
    async fn until(&mut self, done: impl Fn(&Self) -> bool) {
        while !done(self) {
            match self.read().await {
                Read::Message => {}
                Read::Reply(reference, outcome) => panic!("an answer to {reference}: {outcome}"),
                Read::Ended => panic!("the connection ended"),
            }
        }
    }

    /// Sends something with a reference, and returns what became of it.
    async fn ask(&mut self, kind: &str, mut body: Value) -> String {
        self.references += 1;
        body["reference"] = json!(self.references);
        self.say(json!({ kind: body })).await;
        loop {
            match self.read().await {
                Read::Message => {}
                Read::Reply(reference, outcome) => {
                    assert_eq!(reference, self.references);
                    return outcome;
                }
                Read::Ended => panic!("the connection ended before an answer"),
            }
        }
    }

    async fn answer(&mut self, prompt: &Prompt, answer: Value) -> String {
        let answer = json!({ "prompt": prompt.id, "answer": answer });
        self.ask("answer", json!({ "answer": answer })).await
    }

    async fn report(&mut self, about: Value, words: &str) -> String {
        let body = json!({ "about": about, "category": "abuse", "words": words });
        self.ask("report", body).await
    }

    async fn act(&mut self, action: Value) -> String {
        self.ask("act", json!({ "action": action })).await
    }

    /// The prompts this browser's person can answer.
    fn prompts(&self) -> Vec<Prompt> {
        let view = self.view.as_ref().unwrap();
        match (&view.narrator, &view.you) {
            (Some(narrator), _) => narrator.prompts.clone(),
            (None, Some(you)) => you.prompts.clone(),
            (None, None) => Vec::new(),
        }
    }

    fn prompt(&self, label: &str) -> Prompt {
        let prompts = self.prompts();
        let found = prompts.iter().find(|p| p.label.as_str() == label);
        found
            .unwrap_or_else(|| panic!("no `{label}` in {prompts:?}"))
            .clone()
    }

    async fn tap(&mut self, label: &str) {
        self.settle().await;
        let prompt = self.prompt(label);
        assert_eq!(self.answer(&prompt, json!("acknowledge")).await, "accepted");
    }

    async fn pick(&mut self, label: &str, seat: usize) {
        self.settle().await;
        let prompt = self.prompt(label);
        let answer = json!({ "seats": [seat] });
        assert_eq!(self.answer(&prompt, answer).await, "accepted");
    }

    fn phase(&self) -> String {
        let phase = self.view.as_ref().unwrap().table.phase.clone();
        phase.map_or_else(String::new, |p| p.0.to_string())
    }

    fn connected(&self) -> Vec<bool> {
        let people = &self.room.as_ref().unwrap().people;
        people.iter().map(|p| p.connected).collect()
    }
}

/// A Narrator and five players, all connected. Each player's seat has the role at the same place
/// in [`ROLES`].
struct Game {
    narrator: Browser,
    players: Vec<Browser>,
    /// Everyone's way back in, the Narrator first.
    passes: Vec<Admission>,
}

impl Game {
    async fn lobby(server: &Server) -> Self {
        Self::lobby_aged(server, [ADULT; 5]).await
    }

    /// [`lobby`](Self::lobby), with the players these ages.
    async fn lobby_aged(server: &Server, ages: [u16; 5]) -> Self {
        let mut passes = vec![server.open("Nia").await];
        let mut players = Vec::new();
        for (name, age) in PLAYERS.into_iter().zip(ages) {
            let pass = server.join_aged(&passes[0].room.clone(), name, age).await;
            players.push(server.enter(&pass, None).await);
            passes.push(pass);
        }
        let narrator = server.enter(&passes[0], None).await;
        Self {
            narrator,
            players,
            passes,
        }
    }

    /// Takes in everything, on every browser, that follows from what any of them has sent. The
    /// first round makes sure the room has read everything each browser sent, the second that
    /// each has what came of it.
    async fn settle(&mut self) {
        for _ in 0..2 {
            self.narrator.settle().await;
            for player in &mut self.players {
                player.settle().await;
            }
        }
    }

    /// Starts and deals, and everyone has seen their role.
    async fn to_first_night(server: &Server) -> Self {
        Self::to_first_night_aged(server, [ADULT; 5]).await
    }

    /// [`to_first_night`](Self::to_first_night), with the players these ages.
    async fn to_first_night_aged(server: &Server, ages: [u16; 5]) -> Self {
        let mut game = Self::lobby_aged(server, ages).await;
        game.narrator.say(json!("start")).await;
        game.narrator.settle().await;
        for (seat, role) in ROLES.iter().enumerate() {
            let prompts = game.narrator.prompts();
            let id = format!("assign-{seat}");
            let prompt = prompts.into_iter().find(|p| p.id.0 == id).unwrap();
            let answer = json!({ "options": [role] });
            assert_eq!(game.narrator.answer(&prompt, answer).await, "accepted");
        }
        game.narrator.tap("reveal").await;
        for player in &mut game.players {
            player.tap("see-role").await;
        }
        game.settle().await;
        assert_eq!(game.narrator.phase(), "night");
        game
    }

    /// Plays on from the first night until the game is over: Fay dies in the night, and the
    /// werewolf is voted out the next day.
    async fn play_to_the_end(&mut self) {
        self.players[2].pick("night-choice", 1).await;
        self.narrator.tap("close-slot").await;
        self.players[0].pick("night-choice", 4).await;
        self.narrator.tap("close-slot").await;
        self.players[1].pick("night-choice", 0).await;
        self.settle().await;
        let prompts = self.narrator.prompts();
        let end = prompts
            .iter()
            .find(|p| ["close-slot", "end-night"].contains(&p.label.as_str()));
        let end = end.unwrap().label.to_string();
        self.narrator.tap(&end).await;
        self.settle().await;
        self.narrator.tap("advance").await;
        for (seat, player) in self.players.iter_mut().take(4).enumerate() {
            player.pick("vote", usize::from(seat == 0)).await;
        }
        self.settle().await;
        let table = &self.narrator.view.as_ref().unwrap().table;
        assert_eq!(table.status, Status::Ended);
    }

    /// Plays the first night with the fewest steps: nobody dies.
    async fn to_discussion(server: &Server) -> Self {
        let mut game = Self::to_first_night(server).await;
        for _ in 0..3 {
            game.narrator.settle().await;
            let prompts = game.narrator.prompts();
            let on = ["close-slot", "end-night"]
                .into_iter()
                .find(|label| prompts.iter().any(|p| p.label.as_str() == *label));
            game.narrator.tap(on.unwrap()).await;
        }
        game.settle().await;
        assert_eq!(game.narrator.phase(), "discussion");
        game
    }
}

async fn running(adjust: impl FnOnce(&mut Timing)) -> (Database, Server) {
    let database = database().await;
    let server = Server::start(&database.config, adjust).await;
    (database, server)
}

#[tokio::test]
async fn there_are_no_rooms_unless_the_instance_turns_them_on() {
    let config = config_with_database("postgres://nobody@127.0.0.1:1/none");
    assert_eq!(config.public.rooms.online, OnlineRooms::Off);
    let pool = db::connect_lazy(&config.database).unwrap();
    let valkey = hushfire_server::valkey::Valkey::connect_lazy(&config.valkey).unwrap();
    let state = AppState::new(pool, valkey, config.tenant, config.public);
    let room = "0".repeat(32);
    for path in [
        "/api/rooms".to_owned(),
        format!("/api/rooms/{room}/people"),
        format!("/rooms/{room}/ws"),
    ] {
        let (status, _) = post(&state, &path, joining("Ana", ADULT)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
}

#[tokio::test]
async fn a_whole_game_runs_and_each_browser_gets_only_its_own_view() {
    let (_database, server) = running(|_| {}).await;
    let mut game = Game::to_first_night(&server).await;
    // Every screen is told which game it's wording.
    for browser in game.players.iter().chain([&game.narrator]) {
        let room = browser.room.as_ref().unwrap();
        assert_eq!(room.game.as_deref(), Some("werewolf"));
    }

    // The protector's choice reaches the protector and the Narrator, and nobody else hears a thing.
    let before: Vec<usize> = game.players.iter().map(|p| p.received.len()).collect();
    game.players[2].pick("night-choice", 1).await;
    game.settle().await;
    for (seat, player) in game.players.iter().enumerate() {
        let heard = player.received.len() - before[seat];
        assert_eq!(heard > 0, seat == 2, "seat {seat} heard {heard}");
    }
    game.narrator.tap("close-slot").await;
    game.players[0].pick("night-choice", 4).await;
    game.narrator.tap("close-slot").await;
    game.players[1].pick("night-choice", 0).await;
    game.settle().await;
    // Fay is dead, and only the Narrator has been told.
    for player in &game.players {
        let table = &player.view.as_ref().unwrap().table;
        assert!(table.seats.iter().all(|s| s.alive));
    }
    let prompts = game.narrator.prompts();
    let end = prompts
        .iter()
        .find(|p| ["close-slot", "end-night"].contains(&p.label.as_str()));
    let end = end.unwrap().label.to_string();
    game.narrator.tap(&end).await;
    game.settle().await;
    for player in &game.players {
        assert!(!player.view.as_ref().unwrap().table.seats[4].alive);
    }

    game.narrator.tap("advance").await;
    for (seat, player) in game.players.iter_mut().take(4).enumerate() {
        player.pick("vote", usize::from(seat == 0)).await;
    }
    game.settle().await;
    for browser in game.players.iter().chain([&game.narrator]) {
        let table = &browser.view.as_ref().unwrap().table;
        assert_eq!(table.status, Status::Ended);
    }

    check_secrets(&game);

    // Everyone is told which of the room's games it is, and it's the same for all of them.
    let number = |browser: &Browser| browser.room.as_ref().unwrap().number;
    let first = number(&game.narrator);
    assert!(first.is_some());
    assert!(game.players.iter().all(|p| number(p) == first));

    // Everyone can play again, in the same room, where nobody holds a seat until it starts.
    game.narrator.say(json!("lobby")).await;
    game.settle().await;
    let held: i64 = sqlx::query_scalar("SELECT count(seat) FROM room_people")
        .fetch_one(&server.owner)
        .await
        .unwrap();
    assert_eq!(held, 0);
    let lobby = game.players[3].lobby.clone().unwrap();
    assert_eq!(lobby.players.len(), 5);
    assert!(lobby.players.iter().all(|p| p.connected));
    server.join(&game.passes[0].room, "Gus").await;
    game.narrator.say(json!("start")).await;
    game.settle().await;
    assert_eq!(game.players[0].view.as_ref().unwrap().table.seats.len(), 6);
    assert_ne!(number(&game.players[0]), first);
}

/// Nothing any player was sent, at any point, holds what only others may know.
fn check_secrets(game: &Game) {
    for (seat, player) in game.players.iter().enumerate() {
        for text in &player.received {
            let message: Value = serde_json::from_str(text).unwrap();
            let view = &message["view"]["view"];
            assert!(view["narrator"].is_null(), "seat {seat}: {text}");
            let told = view["you"]["told"].as_array();
            for item in told.into_iter().flatten() {
                let (about, fact) = (&item["about"]["seat"], item["fact"].as_str().unwrap());
                if fact == "role" {
                    assert_eq!(*about, json!(seat), "{text}");
                    assert_eq!(item["value"]["name"], ROLES[seat], "{text}");
                }
            }
        }
        // Nobody's key, their own included, is ever sent back.
        for pass in &game.passes {
            assert!(!player.received.concat().contains(&pass.key));
        }
    }
}

#[tokio::test]
async fn players_cant_act_for_anyone_else() {
    let (_database, server) = running(|_| {}).await;
    let mut game = Game::lobby(&server).await;
    // The lobby is the Narrator's.
    for request in [
        json!("start"),
        json!("close"),
        json!({ "remove": { "person": 2 } }),
        json!({ "move": { "person": 2, "to": 0 } }),
    ] {
        game.players[0].say(request).await;
    }
    // Neither can the Narrator be moved or removed, or a game start with a request nobody knows.
    game.narrator
        .say(json!({ "remove": { "person": 0 } }))
        .await;
    game.narrator.say(json!({ "shuffle": {} })).await;
    game.settle().await;
    let lobby = game.narrator.lobby.clone().unwrap();
    let names: Vec<&str> = lobby.players.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, PLAYERS);

    let mut game = Game::to_first_night(&server).await;
    let choice = game.players[2].prompt("night-choice");
    let answer = json!({
        "answer": { "prompt": choice.id, "forSeat": 2, "answer": { "seats": [1] } }
    });
    assert_ne!(game.players[0].ask("answer", answer).await, "accepted");
    for action in [
        json!("undo"),
        json!({ "set-alive": { "seat": 1, "alive": false } }),
        json!({ "set-role": { "seat": 0, "role": "villager", "tell": false } }),
    ] {
        assert_eq!(game.players[0].act(action).await, "not-allowed");
    }
    // Only the server ends a deadline.
    let end = json!({ "time-up": { "deadline": "day-timer" } });
    assert_eq!(game.narrator.act(end).await, "not-now");
    // A room's seats are its people's, so a seat joins only with someone in it.
    let empty = json!({ "join": { "after": 1 } });
    assert_eq!(game.narrator.act(empty).await, "not-now");
    for change in [
        json!({ "leave": { "seat": 1 } }),
        json!({ "move": { "seat": 1, "after": null } }),
    ] {
        assert_eq!(game.players[0].act(change).await, "not-allowed");
    }
    // The Narrator can answer for anyone, and correct.
    let dead = json!({ "set-alive": { "seat": 4, "alive": false } });
    assert_eq!(game.narrator.act(dead).await, "accepted");
    game.settle().await;
    assert!(!game.players[0].view.as_ref().unwrap().table.seats[4].alive);
}

#[tokio::test]
async fn a_game_carries_on_after_a_dropped_connection_and_a_restart() {
    let (database, server) = running(|_| {}).await;
    let mut game = Game::to_discussion(&server).await;

    // A dropped connection gets the whole view and only the lines it missed.
    let mut dee = game.players.remove(2);
    dee.socket.close(None).await.unwrap();
    game.narrator.tap("advance").await;
    game.settle().await;
    let back = server.enter(&game.passes[3], dee.place).await;
    let first = back.received.iter().find(|t| t.starts_with("{\"view\""));
    let update: Value = serde_json::from_str(first.unwrap()).unwrap();
    let missed = update["view"]["linesBefore"].as_u64().unwrap();
    assert_eq!(missed, dee.lines.len() as u64);
    assert_eq!(back.phase(), "voting");

    // Another server, with nothing but the database, has the same game.
    let other = Server::start(&database.config, |_| {}).await;
    for (pass, was) in game.passes.iter().zip([&game.narrator, &game.players[0]]) {
        let now = other.enter(pass, was.place).await;
        assert_eq!(now.view, was.view);
        assert_eq!(now.lines, was.lines);
    }
}

#[tokio::test]
async fn the_database_keeps_who_holds_each_seat() {
    let (database, server) = running(|_| {}).await;
    let game = Game::to_discussion(&server).await;
    let db = &server.owner;
    let seats: Vec<(String, Option<i32>)> =
        sqlx::query_as("SELECT name, seat FROM room_people ORDER BY person")
            .fetch_all(db)
            .await
            .unwrap();
    let expected = [
        ("Nia", None),
        ("Ana", Some(0)),
        ("Cai", Some(1)),
        ("Dee", Some(2)),
        ("Eli", Some(3)),
        ("Fay", Some(4)),
    ];
    let seats: Vec<(&str, Option<i32>)> = seats.iter().map(|(n, s)| (n.as_str(), *s)).collect();
    assert_eq!(seats, expected, "the Narrator holds no seat");

    // Where people sit in the lobby is no longer who holds which seat, once a game has begun.
    sqlx::query("UPDATE room_people SET place = 100 - place")
        .execute(db)
        .await
        .unwrap();
    let other = Server::start(&database.config, |_| {}).await;
    for (pass, was) in game.passes.iter().skip(1).zip(&game.players) {
        let now = other.enter(pass, was.place).await;
        let seat = |b: &Browser| b.view.as_ref().unwrap().you.as_ref().unwrap().seat;
        assert_eq!(seat(&now), seat(was));
    }
}

/// The names of the people at the table, by seat.
fn seated(browser: &Browser) -> Vec<(u16, &str)> {
    let people = &browser.room.as_ref().unwrap().people;
    people.iter().map(|p| (p.seat.0, p.name.as_str())).collect()
}

#[tokio::test]
async fn the_narrator_gives_a_gone_players_seat_and_what_it_knows_to_someone_waiting() {
    let (database, server) = running(|t| t.absence = Duration::from_millis(400)).await;
    let mut game = Game::to_discussion(&server).await;
    let room = game.passes[0].room.clone();
    let pass = server.join(&room, "Gus").await;
    let mut gus = server.enter(&pass, None).await;
    game.settle().await;
    let id = gus.waiting.as_ref().unwrap()[0].id;
    let you = |b: &Browser| b.view.as_ref().unwrap().you.clone();
    let cai = you(&game.players[1]).unwrap();
    assert_ne!(cai.told.len(), 0);
    let place = json!({ "person": id, "seat": 1 });

    // Not while Cai is connected, and never by a player.
    assert_eq!(
        game.narrator.ask("replace", place.clone()).await,
        "still-here"
    );
    drop(game.players.remove(1));
    game.players[0].until(|ana| !ana.connected()[1]).await;
    let refused = game.players[0].ask("replace", place.clone()).await;
    assert_eq!(refused, "not-allowed");
    gus.settle().await;
    assert_eq!(you(&gus), None);
    let nobody = json!({ "person": id.0 + 100, "seat": 1 });
    assert_eq!(game.narrator.ask("replace", nobody).await, "not-waiting");
    let nowhere = json!({ "person": id, "seat": 9 });
    assert_eq!(game.narrator.ask("replace", nowhere).await, "not-now");

    assert_eq!(game.narrator.ask("replace", place).await, "accepted");
    game.settle().await;
    gus.settle().await;
    assert_eq!(you(&gus), Some(cai.clone()), "Gus takes over all of it");
    for browser in game.players.iter().chain([&game.narrator, &gus]) {
        assert_eq!(seated(browser)[1], (1, "Gus"));
        assert_eq!(seated(browser).len(), 5);
        assert_eq!(waiting(browser), ["Cai"]);
    }

    // Cai comes back to the public table, and it's the same after a restart.
    let other = Server::start(&database.config, |_| {}).await;
    for server in [&server, &other] {
        let back = server.enter(&game.passes[2], None).await;
        assert_eq!(you(&back), None);
        let gus = server.enter(&pass, None).await;
        assert_eq!(you(&gus), Some(cai.clone()));
    }
}

/// The names of the people waiting to be seated.
fn waiting(browser: &Browser) -> Vec<&str> {
    let people = browser.waiting.as_deref().unwrap_or_default();
    people.iter().map(|p| p.name.as_str()).collect()
}

#[tokio::test]
async fn someone_who_joins_mid_game_waits_until_the_narrator_seats_them() {
    let (database, server) = running(|_| {}).await;
    let mut game = Game::to_discussion(&server).await;
    let room = game.passes[0].room.clone();
    let pass = server.join(&room, "Gus").await;
    let mut gus = server.enter(&pass, None).await;
    game.settle().await;

    // Waiting, Gus watches the public table and is asked nothing.
    let view = gus.view.clone().unwrap();
    assert!(view.you.is_none() && view.narrator.is_none());
    assert_eq!(view.table.seats.len(), 5);
    assert_eq!(seated(&gus).len(), 5);
    for browser in game.players.iter().chain([&game.narrator, &gus]) {
        assert_eq!(waiting(browser), ["Gus"]);
    }
    let id = gus.waiting.as_ref().unwrap()[0].id;

    // Only the Narrator seats people, and only someone waiting.
    let after_eli = json!({ "person": id, "after": 4 });
    assert_eq!(
        game.players[0].ask("seat", after_eli.clone()).await,
        "not-allowed"
    );
    let nobody = json!({ "person": id.0 + 100, "after": 4 });
    assert_eq!(game.narrator.ask("seat", nobody).await, "not-waiting");
    assert_eq!(
        game.narrator.ask("seat", after_eli.clone()).await,
        "accepted"
    );
    assert_eq!(game.narrator.ask("seat", after_eli).await, "not-waiting");
    game.settle().await;
    gus.settle().await;
    assert_eq!(gus.view.as_ref().unwrap().you.as_ref().unwrap().seat.0, 5);
    for browser in game.players.iter().chain([&game.narrator, &gus]) {
        assert_eq!(browser.view.as_ref().unwrap().table.seats.len(), 6);
        assert_eq!(seated(browser).last(), Some(&(5, "Gus")));
        assert_eq!(waiting(browser), [] as [&str; 0]);
    }

    // Another server, with nothing but the database, has Gus in his seat.
    let other = Server::start(&database.config, |_| {}).await;
    let back = other.enter(&pass, gus.place).await;
    assert_eq!(back.view.as_ref().unwrap().you.as_ref().unwrap().seat.0, 5);

    // Taken out of the game, Gus watches again and waits to be seated.
    let leave = json!({ "leave": { "seat": 5 } });
    assert_eq!(game.narrator.act(leave).await, "accepted");
    game.settle().await;
    gus.settle().await;
    let view = gus.view.clone().unwrap();
    assert!(view.you.is_none());
    assert_eq!(waiting(&gus), ["Gus"]);
    assert_eq!(seated(&game.players[0]).len(), 5);

    // Undoing that seats him again.
    assert_eq!(game.narrator.act(json!("undo")).await, "accepted");
    game.settle().await;
    gus.settle().await;
    assert_eq!(gus.view.as_ref().unwrap().you.as_ref().unwrap().seat.0, 5);
    assert_eq!(waiting(&gus), [] as [&str; 0]);
}

#[tokio::test]
async fn two_servers_cant_both_run_a_game() {
    let (database, first) = running(|_| {}).await;
    let mut game = Game::to_discussion(&first).await;
    let second = Server::start(&database.config, |_| {}).await;
    let mut elsewhere = second.enter(&game.passes[0], None).await;
    game.narrator.tap("advance").await;

    // The second server's copy is out of date, so its Narrator is sent away without an answer.
    let advance = elsewhere.prompt("advance");
    let body =
        json!({ "reference": 1, "answer": { "prompt": advance.id, "answer": "acknowledge" } });
    elsewhere.say(json!({ "answer": body })).await;
    let before = elsewhere.received.len();
    elsewhere.ends().await;
    assert_eq!(elsewhere.received.len(), before);
    // Coming back finds the game as it is.
    let back = second.enter(&game.passes[0], elsewhere.place).await;
    game.narrator.settle().await;
    assert_eq!(back.view, game.narrator.view);
}

#[tokio::test]
async fn who_drops_at_night_isnt_shown_until_morning() {
    let absence = Duration::from_millis(400);
    let (_database, server) = running(|t| t.absence = absence).await;
    let mut game = Game::to_first_night(&server).await;
    let eli = game.players.remove(3);
    drop(eli);
    let before = game.players[0].received.len();
    tokio::time::sleep(absence * 2).await;
    game.settle().await;
    assert_eq!(game.players[0].received.len(), before);
    assert_eq!(game.players[0].connected(), [true; 5]);

    for _ in 0..3 {
        game.narrator.settle().await;
        let last = game.narrator.prompts();
        let last = last.iter().any(|p| p.label.as_str() == "end-night");
        let label = if last { "end-night" } else { "close-slot" };
        game.narrator.tap(label).await;
    }
    game.settle().await;
    assert_eq!(game.players[0].connected(), [true, true, true, false, true]);

    // By day, a brief drop isn't shown, and coming back is.
    let ana = game.players.remove(0);
    drop(ana);
    let back = server.enter(&game.passes[1], None).await;
    assert!(back.connected()[0]);
    let _eli = server.enter(&game.passes[4], None).await;
    game.settle().await;
    assert_eq!(game.players[0].connected(), [true; 5]);
}

#[tokio::test]
async fn the_narrator_pauses_the_game_and_only_they_can() {
    let (_database, server) = running(|_| {}).await;
    let mut game = Game::to_discussion(&server).await;
    let refused = game.players[0].act(json!("pause")).await;
    assert_ne!(refused, "accepted");
    assert_eq!(game.narrator.act(json!("pause")).await, "accepted");
    game.settle().await;
    for browser in game.players.iter().chain([&game.narrator]) {
        let table = &browser.view.as_ref().unwrap().table;
        assert_eq!(table.paused, Some(name!("asked")));
        let ends = browser.room.clone().unwrap().deadlines;
        assert!(ends.is_empty(), "a paused timer has no end: {ends:?}");
    }
    assert_eq!(game.narrator.act(json!("resume")).await, "accepted");
    game.settle().await;
    let room = game.players[0].room.clone().unwrap();
    assert_eq!(room.deadlines.len(), 1);
}

#[tokio::test]
async fn a_game_pauses_when_its_narrator_is_gone_a_while_and_waits_for_them_to_carry_on() {
    let gone = Duration::from_millis(400);
    let (_database, server) = running(|t| t.narrator = gone).await;
    let Game {
        narrator,
        mut players,
        passes,
    } = Game::to_discussion(&server).await;
    drop(narrator);
    let paused = |browser: &Browser| browser.view.as_ref().unwrap().table.paused.clone();
    players[0].until(|ana| paused(ana).is_some()).await;
    assert_eq!(paused(&players[0]), Some(name!("narrator-away")));

    let mut narrator = server.enter(&passes[0], None).await;
    narrator.settle().await;
    assert_eq!(
        paused(&narrator),
        Some(name!("narrator-away")),
        "they say when"
    );
    assert_eq!(narrator.act(json!("resume")).await, "accepted");
    players[0].until(|ana| paused(ana).is_none()).await;

    // Being gone for less than that changes nothing.
    drop(narrator);
    let mut narrator = server.enter(&passes[0], None).await;
    tokio::time::sleep(gone * 2).await;
    narrator.settle().await;
    assert_eq!(paused(&narrator), None);
}

/// The names of those who run the game, the lead first.
fn runs(browser: &Browser) -> Vec<&str> {
    browser.narrators.iter().map(|p| p.name.as_str()).collect()
}

fn sees_all(browser: &Browser) -> bool {
    browser.view.as_ref().unwrap().narrator.is_some()
}

#[tokio::test]
async fn a_co_narrator_sees_everything_and_decides_but_only_the_lead_goes_back() {
    let (database, server) = running(|_| {}).await;
    let mut game = Game::to_discussion(&server).await;
    let pass = server.join(&game.passes[0].room.clone(), "Gus").await;
    let mut gus = server.enter(&pass, None).await;
    game.settle().await;
    let id = gus.waiting.as_ref().unwrap()[0].id;
    let help = |person: u16, helps: bool| json!({ "person": person, "helps": helps });

    // Only the lead asks someone, and never someone playing, who would see everyone's roles.
    assert_eq!(gus.ask("help", help(id.0, true)).await, "not-allowed");
    let ana = &mut game.players[0];
    assert_eq!(ana.ask("help", help(id.0, true)).await, "not-allowed");
    assert_eq!(game.narrator.ask("help", help(1, true)).await, "playing");
    assert_eq!(game.narrator.ask("help", help(99, true)).await, "not-here");
    gus.settle().await;
    assert!(!sees_all(&gus));
    assert_eq!(game.narrator.ask("help", help(id.0, true)).await, "done");
    game.settle().await;
    gus.settle().await;
    assert!(sees_all(&gus));
    for browser in game.players.iter().chain([&game.narrator, &gus]) {
        assert_eq!(runs(browser), ["Nia", "Gus"]);
        assert_eq!(waiting(browser), [] as [&str; 0]);
    }
    for player in &game.players {
        assert!(!sees_all(player));
    }

    // What one does, the other is told of, and nobody else is.
    assert_eq!(gus.act(json!("pause")).await, "accepted");
    game.settle().await;
    assert_eq!(game.narrator.decided, [id.0]);
    assert_eq!(gus.decided, [] as [u16; 0]);
    assert!(game.players.iter().all(|p| p.decided.is_empty()));

    // Going back, closing the room and handing over are the lead's.
    assert_eq!(gus.act(json!("undo")).await, "not-the-lead");
    let take = json!({ "to": { "person": id } });
    assert_eq!(gus.ask("hand-over", take).await, "still-here");
    let give = json!({ "to": { "seat": 0 } });
    assert_eq!(gus.ask("hand-over", give).await, "not-allowed");
    gus.say(json!("close")).await;
    gus.settle().await;
    assert_eq!(gus.closed, None);
    assert_eq!(gus.act(json!("resume")).await, "accepted");

    // It's kept over a restart, and they can stop.
    let other = Server::start(&database.config, |_| {}).await;
    assert!(sees_all(&other.enter(&pass, None).await));
    assert_eq!(gus.ask("help", help(id.0, false)).await, "done");
    game.settle().await;
    gus.settle().await;
    assert!(!sees_all(&gus));
    assert_eq!(runs(&gus), ["Nia"]);
    assert_eq!(waiting(&gus), ["Gus"]);
}

/// Who a browser was last told is Narrator 1, then Narrator 2.
fn two(browser: &Browser) -> Vec<u16> {
    let heard = browser.received.iter().rev();
    let mut told = heard.filter_map(|text| {
        let message: Value = serde_json::from_str(text).unwrap();
        message.get("narrators").cloned()
    });
    let people = told.next().and_then(|told| told.get("two").cloned());
    people.map_or_default(|two| serde_json::from_value(two).unwrap())
}

#[tokio::test]
async fn two_people_are_the_two_narrators_and_only_the_lead_changes_which() {
    let database = database().await;
    let mut config = database.config.clone();
    config.public.content.enabled_games = vec!["mistfall".to_owned()];
    let server = Server::start(&config, |_| {}).await;
    let mut game = Game::lobby(&server).await;
    let pass = server.join(&game.passes[0].room.clone(), "Gus").await;
    let mut gus = server.enter(&pass, None).await;
    let person = gus.lobby.as_ref().unwrap().you;
    let help = json!({ "person": person, "helps": true });
    assert_eq!(game.narrator.ask("help", help.clone()).await, "done");
    let be = |person: u16, narrator: &str| json!({ "person": person, "narrator": narrator });
    let to_two = be(0, "narrator-2");
    // There's nothing to be before the game has its two Narrators.
    assert_eq!(
        game.narrator.ask("play-narrator", to_two.clone()).await,
        "not-allowed"
    );
    game.narrator.say(json!("start")).await;
    game.narrator.settle().await;
    let roles = [
        "vigil-keeper",
        "wardwife",
        "mudlark",
        "mist-weaver",
        "corpse-candle",
    ];
    for (seat, role) in roles.iter().enumerate() {
        let id = format!("assign-{seat}");
        let prompts = game.narrator.prompts();
        let prompt = prompts.into_iter().find(|p| p.id.0 == id).unwrap();
        let answer = json!({ "options": [role] });
        assert_eq!(game.narrator.answer(&prompt, answer).await, "accepted");
    }
    game.narrator.tap("reveal").await;
    for player in &mut game.players {
        player.tap("see-role").await;
    }
    game.settle().await;
    gus.settle().await;
    // Everyone knows who's which, since players choose whom to ask.
    for browser in game.players.iter().chain([&game.narrator, &gus]) {
        assert_eq!(two(browser), [0, person.0]);
    }

    let refused = "not-allowed";
    assert_eq!(gus.ask("play-narrator", to_two.clone()).await, refused);
    let ana = &mut game.players[0];
    assert_eq!(ana.ask("play-narrator", to_two.clone()).await, refused);
    let player = be(1, "narrator-1");
    assert_eq!(game.narrator.ask("play-narrator", player).await, "not-here");
    assert_eq!(game.narrator.ask("play-narrator", to_two).await, "done");
    game.settle().await;
    assert_eq!(two(&game.players[0]), [person.0, 0]);

    // It's kept over a restart, and one person alone plays both again.
    let other = Server::start(&config, |_| {}).await;
    assert_eq!(two(&other.enter(&pass, None).await), [person.0, 0]);
    let stop = json!({ "person": person, "helps": false });
    assert_eq!(gus.ask("help", stop).await, "done");
    game.settle().await;
    assert_eq!(two(&game.players[0]), [0_u16; 0]);
}

#[tokio::test]
async fn going_back_to_a_step_is_the_leads_and_players_see_no_steps_or_reasons() {
    let (_database, server) = running(|_| {}).await;
    let mut game = Game::to_discussion(&server).await;
    let pass = server.join(&game.passes[0].room.clone(), "Gus").await;
    let mut gus = server.enter(&pass, None).await;
    gus.settle().await;
    let id = gus.waiting.as_ref().unwrap()[0].id;
    let help = json!({ "person": id, "helps": true });
    assert_eq!(game.narrator.ask("help", help).await, "done");
    let why = "I tapped the wrong name.";
    let dead = json!({ "set-alive": { "seat": 3, "alive": false } });
    let because = json!({ "because": { "action": dead, "why": why } });
    assert_eq!(game.narrator.act(because).await, "accepted");
    game.settle().await;
    gus.settle().await;
    let step = |browser: &Browser| browser.lines.iter().filter_map(|line| line.step).max();
    let last = step(&game.narrator).expect("the Narrator can go back to a step");
    assert_eq!(step(&gus), Some(last), "whoever helps sees them too");
    assert!(game.narrator.texts.values().any(|text| text == why));
    let knows = |player: &Browser| {
        let said = player.texts.values().any(|text| text == why);
        said || step(player).is_some() || player.view.as_ref().unwrap().narrator.is_some()
    };
    assert!(!game.players.iter().any(knows));

    let back = |confirmed: bool| json!({ "undo-to": { "to": last, "confirmed": confirmed } });
    assert_eq!(gus.act(back(true)).await, "not-the-lead");
    let hidden = json!({ "because": { "action": back(true), "why": why } });
    assert_ne!(gus.act(hidden).await, "accepted");
    assert_ne!(game.players[0].act(back(true)).await, "accepted");
    assert_eq!(game.narrator.act(back(false)).await, "needs-confirmation");
    assert_eq!(game.narrator.act(back(true)).await, "accepted");
    game.settle().await;
    let narrator = game.narrator.view.clone().unwrap().narrator.unwrap();
    assert!(narrator.back.is_some_and(|back| !back.said.is_empty()));
    assert!(!game.players.iter().any(knows));
    assert_eq!(gus.act(json!("play-again")).await, "not-the-lead");
}

#[tokio::test]
async fn a_player_given_the_lead_leaves_their_seat_and_sees_everything() {
    let (database, server) = running(|_| {}).await;
    let mut game = Game::to_discussion(&server).await;
    let fay = json!({ "to": { "seat": 4 } });
    assert_eq!(
        game.players[0].ask("hand-over", fay.clone()).await,
        "not-allowed"
    );
    assert_eq!(game.narrator.ask("hand-over", fay).await, "done");
    game.settle().await;
    for browser in game.players.iter().chain([&game.narrator]) {
        assert_eq!(runs(browser), ["Fay", "Nia"]);
    }
    assert!(sees_all(&game.narrator) && sees_all(&game.players[4]));
    assert!(!game.players[..4].iter().any(sees_all));
    let view = game.players[4].view.clone().unwrap();
    assert!(view.you.is_none(), "nobody runs a game they play in");
    assert_eq!(game.players[4].act(json!("undo")).await, "accepted");
    assert_eq!(game.narrator.act(json!("undo")).await, "not-the-lead");

    // Their seat is there for someone else, and what they were told in it isn't lost.
    let pass = server.join(&game.passes[0].room.clone(), "Gus").await;
    let mut gus = server.enter(&pass, None).await;
    game.settle().await;
    let id = gus.waiting.as_ref().unwrap()[0].id;
    let place = json!({ "person": id, "seat": 4 });
    assert_eq!(game.narrator.ask("replace", place).await, "accepted");
    gus.settle().await;
    assert_eq!(gus.view.as_ref().unwrap().you.as_ref().unwrap().seat.0, 4);

    // The audit log has it, and who did it.
    let logged: Vec<Value> = sqlx::query_scalar(
        "SELECT after FROM audit_log WHERE action = 'narrators-changed' ORDER BY entry",
    )
    .fetch_all(&server.owner)
    .await
    .unwrap();
    assert_eq!(logged, [json!({ "part": "lead" })]);
    let other = Server::start(&database.config, |_| {}).await;
    let back = other.enter(&game.passes[5], None).await;
    assert!(sees_all(&back) && runs(&back) == ["Fay", "Nia"]);
}

#[tokio::test]
async fn a_co_narrator_keeps_the_game_going_and_takes_over_once_the_lead_is_gone_a_while() {
    let (_database, server) = running(|t| t.narrator = Duration::from_millis(400)).await;
    let mut game = Game::lobby(&server).await;
    let help = json!({ "person": 1, "helps": true });
    assert_eq!(game.narrator.ask("help", help).await, "done");
    let pass = server.join(&game.passes[0].room.clone(), "Gus").await;
    let mut gus = server.enter(&pass, None).await;
    game.settle().await;
    let lobby = gus.lobby.as_ref().unwrap();
    let players: Vec<&str> = lobby.players.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(players, ["Cai", "Dee", "Eli", "Fay", "Gus"]);
    game.players[0].say(json!("start")).await;
    game.players[0].settle().await;
    assert!(game.players[0].view.is_none(), "only the lead starts");
    game.narrator.say(json!("start")).await;
    game.settle().await;
    gus.settle().await;
    assert!(sees_all(&game.players[0]));
    let Game {
        narrator,
        mut players,
        ..
    } = game;
    drop(narrator);
    let ana = &mut players[0];
    ana.until(|ana| !ana.narrators[0].connected).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    ana.settle().await;
    let paused = ana.view.as_ref().unwrap().table.paused.clone();
    assert_eq!(paused, None, "someone still runs the game");
    let cai = &mut players[1];
    let take = json!({ "to": { "person": 2 } });
    assert_eq!(cai.ask("hand-over", take).await, "not-allowed");
    assert!(!sees_all(cai));
    let ana = &mut players[0];
    let take = json!({ "to": { "person": 1 } });
    assert_eq!(ana.ask("hand-over", take).await, "done");
    ana.settle().await;
    assert_eq!(runs(ana), ["Ana", "Nia"]);
}

#[tokio::test]
async fn four_people_at_most_run_a_game() {
    let (_database, server) = running(|_| {}).await;
    let mut nia = Game::lobby(&server).await.narrator;
    let help = |person: u16| json!({ "person": person, "helps": true });
    for person in 1..=3 {
        assert_eq!(nia.ask("help", help(person)).await, "done");
    }
    assert_eq!(nia.ask("help", help(4)).await, "too-many");
    nia.settle().await;
    assert_eq!(runs(&nia).len(), 4);
}

#[tokio::test]
async fn deadlines_end_by_themselves_and_wait_for_a_server_that_was_down() {
    let (_database, server) = running(|t| t.idle = Duration::from_millis(50)).await;
    let game = Game::to_discussion(&server).await;
    let room = game.narrator.room.clone().unwrap();
    let (end, now) = (room.deadlines[0].ends_at, room.now);
    assert!((290..=300).contains(&(end - now)), "{room:?}");
    assert_eq!(
        game.players[1].room.clone().unwrap().deadlines,
        room.deadlines
    );
    let passes = game.passes.clone();
    drop(game);
    server.rooms_close().await;

    // Moves the whole game in time, as if the server had been down.
    let shift = |seconds: i64| {
        sqlx::query("UPDATE room_batches SET accepted_at = accepted_at + $1")
            .bind(seconds)
            .execute(&server.owner)
    };

    // The discussion ran out long ago, and everyone still gets a minute.
    shift(-100_000).await.unwrap();
    let ana = server.enter(&passes[1], None).await;
    let room = ana.room.clone().unwrap();
    assert_eq!(ana.phase(), "discussion");
    let left = room.deadlines[0].ends_at - room.now;
    assert!((55..=60).contains(&left), "{room:?}");
    drop(ana);
    server.rooms_close().await;

    // With a few seconds to go, it ends by itself.
    let soon = i64::from(room.now) + 10;
    shift(100_000 + soon - i64::from(end)).await.unwrap();
    let mut ana = server.enter(&passes[1], None).await;
    let voting = ana.until(|ana| ana.phase() == "voting");
    tokio::time::timeout(Duration::from_secs(90), voting)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_countdown_is_everyones_to_see_and_ends_by_itself_after_a_restart() {
    let (_database, server) = running(|t| t.idle = Duration::from_millis(50)).await;
    let mut game = Game::to_discussion(&server).await;
    game.narrator.settle().await;
    let kind = game.narrator.prompt("choice-kind");
    let answer = json!({ "options": ["countdown"] });
    assert_eq!(game.narrator.answer(&kind, answer).await, "accepted");
    game.narrator.settle().await;
    let who = game.narrator.prompt("choice-who");
    let answer = json!({ "seats": [0, 1, 2] });
    assert_eq!(game.narrator.answer(&who, answer).await, "accepted");
    game.settle().await;

    // Everyone is told when the countdown ends, beside the day's own deadline.
    let room = game.narrator.room.clone().unwrap();
    let ids: Vec<&str> = room.deadlines.iter().map(|d| d.id.0.as_str()).collect();
    assert_eq!(ids, ["choice-countdown", "day-timer"], "soonest first");
    let left = room.deadlines[0].ends_at - room.now;
    assert!((18..=20).contains(&left), "{room:?}");
    for player in &game.players {
        assert_eq!(player.room.clone().unwrap().deadlines, room.deadlines);
    }
    let passes = game.passes.clone();
    drop(game);
    server.rooms_close().await;

    // The server was down for most of the countdown, and ends it by itself once it's back.
    sqlx::query("UPDATE room_batches SET accepted_at = accepted_at - 17")
        .execute(&server.owner)
        .await
        .unwrap();
    let mut ana = server.enter(&passes[1], None).await;
    let revealed = |ana: &Browser| {
        ana.lines
            .iter()
            .any(|line| line.text.key.starts_with("pointing-"))
    };
    tokio::time::timeout(Duration::from_secs(60), ana.until(revealed))
        .await
        .unwrap();
    assert_eq!(ana.phase(), "discussion", "the day goes on");
    ana.settle().await;
    let ids: Vec<String> = ana
        .room
        .clone()
        .unwrap()
        .deadlines
        .iter()
        .map(|d| d.id.0.to_string())
        .collect();
    assert_eq!(ids, ["day-timer"]);
}

#[tokio::test]
async fn the_lobby_checks_names_and_keeps_its_order() {
    let (_database, server) = running(|_| {}).await;
    let nia = server.open("Nia").await;
    let people = people(&nia.room);
    for (name, status, reason) in [
        ("", StatusCode::BAD_REQUEST, "bad-name"),
        ("nia", StatusCode::CONFLICT, "name-taken"),
        // Drawn the same as the Narrator's name, and typed differently.
        ("\u{FF2E}ia", StatusCode::CONFLICT, "name-taken"),
        ("Nia\u{FE0F}", StatusCode::CONFLICT, "name-taken"),
    ] {
        let refused = server.post(&people, joining(name, ADULT)).await;
        assert_eq!(refused, (status, json!({ "reason": reason })));
    }
    let nowhere = format!("/api/rooms/{}/people", "0".repeat(32));
    for path in [nowhere.as_str(), "/api/rooms/table-1/people"] {
        let refused = server.post(path, joining("Ana", ADULT)).await;
        let reason = json!({ "reason": "not-found" });
        assert_eq!(refused, (StatusCode::NOT_FOUND, reason));
    }

    let mut passes = BTreeMap::new();
    for name in PLAYERS {
        passes.insert(name, server.join(&nia.room, name).await);
    }
    let mut narrator = server.enter(&nia, None).await;
    let mut dee = server.enter(&passes["Dee"], None).await;
    let mut eli = server.enter(&passes["Eli"], None).await;
    narrator
        .say(json!({ "move": { "person": 5, "to": 0 } }))
        .await;
    narrator.say(json!({ "remove": { "person": 3 } })).await;
    eli.say(json!("leave")).await;
    narrator.settle().await;
    dee.ends().await;
    eli.ends().await;
    assert_eq!(dee.closed, Some(Closed::Removed));
    assert_eq!(eli.closed, Some(Closed::Removed));
    // Their keys no longer work, and a game can't start with three.
    assert_eq!(
        server.enter(&passes["Dee"], None).await.closed,
        Some(Closed::NotFound)
    );
    narrator.say(json!("start")).await;
    narrator.settle().await;
    let lobby = narrator.lobby.clone().unwrap();
    let names: Vec<&str> = lobby.players.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Fay", "Ana", "Cai"]);

    let mut here = Vec::new();
    for name in ["Fay", "Ana", "Cai"] {
        here.push(server.enter(&passes[name], None).await);
    }
    for seat in 3..15 {
        let pass = server.join(&nia.room, &format!("Player {seat}")).await;
        here.push(server.enter(&pass, None).await);
    }
    let full = server.post(&people, joining("Zed", ADULT)).await;
    assert_eq!(full, (StatusCode::CONFLICT, json!({ "reason": "full" })));
    narrator.say(json!("start")).await;
    narrator.settle().await;
    // A game under way that's full has no seat for anyone else either.
    let late = server.post(&people, joining("Zed", ADULT)).await;
    assert_eq!(late, (StatusCode::CONFLICT, json!({ "reason": "full" })));
    let people_path = people;
    let people = narrator.room.clone().unwrap().people;
    assert_eq!(people[0].name, "Fay");
    assert_eq!(people.len(), 15);

    // Once a player has gone, someone can come in to take their place.
    drop(here.pop());
    let joined = async {
        while server.post(&people_path, joining("Zed", ADULT)).await.0 == StatusCode::CONFLICT {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(PATIENCE, joined).await.unwrap();
    let another = server.post(&people_path, joining("Yan", ADULT)).await;
    assert_eq!(another.0, StatusCode::CONFLICT);
}

#[tokio::test]
async fn closing_a_room_or_leaving_it_unused_deletes_everything_in_it() {
    let (_database, server) = running(|_| {}).await;
    let db = server.owner.clone();
    let rows = async || {
        let count = "SELECT (SELECT count(*) FROM rooms) + (SELECT count(*) FROM room_people)
             + (SELECT count(*) FROM room_games) + (SELECT count(*) FROM room_batches)
             + (SELECT count(*) FROM room_texts)";
        sqlx::query_scalar::<_, i64>(count)
            .fetch_one(&db)
            .await
            .unwrap()
    };
    let mut game = Game::to_discussion(&server).await;
    game.narrator.settle().await;
    let note = game.narrator.prompt("note");
    let answer = json!({ "text": "Nothing yet" });
    assert_eq!(game.narrator.answer(&note, answer).await, "accepted");
    assert!(rows().await > 10);

    // What's stored can't be used to get in, and the log names nobody.
    let keys: Vec<Vec<u8>> = sqlx::query_scalar("SELECT key_hash FROM room_people")
        .fetch_all(&db)
        .await
        .unwrap();
    for pass in &game.passes {
        assert!(keys.iter().all(|k| k != pass.key.as_bytes()));
    }
    let log: Vec<String> = sqlx::query_scalar("SELECT body FROM room_batches")
        .fetch_all(&db)
        .await
        .unwrap();
    for name in PLAYERS.iter().chain(&["Nia"]) {
        assert!(!log.concat().contains(name));
    }

    game.narrator.say(json!("close")).await;
    for browser in game.players.iter_mut().chain([&mut game.narrator]) {
        browser.ends().await;
    }
    assert_eq!(game.players[0].closed, Some(Closed::Ended));
    assert_eq!(rows().await, 0);

    let old = server.open("Nia").await;
    server.join(&old.room, "Ana").await;
    sqlx::query("UPDATE rooms SET active_at = now() - interval '31 days'")
        .execute(&db)
        .await
        .unwrap();
    server.open("Olu").await;
    assert_eq!(rows().await, 2);
}

#[tokio::test]
async fn strangers_and_bad_messages_get_nowhere() {
    let (_database, server) = running(|t| t.idle = Duration::from_millis(50)).await;
    let nia = server.open("Nia").await;
    let ana = server.join(&nia.room, "Ana").await;
    let elsewhere = server.open("Olu").await;

    // A key is for one room.
    let wrong = Admission {
        room: elsewhere.room.clone(),
        key: ana.key.clone(),
    };
    let nowhere = Admission {
        room: "table-1".to_owned(),
        key: ana.key.clone(),
    };
    for pass in [&wrong, &nowhere] {
        let browser = server.enter(pass, None).await;
        assert_eq!(browser.closed, Some(Closed::NotFound));
        assert_eq!(browser.received.len(), 1);
    }

    // Saying anything before who you are ends the connection.
    for first in [
        json!("start"),
        json!({ "hello": { "format": 1 } }),
        json!(7),
    ] {
        let mut browser = server.dial(&nia.room).await;
        browser.say(first).await;
        browser.ends().await;
        assert_eq!(browser.received, Vec::<String>::new());
    }

    // An old app is told to update, and nothing else.
    let mut old = server.dial(&nia.room).await;
    old.say(json!({ "enter": { "key": ana.key } })).await;
    old.say(json!({ "hello": { "format": 0 } })).await;
    old.ends().await;
    assert_eq!(old.received, [r#"{"update":{"who":"screen"}}"#]);

    // A message that's too long ends the connection, and the room carries on.
    let mut loud = server.enter(&ana, None).await;
    let _ = loud
        .socket
        .send(Message::text("x".repeat(MAX_MESSAGE_BYTES + 1)))
        .await;
    loud.ends().await;
    let mut narrator = server.enter(&nia, None).await;
    // The room hears of the end from the connection's own task, in its own time.
    narrator
        .until(|n| !n.lobby.as_ref().unwrap().players[0].connected)
        .await;
    drop(narrator);
    server.rooms_close().await;
}

#[tokio::test]
async fn one_person_can_only_hold_so_many_connections() {
    let (_database, server) = running(|_| {}).await;
    let nia = server.open("Nia").await;
    let mut first = server.enter(&nia, None).await;
    let mut others = Vec::new();
    for _ in 0..MAX_CONNECTIONS {
        others.push(server.enter(&nia, None).await);
    }
    // The oldest made room for the newest, and the rest still hear everything.
    let before = first.received.len();
    server.join(&nia.room, "Ana").await;
    first.ends().await;
    let heard = first.received[before..].concat();
    assert!(!heard.contains("Ana"), "{heard}");
    assert_eq!(first.closed, Some(Closed::Elsewhere));
    for other in &mut others {
        other.settle().await;
        assert_eq!(other.lobby.clone().unwrap().players.len(), 1);
    }
}

/// What a refused attempt to open or join a room gets back.
fn refusal(status: StatusCode, reason: &str) -> (StatusCode, Value) {
    (status, json!({ "reason": reason }))
}

/// Opens a room for `game`, or the instance's first if `None`, and returns its lobby.
async fn lobby_for(server: &Server, game: Option<&str>) -> Result<Lobby, (StatusCode, Value)> {
    let mut body = opening("Nia", ADULT, None);
    if let Some(game) = game {
        body["game"] = json!(game);
    }
    let (status, body) = server.post("/api/rooms", body).await;
    if status != StatusCode::CREATED {
        return Err((status, body));
    }
    let nia: Admission = serde_json::from_value(body).unwrap();
    Ok(server.enter(&nia, None).await.lobby.unwrap())
}

#[tokio::test]
async fn a_room_plays_a_game_the_instance_offers() {
    let database = database().await;
    // An instance that enables no games offers Folk Werewolf alone.
    let server = Server::start(&database.config, |_| {}).await;
    let lobby = lobby_for(&server, None).await.unwrap();
    assert_eq!(
        (lobby.game.as_str(), lobby.least, lobby.most),
        ("werewolf", 5, 15)
    );
    let not_here = refusal(StatusCode::BAD_REQUEST, "bad-game");
    for game in ["low-tide", "nonesuch"] {
        assert_eq!(lobby_for(&server, Some(game)).await.unwrap_err(), not_here);
    }

    // One that enables games offers them, the first unless the Narrator picks another.
    let mut config = database.config.clone();
    config.public.content.enabled_games = vec!["low-tide".to_owned(), "werewolf".to_owned()];
    let server = Server::start(&config, |_| {}).await;
    let lobby = lobby_for(&server, None).await.unwrap();
    assert_eq!(
        (lobby.game.as_str(), lobby.least, lobby.most),
        ("low-tide", 5, 10)
    );
    let lobby = lobby_for(&server, Some("werewolf")).await.unwrap();
    assert_eq!(lobby.game, "werewolf");
    assert_eq!(
        lobby_for(&server, Some("nonesuch")).await.unwrap_err(),
        not_here
    );
}

#[tokio::test]
async fn opening_a_room_asks_an_age_and_takes_a_rating() {
    let (_database, server) = running(|_| {}).await;
    let refused = refusal(StatusCode::FORBIDDEN, "refused");
    for age in [0, 5, 12] {
        let answer = server.post("/api/rooms", opening("Nia", age, None)).await;
        assert_eq!(answer, refused, "{age}");
    }
    let today = Month::now();
    for born in [
        json!({ "year": today.year, "month": 13 }),
        json!({ "year": today.year, "month": 0 }),
        json!({ "year": today.year + 1, "month": 1 }),
        json!({ "year": today.year - 121, "month": 1 }),
    ] {
        let body = json!({ "who": { "name": "Nia" }, "born": born });
        let answer = server.post("/api/rooms", body).await;
        assert_eq!(
            answer,
            refusal(StatusCode::BAD_REQUEST, "bad-date"),
            "{born}"
        );
    }
    let typed = json!({ "who": { "name": "Nia" }, "born": { "year": "2001", "month": 4 } });
    let answer = server.post("/api/rooms", typed).await;
    assert_eq!(answer.0, StatusCode::UNPROCESSABLE_ENTITY);
    // Teens only waits for the checklist, and an unknown rating is no rating.
    let teens = opening("Nia", 15, Some("teens-only"));
    let answer = server.post("/api/rooms", teens).await;
    assert_eq!(answer, refusal(StatusCode::BAD_REQUEST, "bad-audience"));
    let unknown = opening("Nia", ADULT, Some("everyone"));
    let answer = server.post("/api/rooms", unknown).await;
    assert_eq!(answer.0, StatusCode::UNPROCESSABLE_ENTITY);
    // Someone under 18 can't open a room for adults, and isn't told what the cut-off is.
    let teen = server
        .post("/api/rooms", opening("Nia", 17, Some("adults-only")))
        .await;
    assert_eq!(teen, refusal(StatusCode::FORBIDDEN, "audience"));

    // A guest room is mixed unless whoever opens it says otherwise, and everyone in it sees which.
    for (age, asked, rated) in [
        (13, None, Audience::Mixed),
        (ADULT, Some("mixed"), Audience::Mixed),
        (18, Some("adults-only"), Audience::AdultsOnly),
    ] {
        let (status, body) = server.post("/api/rooms", opening("Nia", age, asked)).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        let nia: Admission = serde_json::from_value(body).unwrap();
        let narrator = server.enter(&nia, None).await;
        assert_eq!(narrator.lobby.unwrap().audience, rated);
    }
}

#[tokio::test]
async fn joining_by_invite_link_checks_the_age_against_the_room() {
    let (_database, server) = running(|_| {}).await;
    let mixed = server.open("Nia").await;
    let (_, adults) = server
        .post("/api/rooms", opening("Olu", ADULT, Some("adults-only")))
        .await;
    let adults: Admission = serde_json::from_value(adults).unwrap();

    for age in [3, 12] {
        for room in [&mixed.room, &adults.room] {
            let answer = server.post(&people(room), joining("Kit", age)).await;
            assert_eq!(answer, refusal(StatusCode::FORBIDDEN, "refused"), "{age}");
        }
    }
    for age in [13, 15, 16, 17] {
        let answer = server
            .post(&people(&adults.room), joining("Kit", age))
            .await;
        assert_eq!(answer, refusal(StatusCode::FORBIDDEN, "audience"), "{age}");
    }
    let bad = json!({ "who": { "name": "Kit" }, "born": { "year": 2001, "month": 13 } });
    let answer = server.post(&people(&mixed.room), bad).await;
    assert_eq!(answer, refusal(StatusCode::BAD_REQUEST, "bad-date"));
    // Saying nothing about age isn't a way in for a guest.
    let silent = json!({ "who": { "name": "Kit" } });
    assert_eq!(
        server.post(&people(&mixed.room), silent).await,
        refusal(StatusCode::BAD_REQUEST, "bad-date")
    );

    for (age, name) in [
        (13, "Ana"),
        (15, "Cai"),
        (16, "Dee"),
        (17, "Eli"),
        (18, "Fay"),
    ] {
        server.join_aged(&mixed.room, name, age).await;
    }
    server.join_aged(&adults.room, "Gus", 18).await;
    let narrator = server.enter(&mixed, None).await;
    assert_eq!(narrator.lobby.unwrap().players.len(), 5);
}

/// The instance raises its minimum age to 16. People already let in under the old rule are checked
/// again when they come back, except in a game that's under way, which keeps its audience.
#[tokio::test]
async fn coming_back_checks_the_age_again() {
    let database = database().await;
    let before = Server::start(&database.config, |_| {}).await;
    let nia = before.open("Nia").await;
    let ana = before.join_aged(&nia.room, "Ana", 15).await;
    let ben = before.join_aged(&nia.room, "Ben", 16).await;
    let mut kept = before.enter(&ana, None).await;
    assert!(kept.lobby.is_some());
    kept.socket.close(None).await.unwrap();

    let mut stricter = database.config.clone();
    stricter.public.safety.minimum_age = MinimumAge::Sixteen;
    let after = Server::start(&stricter, |_| {}).await;
    let mut narrator = after.enter(&nia, None).await;
    let mut ben_back = after.enter(&ben, None).await;
    narrator.settle().await;
    let heard = narrator.received.len();

    // Rejoining, with the link and the key this device kept.
    let rejoin = after.enter(&ana, None).await;
    assert_eq!(rejoin.closed, Some(Closed::Refused));
    assert_eq!(rejoin.received.len(), 1);
    // Nobody else hears a thing, so nobody learns why.
    narrator.settle().await;
    ben_back.settle().await;
    assert_eq!(narrator.received.len(), heard);
    let lobby = narrator.lobby.clone().unwrap();
    assert!(!lobby.players[0].connected);
    // Joining again as someone new is checked too.
    let again = after.post(&people(&nia.room), joining("Ana 2", 15)).await;
    assert_eq!(again, refusal(StatusCode::FORBIDDEN, "refused"));

    // Reconnecting: a dropped connection comes back to the lobby only if the age still fits.
    drop(ben_back);
    let ben_back = after.enter(&ben, None).await;
    assert!(ben_back.lobby.is_some());
}

#[tokio::test]
async fn a_game_under_way_keeps_its_audience() {
    let database = database().await;
    let before = Server::start(&database.config, |_| {}).await;
    let nia = before.open("Nia").await;
    let mut passes = vec![nia.clone()];
    for (name, age) in PLAYERS.iter().zip([15, 30, 30, 30, 30]) {
        passes.push(before.join_aged(&nia.room, name, age).await);
    }
    let mut narrator = before.enter(&nia, None).await;
    let mut ana = before.enter(&passes[1], None).await;
    narrator.say(json!("start")).await;
    narrator.settle().await;
    ana.settle().await;
    let place = ana.place;
    drop(ana);

    let mut stricter = database.config.clone();
    stricter.public.safety.minimum_age = MinimumAge::Sixteen;
    let after = Server::start(&stricter, |_| {}).await;
    // Reconnecting mid-game, with what the screen already has.
    let back = after.enter(&passes[1], place).await;
    assert_eq!(back.closed, None);
    assert!(back.view.is_some());
}

/// Someone the stricter rule turned away is never seated: starting the next game takes them out of
/// the room, so their seat can't be empty all game, and their key can't get them into it.
#[tokio::test]
async fn a_new_game_seats_nobody_whose_age_no_longer_fits() {
    let database = database().await;
    let before = Server::start(&database.config, |_| {}).await;
    let nia = before.open("Nia").await;
    let mut passes = Vec::new();
    for (name, age) in PLAYERS.iter().zip([15, 30, 30, 30, 30]) {
        passes.push(before.join_aged(&nia.room, name, age).await);
    }

    let mut stricter = database.config.clone();
    stricter.public.safety.minimum_age = MinimumAge::Sixteen;
    let after = Server::start(&stricter, |_| {}).await;
    let mut narrator = after.enter(&nia, None).await;
    assert_eq!(
        after.enter(&passes[0], None).await.closed,
        Some(Closed::Refused)
    );
    narrator.settle().await;
    assert_eq!(narrator.lobby.as_ref().unwrap().players.len(), 5);

    // Four players are too few, so nothing starts, and the lobby shows who's left.
    narrator.say(json!("start")).await;
    narrator.settle().await;
    assert!(narrator.view.is_none());
    let lobby = narrator.lobby.clone().unwrap();
    let names: Vec<&str> = lobby.players.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, PLAYERS[1..]);
    assert_eq!(
        after.enter(&passes[0], None).await.closed,
        Some(Closed::NotFound)
    );

    after.join(&nia.room, "Gus").await;
    narrator.say(json!("start")).await;
    narrator.settle().await;
    assert_eq!(narrator.view.as_ref().unwrap().table.seats.len(), 5);
    assert_eq!(
        after.enter(&passes[0], None).await.closed,
        Some(Closed::NotFound)
    );
}

/// A game that kept its audience after the rule changed ends, and back in the lobby the rule
/// applies again: whoever it bars is sent away, and nobody else hears why.
#[tokio::test]
async fn back_in_the_lobby_the_age_is_checked_again() {
    let database = database().await;
    let before = Server::start(&database.config, |_| {}).await;
    let mut game = Game::to_first_night_aged(&before, [15, 30, 30, 30, 30]).await;
    game.play_to_the_end().await;
    let passes = game.passes.clone();
    drop(game);

    let mut stricter = database.config.clone();
    stricter.public.safety.minimum_age = MinimumAge::Sixteen;
    let after = Server::start(&stricter, |_| {}).await;
    let mut narrator = after.enter(&passes[0], None).await;
    let mut ana = after.enter(&passes[1], None).await;
    let mut cai = after.enter(&passes[2], None).await;
    assert_eq!(ana.closed, None);
    assert!(ana.view.is_some());

    narrator.say(json!("lobby")).await;
    narrator.settle().await;
    cai.settle().await;
    ana.ends().await;
    assert_eq!(ana.closed, Some(Closed::Refused));
    assert!(ana.lobby.is_none());
    for browser in [&narrator, &cai] {
        let lobby = browser.lobby.clone().unwrap();
        assert_eq!(lobby.players.len(), 5);
        assert!(!lobby.players[0].connected);
        assert!(lobby.players[1].connected);
    }
}

/// Raises the minimum age to 16 as the operator would, on another server of the same instance.
async fn raise_the_minimum_age(config: &InstanceConfig) {
    let elsewhere = hushfire_server::prepare(config).await.unwrap().rules;
    let stored = elsewhere.stored().await.unwrap();
    let settings = SafetySettings {
        minimum_age: MinimumAge::Sixteen,
        ..stored.settings
    };
    let operator = uuid::Uuid::from_u128(7);
    let changed = elsewhere.change(operator, stored.version, settings, false);
    changed.await.unwrap();
}

/// The rule changes while everyone is in the lobby. The next game goes by it, with no restart.
#[tokio::test]
async fn a_game_starts_by_the_rules_as_they_are_now() {
    let database = database().await;
    let server = Server::start(&database.config, |_| {}).await;
    let nia = server.open("Nia").await;
    for (name, age) in PLAYERS.iter().zip([15, 30, 30, 30, 30]) {
        server.join_aged(&nia.room, name, age).await;
    }
    server.join(&nia.room, "Gus").await;
    let mut narrator = server.enter(&nia, None).await;

    raise_the_minimum_age(&database.config).await;
    narrator.say(json!("start")).await;
    narrator.settle().await;
    let seats = &narrator.view.as_ref().unwrap().table.seats;
    assert_eq!(seats.len(), 5, "everyone but Ana");
}

/// The rule changes during a game, which keeps its audience. Back in the lobby it applies.
#[tokio::test]
async fn the_lobby_opens_again_by_the_rules_as_they_are_now() {
    let database = database().await;
    let server = Server::start(&database.config, |_| {}).await;
    let mut game = Game::to_first_night_aged(&server, [15, 30, 30, 30, 30]).await;
    raise_the_minimum_age(&database.config).await;
    game.play_to_the_end().await;
    let passes = game.passes.clone();
    drop(game);

    let mut narrator = server.enter(&passes[0], None).await;
    let mut ana = server.enter(&passes[1], None).await;
    assert_eq!(ana.closed, None);
    narrator.say(json!("lobby")).await;
    ana.ends().await;
    assert_eq!(ana.closed, Some(Closed::Refused));
}

#[tokio::test]
async fn nobody_is_told_anyone_elses_age_and_only_the_band_is_kept() {
    let (_database, server) = running(|_| {}).await;
    let ages = [13, 15, 16, 17, 40];
    let (_, body) = server.post("/api/rooms", opening("Nia", 19, None)).await;
    let nia: Admission = serde_json::from_value(body).unwrap();
    let mut passes = vec![nia.clone()];
    let mut players = Vec::new();
    for (name, age) in PLAYERS.iter().zip(ages) {
        let pass = server.join_aged(&nia.room, name, age).await;
        players.push(server.enter(&pass, None).await);
        passes.push(pass);
    }
    let narrator = server.enter(&nia, None).await;
    let mut game = Game {
        narrator,
        players,
        passes,
    };
    game.narrator.say(json!("start")).await;
    game.settle().await;
    game.narrator.say(json!("lobby")).await;
    game.settle().await;

    // No message to anyone, the Narrator included, holds a band, how an age was given, or a year
    // anyone was born in.
    let today = Month::now();
    let years: Vec<String> = ages
        .iter()
        .chain(&[19])
        .map(|age| (today.year - age - 1).to_string())
        .collect();
    for browser in game.players.iter().chain([&game.narrator]) {
        let heard = browser.received.concat();
        assert_ne!(heard, "");
        for secret in ["13-15", "16-17", "18+", "band", "declared", "born"] {
            assert!(!heard.contains(secret), "`{secret}` in {heard}");
        }
        for year in &years {
            assert!(!holds_word(&heard, year), "`{year}` in {heard}");
        }
    }

    // The database keeps the band and that it was declared, and nothing more about age.
    let db = &server.owner;
    let kept: Vec<(String, String, String)> =
        sqlx::query_as("SELECT name, age_band, age_given FROM room_people ORDER BY person")
            .fetch_all(db)
            .await
            .unwrap();
    let expected = [
        ("Nia", "18+"),
        ("Ana", "13-15"),
        ("Cai", "13-15"),
        ("Dee", "16-17"),
        ("Eli", "16-17"),
        ("Fay", "18+"),
    ];
    let kept: Vec<(&str, &str, &str)> = kept
        .iter()
        .map(|(n, b, g)| (n.as_str(), b.as_str(), g.as_str()))
        .collect();
    let expected: Vec<(&str, &str, &str)> =
        expected.iter().map(|(n, b)| (*n, *b, "declared")).collect();
    assert_eq!(kept, expected);
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT column_name::text FROM information_schema.columns
         WHERE table_name IN ('rooms', 'room_people', 'room_games', 'room_batches')",
    )
    .fetch_all(db)
    .await
    .unwrap();
    for column in &columns {
        assert!(
            !["born", "birth", "year", "month", "dob"]
                .iter()
                .any(|word| column.contains(word)),
            "{column}"
        );
    }
    let stored: Vec<String> = sqlx::query_scalar(
        "SELECT concat_ws(' ', r::text, p::text) FROM rooms r JOIN room_people p ON p.room = r.id",
    )
    .fetch_all(db)
    .await
    .unwrap();
    for year in &years {
        let stored = stored.concat();
        assert!(!holds_word(&stored, year), "`{year}` in {stored}");
    }
}

/// Whether `text` holds `word` on its own, and not inside a longer run of letters and digits. A
/// year can turn up by chance inside a random number, such as a view's edition, or a key's hash.
fn holds_word(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|run| run == word)
}

#[tokio::test]
async fn a_narrators_note_is_kept_apart_from_the_log_and_shown_only_to_them() {
    let (database, server) = running(|_| {}).await;
    let db = server.owner.clone();
    let mut game = Game::to_discussion(&server).await;
    game.narrator.settle().await;
    let note = game.narrator.prompt("note");
    let answer = json!({ "text": "Dee hesitated" });
    assert_eq!(game.narrator.answer(&note, answer).await, "accepted");
    game.settle().await;

    let words = BTreeMap::from([(noted(&game.narrator), "Dee hesitated".to_owned())]);
    assert_eq!(game.narrator.texts, words);
    for player in &game.players {
        assert!(player.texts.is_empty());
        assert!(!player.received.concat().contains("hesitated"));
        assert!(player.prompts().iter().all(|p| p.label.as_str() != "note"));
    }

    // The words are kept beside the log, never in it.
    let log: Vec<String> = sqlx::query_scalar("SELECT body FROM room_batches")
        .fetch_all(&db)
        .await
        .unwrap();
    assert!(!log.concat().contains("hesitated"));
    let kept: Vec<String> = sqlx::query_scalar("SELECT words FROM room_texts")
        .fetch_all(&db)
        .await
        .unwrap();
    assert_eq!(kept, ["Dee hesitated"]);

    // A player can't write one, even by sending the Narrator's prompt.
    let refused = game.players[0].answer(&note, json!({ "text": "x" })).await;
    assert_ne!(refused, "accepted");
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM room_texts")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(kept, 1);

    // Another server, with nothing but the database, shows the same words.
    let other = Server::start(&database.config, |_| {}).await;
    let back = other.enter(&game.passes[0], None).await;
    assert_eq!(back.texts, words);

    // Thirty days after they were written, the words are gone, and only they are.
    sqlx::query("UPDATE room_texts SET written_at = written_at - 30 * 86400 - 1")
        .execute(&db)
        .await
        .unwrap();
    let third = Server::start(&database.config, |_| {}).await;
    third.open("Olu").await;
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM room_texts")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(kept, 0);
    let back = third.enter(&game.passes[0], None).await;
    assert!(back.texts.is_empty());
    assert_eq!(noted(&back), words.keys().next().unwrap().clone());
}

/// The text the last note in a browser's story names.
fn noted(browser: &Browser) -> String {
    let line = browser.lines.iter().rev().find(|l| l.text.key == "noted");
    let words = line.unwrap().text.details.get(&name!("words"));
    match words {
        Some(Detail::FreeText(id)) => id.clone(),
        other => panic!("{other:?}"),
    }
}

/// The reports made, oldest first: the reporter's and the reported person's numbers, the game, the
/// words and the evidence.
type Kept = (Option<i32>, Option<i32>, Option<i32>, String, Value);

async fn reports(server: &Server) -> Vec<Kept> {
    sqlx::query_as(
        "SELECT reporter_person, subject_person, game, words, evidence FROM reports
         ORDER BY created_at",
    )
    .fetch_all(&server.owner)
    .await
    .unwrap()
}

/// Every secret of the first night is in the game when these are made, and each report's evidence
/// has exactly what its reporter's own screen does.
#[tokio::test]
async fn a_report_keeps_what_the_reporter_could_see_and_tells_nobody_else() {
    let (_database, server) = running(|_| {}).await;
    let mut game = Game::to_first_night(&server).await;
    // Someone waiting for a seat has only the public view.
    let gus = server.join(&game.passes[0].room, "Gus").await;
    let mut gus = server.enter(&gus, None).await;
    game.settle().await;
    let count = |game: &Game| -> Vec<usize> {
        let everyone = game.players.iter().chain([&game.narrator]);
        everyone.map(|b| b.received.len()).collect()
    };
    let before = count(&game);

    // Cai, the seer, reports Ana, the werewolf, by her seat. Gus reports Cai, and the Narrator Gus.
    let words = "Kept shouting at me.";
    assert_eq!(
        game.players[1].report(json!({ "seat": 0 }), words).await,
        "kept"
    );
    assert_eq!(gus.report(json!({ "seat": 1 }), "").await, "kept");
    assert_eq!(
        game.narrator.report(json!({ "person": 6 }), "").await,
        "kept"
    );
    game.settle().await;
    let mut after = count(&game);
    // Only the reporter's own answer.
    after[1] -= 1;
    after[5] -= 1;
    assert_eq!(after, before, "nobody else hears of a report");

    let made = reports(&server).await;
    let who: Vec<_> = made.iter().map(|r| (r.0, r.1, r.2)).collect();
    let first = Some(1);
    assert_eq!(
        who,
        [
            (Some(2), Some(1), first),
            (Some(6), Some(2), first),
            (Some(0), Some(6), first)
        ]
    );
    assert_eq!(made[0].3, words);
    for ((.., evidence), reporter) in made.iter().zip([&game.players[1], &gus, &game.narrator]) {
        let screen = &evidence["screen"];
        let seen = serde_json::to_value(reporter.view.as_ref().unwrap()).unwrap();
        assert_eq!(screen["view"], seen);
        let lines = serde_json::to_value(&reporter.lines).unwrap();
        assert_eq!(screen["lines"], lines);
        assert_eq!(evidence["room"]["people"].as_array().unwrap().len(), 5);
    }
    assert!(made[0].4["screen"]["view"].get("narrator").is_none());
    assert!(made[1].4["screen"]["view"].get("you").is_none());
    assert_eq!(made[0].4["reported"]["name"], "Ana");
    assert_eq!(made[0].4["reported"]["seat"], 0);
}

#[tokio::test]
async fn anyone_in_the_lobby_can_report_anyone_else_a_few_times() {
    let (_database, server) = running(|_| {}).await;
    let mut game = Game::lobby(&server).await;
    let ana = &mut game.players[0];
    // The Narrator is person 0. Nobody else is told, and the lobby is what Ana saw.
    assert_eq!(ana.report(json!({ "person": 0 }), "").await, "kept");
    let made = reports(&server).await;
    assert_eq!(made[0].2, None, "no game yet");
    let seen = serde_json::to_value(ana.lobby.as_ref().unwrap()).unwrap();
    assert_eq!(made[0].4["lobby"], seen);
    assert!(made[0].4.get("screen").is_none());

    for (about, why) in [
        (json!({ "person": 1 }), "herself"),
        (json!({ "person": 40 }), "nobody"),
        (json!({ "seat": 0 }), "no game has seats"),
    ] {
        assert_eq!(ana.report(about, "").await, "not-here", "{why}");
    }
    let about = json!({ "person": 2 });
    // The longest there can be, in characters that take the most room.
    let longest = "🐺".repeat(1000);
    assert_eq!(ana.report(about.clone(), &longest).await, "kept");
    let longer = "x".repeat(1001);
    assert_eq!(ana.report(about.clone(), &longer).await, "too-long");
    for _ in 2..10 {
        assert_eq!(ana.report(about.clone(), "").await, "kept");
    }
    assert_eq!(ana.report(about.clone(), "").await, "too-many");
    // Only hers count.
    assert_eq!(game.players[2].report(about, "").await, "kept");
    assert_eq!(reports(&server).await.len(), 11);
}

/// A report that can't be kept says so, and the room carries on.
#[tokio::test]
async fn a_report_that_cant_be_kept_is_refused_and_the_room_goes_on() {
    let (_database, server) = running(|_| {}).await;
    let mut game = Game::lobby(&server).await;
    sqlx::raw_sql("ALTER TABLE reports RENAME TO reports_gone")
        .execute(&server.owner)
        .await
        .unwrap();
    let outcome = game.players[0].report(json!({ "person": 2 }), "").await;
    assert_eq!(outcome, "unavailable");
    game.settle().await;
}

/// A moderator can read a whole game once it's over, and before then only if it's urgent.
#[tokio::test]
async fn a_whole_game_can_be_read_once_its_over() {
    let (_database, server) = running(|_| {}).await;
    let mut game = Game::to_first_night(&server).await;
    let id: RoomId = game.passes[0].room.parse().unwrap();
    let read = |number, urgent| server.state.rooms.record(&id, number, urgent);
    assert!(matches!(read(1, false).await.unwrap(), Record::Playing));
    assert!(matches!(read(1, true).await.unwrap(), Record::Open(_)));
    assert!(matches!(read(2, true).await.unwrap(), Record::Gone));
    game.play_to_the_end().await;
    let Record::Open(screen) = read(1, false).await.unwrap() else {
        panic!("it's over");
    };
    assert_eq!(&screen.view, game.narrator.view.as_ref().unwrap());
    // Back in the lobby, it can still be read.
    game.narrator.say(json!("lobby")).await;
    game.narrator.until(|b| b.lobby.is_some()).await;
    assert!(matches!(read(1, false).await.unwrap(), Record::Open(_)));
}
