//! The load check for every pull request
//! ([testing.md](../../../docs/design/testing.md#load-tests)).
//!
//! The server runs in a process of its own, against a real Postgres and Valkey started in
//! containers (Docker must be running), and about a hundred simulated players play games on it at
//! once from this one. It measures what doesn't depend on how fast the machine is, and fails if any
//! of it is more than 10% worse than the baseline in `tests/load-baseline.json`:
//!
//! - **game traffic:** what each player is sent for each answer the server accepts. It doesn't
//!   depend on how quickly anyone answers, so the run can be quicker than people. What a player
//!   is sent in an hour of play at the run's pace is shown too, but not compared;
//! - **database writes:** rows written for each answer the server accepts;
//! - **Valkey calls:** commands for each answer the server accepts;
//! - **memory per running game:** how much bigger the server process is while every game is being
//!   played than before, divided by the number of games. It's the process's size as the operating
//!   system counts it (RSS on Linux, the working set on Windows), so it's coarse: memory that's
//!   been freed isn't always given back. It's for spotting trends, not an exact count of the heap.
//!   The baseline keeps one figure for each kind of count, and only a matching one is compared.
//!
//! It takes about ten minutes, most of it the games' own timers, so it's ignored unless asked
//! for:
//!
//! ```sh
//! cargo test -p hushfire-server --test load --locked -- --ignored --nocapture
//! ```
//!
//! A change that makes something worse on purpose updates the baseline, and its pull request says
//! why. `HUSHFIRE_LOAD_BASELINE=write` writes what was measured as the new baseline.
//!
//! `HUSHFIRE_LOAD_PACE=human` plays at the pace of people instead, and compares nothing. It shows
//! what a player is really sent in an hour, against the target of about 1 MB.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]
#![allow(
    clippy::print_stdout,
    reason = "the load check reports what it measured, for whoever reads the run"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod process;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;
use std::{env, fs};

use hushfire_sim::client::Server;
use hushfire_sim::game::{self, Options};
use hushfire_sim::load::{self, Load, Stage};
use hushfire_sim::player::Style;
use redis::aio::MultiplexedConnection;
use serde::{Deserialize, Serialize};
use sqlx::{Connection, PgConnection};
use tokio::time::{Instant, sleep};

use common::database;
use process::{SAMPLE_EVERY, kilobytes, median, size_at_rest, size_now, size_of, start_server};

/// How much worse than the baseline a measurement may be.
const SLACK: f64 = 0.10;

/// The tables that hold rooms. Their rows are the database writes counted.
const ROOM_TABLES: &str = "'rooms', 'room_people', 'room_games', 'room_batches'";

/// The run the baseline was measured with. Changing it means measuring a new baseline.
fn load() -> Load {
    Load {
        games: 8,
        players: 12,
        seed: 2026,
        // Quicker than people, so the run takes minutes. Nothing compared depends on the pace.
        style: Style::quick(),
        limit: Duration::from_mins(15),
    }
}

/// What's measured, and compared with the baseline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Measurements {
    /// Bytes each player is sent for each answer accepted.
    bytes_per_player_per_action: f64,
    /// Rows written to the room tables for each answer accepted.
    db_writes_per_action: f64,
    /// Valkey commands for each answer accepted.
    valkey_calls_per_action: f64,
    /// Bytes of memory per running game, by how the operating system counts a process's size.
    memory_per_game: BTreeMap<String, f64>,
}

/// The baseline file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Baseline {
    /// What this is, for anyone who opens the file.
    about: String,
    /// The run it was measured with.
    run: Run,
    /// What was measured.
    measured: Measurements,
}

/// A run's size, as written in the baseline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Run {
    games: u16,
    players: u16,
    seed: u64,
    pace: String,
}

impl Run {
    fn of(load: &Load) -> Self {
        Self {
            games: load.games,
            players: load.players,
            seed: load.seed,
            pace: format!("{:?}, patience {:?}", load.style.pace, load.style.patience),
        }
    }
}

fn baseline_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/load-baseline.json")
}

/// Each measurement next to its baseline, by name. Memory counted another way has no baseline.
fn pairs(baseline: &Measurements, now: &Measurements) -> Vec<(String, f64, f64)> {
    let mut pairs = vec![
        (
            "game traffic per player per action".to_owned(),
            baseline.bytes_per_player_per_action,
            now.bytes_per_player_per_action,
        ),
        (
            "database writes per action".to_owned(),
            baseline.db_writes_per_action,
            now.db_writes_per_action,
        ),
        (
            "Valkey calls per action".to_owned(),
            baseline.valkey_calls_per_action,
            now.valkey_calls_per_action,
        ),
    ];
    for (kind, is) in &now.memory_per_game {
        if let Some(was) = baseline.memory_per_game.get(kind) {
            pairs.push((format!("memory per running game ({kind})"), *was, *is));
        }
    }
    pairs
}

/// What's more than [`SLACK`] worse than the baseline, said for a person. A measurement whose
/// baseline is zero must stay zero.
fn worse(baseline: &Measurements, now: &Measurements) -> Vec<String> {
    pairs(baseline, now)
        .into_iter()
        .filter(|(_, was, is)| *is > was * (1.0 + SLACK))
        .map(|(what, was, is)| format!("{what} went from {was:.3} to {is:.3}"))
        .collect()
}

/// Whether anything is more than [`SLACK`] better, so the baseline could be lowered.
fn better(baseline: &Measurements, now: &Measurements) -> bool {
    pairs(baseline, now)
        .into_iter()
        .any(|(_, was, is)| is < was * (1.0 - SLACK))
}

/// The new baseline: what was measured now, keeping memory counted in other ways.
fn rebased(old: Option<Measurements>, mut now: Measurements) -> Measurements {
    for (kind, bytes) in old.into_iter().flat_map(|old| old.memory_per_game) {
        now.memory_per_game.entry(kind).or_insert(bytes);
    }
    now
}

/// Calls made to Valkey so far, by command, leaving out the `INFO` that asks.
async fn valkey_calls(asking: &mut MultiplexedConnection) -> BTreeMap<String, u64> {
    let info: String = redis::cmd("INFO")
        .arg("commandstats")
        .query_async(asking)
        .await
        .unwrap();
    commands(&info)
}

/// Reads `INFO commandstats`: a line like `cmdstat_get:calls=12,usec=...` for each command.
fn commands(info: &str) -> BTreeMap<String, u64> {
    info.lines()
        .filter_map(|line| {
            let (name, stats) = line.strip_prefix("cmdstat_")?.split_once(':')?;
            let calls = stats.split(',').find_map(|s| s.strip_prefix("calls="))?;
            Some((name.to_owned(), calls.parse().ok()?))
        })
        .filter(|(name, _)| name != "info")
        .collect()
}

/// Rows written to the room tables, as Postgres counts them. A connection reports what it did
/// when it closes, so this waits until the server's connections have gone.
async fn rows_written(url: &str) -> u64 {
    let mut connection = PgConnection::connect(url).await.unwrap();
    let others = "SELECT COUNT(*) FROM pg_stat_activity \
                  WHERE datname = current_database() AND pid <> pg_backend_pid()";
    let began = Instant::now();
    loop {
        let open: i64 = sqlx::query_scalar(others)
            .fetch_one(&mut connection)
            .await
            .unwrap();
        if open == 0 {
            break;
        }
        assert!(
            began.elapsed() < Duration::from_secs(30),
            "the server's database connections didn't close"
        );
        sleep(Duration::from_millis(100)).await;
    }
    let query = format!(
        "SELECT COALESCE(SUM(n_tup_ins + n_tup_upd + n_tup_del), 0)::BIGINT \
         FROM pg_stat_user_tables WHERE relname IN ({ROOM_TABLES})"
    );
    let rows: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(query))
        .fetch_one(&mut connection)
        .await
        .unwrap();
    connection.close().await.unwrap();
    u64::try_from(rows).unwrap()
}

#[expect(
    clippy::cast_precision_loss,
    reason = "counts stay far below 2^52, where precision is lost"
)]
fn per(count: u64, of: u64) -> f64 {
    count as f64 / of.max(1) as f64
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "about ten minutes long: the load check runs it on its own"]
async fn the_load_check() {
    let load = load();
    if env::var("HUSHFIRE_LOAD_PACE").as_deref() == Ok("human") {
        let load = Load {
            style: Style::human(),
            limit: Duration::from_hours(3),
            ..load
        };
        Box::pin(measure(&load)).await;
        return;
    }
    let now = Box::pin(measure(&load)).await;
    let path = baseline_path();
    let old: Option<Baseline> = fs::read_to_string(&path)
        .ok()
        .map(|text| serde_json::from_str(&text).unwrap());
    if env::var("HUSHFIRE_LOAD_BASELINE").as_deref() == Ok("write") {
        let baseline = Baseline {
            about: "What the load check measured, which every pull request is compared with. \
                    Written by `HUSHFIRE_LOAD_BASELINE=write`; see tests/load.rs."
                .to_owned(),
            run: Run::of(&load),
            measured: rebased(old.map(|b| b.measured), now),
        };
        let text = serde_json::to_string_pretty(&baseline).unwrap() + "\n";
        fs::write(&path, text).unwrap();
        println!("wrote {}", path.display());
        return;
    }
    let baseline = old.expect("no baseline: write one with HUSHFIRE_LOAD_BASELINE=write");
    assert_eq!(
        baseline.run,
        Run::of(&load),
        "the baseline was measured with another run: measure it again"
    );
    println!("baseline: {:#?}", baseline.measured);
    for kind in now.memory_per_game.keys() {
        if !baseline.measured.memory_per_game.contains_key(kind) {
            println!("memory counted as {kind} has no baseline yet, so it isn't compared");
        }
    }
    let worse = worse(&baseline.measured, &now);
    assert!(
        worse.is_empty(),
        "more than 10% worse than the baseline: {}. If that's on purpose, write a new baseline \
         with HUSHFIRE_LOAD_BASELINE=write and say why in the pull request.",
        worse.join("; ")
    );
    if better(&baseline.measured, &now) {
        println!("more than 10% better than the baseline: consider writing a new one");
    }
}

/// Runs `load` against a server of its own, and measures it.
async fn measure(load: &Load) -> Measurements {
    let db = database().await;
    let database_url = db.config.database.url.expose();
    let valkey = db.config.valkey.url.expose();
    let (process, address) = start_server(database_url, db.owner_url(), valkey).await;
    let pid = process.pid();
    let server = Server::new(address.to_string());

    // A first game, so whatever the server sets up once is there before it's measured.
    let warm = Options {
        players: 5,
        seed: 1,
        style: Style::instant(),
        limit: Duration::from_mins(2),
    };
    game::play(&server, &warm).await.unwrap();
    let at_rest = size_at_rest(pid).await;
    // One connection asks both times, so its own commands aren't counted.
    let mut asking = redis::Client::open(valkey)
        .unwrap()
        .get_multiplexed_async_connection()
        .await
        .unwrap();
    let calls_before = valkey_calls(&mut asking).await;

    // Reads the server's size while every game is being played.
    let stage = Arc::new(AtomicU8::new(0));
    let sampling = {
        let stage = Arc::clone(&stage);
        tokio::spawn(async move {
            let mut readings = Vec::new();
            while stage.load(Ordering::Relaxed) < 2 {
                if stage.load(Ordering::Relaxed) == 1
                    && let Some(size) = size_now(pid).await
                {
                    readings.push(size.bytes);
                }
                sleep(SAMPLE_EVERY).await;
            }
            readings
        })
    };
    let measured = load::run(&server, load, |now| {
        let at = match now {
            Stage::Seated => 0,
            Stage::Started => 1,
            Stage::FirstEnded | Stage::Ended => 2,
        };
        stage.store(at, Ordering::Relaxed);
    })
    .await
    .unwrap();
    let readings = sampling.await.unwrap();

    let calls_after = valkey_calls(&mut asking).await;
    let calls: u64 = calls_after
        .iter()
        .map(|(name, after)| after - calls_before.get(name).unwrap_or(&0))
        .sum();
    // Stopping the server closes its database connections, which report what they wrote.
    drop(process);
    let rows = rows_written(db.owner_url()).await;

    let playing = median(readings.clone());
    let mut memory_per_game = BTreeMap::new();
    if let (Some(rest), Some(playing)) = (at_rest, playing) {
        let grown = playing.saturating_sub(rest.bytes);
        memory_per_game.insert(rest.kind.to_owned(), per(grown, u64::from(load.games)));
    }
    let actions = measured.accepted();
    let seats = u64::from(load.players);
    let now = Measurements {
        bytes_per_player_per_action: per(measured.seats.received_bytes, seats * actions),
        db_writes_per_action: per(rows, actions),
        valkey_calls_per_action: per(calls, actions),
        memory_per_game,
    };
    println!(
        "{} games of {} players took {:.0?}: {actions} answers accepted, {rows} rows written, \
         {calls} Valkey calls, {:.2} player-hours at {:.0} bytes per player-hour",
        measured.games,
        measured.players,
        measured.took,
        measured.player_hours,
        measured.bytes_per_player_hour()
    );
    println!(
        "what the players were sent, by kind:\n{}",
        measured.seats.traffic
    );
    println!("how long people waited:\n{}", measured.waits);
    match at_rest {
        Some(rest) => println!(
            "server size ({}): {} bytes at rest, {} readings while every game was played, \
             middle {}",
            rest.kind,
            rest.bytes,
            readings.len(),
            playing.unwrap_or_default()
        ),
        None => println!("the server's size can't be read here, so memory isn't measured"),
    }
    println!("measured: {now:#?}");
    now
}

fn measurements(memory: &[(&str, f64)]) -> Measurements {
    Measurements {
        bytes_per_player_per_action: 1_000.0,
        db_writes_per_action: 2.0,
        valkey_calls_per_action: 0.0,
        memory_per_game: memory.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect(),
    }
}

#[test]
fn a_measurement_more_than_ten_percent_worse_fails_the_check() {
    let baseline = measurements(&[("rss-linux", 500_000.0)]);
    let mut now = baseline.clone();
    now.bytes_per_player_per_action = 1_099.0;
    now.db_writes_per_action = 1.0;
    assert_eq!(worse(&baseline, &now), Vec::<String>::new());
    assert!(better(&baseline, &now), "writes halved");
    now.bytes_per_player_per_action = 1_101.0;
    now.memory_per_game
        .insert("rss-linux".to_owned(), 560_000.0);
    assert_eq!(worse(&baseline, &now).len(), 2);
}

#[test]
fn a_measurement_whose_baseline_is_zero_must_stay_zero() {
    let baseline = measurements(&[]);
    let mut now = baseline.clone();
    assert_eq!(worse(&baseline, &now), Vec::<String>::new());
    now.valkey_calls_per_action = 0.01;
    assert_eq!(
        worse(&baseline, &now),
        ["Valkey calls per action went from 0.000 to 0.010"]
    );
}

#[test]
fn memory_is_compared_only_with_memory_counted_the_same_way() {
    let baseline = measurements(&[("working-set-windows", 100_000.0)]);
    let now = measurements(&[("rss-linux", 900_000.0)]);
    assert_eq!(worse(&baseline, &now), Vec::<String>::new());
    let written = rebased(Some(baseline), now);
    assert_eq!(written.memory_per_game.len(), 2, "both kinds are kept");
}

#[test]
fn process_sizes_are_read_however_thousands_are_separated() {
    assert_eq!(kilobytes("VmRSS:\t   45676 kB"), Some(45_676));
    assert_eq!(kilobytes("45,676 K\""), Some(45_676));
    assert_eq!(kilobytes("45.676 K"), Some(45_676));
    assert_eq!(kilobytes("N/A"), None);
}

#[test]
fn this_process_size_can_be_read_where_the_check_runs() {
    if cfg!(any(target_os = "linux", windows)) {
        let size = size_of(std::process::id()).expect("a size");
        assert!(size.bytes > 1024 * 1024, "{size:?}");
    }
}

#[test]
fn valkeys_command_counts_are_read_without_the_info_that_asks() {
    let info = "# Commandstats\r\ncmdstat_ping:calls=3,usec=10,usec_per_call=3.33\r\n\
                cmdstat_info:calls=2,usec=50\r\ncmdstat_get:calls=7,usec=1\r\n";
    let counted = commands(info);
    assert_eq!(counted.get("ping"), Some(&3));
    assert_eq!(counted.get("get"), Some(&7));
    assert_eq!(counted.get("info"), None);
}
