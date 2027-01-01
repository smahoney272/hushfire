//! Whole online games played by simulated players, against a real Postgres and Valkey started in
//! containers (Docker must be running). Every message each player is sent is checked as it arrives
//! (`hushfire-sim`), and the screens are compared at the end.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use hushfire_server::config::{InstanceConfig, OnlineRooms, Secret, VoiceConfig};
use hushfire_sim::SimError;
use hushfire_sim::client::Server;
use hushfire_sim::game::{self, Options};
use hushfire_sim::player::Style;
use hushfire_sim::script::{self, ScriptError};
use hushfire_sim::trouble::{Mishap, Trouble};
use tokio::net::TcpListener;

use common::{Database, database};

/// Starts a server with rooms on, and returns its address.
async fn serve(db: &Database) -> Server {
    serve_with(db, |_| {}).await
}

async fn serve_with(db: &Database, change: impl FnOnce(&mut InstanceConfig)) -> Server {
    let mut config = db.config.clone();
    change(&mut config);
    config.public.rooms.online = OnlineRooms::InviteOnly;
    let state = hushfire_server::prepare(&config).await.unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(hushfire_server::serve(
        listener,
        state,
        std::future::pending(),
    ));
    Server::new(address.to_string())
}

fn options(players: u16, seed: u64, style: Style) -> Options {
    Options {
        players,
        seed,
        style,
        limit: Duration::from_secs(120),
    }
}

#[tokio::test]
async fn simulated_players_play_whole_games_and_every_screen_checks_out() {
    let db = database().await;
    let server = serve(&db).await;
    for (players, seed) in [(5, 1), (8, 2), (12, 3)] {
        let report = game::play(&server, &options(players, seed, Style::instant()))
            .await
            .unwrap_or_else(|error| panic!("{players} players, seed {seed}: {error}"));
        assert!(report.winner.is_some(), "the game ended with a winner");
        assert!(report.tally.answers > 0);
        assert!(report.tally.received_bytes > 0);
    }
}

#[tokio::test]
async fn simulated_players_play_on_in_a_room_with_voice() {
    let db = database().await;
    let voice = VoiceConfig {
        url: "ws://localhost:7880".parse().unwrap(),
        api_url: "http://localhost:7880".parse().unwrap(),
        api_key: "key".to_owned(),
        api_secret: Secret::new("only for these tests"),
    };
    let server = serve_with(&db, |config| config.voice = Some(Box::new(voice))).await;
    let report = game::play(&server, &options(5, 1, Style::instant()))
        .await
        .unwrap();
    assert!(report.winner.is_some(), "the game ended with a winner");
}

#[tokio::test]
async fn games_finish_while_connections_drop_reload_and_open_twice() {
    let db = database().await;
    let server = serve(&db).await;
    for (seed, mishap) in (10..).zip(Mishap::ALL) {
        // Something goes wrong before three answers in ten, so each game has many.
        let trouble = Trouble {
            per_mille: 300,
            mishaps: vec![mishap],
            ..Trouble::often(1)
        };
        let style = Style {
            trouble,
            ..Style::instant()
        };
        let report = game::play(&server, &options(6, seed, style))
            .await
            .unwrap_or_else(|error| panic!("{mishap:?}: {error}"));
        assert!(report.winner.is_some(), "{mishap:?}");
        let happened = report.tally.mishaps.get(&format!("{mishap:?}"));
        assert!(
            happened.is_some_and(|n| *n > 0),
            "{mishap:?} never happened"
        );
    }
}

#[tokio::test]
async fn werewolf_scenarios_play_the_same_on_the_server_as_in_the_engine() {
    let db = database().await;
    let server = serve(&db).await;
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../hushfire-scenario/games/werewolf/scenarios");
    let mut files: Vec<PathBuf> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    let mut played = 0;
    for file in files {
        let text = fs::read_to_string(&file).unwrap();
        match script::play(&server, &text).await {
            Ok(report) => {
                assert!(report.sent > 0, "{}: nothing was sent", file.display());
                played += 1;
            }
            // Timers and going back can't be asked of a server.
            Err(SimError::Script(ScriptError::Unsupported(_))) => {}
            Err(error) => panic!("{}: {error}", file.display()),
        }
    }
    assert!(played >= 6, "only {played} scenarios could be played");
}
