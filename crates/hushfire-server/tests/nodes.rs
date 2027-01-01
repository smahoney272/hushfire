//! An instance on two servers ([ADR 0170](../../../docs/adr/0170-rooms-on-several-servers.md)), against a real
//! Postgres and Valkey (Docker must be running, unless `pnpm check` shares them). Each server has a runtime of its own,
//! so that one can die with everything it was doing.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

#[path = "common/team.rs"]
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod team;

#[path = "common/whole.rs"]
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod whole;

use std::sync::Arc;
use std::time::Duration;

use hushfire_server::config::{InstanceConfig, NodesConfig, Secret};
use hushfire_server::room::protocol::Admission;
use hushfire_server::room::{Rooms, Timing};
use serde_json::json;
use tokio::net::TcpListener;
use tokio::runtime::Runtime;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::Error as SocketError;
use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;

use common::{Database, database};
use team::*;

const KEY: &str = "a-key-for-tests-only-of-32-or-more";
const LEASE: Duration = Duration::from_millis(1500);

/// One of an instance's servers.
struct Node {
    server: Arc<Server>,
    config: NodesConfig,
    runtime: Option<Runtime>,
    stop: Option<oneshot::Sender<()>>,
    serving: JoinHandle<()>,
}

impl Node {
    async fn start(database: &Database, config: &InstanceConfig) -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        // Nothing else takes the port in the moment before the server does.
        let free = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let listen = free.local_addr().unwrap();
        drop(free);
        let nodes = NodesConfig {
            address: format!("http://{listen}").parse().unwrap(),
            listen,
            key: Secret::new(KEY),
        };
        let (stop, stopped) = oneshot::channel::<()>();
        let (config, database, ours) = (config.clone(), database.clone(), nodes.clone());
        let starting = runtime.spawn(async move {
            let mut state = Box::pin(hushfire_server::prepare(&config)).await.unwrap();
            let timing = Timing {
                lease: LEASE,
                ..Timing::default()
            };
            let (db, rules) = (state.db.clone(), state.rules.clone());
            state.rooms = Rooms::new(db, config.tenant.clone(), timing, rules)
                .with_nodes(state.valkey.clone(), &ours);
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let until = async {
                let _ = stopped.await;
            };
            let serving = hushfire_server::serve(listener, state.clone(), until);
            let serving = tokio::spawn(async move { serving.await.unwrap() });
            let server = Server {
                state,
                address,
                owner: database.owner().await,
                outbox: hushfire_server::mail::Mailer::outbox(
                    "Hushfire <noreply@localhost>".parse().unwrap(),
                )
                .1,
                config,
                _database: database,
            };
            (Arc::new(server), serving)
        });
        let (server, serving) = starting.await.unwrap();
        Self {
            server,
            config: nodes,
            runtime: Some(runtime),
            stop: Some(stop),
            serving,
        }
    }

    /// Does something on this server's own runtime, so that what it starts dies with the server.
    async fn on<T, F>(&self, what: impl FnOnce(Arc<Server>) -> F) -> T
    where
        T: Send + 'static,
        F: Future<Output = T> + Send + 'static,
    {
        let runtime = self.runtime.as_ref().unwrap();
        runtime.spawn(what(self.server.clone())).await.unwrap()
    }

    async fn open(&self) -> Admission {
        self.on(|server| async move { server.open("Nia").await })
            .await
    }

    async fn join(&self, room: &str, name: &'static str) -> Admission {
        let room = room.to_owned();
        self.on(|server| async move { server.try_join(&room, name).await })
            .await
            .unwrap()
    }

    fn open_rooms(&self) -> usize {
        self.server.state.rooms.open_rooms()
    }

    /// Stops as a server that's being updated does.
    async fn stop(&mut self) {
        self.stop.take().unwrap().send(()).unwrap();
        (&mut self.serving).await.unwrap();
    }

    /// Dies, with everything it was doing.
    fn die(&mut self) {
        self.runtime.take().unwrap().shutdown_background();
    }

    /// Comes in, as soon as this server can say where the room is.
    async fn comes_back(&self, seat: &Admission) -> Screen {
        let trying = async {
            loop {
                let screen = self.server.enter(seat).await;
                if !screen.heard.is_empty() {
                    return screen;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        };
        tokio::time::timeout(PATIENCE, trying).await.unwrap()
    }
}

impl Drop for Node {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

/// Waits for something that happens by itself in time.
async fn until(happens: impl AsyncFn() -> bool) {
    let waiting = async {
        while !happens().await {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(PATIENCE, waiting).await.unwrap();
}

/// Two servers of one instance.
async fn two() -> (Node, Node) {
    let mut database = database().await;
    // Who leads is kept once for each instance, and tests share a Valkey.
    let tenant = own_tenant();
    database.config.tenant = tenant;
    common::set_up(&database).await;
    let mut config = database.config.clone();
    config.public.rooms.online = hushfire_server::config::OnlineRooms::InviteOnly;
    let first = Node::start(&database, &config).await;
    let second = Node::start(&database, &config).await;
    (first, second)
}

/// A room open on `here`, whose people come in by both servers in turn.
async fn lobby(here: &Node, there: &Node) -> Table {
    let mut seats = vec![here.open().await];
    let mut screens = vec![here.server.enter(&seats[0]).await];
    for (i, name) in PLAYERS.into_iter().enumerate() {
        let by = if i % 2 == 0 { there } else { here };
        let seat = by.join(&seats[0].room, name).await;
        screens.push(by.server.enter(&seat).await);
        seats.push(seat);
    }
    assert_eq!((here.open_rooms(), there.open_rooms()), (1, 0));
    Table { seats, screens }
}

async fn start(table: &mut Table) {
    table.screens[0].say(&json!("start")).await;
    for screen in &mut table.screens {
        screen.until("view").await;
    }
    whole::settle(table).await;
}

#[tokio::test]
async fn people_on_two_servers_play_a_whole_game_and_see_only_what_is_theirs() {
    let (here, there) = two().await;
    let mut table = lobby(&here, &there).await;
    start(&mut table).await;
    for seat in &table.seats {
        // The same person is told the same, whichever server they reach.
        let mut near = here.server.enter(seat).await;
        let mut far = there.server.enter(seat).await;
        assert_eq!(near.until("view").await, far.until("view").await);
    }
    for screen in &table.screens[1..] {
        let view = &screen.last("view").unwrap()["view"];
        assert!(view.get("narrator").is_none_or(serde_json::Value::is_null));
    }
    whole::play(&mut table).await;
    assert_eq!((here.open_rooms(), there.open_rooms()), (1, 0));
}

#[tokio::test]
async fn a_change_made_on_one_server_reaches_a_room_on_the_other() {
    let (here, there) = two().await;
    let mut table = lobby(&here, &there).await;
    let rooms = [table.seats[0].room.clone()];
    let known = &there.server.state.rooms;
    // The room's server says who's in it each time it renews its lease.
    until(async || known.with_people(&rooms).await.len() == 1).await;
    until(async || known.usage_everywhere().await.people == 6).await;
    assert_eq!(known.usage().people, 0);

    // A browser reads what it's sent as it comes.
    whole::settle(&mut table).await;
    known.end(&rooms).await;
    for screen in &mut table.screens {
        assert_eq!(screen.ends().await["reason"], "ended");
    }
}

#[tokio::test]
async fn a_server_that_stops_hands_its_rooms_on() {
    let (mut here, there) = two().await;
    let mut table = lobby(&here, &there).await;
    start(&mut table).await;
    let before = table.screens[1].last("view").unwrap()["view"]["table"]["seats"].clone();
    here.stop().await;
    let mut back = there.comes_back(&table.seats[1]).await;
    let after = back.until("view").await["view"]["table"]["seats"].clone();
    assert_eq!(after, before);
    assert_eq!(there.open_rooms(), 1);
}

#[tokio::test]
async fn a_room_whose_server_dies_opens_on_another() {
    let (mut here, there) = two().await;
    let mut table = lobby(&here, &there).await;
    start(&mut table).await;
    here.die();
    // Whoever came by the other server is dropped as well, so that their browser comes back.
    while table.screens[1].read().await.is_some() {}
    let mut back = there.comes_back(&table.seats[1]).await;
    back.until("view").await;
    assert_eq!(there.open_rooms(), 1);
}

#[tokio::test]
async fn a_server_that_has_lost_a_room_stops_running_it() {
    let (here, there) = two().await;
    let mut table = lobby(&here, &there).await;
    let state = &here.server.state;
    let key = state
        .tenant
        .id
        .key(&format!("room-at:{}", table.seats[0].room));
    let taken = "return redis.call('HSET', KEYS[1], 'at', ARGV[1])";
    let other = there.config.address.as_str().trim_end_matches('/');
    let _: i64 = state
        .valkey
        .script(taken, &[key], &[other.to_owned()])
        .await
        .unwrap();
    for screen in &mut table.screens {
        while screen.read().await.is_some() {}
    }
    until(async || here.open_rooms() == 0).await;
}

#[tokio::test]
async fn one_server_at_a_time_does_what_is_done_once() {
    let (mut here, mut there) = two().await;
    let leads = |node: &Node| node.server.state.rooms.leads();
    until(async || leads(&here) || leads(&there)).await;
    // Longer than a lease, so both have looked again.
    tokio::time::sleep(LEASE * 2).await;
    assert_ne!(leads(&here), leads(&there));
    let (leader, other) = if leads(&here) {
        (&mut here, &there)
    } else {
        (&mut there, &here)
    };
    leader.stop().await;
    until(async || leads(other)).await;
    assert!(!leads(leader));
}

#[tokio::test]
async fn only_the_instances_own_servers_can_link() {
    let (here, _there) = two().await;
    let room = here.open().await.room;
    let at = here.config.address.as_str().replacen("http", "ws", 1);
    let dial = async |format: u32, key: Option<&str>| {
        let url = format!("{at}link/{format}/{room}");
        let mut request = url.into_client_request().unwrap();
        if let Some(key) = key {
            let shown = format!("Bearer {key}").parse().unwrap();
            request.headers_mut().insert("authorization", shown);
        }
        match tokio_tungstenite::connect_async(request).await {
            Ok(_) => 101,
            Err(SocketError::Http(refused)) => refused.status().as_u16(),
            Err(other) => panic!("{other}"),
        }
    };
    assert_eq!(dial(1, None).await, 401);
    assert_eq!(dial(1, Some("not the key")).await, 401);
    assert_eq!(dial(2, Some(KEY)).await, 501);
    assert_eq!(dial(1, Some(KEY)).await, 101);
    // What everyone reaches has no way in.
    let public = format!("ws://{}/link/1/{room}", here.server.address);
    let refused = tokio_tungstenite::connect_async(public).await.unwrap_err();
    assert!(matches!(refused, SocketError::Http(r) if r.status() == 404));
}
