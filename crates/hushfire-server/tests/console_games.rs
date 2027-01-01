//! Choosing which games are offered, in the operator console (instances.md section 5).

#![allow(clippy::unwrap_used, reason = "tests may panic on setup failures")]

#[allow(dead_code, reason = "shared with tests that need more of it")]
mod common;
#[path = "common/team.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod team;

use axum::http::{Method, StatusCode};
use hushfire_server::config::InstanceConfig;
use hushfire_server::moderation::Role;
use serde_json::{Value, json};

use common::database;
use team::{ORIGIN, Server, SignedIn, born};

const GAMES: &str = "/api/console/games";

fn enables(config: &mut InstanceConfig, games: &[&str]) {
    config.public.content.enabled_games = games.iter().map(|&g| g.to_owned()).collect();
}

async fn both() -> Server {
    Server::start_with(|config| enables(config, &["werewolf", "low-tide"])).await
}

fn turn(game: &str, offered: bool) -> Value {
    json!([{ "game": game, "offered": offered }])
}

/// What anyone's app is told it can offer.
async fn told(server: &Server) -> Value {
    let asked = server.stranger(Method::GET, "/api/instance", Value::Null);
    asked.await.1["content"]["enabled_games"].clone()
}

/// Opens a room for a game, or one that relays it from a real table.
async fn open(server: &Server, game: Option<&str>, relay: bool) -> (StatusCode, Value) {
    let mut body = json!({ "who": { "name": "Nia" }, "born": born() });
    if let Some(game) = game {
        body["game"] = json!(game);
    }
    if relay {
        body["relay"] = json!({ "proof": "ab".repeat(32) });
    }
    server.stranger(Method::POST, "/api/rooms", body).await
}

#[tokio::test]
async fn only_operators_choose_the_games() {
    let server = both().await;
    let op = server.hire("op", Role::Operator).await;
    let mo = server.hire("mo", Role::Moderator).await;
    let ben = server.sign_up("ben").await;
    let tries: [(Option<&SignedIn>, StatusCode); 3] = [
        (None, StatusCode::UNAUTHORIZED),
        (Some(&ben), StatusCode::FORBIDDEN),
        (Some(&mo), StatusCode::FORBIDDEN),
    ];
    for (who, status) in tries {
        for (method, body) in [
            (Method::GET, Value::Null),
            (Method::POST, turn("low-tide", false)),
        ] {
            let asked = server.request(method, GAMES, who, ORIGIN, body).await;
            assert_eq!(asked.0, status);
        }
    }
    let games = json!([
        { "game": "werewolf", "offered": true },
        { "game": "low-tide", "offered": true },
    ]);
    assert_eq!(server.get(GAMES, &op).await, (StatusCode::OK, games));
}

#[tokio::test]
async fn a_game_turned_off_cant_be_started_until_its_on_again() {
    let server = both().await;
    let op = server.hire("op", Role::Operator).await;
    let already = server.lobby().await;
    server.done(GAMES, &op, turn("werewolf", false)).await;

    let (status, refused) = open(&server, Some("werewolf"), false).await;
    assert_eq!(
        (status, &refused["reason"]),
        (StatusCode::BAD_REQUEST, &json!("bad-game"))
    );
    assert_eq!(told(&server).await, json!(["low-tide"]));
    // Someone who didn't choose gets one that's offered.
    assert_eq!(open(&server, None, false).await.0, StatusCode::CREATED);
    // A game already being played at a real table can still connect its phones.
    assert_eq!(
        open(&server, Some("werewolf"), true).await.0,
        StatusCode::CREATED
    );
    // A room that was already open for it carries on.
    let mut screens = already.screens;
    screens[0].say(&json!("start")).await;
    screens[1].until("view").await;

    server.done(GAMES, &op, turn("werewolf", true)).await;
    assert_eq!(
        open(&server, Some("werewolf"), false).await.0,
        StatusCode::CREATED
    );
    assert_eq!(told(&server).await, json!(["werewolf", "low-tide"]));
}

#[tokio::test]
async fn the_console_only_narrows_what_the_file_enables() {
    let server = both().await;
    let op = server.hire("op", Role::Operator).await;
    assert_eq!(
        server.refused(GAMES, &op, turn("mistfall", true)).await,
        "out-of-date"
    );
    let none = json!([
        { "game": "werewolf", "offered": false },
        { "game": "low-tide", "offered": false },
    ]);
    assert_eq!(server.refused(GAMES, &op, none).await, "no-games");
    // Nor one at a time.
    server.done(GAMES, &op, turn("werewolf", false)).await;
    assert_eq!(
        server.refused(GAMES, &op, turn("low-tide", false)).await,
        "no-games"
    );
    assert_eq!(told(&server).await, json!(["low-tide"]));

    // Two operators can't each turn off the one the other leaves.
    server.done(GAMES, &op, turn("werewolf", true)).await;
    let (one, two) = tokio::join!(
        server.post(GAMES, &op, turn("werewolf", false)),
        server.post(GAMES, &op, turn("low-tide", false)),
    );
    let done = [one.0, two.0];
    assert!(done.contains(&StatusCode::NO_CONTENT), "{done:?}");
    assert!(done.contains(&StatusCode::BAD_REQUEST), "{done:?}");
}

#[tokio::test]
async fn each_change_is_logged_once_with_who_made_it() {
    let server = both().await;
    let op = server.hire("op", Role::Operator).await;
    for offered in [true, false, false, true] {
        server.done(GAMES, &op, turn("low-tide", offered)).await;
    }
    let logged: Vec<(uuid::Uuid, String, Value, Value)> = sqlx::query_as(
        "SELECT actor, target_thing, before, after FROM audit_log
         WHERE action = 'game-changed' ORDER BY entry",
    )
    .fetch_all(&server.owner)
    .await
    .unwrap();
    let entry = |offered: bool| {
        let was = json!({ "offered": !offered });
        (
            op.account,
            "low-tide".to_owned(),
            was,
            json!({ "offered": offered }),
        )
    };
    assert_eq!(logged, [entry(false), entry(true)]);
}

#[tokio::test]
async fn the_choice_outlives_a_restart_and_a_change_to_the_file() {
    let database = database().await;
    let config = |games: &[&str]| {
        let mut config = database.config.clone();
        enables(&mut config, games);
        config
    };
    let started = async |games: &[&str]| hushfire_server::prepare(&config(games)).await.unwrap();
    let state = started(&["werewolf", "low-tide"]).await;
    let off = [("werewolf".to_owned(), false)].into();
    let operator = uuid::Uuid::from_u128(1);
    state.games.change(operator, &off).await.unwrap();
    // Told at once after a restart, before anyone opens a room.
    let state = started(&["werewolf", "low-tide"]).await;
    assert_eq!(state.games.last_read(), ["low-tide"]);
    // A game added to the file is offered without anyone turning it on.
    let state = started(&["werewolf", "low-tide", "mistfall"]).await;
    assert_eq!(state.games.last_read(), ["low-tide", "mistfall"]);
    // A file that leaves only what's turned off has the last word.
    let state = started(&["werewolf"]).await;
    assert_eq!(state.games.last_read(), ["werewolf"]);
}
