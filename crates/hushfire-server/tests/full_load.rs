//! The full load runs ([testing.md](../../../docs/design/testing.md#the-runs)): what depends on how fast the machine
//! is, which the short check on every pull request leaves out.
//!
//! - **evening peak:** many games of 12 at once, at the pace of people. How long an answer takes to reach everyone's
//!   screens, how many players one core carries, and memory per game;
//! - **two nodes:** the same across two servers, one of which dies on the way and comes back;
//! - **reconnect storm:** the only server dies while every game is being played, and starts again. Everyone is back at
//!   their table within 30 seconds of that, and every game carries on to its end;
//! - **idle rooms:** saved rooms with nobody in them use no memory, and opening one again is quick;
//! - **lobby churn:** people join, leave, drop and come back to lobbies, and the server doesn't keep growing. That the
//!   rate limits hold is checked in `limits.rs`.
//!
//! They need Docker, or a Postgres and Valkey of their own, and a machine doing nothing else. The players run on it
//! too, so it's busier than a server of its own would be. Run them one at a time, as built for release:
//!
//! ```sh
//! cargo test --release -p hushfire-server --test full_load --locked -- --ignored --nocapture --test-threads=1
//! ```
//!
//! `HUSHFIRE_LOAD_GAMES` is how many games (50), `HUSHFIRE_LOAD_ROOMS` how many idle rooms (10,000), and
//! `HUSHFIRE_LOAD_MINUTES` how long the lobbies churn (10). The times are only held to their targets in a release build.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]
#![allow(
    clippy::print_stdout,
    reason = "the runs report what they measured, for whoever reads them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod process;

use std::env;
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use hushfire_sim::SimError;
use hushfire_sim::client::Server;
use hushfire_sim::load::{self, Load, Measured, Stage};
use hushfire_sim::player::{Player, Style};
use hushfire_sim::random::Dice;
use hushfire_sim::screen::Role;
use hushfire_sim::timing::within;
use hushfire_sim::wire::{Admission, RoomRequest, Sent};
use tokio::task::{JoinSet, spawn_blocking};
use tokio::time::{Instant, sleep};

use common::{Database, database};
use process::{
    Instance, Process, SAMPLE_EVERY, free_address, median, size_at_rest, size_now, start_at,
    work_of,
};

/// How long an answer may take to reach 95% of the screens it changes.
const FELT: Duration = Duration::from_millis(250);

/// How long everyone has to be back at their table, once there's a server to come back to.
const BACK: Duration = Duration::from_secs(30);

/// How long before another server takes on the rooms of one that died.
const LEASE: Duration = Duration::from_secs(15);

/// How long into the games a server dies.
const SETTLED: Duration = Duration::from_secs(60);

/// How long between two people coming to a lobby. Sixteen lobbies then have about 40 people a second, which is far
/// more than an evening does. Each takes two or three connections, and a computer that opens many more than that runs
/// out of ports to open them from, since each stays taken for a minute or two after it closes.
const LEAST_APART: Duration = Duration::from_millis(250);
const MOST_APART: Duration = Duration::from_millis(550);

const PLAYERS: u16 = 12;

/// A number from the environment, or the usual one.
fn asked<T: std::str::FromStr>(name: &str, usual: T) -> T {
    env::var(name)
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(usual)
}

fn load(style: Style) -> Load {
    Load {
        games: asked("HUSHFIRE_LOAD_GAMES", 50),
        players: PLAYERS,
        seed: 2026,
        style,
        limit: Duration::from_hours(3),
    }
}

fn instance(db: &Database) -> Instance<'_> {
    Instance {
        database: db.config.database.url.expose(),
        owner: db.owner_url(),
        valkey: db.config.valkey.url.expose(),
    }
}

/// Where the games have got to.
const SEATED: u8 = 1;
const PLAYING: u8 = 2;
const FIRST_OVER: u8 = 3;

/// Plays the games, with `beside` going on at the same time. It's told where they've got to.
async fn play<T>(
    server: &Server,
    load: &Load,
    beside: impl AsyncFnOnce(Arc<AtomicU8>) -> T,
) -> (Measured, T) {
    let stage = Arc::new(AtomicU8::new(0));
    let telling = Arc::clone(&stage);
    let games = load::run(server, load, move |now| {
        let at = match now {
            Stage::Seated => SEATED,
            Stage::Started => PLAYING,
            Stage::FirstEnded | Stage::Ended => FIRST_OVER,
        };
        telling.store(at, Ordering::Relaxed);
    });
    let (measured, beside) = Box::pin(async { tokio::join!(games, beside(stage)) }).await;
    let measured = measured.unwrap();
    println!(
        "{} games of {} players took {:.0?}: {} answers accepted, {:.0} bytes per player-hour\n{}",
        measured.games,
        measured.players,
        measured.took,
        measured.accepted(),
        measured.bytes_per_player_hour(),
        measured.waits,
    );
    (measured, beside)
}

async fn until(stage: &AtomicU8, at: u8) {
    while stage.load(Ordering::Relaxed) < at {
        sleep(Duration::from_millis(50)).await;
    }
}

async fn work(pid: u32) -> Option<Duration> {
    spawn_blocking(move || work_of(pid)).await.unwrap()
}

/// Says how a target went, and holds it to it in a release build.
fn target(what: &str, is: Duration, most: Duration) {
    println!("{what}: {is:.1?}, against {most:.1?}");
    if cfg!(not(debug_assertions)) {
        assert!(is <= most, "{what} took {is:?}, more than {most:?}");
    }
}

fn felt(measured: &Measured) {
    let updates = within(&measured.waits.updates, 95).unwrap();
    target("an answer reaching 95% of screens", updates, FELT);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "half an hour long: a full load run"]
async fn an_evening_peak() {
    let db = database().await;
    let address = free_address();
    let process = start_at(address, None, &instance(&db)).await;
    let pid = process.pid();
    let rest = size_at_rest(pid).await;
    let load = load(Style::human());
    let (measured, (worked, sizes)) =
        play(&Server::new(address.to_string()), &load, async |stage| {
            until(&stage, PLAYING).await;
            let (began, before) = (Instant::now(), work(pid).await);
            let mut sizes = Vec::new();
            while stage.load(Ordering::Relaxed) == PLAYING {
                sizes.extend(size_now(pid).await.map(|size| size.bytes));
                sleep(SAMPLE_EVERY * 4).await;
            }
            let worked = before.zip(work(pid).await);
            let share =
                worked.map(|(was, is)| is.saturating_sub(was).div_duration_f64(began.elapsed()));
            (share, sizes)
        })
        .await;
    if let Some(cores) = worked {
        let players = f64::from(load.games) * f64::from(PLAYERS);
        println!(
            "{players} players kept {cores:.3} of a core busy: {:.0} for each core",
            players / cores.max(f64::EPSILON)
        );
    }
    if let (Some(rest), Some(playing)) = (rest, median(sizes)) {
        println!(
            "{} KB a game ({}), and {} KB at rest",
            playing.saturating_sub(rest.bytes) / 1024 / u64::from(load.games),
            rest.kind,
            rest.bytes / 1024
        );
    }
    felt(&measured);
}

/// A server's gone, and everyone who was on it came back.
fn everyone_came_back(measured: &Measured, load: &Load, least: usize, most: Duration) {
    let returns = &measured.waits.returns;
    assert!(
        returns.len() >= least,
        "only {} came back, in {} games: did the server go while they played?",
        returns.len(),
        load.games
    );
    let slowest = within(returns, 100).unwrap_or_default();
    target("the last person back at their table", slowest, most);
}

/// Everyone at every table, the Narrators included.
fn people(load: &Load) -> usize {
    usize::from(load.games) * usize::from(load.players + 1)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "ten minutes long: a full load run"]
async fn a_reconnect_storm() {
    let db = database().await;
    let address = free_address();
    let first = start_at(address, None, &instance(&db)).await;
    let load = load(Style::quick());
    let server = Server::new(address.to_string());
    let (measured, (away, _second)) = play(&server, &load, async |stage| {
        until(&stage, PLAYING).await;
        sleep(SETTLED).await;
        let gone = Instant::now();
        drop(first);
        let second = start_at(address, None, &instance(&db)).await;
        (gone.elapsed(), second)
    })
    .await;
    println!("the server was away for {away:.1?}");
    everyone_came_back(&measured, &load, people(&load), away + BACK);
}

/// Two servers of one instance, and where people reach each.
async fn pair(db: &Database) -> [(Process, std::net::SocketAddr, std::net::SocketAddr); 2] {
    let mut servers = Vec::new();
    for _ in 0..2 {
        let (address, link) = (free_address(), free_address());
        let process = start_at(address, Some(link), &instance(db)).await;
        servers.push((process, address, link));
    }
    servers.try_into().ok().unwrap()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "half an hour long: a full load run"]
async fn an_evening_peak_on_two_servers_while_one_dies() {
    let db = database().await;
    let [(_one, first, _), (two, second, link)] = pair(&db).await;
    let load = load(Style::human());
    let server = Server::new(first.to_string()).and(second.to_string());
    let (measured, _two) = play(&server, &load, async |stage| {
        until(&stage, PLAYING).await;
        sleep(SETTLED * 2).await;
        drop(two);
        // Long enough for its rooms to have moved.
        sleep(SETTLED).await;
        start_at(second, Some(link), &instance(&db)).await
    })
    .await;
    // Half came in by the server that died, and half the rooms were on it.
    everyone_came_back(&measured, &load, people(&load) / 2, LEASE + BACK);
    felt(&measured);
}

/// Someone who came in, and their connection.
async fn comes_in(
    server: &Server,
    who: Admission,
    role: Role,
    seed: u64,
) -> Result<Player, SimError> {
    let mut player =
        Player::connect(server, who, role, Dice::new(seed, 1), Style::instant()).await?;
    let limit = Duration::from_secs(30);
    let there = player.wait_until(|screen| screen.lobby().is_some(), limit);
    there.await?;
    Ok(player)
}

/// Does `what` for each of `count`, `at_once` at a time.
async fn many<T: Send + 'static, F>(
    count: usize,
    at_once: usize,
    what: impl Fn(usize) -> F,
) -> Vec<T>
where
    F: Future<Output = T> + Send + 'static,
{
    let (mut doing, mut done) = (JoinSet::new(), Vec::new());
    for n in 0..count {
        if doing.len() >= at_once {
            done.extend(doing.join_next().await.map(Result::unwrap));
        }
        doing.spawn(what(n));
    }
    while let Some(one) = doing.join_next().await {
        done.push(one.unwrap());
    }
    done
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "minutes long: a full load run"]
async fn idle_rooms_use_no_memory_and_open_again_quickly() {
    let db = database().await;
    let address = free_address();
    let server = Server::new(address.to_string());
    let process = start_at(address, None, &instance(&db)).await;
    let without = size_at_rest(process.pid()).await;
    let rooms = asked("HUSHFIRE_LOAD_ROOMS", 10_000);
    let opened = many(rooms, 32, |_| {
        let server = server.clone();
        async move { server.open("Nia").await.unwrap() }
    })
    .await;
    drop(process);

    let process = start_at(address, None, &instance(&db)).await;
    let with = size_at_rest(process.pid()).await;
    if let (Some(without), Some(with)) = (without, with) {
        println!(
            "{} KB at rest with no rooms, and {} KB with {rooms}",
            without.bytes / 1024,
            with.bytes / 1024
        );
        assert!(
            with.bytes <= without.bytes * 11 / 10,
            "idle rooms take up memory"
        );
    }
    let mut waits = Vec::new();
    for who in opened.into_iter().step_by(rooms.div_ceil(200)) {
        let began = Instant::now();
        let there = comes_in(&server, who, Role::Narrator, 1).await.unwrap();
        waits.push(began.elapsed());
        there.leave().await;
    }
    target("opening one again, 95%", within(&waits, 95).unwrap(), FELT);
}

/// People come and go in one lobby after another until `ends`. Returns how many came.
async fn churn(server: Server, table: u64, ends: Instant) -> Result<u64, SimError> {
    let (mut came, mut dice) = (0, Dice::new(table, 0));
    while Instant::now() < ends {
        let opened = server.open("Nia").await?;
        let room = opened.room.clone();
        let mut narrator = comes_in(&server, opened, Role::Narrator, table).await?;
        for n in 0..20 {
            let name = format!("Player {n}");
            let who = server.join(&room, &name).await?;
            came += 1;
            let role = || Role::Player(name.clone());
            let mut player = comes_in(&server, who.clone(), role(), came).await?;
            // Half drop and come back, and then all but a few leave.
            if dice.chance(500) {
                player.leave().await;
                player = comes_in(&server, who, role(), came).await?;
            }
            if dice.chance(800) {
                player.send(&Sent::Room(RoomRequest::Leave)).await?;
            }
            player.leave().await;
            narrator.drain(Duration::from_millis(5)).await?;
            sleep(dice.between(LEAST_APART, MOST_APART)).await;
        }
        narrator.send(&Sent::Room(RoomRequest::Close)).await?;
        narrator.leave().await;
    }
    Ok(came)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "minutes long: a full load run"]
async fn lobbies_people_come_and_go_in_leave_nothing_behind() {
    let db = database().await;
    let address = free_address();
    let process = start_at(address, None, &instance(&db)).await;
    let server = Server::new(address.to_string());
    let ends = Instant::now() + Duration::from_mins(asked("HUSHFIRE_LOAD_MINUTES", 10));
    let mut lobbies = JoinSet::new();
    for table in 0..16 {
        lobbies.spawn(churn(server.clone(), table, ends));
    }
    let mut sizes = Vec::new();
    while Instant::now() < ends {
        sizes.extend(size_now(process.pid()).await.map(|size| size.bytes));
        sleep(SAMPLE_EVERY).await;
    }
    let came: u64 = lobbies
        .join_all()
        .await
        .into_iter()
        .map(Result::unwrap)
        .sum();
    println!("{came} people came");
    let quarter = sizes.len() / 4;
    let of = |n: usize| {
        median(
            sizes
                .iter()
                .skip(n * quarter)
                .take(quarter)
                .copied()
                .collect(),
        )
    };
    // The first quarter is left out while the server warms up.
    if let (Some(early), Some(late)) = (of(1), of(3)) {
        println!(
            "{} KB early on, {} KB at the end",
            early / 1024,
            late / 1024
        );
        assert!(late <= early * 5 / 4, "the server keeps growing");
    }
}
