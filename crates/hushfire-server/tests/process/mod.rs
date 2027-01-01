//! The server in a process of its own, as it runs on an instance, and how big that process is.
//! The load check, the soak and the chaos run start it like this, so the simulated players playing
//! on it from the test's own process aren't counted in its size.

#![allow(
    clippy::unwrap_used,
    unreachable_pub,
    reason = "shared by test files, which panic on setup failures"
)]

use std::fmt::Write as _;
use std::fs;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use hushfire_server::config::{
    ENV_CONFIG_PATH, ENV_DATABASE_MIGRATION_URL, ENV_DATABASE_URL, ENV_LISTEN, ENV_NODE_ADDRESS,
    ENV_NODES_KEY, ENV_VALKEY_URL,
};
use tokio::task::spawn_blocking;
use tokio::time::{Instant, sleep};

/// How often the server's size is read while the games are played.
pub const SAMPLE_EVERY: Duration = Duration::from_millis(500);

const EXAMPLE: &str = include_str!("../../../../deploy/instance.example.toml");

/// A process's size, and how the operating system counted it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    /// Bytes.
    pub bytes: u64,
    /// How they were counted, such as `rss-linux`.
    pub kind: &'static str,
}

/// The size of process `pid`: its resident set on Linux, read from `/proc`.
#[cfg(target_os = "linux")]
pub fn size_of(pid: u32) -> Option<Size> {
    let status = fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let line = status.lines().find(|l| l.starts_with("VmRSS:"))?;
    Some(Size {
        bytes: kilobytes(line)? * 1024,
        kind: "rss-linux",
    })
}

/// The size of process `pid`: its working set on Windows, from `tasklist`, which comes with
/// Windows. A program can't read another's size without it, or code this workspace doesn't allow.
#[cfg(windows)]
pub fn size_of(pid: u32) -> Option<Size> {
    let filter = format!("PID eq {pid}");
    let output = Command::new("tasklist")
        .args(["/FI", &filter, "/FO", "CSV", "/NH"])
        .output()
        .ok()?;
    // One line like `"hushfire-server.exe","1234","Console","1","45,676 K"`.
    let text = String::from_utf8_lossy(&output.stdout);
    let last = text.trim().rsplit("\",\"").next()?;
    Some(Size {
        bytes: kilobytes(last)? * 1024,
        kind: "working-set-windows",
    })
}

/// No way to read it here, so memory isn't measured.
#[cfg(not(any(target_os = "linux", windows)))]
pub fn size_of(_pid: u32) -> Option<Size> {
    None
}

/// The kilobytes in a figure like `VmRSS:   45676 kB` or `45,676 K`, whatever separates thousands.
pub fn kilobytes(text: &str) -> Option<u64> {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// The middle value, or `None` if there are none.
pub fn median(mut values: Vec<u64>) -> Option<u64> {
    values.sort_unstable();
    values.get(values.len() / 2).copied()
}

/// The server, in a process of its own so its size is only its own. Stopped when dropped.
pub struct Process(Child);

impl Process {
    /// The process's id.
    pub fn pid(&self) -> u32 {
        self.0.id()
    }

    /// Whether it's still running.
    pub fn running(&mut self) -> bool {
        self.0.try_wait().unwrap().is_none()
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// How much processor time `pid` has used. It's in hundredths of a second on Linux, and in whole seconds on Windows.
#[cfg(target_os = "linux")]
pub fn work_of(pid: u32) -> Option<Duration> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The program's name is in brackets and can hold spaces. User and system time are the 12th and 13th after it.
    let mut after = stat.rsplit_once(')')?.1.split_whitespace().skip(11);
    let mut ticks = || after.next()?.parse::<u64>().ok();
    Some(Duration::from_millis((ticks()? + ticks()?) * 10))
}

/// How much processor time `pid` has used. It's in hundredths of a second on Linux, and in whole seconds on Windows.
#[cfg(windows)]
pub fn work_of(pid: u32) -> Option<Duration> {
    let filter = format!("PID eq {pid}");
    let output = Command::new("tasklist")
        .args(["/V", "/FI", &filter, "/FO", "CSV", "/NH"])
        .output()
        .ok()?;
    // The eighth is like `0:01:23`.
    let text = String::from_utf8_lossy(&output.stdout);
    let clock = text.trim().split("\",\"").nth(7)?;
    let seconds = clock.split(':').try_fold(0, |so_far, part| {
        Some(so_far * 60 + part.parse::<u64>().ok()?)
    })?;
    Some(Duration::from_secs(seconds))
}

/// No way to read it here.
#[cfg(not(any(target_os = "linux", windows)))]
pub fn work_of(_pid: u32) -> Option<Duration> {
    None
}

/// The parts of an instance that outlive any one server.
pub struct Instance<'a> {
    /// Where the server's login reaches the database.
    pub database: &'a str,
    /// Where the login that migrates does.
    pub owner: &'a str,
    pub valkey: &'a str,
}

/// An address nothing listens at yet.
pub fn free_address() -> SocketAddr {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
}

/// Starts the server binary with rooms on, serving with the `database` login and migrating with
/// the `owner` one, and waits until it listens.
pub async fn start_server(database: &str, owner: &str, valkey: &str) -> (Process, SocketAddr) {
    let instance = Instance {
        database,
        owner,
        valkey,
    };
    let address = free_address();
    (start_at(address, None, &instance).await, address)
}

/// Starts a server at `address`, as one of several if it has somewhere to listen for the others.
pub async fn start_at(
    address: SocketAddr,
    link: Option<SocketAddr>,
    instance: &Instance<'_>,
) -> Process {
    let name = format!("instance-{}.toml", address.port());
    let config = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    // Every simulated person comes from one address, so the limits are out of the way.
    let mut rooms_on = EXAMPLE
        .replace("online = \"off\"", "online = \"invite_only\"")
        .replace("rooms_an_hour = 30", "rooms_an_hour = 1000000")
        .replace("joins_an_hour = 300", "joins_an_hour = 1000000");
    assert_ne!(rooms_on, EXAMPLE, "the example config turns rooms off");
    let mut command = Command::new(env!("CARGO_BIN_EXE_hushfire-server"));
    if let Some(listen) = link {
        write!(rooms_on, "\n[nodes]\nlisten = \"{listen}\"\n").unwrap();
        command
            .env(ENV_NODE_ADDRESS, format!("http://{listen}"))
            .env(ENV_NODES_KEY, "a-key-for-tests-only-of-32-or-more");
    }
    fs::write(&config, rooms_on).unwrap();
    let child = command
        .env(ENV_CONFIG_PATH, &config)
        .env(ENV_DATABASE_URL, instance.database)
        .env(ENV_DATABASE_MIGRATION_URL, instance.owner)
        .env(ENV_VALKEY_URL, instance.valkey)
        .env(ENV_LISTEN, address.to_string())
        .env("RUST_LOG", "warn")
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let mut process = Process(child);
    let began = Instant::now();
    // It listens once it's ready: migrated, and Valkey answering.
    while TcpStream::connect(address).is_err() {
        assert!(process.running(), "the server stopped before it listened");
        assert!(
            began.elapsed() < Duration::from_mins(2),
            "the server didn't listen"
        );
        sleep(Duration::from_millis(100)).await;
    }
    process
}

/// The server's size now, read on a thread that may wait.
pub async fn size_now(pid: u32) -> Option<Size> {
    spawn_blocking(move || size_of(pid)).await.unwrap()
}

/// The server's size while nothing is happening: the middle of a few readings.
pub async fn size_at_rest(pid: u32) -> Option<Size> {
    let mut readings = Vec::new();
    for _ in 0..5 {
        readings.push(size_now(pid).await?);
        sleep(SAMPLE_EVERY).await;
    }
    let kind = readings.first()?.kind;
    let bytes = median(readings.iter().map(|s| s.bytes).collect())?;
    Some(Size { bytes, kind })
}
