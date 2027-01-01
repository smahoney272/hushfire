//! The chaos run ([testing.md](../../../docs/design/testing.md#soak-tests-fuzzing-and-chaos)):
//! the database and then Valkey stop for a minute each while games are being played.
//!
//! The server runs in a process of its own, against a Postgres and a Valkey in containers (Docker
//! must be running), with 4 games of 8 simulated players on it. While they play:
//!
//! - **the database goes:** it refuses new connections and drops the server's, as when it fails
//!   over or restarts, for a minute;
//! - **then Valkey stops answering** (`CLIENT PAUSE`), for a minute.
//!
//! Each time, the server must say it isn't ready, and be ready again soon after. The rooms stop
//! and the players' screens lose their connection; they come back as the web app does, and every
//! game carries on to its end. Nothing is lost: every screen checks that each update follows on
//! from the last one it had and fits the story so far, so an answer the server confirmed and then
//! forgot would show. Nothing is leaked: the server's database connections stay within its pool.
//!
//! It takes about a quarter of an hour, and it's nightly, so it's ignored unless asked for:
//!
//! ```sh
//! cargo test -p hushfire-server --test chaos --locked -- --ignored --nocapture
//! ```
//!
//! `HUSHFIRE_CHAOS_SECONDS` sets how long each outage lasts (60 by default).

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]
#![allow(
    clippy::print_stdout,
    reason = "the chaos run reports what happened, for whoever reads the run"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod process;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use hushfire_sim::client::Server;
use hushfire_sim::load::{self, Load, Stage};
use hushfire_sim::player::Style;
use sqlx::{AssertSqlSafe, Connection, PgConnection};
use tokio::task::spawn_blocking;
use tokio::time::{Instant, sleep};

use common::database;
use process::start_server;

/// How long into the games the first outage starts.
const SETTLED: Duration = Duration::from_secs(20);

/// How long the server has to be ready again once something is back.
const RECOVERY: Duration = Duration::from_secs(60);

fn outage() -> Duration {
    let seconds = std::env::var("HUSHFIRE_CHAOS_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(60);
    Duration::from_secs(seconds)
}

/// The run's games: at human pace, so they're still being played when both outages are over, and
/// with nothing going wrong on purpose except the outages.
fn load() -> Load {
    Load {
        games: 4,
        players: 8,
        seed: 4242,
        style: Style::human(),
        limit: Duration::from_mins(30),
    }
}

/// Where the games have got to: being played, and then every one over.
const PLAYING: u8 = 1;
const OVER: u8 = 2;

/// The HTTP status of `GET path` on the server, or `None` if it doesn't answer within a few
/// seconds. Plain HTTP over a socket, so the test needs no HTTP client.
async fn status(address: SocketAddr, path: &'static str) -> Option<u16> {
    spawn_blocking(move || {
        let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(5)).ok()?;
        stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
        let request =
            format!("GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).ok()?;
        let mut reply = String::new();
        stream.read_to_string(&mut reply).ok()?;
        reply.split_whitespace().nth(1)?.parse().ok()
    })
    .await
    .unwrap()
}

/// Waits until the server says it's ready, or `within` passes. Returns how long it took.
async fn ready_within(address: SocketAddr, within: Duration) -> Option<Duration> {
    let began = Instant::now();
    while began.elapsed() < within {
        if status(address, "/health/ready").await == Some(200) {
            return Some(began.elapsed());
        }
        sleep(Duration::from_millis(500)).await;
    }
    None
}

/// The database's name, and a URL for the same server's `postgres` database, which stays up.
fn split(url: &str) -> (String, String) {
    let (server, name) = url.rsplit_once('/').unwrap();
    (name.to_owned(), format!("{server}/postgres"))
}

/// Stops the database from taking connections, and drops the ones it has.
async fn take_database_away(admin: &mut PgConnection, name: &str) {
    let refuse = format!("ALTER DATABASE {name} WITH ALLOW_CONNECTIONS false");
    sqlx::raw_sql(AssertSqlSafe(refuse))
        .execute(&mut *admin)
        .await
        .unwrap();
    let drop =
        format!("SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = '{name}'");
    sqlx::raw_sql(AssertSqlSafe(drop))
        .execute(&mut *admin)
        .await
        .unwrap();
}

async fn bring_database_back(admin: &mut PgConnection, name: &str) {
    let allow = format!("ALTER DATABASE {name} WITH ALLOW_CONNECTIONS true");
    sqlx::raw_sql(AssertSqlSafe(allow))
        .execute(&mut *admin)
        .await
        .unwrap();
}

/// The server's connections to its database now.
async fn connections(admin: &mut PgConnection, name: &str) -> i64 {
    let query = format!("SELECT COUNT(*) FROM pg_stat_activity WHERE datname = '{name}'");
    sqlx::query_scalar(AssertSqlSafe(query))
        .fetch_one(&mut *admin)
        .await
        .unwrap()
}

/// Makes Valkey stop answering every client for `how_long`. It starts again by itself.
async fn pause_valkey(url: &str, how_long: Duration) {
    let client = redis::Client::open(url).unwrap();
    let mut connection = client.get_multiplexed_async_connection().await.unwrap();
    let millis = u64::try_from(how_long.as_millis()).unwrap();
    let () = redis::cmd("CLIENT")
        .arg("PAUSE")
        .arg(millis)
        .arg("ALL")
        .query_async(&mut connection)
        .await
        .unwrap();
}

/// What happened in an outage, said for a person.
struct Outage {
    what: &'static str,
    /// Whether the server said it wasn't ready while it lasted.
    noticed: bool,
    /// How long it took to be ready once it was over.
    recovered: Option<Duration>,
    /// Whether any game was still being played when it ended.
    during_play: bool,
}

/// Once the games are being played, takes the database away for `outage`, then Valkey. Returns
/// what happened, the server's database connections after, and the connection it used.
async fn cause_outages(
    stage: Arc<AtomicU8>,
    address: SocketAddr,
    admin_url: String,
    name: String,
    valkey: String,
    outage: Duration,
) -> (Vec<Outage>, i64, PgConnection) {
    let mut admin = PgConnection::connect(&admin_url).await.unwrap();
    while stage.load(Ordering::Relaxed) < PLAYING {
        sleep(Duration::from_millis(100)).await;
    }
    sleep(SETTLED).await;
    let mut outages = Vec::new();

    take_database_away(&mut admin, &name).await;
    sleep(outage / 2).await;
    let noticed = status(address, "/health/ready").await != Some(200);
    sleep(outage / 2).await;
    bring_database_back(&mut admin, &name).await;
    let during_play = stage.load(Ordering::Relaxed) == PLAYING;
    let recovered = ready_within(address, RECOVERY).await;
    outages.push(Outage {
        what: "the database",
        noticed,
        recovered,
        during_play,
    });

    pause_valkey(&valkey, outage).await;
    sleep(outage / 2).await;
    let noticed = status(address, "/health/ready").await != Some(200);
    sleep(outage / 2).await;
    let during_play = stage.load(Ordering::Relaxed) == PLAYING;
    let recovered = ready_within(address, RECOVERY).await;
    outages.push(Outage {
        what: "Valkey",
        noticed,
        recovered,
        during_play,
    });

    let most = connections(&mut admin, &name).await;
    (outages, most, admin)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "nightly: minutes long, and stops the database on purpose"]
async fn games_carry_on_when_the_database_and_valkey_stop_for_a_minute() {
    let db = database().await;
    let database_url = db.config.database.url.expose().to_owned();
    let valkey = db.config.valkey.url.expose().to_owned();
    let pool = db.config.database.max_connections;
    let (name, admin_url) = split(db.owner_url());
    let (mut server_process, address) = start_server(&database_url, db.owner_url(), &valkey).await;
    let server = Server::new(address.to_string());
    let outage = outage();

    let stage = Arc::new(AtomicU8::new(0));
    let chaos = tokio::spawn(cause_outages(
        Arc::clone(&stage),
        address,
        admin_url,
        name.clone(),
        valkey.clone(),
        outage,
    ));

    let load = load();
    let measured = load::run(&server, &load, |now| {
        let at = match now {
            Stage::Seated => 0,
            Stage::Started | Stage::FirstEnded => PLAYING,
            Stage::Ended => OVER,
        };
        stage.store(at, Ordering::Relaxed);
    })
    .await;
    // Outages that hadn't finished when the games ended finish now, so nothing is left stopped.
    let (outages, connections_after, mut admin) = chaos.await.unwrap();
    let measured = measured.unwrap();
    let still = connections(&mut admin, &name).await;

    let seats = u64::from(load.games) * (u64::from(load.players) + 1);
    println!(
        "{} games of {} players took {:.0?}: {} answers accepted, {} connections for {seats} \
         screens",
        measured.games,
        measured.players,
        measured.took,
        measured.accepted(),
        measured.tally.connections
    );
    for outage in &outages {
        println!(
            "{}: the server {} it wasn't ready, and was ready again {}; the games were {}",
            outage.what,
            if outage.noticed { "said" } else { "didn't say" },
            outage
                .recovered
                .map_or_else(|| "never".to_owned(), |took| format!("after {took:.1?}")),
            if outage.during_play {
                "still being played"
            } else {
                "all over by then"
            }
        );
    }
    println!(
        "the server's database connections: {connections_after} after the outages, {still} at the \
         end, of a pool of {pool}"
    );

    assert!(server_process.running(), "the server stopped");
    for outage in &outages {
        assert!(
            outage.noticed,
            "{} stopped, but the server said it was ready",
            outage.what
        );
        assert!(
            outage.recovered.is_some(),
            "the server wasn't ready again after {}",
            outage.what
        );
        assert!(
            outage.during_play,
            "the games were over before {} came back, so the run tested nothing: make them longer",
            outage.what
        );
    }
    assert!(
        measured.tally.connections > seats,
        "nobody lost their connection, so the outages didn't reach the rooms"
    );
    assert!(
        still <= i64::from(pool),
        "the server holds {still} database connections, more than its pool of {pool}"
    );
}

#[test]
fn the_database_url_is_split_into_its_name_and_the_server_s_own_database() {
    let (name, admin) = split("postgres://postgres:postgres@127.0.0.1:5432/test_3");
    assert_eq!(name, "test_3");
    assert_eq!(
        admin,
        "postgres://postgres:postgres@127.0.0.1:5432/postgres"
    );
}
