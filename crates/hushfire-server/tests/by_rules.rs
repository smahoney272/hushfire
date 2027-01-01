//! Rooms whose games the rules run: the host plays and sees no more than a player, and the table looks after itself
//! ([ADR 0071](../../../docs/adr/0071-rooms-without-a-narrator.md)). Docker must be running.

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

use axum::http::{Method, StatusCode};
use hushfire_server::room::protocol::Admission;
use serde_json::{Value, json};

use team::{Screen, Server, born};

const NAMES: [&str; 5] = ["Hal", "Ana", "Cai", "Dee", "Eli"];

/// How long someone is gone before the table acts on it, in these tests.
const GONE: Duration = Duration::from_millis(300);

/// A room run by the rules. The first person opened it, and hosts.
struct Room {
    server: Server,
    seats: Vec<Admission>,
    screens: Vec<Screen>,
}

async fn open(server: &Server, game: &str) -> (StatusCode, Value) {
    let body = json!({ "who": { "name": NAMES[0] }, "born": born(), "game": game, "rules": true });
    server.stranger(Method::POST, "/api/rooms", body).await
}

impl Room {
    async fn lobby(server: Server) -> Self {
        let (status, body) = open(&server, "werewolf").await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        let host = serde_json::from_value(body).unwrap();
        Box::pin(Self::filled(server, host)).await
    }

    /// The lobby of a room someone has opened, with everyone in it.
    async fn filled(server: Server, host: Admission) -> Self {
        let mut seats = vec![host];
        for name in &NAMES[1..] {
            let room = seats[0].room.clone();
            seats.push(server.try_join(&room, name).await.unwrap());
        }
        let mut screens = Vec::new();
        for seat in &seats {
            screens.push(server.enter(seat).await);
        }
        Self {
            server,
            seats,
            screens,
        }
    }

    /// A game where everyone is reading their role. It isn't night, so who has gone shows.
    async fn playing(server: Server) -> Self {
        let mut room = Box::pin(Self::lobby(server)).await;
        room.screens[0].say(&json!("start")).await;
        for screen in &mut room.screens {
            screen.until("view").await;
        }
        room
    }

    /// Everyone reads their role, and it's night.
    async fn until_night(&mut self) {
        for screen in &mut self.screens {
            let prompts = view(screen)["you"]["prompts"].clone();
            let find = |p: &&Value| p["label"] == "see-role";
            let prompt = prompts.as_array().unwrap().iter().find(find).unwrap()["id"].clone();
            let answer = json!({ "prompt": prompt, "answer": "acknowledge" });
            assert_eq!(
                ask(screen, "answer", json!({ "answer": answer })).await,
                "accepted"
            );
        }
        self.settle().await;
        assert_ne!(view(&self.screens[0])["table"]["night"], Value::Null);
    }

    async fn settle(&mut self) {
        for screen in &mut self.screens {
            screen.settle().await;
        }
    }
}

/// Asks for something that's answered with a reply, and returns what became of it.
async fn ask(screen: &mut Screen, what: &str, mut body: Value) -> String {
    body["reference"] = json!(7);
    screen.say(&json!({ what: body })).await;
    loop {
        let message = screen.read().await.unwrap();
        if message["reply"]["reference"] == 7 {
            let outcome = &message["reply"]["outcome"];
            let reason = outcome["refused"]["reason"].as_str();
            return reason.unwrap_or("accepted").to_owned();
        }
    }
}

async fn act(screen: &mut Screen, action: Value) -> String {
    ask(screen, "act", json!({ "action": action })).await
}

async fn ask_pause(screen: &mut Screen, paused: bool, asks: bool) -> String {
    ask(
        screen,
        "ask-pause",
        json!({ "paused": paused, "asks": asks }),
    )
    .await
}

fn view(screen: &Screen) -> Value {
    screen.last("view").unwrap()["view"].clone()
}

fn paused(screen: &Screen) -> Value {
    view(screen)["table"]["paused"].clone()
}

/// Who hosts, as this screen was told.
fn host(screen: &Screen) -> String {
    let told = screen.last("narrators").unwrap();
    assert_eq!(told["rules"], true, "{told}");
    assert_eq!(told["people"].as_array().unwrap().len(), 1);
    told["people"][0]["name"].as_str().unwrap().to_owned()
}

/// Reads until something this screen has been told is so.
async fn until(screen: &mut Screen, so: impl Fn(&Screen) -> bool) {
    while !so(screen) {
        assert!(screen.read().await.is_some(), "it never came");
    }
}

/// A game played as a test plays it: seats in order, with whoever opened the room in the first.
#[tokio::test]
async fn the_host_plays_and_is_shown_only_what_their_seat_is() {
    let mut room = Room::lobby(Server::start().await).await;
    room.settle().await;
    let lobby = room.screens[1].last("lobby").unwrap();
    assert_eq!(lobby["rules"], true);
    assert_eq!(lobby["narrator"]["name"], "Hal");
    let players = lobby["players"].as_array().unwrap();
    let names: Vec<&str> = players
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, NAMES);

    // Only the host starts it.
    room.screens[1].say(&json!("start")).await;
    room.settle().await;
    assert!(room.screens[1].last("view").is_none());
    room.screens[0].say(&json!("start")).await;
    for (seat, screen) in room.screens.iter_mut().enumerate() {
        screen.until("view").await;
        screen.settle().await;
        assert_eq!(view(screen)["you"]["seat"], seat, "{}", view(screen));
        assert_eq!(host(screen), "Hal");
        // Nothing anyone here was ever sent has the Narrator's part of the view in it.
        for message in &screen.heard {
            let narrator = &message["view"]["view"]["narrator"];
            assert_eq!(narrator, &Value::Null, "{message}");
        }
    }
}

#[tokio::test]
async fn the_host_does_only_what_needs_nothing_hidden() {
    let mut room = Box::pin(Room::playing(Server::start().await)).await;
    let hal = &mut room.screens[0];
    let kill = json!({ "set-alive": { "seat": 1, "alive": false } });
    let role = json!({ "set-role": { "seat": 1, "role": "seer", "tell": true } });
    for action in [json!("undo"), kill, role] {
        assert_eq!(act(hal, action).await, "not-allowed");
    }
    // Nobody is taken out while they're here.
    let leave = json!({ "leave": { "seat": 1 } });
    assert_eq!(act(hal, leave.clone()).await, "still-here");
    assert_eq!(act(hal, json!("pause")).await, "accepted");
    room.settle().await;
    for screen in &room.screens {
        assert_eq!(paused(screen), "asked");
    }
    // The others have none of it.
    for action in [json!("resume"), leave] {
        assert_eq!(act(&mut room.screens[1], action).await, "not-allowed");
    }
    assert_eq!(act(&mut room.screens[0], json!("resume")).await, "accepted");

    // Ending it early takes everyone back to the lobby.
    room.screens[1].say(&json!("lobby")).await;
    room.settle().await;
    let lobbies = |s: &Screen| s.heard.iter().filter(|m| m.get("lobby").is_some()).count();
    let before = lobbies(&room.screens[2]);
    room.screens[0].say(&json!("lobby")).await;
    until(&mut room.screens[2], |s| lobbies(s) > before).await;
}

#[tokio::test]
async fn only_the_hosts_answers_are_taken_as_the_hosts() {
    let mut room = Box::pin(Room::playing(Server::start().await)).await;
    // Everyone is told what the host can do, which is nothing yet.
    for screen in &room.screens {
        assert_eq!(view(screen)["host"], json!({ "prompts": [] }));
    }
    let close = json!({ "answer": { "prompt": "close-vote-1", "answer": "acknowledge" } });
    assert_eq!(
        act(&mut room.screens[0], close.clone()).await,
        "prompt-closed"
    );
    assert_eq!(act(&mut room.screens[1], close).await, "not-allowed");
}

#[tokio::test]
async fn most_of_the_players_can_pause_the_game_and_carry_on() {
    let mut room = Box::pin(Room::playing(Server::start().await)).await;
    assert_eq!(
        ask_pause(&mut room.screens[1], true, true).await,
        "accepted"
    );
    assert_eq!(
        ask_pause(&mut room.screens[2], true, true).await,
        "accepted"
    );
    room.settle().await;
    for (seat, left) in [(0, 3), (1, 2), (2, 2)] {
        let told = room.screens[seat].last("asks").unwrap();
        assert_eq!(told, json!({ "seats": [1, 2], "needed": 3, "left": left }));
        assert_eq!(paused(&room.screens[seat]), Value::Null);
    }
    // The host counts as one of them.
    assert_eq!(
        ask_pause(&mut room.screens[0], true, true).await,
        "accepted"
    );
    room.settle().await;
    for screen in &room.screens {
        assert_eq!(paused(screen), "table-asked");
        assert_eq!(screen.last("asks").unwrap()["seats"], json!([]));
    }

    // Asking for what's so already does nothing. Carrying on takes as many, and uses up nobody's asks.
    assert_eq!(ask_pause(&mut room.screens[3], true, true).await, "not-now");
    for screen in &mut room.screens[1..4] {
        assert_eq!(ask_pause(screen, false, true).await, "accepted");
    }
    room.settle().await;
    assert_eq!(paused(&room.screens[4]), Value::Null);
    assert_eq!(room.screens[1].last("asks").unwrap()["left"], 2);
    assert_eq!(room.screens[3].last("asks").unwrap()["left"], 3);
}

#[tokio::test]
async fn each_player_can_ask_to_pause_only_a_few_times() {
    let mut room = Box::pin(Room::playing(Server::start().await)).await;
    let ana = &mut room.screens[1];
    for _ in 0..3 {
        assert_eq!(ask_pause(ana, true, true).await, "accepted");
        assert_eq!(ask_pause(ana, true, false).await, "accepted");
    }
    assert_eq!(ask_pause(ana, true, true).await, "no-asks-left");
    ana.settle().await;
    let told = ana.last("asks").unwrap();
    assert_eq!(told, json!({ "seats": [], "needed": 3, "left": 0 }));
}

#[tokio::test]
async fn someone_else_hosts_once_the_host_is_gone_a_while() {
    let server = Server::start_timed(|t| t.narrator = GONE).await;
    let mut room = Box::pin(Room::playing(server)).await;
    let seat = |screen: &Screen| view(screen)["you"]["seat"].clone();
    drop(room.screens.remove(0));
    let ana = &mut room.screens[0];
    until(ana, |ana| host(ana) == "Ana").await;
    assert_eq!(seat(ana), 1, "she still plays");
    assert_eq!(view(ana)["narrator"], Value::Null);
    assert_eq!(act(ana, json!("pause")).await, "accepted");
    assert_eq!(act(ana, json!("resume")).await, "accepted");

    // Whoever hosted comes back to their seat, and doesn't host.
    let mut hal = room.server.enter(&room.seats[0]).await;
    hal.settle().await;
    assert_eq!(seat(&hal), 0);
    assert_eq!(act(&mut hal, json!("pause")).await, "not-allowed");

    // A host can pass it on themself, and keeps their seat too.
    let to = json!({ "hand-over": { "reference": 3, "to": { "seat": 0 } } });
    hal.say(&to).await;
    hal.until("handed").await;
    assert_eq!(hal.last("handed").unwrap()["refused"], "not-allowed");
    room.screens[0].say(&to).await;
    until(&mut hal, |hal| host(hal) == "Hal").await;
    room.settle().await;
    assert_eq!(seat(&room.screens[0]), 1);
    assert_eq!(act(&mut hal, json!("pause")).await, "accepted");
}

#[tokio::test]
async fn the_game_waits_when_everyone_has_gone() {
    let server = Server::start_timed(|t| t.narrator = GONE).await;
    let mut room = Box::pin(Room::playing(server)).await;
    room.screens.clear();
    tokio::time::sleep(GONE * 3).await;
    let mut cai = room.server.enter(&room.seats[2]).await;
    cai.until("view").await;
    until(&mut cai, |cai| cai.last("narrators").is_some()).await;
    until(&mut cai, |cai| host(cai) == "Cai").await;
    assert_eq!(paused(&cai), "everyone-away");
    assert_eq!(act(&mut cai, json!("resume")).await, "accepted");
}

#[tokio::test]
async fn a_gone_players_seat_goes_to_someone_waiting_or_leaves_the_game() {
    let server = Server::start_timed(|t| t.absence = GONE).await;
    let mut room = Box::pin(Room::playing(server)).await;
    let gus = room
        .server
        .try_join(&room.seats[0].room.clone(), "Gus")
        .await;
    let mut gus = room.server.enter(&gus.unwrap()).await;
    gus.settle().await;
    let you = |screen: &Screen| view(screen)["you"].clone();
    assert_eq!(you(&gus), Value::Null);
    let told = you(&room.screens[4]);
    let replace = |seat: u16| json!({ "person": 5, "seat": seat });
    assert_eq!(
        ask(&mut room.screens[1], "replace", replace(4)).await,
        "not-allowed"
    );
    assert_eq!(
        ask(&mut room.screens[0], "replace", replace(4)).await,
        "still-here"
    );

    drop(room.screens.remove(4));
    drop(room.screens.remove(3));
    let away = |hal: &Screen| {
        let people = hal.last("room").unwrap()["people"].clone();
        let gone = people
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["connected"] == false);
        gone.count() == 2
    };
    until(&mut room.screens[0], away).await;
    assert_eq!(
        ask(&mut room.screens[0], "replace", replace(4)).await,
        "accepted"
    );
    until(&mut gus, |gus| you(gus)["seat"] == 4).await;
    assert_eq!(you(&gus)["facts"], told["facts"]);
    let leave = json!({ "leave": { "seat": 3 } });
    assert_eq!(act(&mut room.screens[0], leave).await, "accepted");
    room.settle().await;
    for screen in &room.screens {
        let seats = view(screen)["table"]["seats"].as_array().unwrap().len();
        assert_eq!(seats, 4);
    }
}

#[tokio::test]
async fn nobody_is_known_to_be_gone_at_night() {
    let server = Server::start_timed(|t| t.absence = GONE).await;
    let mut room = Box::pin(Room::playing(server)).await;
    room.until_night().await;
    drop(room.screens.remove(4));
    tokio::time::sleep(GONE * 2).await;
    // Refused in the same way as for someone who's here.
    for seat in [3, 4] {
        let leave = json!({ "leave": { "seat": seat } });
        assert_eq!(act(&mut room.screens[0], leave).await, "not-now");
    }
    room.settle().await;
    let asks = room.screens[0].last("asks").unwrap();
    assert_eq!(asks["needed"], 3, "it would show that someone has gone");
}

#[tokio::test]
async fn a_host_who_goes_at_night_hosts_until_the_morning() {
    let server = Server::start_timed(|t| t.narrator = GONE).await;
    let mut room = Box::pin(Room::playing(server)).await;
    room.until_night().await;
    drop(room.screens.remove(0));
    tokio::time::sleep(GONE * 3).await;
    room.settle().await;
    // Anyone else hosting now would show that Hal had gone.
    for screen in &room.screens {
        assert_eq!(host(screen), "Hal");
    }
}

#[tokio::test]
async fn half_of_the_players_arent_enough_to_pause() {
    let server = Server::start_timed(|t| t.absence = GONE).await;
    let mut room = Box::pin(Room::playing(server)).await;
    drop(room.screens.remove(4));
    until(&mut room.screens[0], |hal| {
        let people = hal.last("room").unwrap()["people"].clone();
        let mut people = people.as_array().unwrap().iter();
        people.any(|p| p["connected"] == false)
    })
    .await;
    for screen in &mut room.screens[1..3] {
        let asked = ask_pause(screen, true, true).await;
        assert_eq!(asked, "accepted");
    }
    room.settle().await;
    let hal = &room.screens[0];
    assert_eq!(hal.last("asks").unwrap()["needed"], 3, "of four");
    assert_eq!(paused(hal), Value::Null);

    // The host pauses it, so nobody is still asking for that.
    let host = act(&mut room.screens[0], json!("pause")).await;
    assert_eq!(host, "accepted");
    room.settle().await;
    let asks = room.screens[1].last("asks").unwrap();
    assert_eq!(asks["seats"], json!([]));
}

#[tokio::test]
async fn a_game_that_needs_a_narrator_isnt_opened_without_one() {
    let games = vec!["werewolf".to_owned(), "werewolf-wise-woman".to_owned()];
    let server = Server::start_with(|c| c.public.content.enabled_games = games).await;
    let (status, body) = open(&server, "werewolf-wise-woman").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body, json!({ "reason": "bad-game" }));
    let (status, _) = open(&server, "werewolf").await;
    assert_eq!(status, StatusCode::CREATED);
}

#[tokio::test]
async fn everyone_in_a_room_sees_its_rule_changes_before_and_during_a_game() {
    let server = Server::start_timed(|t| t.idle = Duration::from_millis(50)).await;
    let body = json!({
        "who": { "name": NAMES[0] }, "born": born(), "game": "werewolf", "rules": true,
        "modifiers": ["teams-only", "secret-ballots"],
    });
    let (status, body) = server.stranger(Method::POST, "/api/rooms", body).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let hal: Admission = serde_json::from_value(body).unwrap();
    let mut room = Box::pin(Room::filled(server, hal)).await;
    let chosen = json!(["secret-ballots", "teams-only"]);
    for screen in &mut room.screens {
        assert_eq!(screen.last("lobby").unwrap()["modifiers"], chosen);
    }
    room.screens[0].say(&json!("start")).await;
    for screen in &mut room.screens {
        screen.until("view").await;
        screen.settle().await;
        assert_eq!(screen.last("room").unwrap()["modifiers"], chosen);
    }

    // The room and its game both keep them through a restart.
    room.screens.clear();
    while room.server.state.rooms.open_rooms() > 0 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let mut ana = room.server.enter(&room.seats[1]).await;
    ana.settle().await;
    assert_eq!(ana.last("room").unwrap()["modifiers"], chosen);
    let mut hal = room.server.enter(&room.seats[0]).await;
    hal.settle().await;
    hal.say(&json!("lobby")).await;
    assert_eq!(ana.until("lobby").await["modifiers"], chosen);
}

#[tokio::test]
async fn a_room_isnt_opened_with_a_rule_change_its_game_doesnt_have() {
    let server = Server::start().await;
    let open = async |modifiers: Value| {
        let mut body = json!({ "who": { "name": NAMES[0] }, "born": born(), "game": "werewolf" });
        body["modifiers"] = modifiers;
        server.stranger(Method::POST, "/api/rooms", body).await
    };
    let (status, body) = open(json!(["nonesuch"])).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body, json!({ "reason": "bad-game" }));
    let (status, _) = open(json!(["teams-only"])).await;
    assert_eq!(status, StatusCode::CREATED);
}

#[tokio::test]
async fn a_rule_change_an_update_took_away_is_gone_from_the_lobby() {
    let server = Server::start_timed(|t| t.idle = Duration::from_millis(50)).await;
    let mut room = Box::pin(Room::lobby(server)).await;
    room.screens.clear();
    while room.server.state.rooms.open_rooms() > 0 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let old = "UPDATE rooms SET modifiers = '{teams-only,long-gone}'";
    room.server.sql(old).await;
    let mut hal = room.server.enter(&room.seats[0]).await;
    hal.settle().await;
    assert_eq!(hal.last("lobby").unwrap().get("modifiers"), None);
    hal.say(&json!("start")).await;
    hal.until("view").await;
}

#[tokio::test]
async fn a_room_run_by_the_rules_still_is_after_a_restart() {
    let server = Server::start_timed(|t| t.idle = Duration::from_millis(50)).await;
    let mut room = Box::pin(Room::playing(server)).await;
    room.screens.clear();
    while room.server.state.rooms.open_rooms() > 0 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let mut hal = room.server.enter(&room.seats[0]).await;
    hal.settle().await;
    assert_eq!(host(&hal), "Hal");
    assert_eq!(view(&hal)["you"]["seat"], 0);
    assert_eq!(view(&hal)["narrator"], Value::Null);
}

/// What a room is opened with to play `werewolf` with these changes to its setup.
fn changed(changes: &Value) -> Value {
    json!({
        "who": { "name": NAMES[0] }, "born": born(), "game": "werewolf", "rules": true,
        "changes": changes,
    })
}

#[tokio::test]
async fn a_room_plays_a_changed_setup_and_keeps_it_through_a_restart() {
    let server = Server::start_timed(|t| t.idle = Duration::from_millis(50)).await;
    let changes = json!({ "players": { "min": 5, "max": 8 }, "without": ["seer"] });
    let (status, body) = server
        .stranger(Method::POST, "/api/rooms", changed(&changes))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let hal: Admission = serde_json::from_value(body).unwrap();
    let mut room = Box::pin(Room::filled(server, hal)).await;
    // Everyone is told, players too, and of how many can play now.
    for screen in &mut room.screens {
        let lobby = screen.last("lobby").unwrap();
        assert_eq!(lobby["changes"], changes);
        assert_eq!(lobby["most"], 8);
    }
    room.screens.clear();
    while room.server.state.rooms.open_rooms() > 0 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let mut hal = room.server.enter(&room.seats[0]).await;
    hal.settle().await;
    assert_eq!(hal.last("lobby").unwrap()["changes"], changes);
    hal.say(&json!("start")).await;
    let view = hal.until("view").await.to_string();
    assert!(view.contains("protector"), "{view}");
    assert!(!view.contains("seer"), "{view}");
    hal.settle().await;
    assert_eq!(hal.last("room").unwrap()["leftOut"], json!(["seer"]));
}

#[tokio::test]
async fn a_room_isnt_opened_with_a_setup_that_cant_be_played() {
    let server = Server::start().await;
    let nobody = json!({ "counts": { "5": { "village": 5, "werewolves": 0 } } });
    for changes in [json!({ "without": ["werewolf"] }), nobody] {
        let (status, body) = server
            .stranger(Method::POST, "/api/rooms", changed(&changes))
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{changes}");
        assert_eq!(body, json!({ "reason": "bad-game" }));
    }
}

#[tokio::test]
async fn a_change_an_update_made_unplayable_is_gone_from_the_lobby() {
    let server = Server::start_timed(|t| t.idle = Duration::from_millis(50)).await;
    let mut room = Box::pin(Room::lobby(server)).await;
    room.screens.clear();
    while room.server.state.rooms.open_rooms() > 0 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let old = r#"UPDATE rooms SET changes = '{"without":["long-gone"]}'"#;
    room.server.sql(old).await;
    let mut hal = room.server.enter(&room.seats[0]).await;
    hal.settle().await;
    let lobby = hal.last("lobby").unwrap();
    assert_eq!(lobby.get("changes"), None);
    assert_eq!(lobby["most"], 15);
}
