//! Voice in rooms ([ADR 0106](../../../docs/adr/0106-two-tracks-each.md)), from several browsers' side of the
//! connection, against a real Postgres and Valkey (Docker must be running, unless `pnpm check` shares them): what
//! each app is told to do, and that a private talk tells nobody else anything.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

#[path = "common/team.rs"]
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod team;

use std::time::Duration;

use axum::extract::{Json, Path};
use axum::http::{Method, StatusCode};
use axum::routing::post;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hushfire_server::config::{SafetyConfig, Secret, VoiceConfig};
use hushfire_server::moderation::Role;
use hushfire_server::safety::Preset;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

use team::*;

/// What each player is dealt, by seat. A player's screen, and their number in the room, is their seat's and one.
const ROLES: [&str; 5] = ["werewolf", "seer", "protector", "hunter", "villager"];
const NARRATOR: usize = 0;
const WOLF: usize = 1;
const SEER: usize = 2;
const DEE: usize = 3;

/// A voice server that notes who it's told to put out.
async fn livekit() -> (VoiceConfig, mpsc::UnboundedReceiver<String>) {
    let (told, notes) = mpsc::unbounded_channel();
    let ask = move |Path(method): Path<String>, Json(body): Json<Value>| async move {
        if method == "RemoveParticipant" {
            let who = body["identity"].as_str().unwrap().to_owned();
            told.send(who).unwrap();
        }
        Json(json!({}))
    };
    let app = axum::Router::new().route("/twirp/livekit.RoomService/{method}", post(ask));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await });
    let config = VoiceConfig {
        url: "ws://localhost:7880".parse().unwrap(),
        api_url: format!("http://{address}").parse().unwrap(),
        api_key: "key".to_owned(),
        api_secret: Secret::new("only for these tests"),
    };
    (config, notes)
}

async fn with_voice() -> (Server, mpsc::UnboundedReceiver<String>) {
    let (voice, notes) = livekit().await;
    let server = Server::start_with(|config| config.voice = Some(Box::new(voice))).await;
    (server, notes)
}

impl Table {
    /// Takes in everything that follows from what anyone has sent.
    async fn settle(&mut self) {
        for _ in 0..2 {
            for screen in &mut self.screens {
                screen.settle().await;
            }
        }
    }

    async fn answer(&mut self, who: usize, prompt: &str, answer: Value) {
        let screen = &mut self.screens[who];
        let view = &screen.last("view").unwrap()["view"];
        let prompts = view["narrator"]["prompts"].as_array();
        let mut prompts = prompts
            .or(view["you"]["prompts"].as_array())
            .unwrap()
            .iter();
        let named = prompts.find(|p| p["id"] == prompt || p["label"] == prompt);
        let id = named.unwrap_or_else(|| panic!("no `{prompt}`"))["id"].clone();
        let answer = json!({ "prompt": id, "answer": answer });
        screen
            .say(&json!({ "answer": { "reference": 7, "answer": answer } }))
            .await;
        while screen.read().await.unwrap()["reply"]["reference"] != 7 {}
        self.settle().await;
    }

    /// Goes on to the first night, with everyone's role seen.
    async fn reach_night(&mut self) {
        self.settle().await;
        for (seat, role) in ROLES.iter().enumerate() {
            let dealt = json!({ "options": [role] });
            self.answer(NARRATOR, &format!("assign-{seat}"), dealt)
                .await;
        }
        self.answer(NARRATOR, "reveal", json!("acknowledge")).await;
        for player in 1..=5 {
            self.answer(player, "see-role", json!("acknowledge")).await;
        }
    }

    async fn voice(&mut self, who: usize, ask: Value) {
        self.screens[who].say(&json!({ "voice": ask })).await;
        self.settle().await;
    }

    /// Everyone comes into voice.
    async fn all_join(&mut self) {
        for who in 0..self.screens.len() {
            self.voice(who, json!("join")).await;
        }
    }

    async fn go(&mut self, to: Value) {
        self.voice(NARRATOR, json!({ "go": { "to": to } })).await;
    }

    /// What someone's app was last told to do.
    fn route(&self, who: usize) -> Value {
        self.screens[who].last("voice").unwrap()["route"].clone()
    }

    fn sent(&self) -> Vec<usize> {
        self.screens.iter().map(|s| s.heard.len()).collect()
    }

    /// Who's been sent anything since.
    fn told_since(&self, before: &[usize]) -> Vec<usize> {
        let now = self.sent();
        (0..now.len())
            .filter(|who| now[*who] != before[*who])
            .collect()
    }
}

#[tokio::test]
async fn a_room_has_no_voice_without_a_voice_server() {
    let server = Server::start().await;
    let mut table = server.lobby().await;
    table.voice(WOLF, json!("join")).await;
    let refused = table.screens[WOLF].last("voice-refused").unwrap();
    assert_eq!(refused, json!({ "reason": "not-here" }));
    assert!(table.screens.iter().all(|s| s.last("voice").is_none()));
}

#[tokio::test]
async fn whoever_joins_gets_a_pass_and_is_heard_by_those_in_voice() {
    let (server, _) = with_voice().await;
    let mut table = server.lobby().await;
    table.settle().await;
    table.voice(WOLF, json!("join")).await;
    table.voice(SEER, json!("join")).await;
    let pass = table.screens[SEER].last("voice-pass").unwrap();
    assert_eq!(pass["url"], "ws://localhost:7880/");
    assert!(table.screens[DEE].last("voice-pass").is_none());
    let route = json!({
        "mic": "square", "square": [1], "private": [], "from_square": [1], "from_private": [],
    });
    let seer = table.screens[SEER].last("voice").unwrap();
    let people = json!([{ "id": 1, "name": "Ana" }, { "id": 2, "name": "Cai" }]);
    let rules = json!({ "hold": false, "cameras": false });
    let everything = json!({ "people": people, "route": route, "rules": rules, "may": "talk" });
    assert_eq!(seer, everything);
    // Everyone else in the room is told only who's in it.
    let dee = table.screens[DEE].last("voice").unwrap();
    assert_eq!(
        dee,
        json!({ "people": people, "rules": rules, "may": "talk" })
    );

    table.voice(SEER, json!("leave")).await;
    assert_eq!(table.route(SEER), Value::Null);
    assert_eq!(table.route(WOLF)["square"], json!([]));
}

#[tokio::test]
async fn a_private_talk_tells_nobody_else_anything() {
    let (server, _) = with_voice().await;
    let mut table = server.playing().await;
    table.all_join().await;
    table.reach_night().await;

    // At night the werewolves can talk, and the others are all told the same.
    assert_eq!(table.route(WOLF)["mic"], "private");
    assert_eq!(table.route(WOLF)["channel"], json!({ "id": "werewolves" }));
    for who in [SEER, DEE, 4, 5] {
        let route = table.route(who);
        assert_eq!(
            (&route["mic"], &route["from_private"]),
            (&json!("off"), &json!([]))
        );
        // The Narrator is the only one anyone hears in the square at night.
        assert_eq!(route["from_square"], json!([0]));
    }

    // The Narrator joins the werewolf, and then wakes Dee.
    let before = table.sent();
    table.go(json!({ "id": "werewolves" })).await;
    assert_eq!(table.told_since(&before), [NARRATOR, WOLF]);
    assert_eq!(table.route(WOLF)["private"], json!([0]));
    assert_eq!(table.route(NARRATOR)["from_private"], json!([1]));
    let before = table.sent();
    table.go(json!({ "id": "narrator", "line": 2 })).await;
    assert_eq!(table.told_since(&before), [NARRATOR, WOLF, DEE]);
    let dee = table.route(DEE);
    assert_eq!(
        (&dee["mic"], &dee["from_private"]),
        (&json!("private"), &json!([0]))
    );
    // Dee still hears the square, and the square's lists haven't changed.
    assert_eq!(
        (&dee["from_square"], &dee["square"]),
        (&json!([0]), &json!([0, 1, 2, 4, 5]))
    );
    assert_eq!(table.route(NARRATOR)["mic"], "private");

    // Several players at once, in a talk the Narrator has started.
    let talk = json!({ "talk": { "seats": [1, 3], "on": true } });
    table.screens[NARRATOR].say(&talk).await;
    table.settle().await;
    let before = table.sent();
    table.go(json!({ "among": [1, 3] })).await;
    assert_eq!(table.told_since(&before), [NARRATOR, SEER, DEE, 4]);
    assert_eq!(table.route(SEER)["from_private"], json!([0, 4]));
    let before = table.sent();
    table.go(Value::Null).await;
    assert_eq!(table.told_since(&before), [NARRATOR, SEER, 4]);
    assert_eq!(table.route(NARRATOR)["mic"], "square");
}

#[tokio::test]
async fn only_the_narrator_can_go_to_a_channel_they_choose() {
    let (server, _) = with_voice().await;
    let mut table = server.playing().await;
    table.all_join().await;
    table.reach_night().await;
    let before = table.sent();
    let go = json!({ "go": { "to": { "id": "werewolves" } } });
    table.voice(SEER, go).await;
    assert_eq!(table.told_since(&before), Vec::<usize>::new());
}

/// A game where the first player, who'll be the werewolf, is 15 and everyone else is an adult.
async fn with_a_minor(server: &Server) -> Table {
    let mut seats = vec![server.open("Nia").await];
    let mut teen = born();
    teen.year += 16;
    let who = json!({ "who": { "name": "Ana" }, "born": teen });
    let path = format!("/api/rooms/{}/people", seats[0].room);
    let (status, body) = server.stranger(Method::POST, &path, who).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    seats.push(serde_json::from_value(body).unwrap());
    for name in ["Cai", "Dee", "Eli", "Fay"] {
        seats.push(server.try_join(&seats[0].room.clone(), name).await.unwrap());
    }
    let mut screens = Vec::new();
    for seat in &seats {
        screens.push(server.enter(seat).await);
    }
    screens[0].say(&json!("start")).await;
    for screen in &mut screens {
        screen.until("view").await;
    }
    Table { seats, screens }
}

#[tokio::test]
async fn an_adult_and_a_minor_talk_in_private_only_in_writing() {
    let (server, _) = with_voice().await;
    let mut table = with_a_minor(&server).await;
    table.all_join().await;
    // They're heard in the square by everyone, before the first night.
    assert_eq!(table.route(WOLF)["square"], json!([0, 2, 3, 4, 5]));
    table.reach_night().await;
    table.go(json!({ "id": "narrator", "line": 0 })).await;
    for who in [NARRATOR, WOLF] {
        let route = table.route(who);
        assert_eq!(
            (&route["mic"], &route["text_only"]),
            (&json!("off"), &json!(true))
        );
        assert_eq!(
            (&route["private"], &route["from_private"]),
            (&json!([]), &json!([]))
        );
    }
    table.go(json!({ "id": "narrator", "line": 1 })).await;
    assert_eq!(table.route(SEER)["from_private"], json!([0]));
}

#[tokio::test]
async fn a_block_stops_two_people_hearing_each_other_at_once() {
    let (server, _) = with_voice().await;
    let mut table = server.lobby().await;
    for (who, name) in [(SEER, "cai"), (DEE, "dee")] {
        let account = server.sign_up(name).await;
        let (status, _) = server.keep(&account, &table.seats[who]).await;
        assert!(status.is_success(), "{status}");
    }
    table.all_join().await;
    let block = json!({ "block": { "reference": 9, "about": person(3) } });
    table.screens[SEER].say(&block).await;
    table.settle().await;
    for (who, other) in [(SEER, 3), (DEE, 2)] {
        let route = table.route(who);
        for list in ["square", "from_square"] {
            let list = route[list].as_array().unwrap();
            assert!(!list.contains(&json!(other)) && list.len() == 4, "{route}");
        }
    }
    // It still holds once one of them comes back.
    table.voice(DEE, json!("leave")).await;
    table.voice(DEE, json!("join")).await;
    assert_eq!(table.route(DEE)["square"], json!([0, 1, 4, 5]));
}

#[tokio::test]
async fn someone_who_leaves_the_room_is_put_out_of_voice() {
    let (server, mut notes) = with_voice().await;
    let mut table = server.lobby().await;
    table.all_join().await;
    table.screens[DEE].say(&json!("leave")).await;
    table.screens[DEE].ends().await;
    let out = tokio::time::timeout(Duration::from_secs(10), notes.recv()).await;
    assert_eq!(out.unwrap().unwrap(), "3");
    table.screens.remove(DEE);
    table.settle().await;
    let left = table.screens[WOLF].last("voice").unwrap();
    let people = left["people"].as_array().unwrap().iter();
    let people: Vec<&Value> = people.map(|person| &person["id"]).collect();
    assert_eq!(people, [0, 1, 2, 4, 5]);
    assert_eq!(left["route"]["square"], json!([0, 2, 4, 5]));
}

/// The Narrator lets someone do something in voice.
fn lets(about: u16, may: &str) -> Value {
    json!({ "let": { "about": person(about), "may": may } })
}

#[tokio::test]
async fn whoever_the_narrator_mutes_is_heard_by_the_narrator_alone() {
    let (server, _) = with_voice().await;
    let mut table = server.playing().await;
    table.all_join().await;
    table.voice(NARRATOR, lets(3, "listen")).await;
    assert_eq!(table.route(DEE)["mic"], "off");
    assert_eq!(table.route(DEE)["from_square"], json!([0, 1, 2, 4, 5]));
    for who in [NARRATOR, WOLF, SEER] {
        let from = table.route(who)["from_square"].clone();
        assert!(!from.as_array().unwrap().contains(&json!(3)), "{from}");
    }
    // Only they and the Narrator are told of it.
    let told = |who: usize| table.screens[who].last("voice").unwrap();
    assert_eq!(told(DEE)["may"], "listen");
    let limits = json!([{ "person": 3, "name": "Dee", "may": "listen" }]);
    assert_eq!(told(NARRATOR)["limits"], limits);
    for who in [WOLF, SEER, DEE] {
        assert_eq!(told(who).get("limits"), None);
    }
    assert_eq!(told(WOLF)["may"], "talk");

    // They can still answer the Narrator in private.
    table.reach_night().await;
    table.go(json!({ "id": "narrator", "line": 2 })).await;
    assert_eq!(table.route(DEE)["mic"], "private");
    assert_eq!(table.route(NARRATOR)["from_private"], json!([3]));
    table.go(Value::Null).await;

    // A werewolf who's muted isn't heard by the pack's visitor either.
    table.voice(NARRATOR, lets(1, "listen")).await;
    table.go(json!({ "id": "werewolves" })).await;
    assert_eq!(table.route(WOLF)["mic"], "off");
    assert_eq!(table.route(NARRATOR)["from_private"], json!([]));
    assert_eq!(table.route(WOLF)["from_private"], json!([0]));
}

#[tokio::test]
async fn only_the_narrator_limits_voice_and_never_someone_who_runs_the_game() {
    let (server, _) = with_voice().await;
    let mut table = server.playing().await;
    table.all_join().await;
    let before = table.sent();
    table.voice(WOLF, lets(3, "nothing")).await;
    table
        .voice(WOLF, json!({ "set-rules": { "hold": true } }))
        .await;
    table.voice(NARRATOR, lets(0, "nothing")).await;
    assert_eq!(table.told_since(&before), Vec::<usize>::new());

    table
        .voice(NARRATOR, json!({ "set-rules": { "hold": true } }))
        .await;
    for screen in &table.screens {
        assert_eq!(screen.last("voice").unwrap()["rules"]["hold"], true);
    }
}

#[tokio::test]
async fn someone_whose_voice_is_taken_away_is_put_out_until_the_game_is_over() {
    let (server, mut notes) = with_voice().await;
    let mut table = server.playing().await;
    table.all_join().await;
    table.voice(NARRATOR, lets(3, "nothing")).await;
    let out = tokio::time::timeout(Duration::from_secs(10), notes.recv()).await;
    assert_eq!(out.unwrap().unwrap(), "3");
    assert_eq!(table.route(DEE), Value::Null);
    table.voice(DEE, json!("join")).await;
    let refused = table.screens[DEE].last("voice-refused").unwrap();
    assert_eq!(refused, json!({ "reason": "taken-away" }));

    // It's kept with the room, and in the audit log, with who did it.
    let kept: Vec<(i32, String)> =
        sqlx::query_as("SELECT person, voice_may FROM room_people WHERE voice_may IS NOT NULL")
            .fetch_all(&server.owner)
            .await
            .unwrap();
    assert_eq!(kept, [(3, "nothing".to_owned())]);
    let logged: Vec<Value> =
        sqlx::query_scalar("SELECT after FROM audit_log WHERE action = 'voice-limited'")
            .fetch_all(&server.owner)
            .await
            .unwrap();
    assert_eq!(logged, [json!({ "may": "nothing" })]);

    // The Narrator can give it back.
    table.voice(NARRATOR, lets(3, "talk")).await;
    table.voice(DEE, json!("join")).await;
    assert_eq!(table.route(DEE)["mic"], "square");
}

#[tokio::test]
async fn nobody_hears_someone_a_moderator_mutes_until_it_ends() {
    let (server, mut notes) = with_voice().await;
    let mo = server.hire("mo", Role::Moderator).await;
    let mut table = server.playing().await;
    let report = table.screens[SEER].report(person(3), "abuse").await;
    let case = server.claim(&mo, &report).await;
    let offered = |view: &Value| {
        let measures = view["measures"].as_array().unwrap();
        ["mute-voice", "remove-voice"].map(|kind| measures.contains(&json!(kind)))
    };
    // It's nothing to someone who's never been in voice.
    let (_, view) = server.get(&case, &mo).await;
    assert_eq!(offered(&view), [false, false]);
    table.all_join().await;
    let (_, view) = server.get(&case, &mo).await;
    assert_eq!(offered(&view), [true, true]);

    server
        .act(&mo, &case, "mute-voice", json!({ "days": 1 }))
        .await;
    table.settle().await;
    let told = table.screens[DEE].last("told").unwrap()["statement"].clone();
    assert_eq!(told["kind"], "mute-voice");
    assert_eq!(table.screens[DEE].last("voice").unwrap()["may"], "listen");
    // The Narrator isn't told, and doesn't hear them even in private.
    assert!(
        table.screens[NARRATOR]
            .last("voice")
            .unwrap()
            .get("limits")
            .is_none()
    );
    table.reach_night().await;
    table.go(json!({ "id": "narrator", "line": 2 })).await;
    assert_eq!(table.route(DEE)["mic"], "off");
    assert_eq!(table.route(NARRATOR)["from_private"], json!([]));

    // It ends by itself.
    server
        .sql("UPDATE moderation_actions SET ends_at = now() + interval '2 seconds' WHERE kind = 'mute-voice'")
        .await;
    let room = table.seats[DEE].room.clone();
    server.state.rooms.refresh_all(&[room]).await;
    table.screens[DEE].heard.clear();
    assert_eq!(table.screens[DEE].until("voice").await["may"], "talk");
    table.settle().await;
    assert_eq!(table.route(DEE)["mic"], "private");

    server.act(&mo, &case, "remove-voice", json!({})).await;
    let out = tokio::time::timeout(Duration::from_secs(10), notes.recv()).await;
    assert_eq!(out.unwrap().unwrap(), "3");
    table.voice(DEE, json!("join")).await;
    let refused = table.screens[DEE].last("voice-refused").unwrap();
    assert_eq!(refused["reason"], "taken-away");
}

#[tokio::test]
async fn a_report_says_who_was_heard_and_only_if_they_could_have_been() {
    let (server, _) = with_voice().await;
    let mo = server.hire("mo", Role::Moderator).await;
    let mut table = server.playing().await;
    table.all_join().await;
    table.reach_night().await;
    table.go(json!({ "id": "werewolves" })).await;

    // Both say they heard the werewolf just now, and only one of them could have.
    let heard = json!([{ "person": 1, "from": 0, "to": 0 }]);
    let mut ids = Vec::new();
    for who in [NARRATOR, SEER] {
        // Longer than the slack for a slow connection since the square could hear anyone.
        tokio::time::sleep(Duration::from_secs(3)).await;
        let report = json!({ "report": {
            "reference": 50, "about": person(1), "category": "abuse", "words": "", "heard": heard,
        } });
        table.screens[who].say(&report).await;
        let answer = table.screens[who].until("reported").await;
        ids.push(answer["report"].as_str().unwrap().to_owned());
    }
    // Both are in one case.
    let case = server.claim(&mo, &ids[0]).await;
    let (_, view) = server.get(&case, &mo).await;
    let reports = view["reports"].as_array().unwrap().iter();
    let shown: Vec<Value> = reports.map(|r| r["evidence"]["voice"].clone()).collect();
    assert_eq!(shown.len(), 2, "{shown:?}");
    let kept: Vec<&Value> = shown.iter().filter(|voice| !voice.is_null()).collect();
    let [kept] = kept[..] else {
        panic!("{shown:?}")
    };
    assert_eq!(kept[0]["name"], "Ana");
    assert_eq!(kept[0]["private"], true);
    assert_eq!(kept.as_array().unwrap().len(), 1);
}

/// A server that's only for adults, where cameras are allowed.
async fn with_cameras() -> (Server, mpsc::UnboundedReceiver<String>) {
    let (voice, notes) = livekit().await;
    let server = Server::start_with(|config| {
        config.voice = Some(Box::new(voice));
        config.public.safety = SafetyConfig::of(Preset::AdultsOnly);
    });
    (server.await, notes)
}

impl Table {
    /// Whoever leads the room lets people have their cameras on, and these people turn theirs on.
    async fn cameras(&mut self, on: &[usize]) {
        let rules = json!({ "set-rules": { "hold": false, "cameras": true } });
        self.voice(NARRATOR, rules).await;
        for who in on {
            self.voice(*who, json!({ "camera": { "on": true } })).await;
        }
    }

    /// Whose cameras are on, as someone in the room is told.
    fn on_camera(&self, who: usize) -> Value {
        self.screens[who].last("voice").unwrap()["cameras"].clone()
    }

    /// Whose cameras someone's app shows.
    fn sees(&self, who: usize) -> Value {
        self.route(who)["from_cameras"].clone()
    }
}

impl Table {
    /// Does something about side rooms.
    async fn side(&mut self, who: usize, ask: Value) {
        self.screens[who].say(&json!({ "side": ask })).await;
        self.settle().await;
    }
}

/// What someone's pass lets their app send.
fn sends(pass: &Value) -> Value {
    let claims = pass["token"].as_str().unwrap().split('.').nth(1).unwrap();
    let claims = URL_SAFE_NO_PAD.decode(claims).unwrap();
    let claims: Value = serde_json::from_slice(&claims).unwrap();
    claims["video"]["canPublishSources"].clone()
}

#[tokio::test]
async fn there_are_no_cameras_where_the_safety_settings_dont_allow_them() {
    let (server, _) = with_voice().await;
    let mut table = server.lobby().await;
    table.all_join().await;
    table.cameras(&[WOLF]).await;
    assert_eq!(table.on_camera(WOLF), Value::Null);
    assert_eq!(
        (table.sees(SEER), &table.route(WOLF)["camera"]),
        (Value::Null, &Value::Null)
    );
    let pass = table.screens[WOLF].last("voice-pass").unwrap();
    assert_eq!(sends(&pass), json!(["microphone", "screen_share_audio"]));
}

#[tokio::test]
async fn a_camera_is_seen_once_the_room_and_its_owner_turn_it_on() {
    let (server, _) = with_cameras().await;
    let mut table = server.lobby().await;
    table.all_join().await;
    let pass = table.screens[WOLF].last("voice-pass").unwrap();
    assert_eq!(
        sends(&pass),
        json!(["microphone", "screen_share_audio", "camera"])
    );
    // Not before the room's leader lets people, whoever asks.
    table.voice(WOLF, json!({ "camera": { "on": true } })).await;
    let rules = json!({ "set-rules": { "hold": false, "cameras": true } });
    table.voice(WOLF, rules).await;
    assert_eq!(table.on_camera(SEER), json!({ "on": [] }));
    table.cameras(&[WOLF]).await;
    assert_eq!(table.on_camera(SEER), json!({ "on": [1] }));
    assert_eq!(table.sees(SEER), json!([1]));
    assert_eq!(
        (&table.route(WOLF)["camera"], table.sees(WOLF)),
        (&json!("square"), Value::Null)
    );

    // Someone who may only listen isn't seen either.
    let listen = json!({ "let": { "about": person(1), "may": "listen" } });
    table.voice(NARRATOR, listen).await;
    assert_eq!(
        (table.sees(SEER), &table.route(WOLF)["camera"]),
        (Value::Null, &Value::Null)
    );
    let talk = json!({ "let": { "about": person(1), "may": "talk" } });
    table.voice(NARRATOR, talk).await;
    assert_eq!(table.sees(SEER), json!([1]));

    // Coming back to voice, or the leader letting people again, turns nobody's on.
    table.voice(WOLF, json!("leave")).await;
    table.voice(WOLF, json!("join")).await;
    assert_eq!(table.on_camera(SEER), json!({ "on": [] }));
    table.voice(WOLF, json!({ "camera": { "on": true } })).await;
    table
        .voice(NARRATOR, json!({ "set-rules": { "hold": false } }))
        .await;
    table.cameras(&[]).await;
    assert_eq!(
        (table.on_camera(SEER), table.sees(SEER)),
        (json!({ "on": [] }), Value::Null)
    );
}

#[tokio::test]
async fn at_night_every_camera_sleeps_and_a_wake_changes_nothing_anyone_sees() {
    let (server, _) = with_cameras().await;
    let mut table = server.playing().await;
    table.all_join().await;
    table.cameras(&[NARRATOR, WOLF, DEE]).await;
    assert_eq!(table.sees(SEER), json!([0, 1, 3]));
    table.reach_night().await;
    for who in 0..table.screens.len() {
        assert_eq!(
            table.on_camera(who),
            json!({ "on": [0, 1, 3], "asleep": true })
        );
        assert_eq!(
            (table.sees(who), &table.route(who)["camera"]),
            (Value::Null, &Value::Null)
        );
    }
    // The pack still talks aloud, and only those in it are told that the Narrator came.
    assert_eq!(table.route(WOLF)["mic"], "private");
    let before = table.sent();
    table.go(json!({ "id": "werewolves" })).await;
    assert_eq!(table.told_since(&before), [NARRATOR, WOLF]);
}

#[tokio::test]
async fn someone_on_camera_writes_in_private_and_nobody_else_is_told() {
    let (server, _) = with_cameras().await;
    let mut table = server.playing().await;
    table.all_join().await;
    table.cameras(&[DEE]).await;
    let before = table.sent();
    table.go(json!({ "id": "narrator", "line": 2 })).await;
    assert_eq!(table.told_since(&before), [NARRATOR, DEE]);
    for who in [NARRATOR, DEE] {
        let route = table.route(who);
        assert_eq!(
            (&route["mic"], &route["text_only"]),
            (&json!("off"), &json!(true))
        );
    }
    assert_eq!(
        (&table.route(DEE)["camera"], table.sees(SEER)),
        (&json!("square"), json!([3]))
    );
    table.voice(DEE, json!({ "camera": { "on": false } })).await;
    assert_eq!(table.route(DEE)["mic"], "private");
}

#[tokio::test]
async fn someone_let_sign_is_on_camera_whatever_the_others_may_do() {
    let (server, _) = with_cameras().await;
    let mut table = server.playing().await;
    table.all_join().await;
    let sign = |on: bool| json!({ "sign": { "about": person(2), "on": on } });
    let camera = json!({ "camera": { "on": true } });
    // Nobody lets themself, and nobody else is let by it.
    table.voice(SEER, sign(true)).await;
    table.voice(SEER, camera.clone()).await;
    assert_eq!(table.on_camera(DEE), json!({ "on": [] }));

    table.voice(NARRATOR, sign(true)).await;
    assert_eq!(table.on_camera(DEE), json!({ "on": [], "signs": [2] }));
    table.voice(SEER, camera.clone()).await;
    table.voice(WOLF, camera.clone()).await;
    assert_eq!(table.on_camera(DEE), json!({ "on": [2], "signs": [2] }));
    assert_eq!(table.sees(DEE), json!([2]));

    // The others being let and not let again changes nothing for them.
    table.cameras(&[WOLF]).await;
    assert_eq!(table.sees(DEE), json!([1, 2]));
    let none = json!({ "set-rules": { "hold": false, "cameras": false } });
    table.voice(NARRATOR, none).await;
    assert_eq!(table.sees(DEE), json!([2]));

    // They sleep with the rest at night, which says nothing of who's awake.
    table.reach_night().await;
    let asleep = json!({ "on": [2], "signs": [2], "asleep": true });
    assert_eq!(table.on_camera(DEE), asleep);
    assert_eq!(table.sees(DEE), Value::Null);

    table.voice(NARRATOR, sign(false)).await;
    assert_eq!(table.on_camera(DEE), json!({ "on": [], "asleep": true }));
}

#[tokio::test]
async fn nobody_signs_on_camera_where_the_safety_settings_allow_no_video() {
    let (server, _) = with_voice().await;
    let mut table = server.lobby().await;
    table.all_join().await;
    let sign = json!({ "sign": { "about": person(1), "on": true } });
    table.voice(NARRATOR, sign).await;
    table.voice(WOLF, json!({ "camera": { "on": true } })).await;
    assert_eq!(table.on_camera(SEER), Value::Null);
    assert_eq!(table.sees(SEER), Value::Null);
}

#[tokio::test]
async fn people_in_a_side_room_see_each_other_and_the_square_sees_neither() {
    let (server, _) = with_cameras().await;
    let mut table = server.playing().await;
    table.all_join().await;
    let on = json!({ "switch-channel": { "channel": "side-rooms", "on": true } });
    table.screens[NARRATOR]
        .say(&json!({ "act": { "reference": 9, "action": on } }))
        .await;
    table.settle().await;
    let rules = json!({ "set-rules": { "hold": false, "cameras": true, "side_cameras": true } });
    table.voice(NARRATOR, rules).await;
    for who in [WOLF, DEE] {
        table.voice(who, json!({ "camera": { "on": true } })).await;
    }
    assert_eq!(table.sees(SEER), json!([1, 3]));
    table.side(WOLF, json!({ "start": { "with": [1] } })).await;
    table.side(SEER, json!({ "enter": { "room": 1 } })).await;
    assert_eq!(table.route(WOLF)["camera"], "private");
    assert_eq!(table.route(WOLF)["mic"], "private");
    assert_eq!(
        (table.sees(SEER), table.sees(DEE)),
        (json!([1, 3]), Value::Null)
    );
    assert_eq!(table.sees(NARRATOR), json!([3]));
    table.side(SEER, json!("leave")).await;
    assert_eq!(table.sees(DEE), json!([1]));
}

/// Someone's device sends what they said, on a track, meant for whoever could have it then.
fn said(phrase: u32, words: &str, mic: &str, to: &[u16]) -> Value {
    json!({ "captions": { "say": {
        "phrase": phrase, "words": words, "over": true, "mic": mic, "to": to,
    } } })
}

impl Table {
    async fn captions(&mut self, who: usize, ask: Value) {
        self.voice(who, json!({ "captions": ask })).await;
    }

    /// What each screen was sent of a caption's words.
    fn captioned(&self, words: &str) -> Vec<usize> {
        let sent = |screen: &Screen| {
            let caption = screen.last("caption");
            caption.is_some_and(|c| c["words"] == words)
        };
        (0..self.screens.len())
            .filter(|who| sent(&self.screens[*who]))
            .collect()
    }
}

/// Everyone in voice reads captions, and the werewolf's device makes them.
async fn with_captions(server: &Server) -> Table {
    let mut table = server.playing().await;
    table.all_join().await;
    for who in 0..table.screens.len() {
        table.captions(who, json!({ "read": true })).await;
    }
    table.captions(WOLF, json!({ "make": true })).await;
    table
}

const EVERYONE_ELSE: [u16; 5] = [0, 2, 3, 4, 5];

#[tokio::test]
async fn a_caption_goes_to_those_who_hear_it_and_asked_for_captions() {
    let (server, _) = with_voice().await;
    let mut table = with_captions(&server).await;
    let told = table.screens[DEE].last("voice").unwrap()["captions"].clone();
    assert_eq!(
        told,
        json!({ "made_by": [1] }),
        "who makes them, and not who reads"
    );
    table.captions(DEE, json!({ "read": false })).await;

    table
        .voice(WOLF, said(1, "Good morning", "square", &EVERYONE_ELSE))
        .await;
    assert_eq!(table.captioned("Good morning"), [NARRATOR, SEER, 4, 5]);
    // Nobody's device speaks for them until they've chosen it to, and nor does one that isn't in voice.
    table
        .voice(SEER, said(1, "Not chosen", "square", &EVERYONE_ELSE))
        .await;
    assert_eq!(table.captioned("Not chosen"), [0_usize; 0]);
    table
        .voice(WOLF, said(2, &"a".repeat(501), "square", &EVERYONE_ELSE))
        .await;
    assert_eq!(table.captioned(&"a".repeat(501)), [0_usize; 0]);

    // Someone would like captions, and nobody's told who.
    let before = table.sent();
    table.captions(DEE, json!("wish")).await;
    assert_eq!(table.told_since(&before).len(), table.screens.len());
    let voice = table.screens[WOLF].last("voice").unwrap();
    assert_eq!(voice["captions"], json!({ "made_by": [1], "wished": true }));

    table.voice(WOLF, json!("leave")).await;
    table
        .voice(WOLF, said(3, "Gone", "square", &EVERYONE_ELSE))
        .await;
    assert_eq!(table.captioned("Gone"), [0_usize; 0]);
}

#[tokio::test]
async fn a_private_caption_never_reaches_anyone_who_couldnt_hear_it() {
    let (server, _) = with_voice().await;
    let mut table = with_captions(&server).await;
    table.reach_night().await;
    // At night nobody talks to the table, so nothing they say is passed on.
    table
        .voice(WOLF, said(1, "Asleep", "square", &EVERYONE_ELSE))
        .await;
    assert_eq!(table.captioned("Asleep"), [0_usize; 0]);

    table.go(json!({ "id": "werewolves" })).await;
    let before = table.sent();
    table
        .voice(WOLF, said(2, "Take Ben", "private", &EVERYONE_ELSE))
        .await;
    assert_eq!(table.captioned("Take Ben"), [NARRATOR]);
    assert_eq!(
        table.told_since(&before),
        [NARRATOR],
        "nobody else is sent anything"
    );
    // Said before the Narrator came, or to the table, it isn't for them.
    table.voice(WOLF, said(3, "Alone", "private", &[])).await;
    table
        .voice(WOLF, said(4, "To the table", "square", &EVERYONE_ELSE))
        .await;
    assert_eq!(table.captioned("Alone"), [0_usize; 0]);
    assert_eq!(table.captioned("To the table"), [0_usize; 0]);
}

#[tokio::test]
async fn a_report_shows_only_captions_the_reporter_was_sent() {
    let (server, _) = with_voice().await;
    let mo = server.hire("mo", Role::Moderator).await;
    let mut table = with_captions(&server).await;
    table
        .voice(WOLF, said(1, "You're awful", "square", &EVERYONE_ELSE))
        .await;
    let genuine = table.screens[SEER].last("caption").unwrap();
    assert!(genuine["proof"]["mark"].is_string());
    let mut changed = genuine.clone();
    changed["words"] = json!("Something worse");
    let someone_elses = table.screens[DEE].last("caption").unwrap();
    let mut unproved = genuine.clone();
    unproved.as_object_mut().unwrap().remove("proof");
    let report = json!({ "report": {
        "reference": 50, "about": person(1), "category": "abuse", "words": "",
        "captions": [genuine, changed, someone_elses, unproved],
    } });
    table.screens[SEER].say(&report).await;
    let answer = table.screens[SEER].until("reported").await;
    let case = server.claim(&mo, answer["report"].as_str().unwrap()).await;
    let (_, view) = server.get(&case, &mo).await;
    let shown = view["reports"][0]["evidence"]["captions"]
        .as_array()
        .unwrap();
    let [shown] = &shown[..] else {
        panic!("{shown:?}")
    };
    assert_eq!(
        (&shown["name"], &shown["words"]),
        (&json!("Ana"), &json!("You're awful"))
    );
}
