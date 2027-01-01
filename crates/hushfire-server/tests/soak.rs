//! The soak run ([testing.md](../../../docs/design/testing.md#soak-tests-fuzzing-and-chaos)):
//! hours of steady play, watching for memory or database connections that keep growing.
//!
//! The server runs in a process of its own, against a Postgres and a Valkey in containers (Docker
//! must be running). Four tables of 8 simulated players play one game after another on it, with
//! things going wrong on their connections now and then: drops, reloads, second tabs and outages.
//! Every so often the server's size and its database connections are read.
//!
//! It fails if any game fails, if the server's size in the last quarter of the run is more than
//! 25% above its size in the second quarter (the first is left out while it warms up), or if it
//! ever holds more database connections than its pool. Size is what the operating system counts
//! (RSS on Linux, the working set on Windows), so it's coarse; a slow leak shows over hours, not
//! minutes. Every reading is written to `target/tmp/soak.csv` so the trend can be looked at.
//!
//! It's nightly, so it's ignored unless asked for:
//!
//! ```sh
//! HUSHFIRE_SOAK_MINUTES=180 \
//!   cargo test -p hushfire-server --test soak --locked -- --ignored --nocapture
//! ```
//!
//! `HUSHFIRE_SOAK_MINUTES` is how long new games keep starting (15 by default); the games playing
//! then finish.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]
#![allow(
    clippy::print_stdout,
    reason = "the soak reports what it saw, for whoever reads the run"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod process;

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use hushfire_sim::client::Server;
use hushfire_sim::game::{self, Options};
use hushfire_sim::player::{Style, Tally};
use hushfire_sim::trouble::Trouble;
use sqlx::{AssertSqlSafe, Connection, PgConnection};
use tokio::time::{Instant, sleep};

use common::database;
use process::{median, size_now, start_server};

/// Tables playing at once.
const TABLES: u64 = 4;

/// Players at each, besides the Narrator.
const PLAYERS: u16 = 8;

/// How much bigger the server may get between the second quarter of the run and the last.
const GROWTH: f64 = 0.25;

fn minutes() -> u64 {
    std::env::var("HUSHFIRE_SOAK_MINUTES")
        .ok()
        .and_then(|m| m.parse().ok())
        .unwrap_or(15)
}

/// How the players behave: quicker than people, and something goes wrong before one answer in
/// forty.
fn style() -> Style {
    Style {
        trouble: Trouble::often(40),
        ..Style::quick()
    }
}

/// One reading of the server.
#[derive(Debug, Clone, Copy)]
struct Reading {
    /// Since the run began.
    at: Duration,
    /// The server's size, in bytes.
    bytes: u64,
    /// Its connections to its database.
    connections: i64,
}

/// What a table did.
#[derive(Debug, Default)]
struct Played {
    games: u64,
    tally: Tally,
}

/// Plays one game after another at a table until `stop`, each from its own seed.
async fn table(server: Server, number: u64, stop: Arc<AtomicBool>) -> Played {
    let mut played = Played::default();
    while !stop.load(Ordering::Relaxed) {
        let options = Options {
            players: PLAYERS,
            seed: number * 1_000_000 + played.games,
            style: style(),
            limit: Duration::from_mins(30),
        };
        let report = game::play(&server, &options).await;
        let report = report
            .unwrap_or_else(|error| panic!("table {number}, game {}: {error}", played.games + 1));
        played.games += 1;
        played.tally.add(&report.tally);
    }
    played
}

/// The middle size of the readings between `from` and `to`, as fractions of the run.
fn size_between(readings: &[Reading], from: f64, to: f64) -> Option<u64> {
    let end = readings.last()?.at.as_secs_f64();
    let part = readings
        .iter()
        .filter(|r| (from * end..=to * end).contains(&r.at.as_secs_f64()))
        .map(|r| r.bytes)
        .collect();
    median(part)
}

/// Whether the server kept growing: its size in the last quarter against the second.
fn kept_growing(readings: &[Reading]) -> Option<(u64, u64, bool)> {
    let early = size_between(readings, 0.25, 0.5)?;
    let late = size_between(readings, 0.75, 1.0)?;
    #[expect(
        clippy::cast_precision_loss,
        reason = "process sizes stay far below 2^52 bytes"
    )]
    let grew = late as f64 > early as f64 * (1.0 + GROWTH);
    Some((early, late, grew))
}

fn csv(readings: &[Reading]) -> String {
    let mut text = "seconds,bytes,database_connections\n".to_owned();
    for r in readings {
        let _ = writeln!(text, "{},{},{}", r.at.as_secs(), r.bytes, r.connections);
    }
    text
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "nightly: hours long, or minutes when asked"]
async fn the_server_doesnt_keep_growing_over_hours_of_play() {
    let db = database().await;
    let database_url = db.config.database.url.expose().to_owned();
    let valkey = db.config.valkey.url.expose().to_owned();
    let pool = db.config.database.max_connections;
    let name = database_url.rsplit_once('/').unwrap().1.to_owned();
    let (mut server_process, address) = start_server(&database_url, db.owner_url(), &valkey).await;
    let pid = server_process.pid();
    let server = Server::new(address.to_string());
    let minutes = minutes();
    let every = Duration::from_secs((minutes * 60 / 200).clamp(5, 60));

    let stop = Arc::new(AtomicBool::new(false));
    let tables: Vec<_> = (1..=TABLES)
        .map(|n| tokio::spawn(table(server.clone(), n, Arc::clone(&stop))))
        .collect();
    let mut watcher = PgConnection::connect(db.owner_url()).await.unwrap();
    let count = format!(
        "SELECT COUNT(*) FROM pg_stat_activity WHERE datname = '{name}' AND pid <> pg_backend_pid()"
    );
    let began = Instant::now();
    let mut readings = Vec::new();
    while tables.iter().any(|t| !t.is_finished()) {
        if began.elapsed() >= Duration::from_mins(minutes) {
            stop.store(true, Ordering::Relaxed);
        }
        let connections: i64 = sqlx::query_scalar(AssertSqlSafe(count.clone()))
            .fetch_one(&mut watcher)
            .await
            .unwrap();
        if let Some(size) = size_now(pid).await {
            readings.push(Reading {
                at: began.elapsed(),
                bytes: size.bytes,
                connections,
            });
        }
        sleep(every).await;
    }
    let mut games = 0;
    let mut tally = Tally::default();
    for finished in tables {
        let played = finished.await.unwrap();
        games += played.games;
        tally.add(&played.tally);
    }

    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("soak.csv");
    fs::write(&path, csv(&readings)).unwrap();
    let most_connections = readings.iter().map(|r| r.connections).max().unwrap_or(0);
    println!(
        "{games} games at {TABLES} tables in {:.0?}: {} answers, {} connections, mishaps {:?}",
        began.elapsed(),
        tally.answers,
        tally.connections,
        tally.mishaps
    );
    println!(
        "{} readings, every {every:?}, written to {}; at most {most_connections} database \
         connections, of a pool of {pool}",
        readings.len(),
        path.display()
    );
    assert!(server_process.running(), "the server stopped");
    assert!(
        most_connections <= i64::from(pool),
        "the server held {most_connections} database connections, more than its pool of {pool}"
    );
    match kept_growing(&readings) {
        Some((early, late, grew)) => {
            println!("server size: {early} bytes in the second quarter, {late} in the last");
            assert!(!grew, "the server kept growing: {early} bytes, then {late}");
        }
        None => println!("the server's size can't be read here, so growth isn't checked"),
    }
}

fn readings(sizes: &[u64]) -> Vec<Reading> {
    sizes
        .iter()
        .zip(0..)
        .map(|(bytes, n)| Reading {
            at: Duration::from_secs(n * 10),
            bytes: *bytes,
            connections: 1,
        })
        .collect()
}

#[test]
fn a_server_that_settles_hasnt_kept_growing() {
    let settled = readings(&[10, 50, 90, 100, 100, 101, 99, 100, 102, 100, 101, 100]);
    assert_eq!(kept_growing(&settled).map(|(_, _, grew)| grew), Some(false));
}

#[test]
fn a_server_that_grows_steadily_has_kept_growing() {
    let leaking = readings(&[100, 110, 120, 130, 140, 150, 160, 170, 180, 190, 200, 210]);
    assert_eq!(kept_growing(&leaking).map(|(_, _, grew)| grew), Some(true));
}

#[test]
fn the_readings_are_written_one_a_line() {
    assert_eq!(
        csv(&readings(&[5, 6])),
        "seconds,bytes,database_connections\n0,5,1\n10,6,1\n"
    );
}
