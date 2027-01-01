//! How much one connection or account can do (ADR 0050), over the server's own routes, against a
//! real Postgres and Valkey (Docker must be running, unless `pnpm check` shares them). The limits on
//! signing in and making accounts are in `accounts.rs`.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

#[path = "common/team.rs"]
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod team;

use std::net::{Ipv6Addr, SocketAddr};

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use hushfire_server::account::{person as person_of, store};
use hushfire_server::db;
use hushfire_server::limits::Limits;
use hushfire_server::valkey::Valkey;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

use team::*;

/// A connection nobody else has. Test runs can share a Valkey, which counts by address.
fn somewhere() -> Ipv6Addr {
    Ipv6Addr::from(Uuid::new_v4().as_u128())
}

/// Opens a page from an address.
async fn open(server: &Server, from: Ipv6Addr, path: &str) -> StatusCode {
    let mut request = Request::get(path).body(Body::empty()).unwrap();
    let address = SocketAddr::from((from, 443));
    request.extensions_mut().insert(ConnectInfo(address));
    let router = hushfire_server::router(server.state.clone());
    router.oneshot(request).await.unwrap().status()
}

/// Sends something from an address. Returns the status, and why it was refused if it was.
async fn send(server: &Server, from: Ipv6Addr, path: &str, name: &str) -> (StatusCode, Value) {
    let body = json!({ "who": { "name": name }, "born": born() });
    let mut request = Request::post(path)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let address = SocketAddr::from((from, 443));
    request.extensions_mut().insert(ConnectInfo(address));
    let response = hushfire_server::router(server.state.clone())
        .oneshot(request)
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap_or_default();
    (status, body["reason"].clone())
}

async fn limited(limits: Limits) -> Server {
    Server::start_with(|config| config.limits = limits).await
}

const CREATED: (StatusCode, Value) = (StatusCode::CREATED, Value::Null);

fn too_many() -> (StatusCode, Value) {
    (StatusCode::TOO_MANY_REQUESTS, json!("too-many"))
}

#[tokio::test]
async fn one_connection_can_open_only_so_many_rooms() {
    let server = limited(Limits {
        rooms_an_hour: 2,
        ..common::NO_LIMITS
    })
    .await;
    let here = somewhere();
    let open = |from, name| send(&server, from, "/api/rooms", name);
    assert_eq!(open(here, "Nia").await, CREATED);
    // A name that has to be changed doesn't use one up.
    for _ in 0..3 {
        assert_eq!(open(here, " ").await.1, "bad-name");
    }
    assert_eq!(open(here, "Nia").await, CREATED);
    assert_eq!(open(here, "Nia").await, too_many());
    // The rest of its /64 is the same connection, and anywhere else isn't.
    let neighbour = Ipv6Addr::from(here.to_bits() ^ 1);
    assert_eq!(open(neighbour, "Ola").await, too_many());
    assert_eq!(open(somewhere(), "Ola").await, CREATED);
    let rooms: i64 = sqlx::query_scalar("SELECT count(*) FROM rooms")
        .fetch_one(&server.owner)
        .await
        .unwrap();
    assert_eq!(rooms, 3);
}

#[tokio::test]
async fn one_connection_can_join_only_so_many_times_whether_or_not_theres_a_room() {
    let server = limited(Limits {
        joins_an_hour: 3,
        ..common::NO_LIMITS
    })
    .await;
    let mut table = server.lobby().await;
    let people = |room: &str| format!("/api/rooms/{room}/people");
    let (real, none) = (people(&table.seats[0].room), people(&"0".repeat(32)));
    let here = somewhere();
    assert_eq!(send(&server, here, &real, "Wren").await, CREATED);
    for _ in 0..2 {
        assert_eq!(send(&server, here, &none, "Wren").await.1, "not-found");
    }
    // Now it's told the same whether or not the room is there.
    assert_eq!(send(&server, here, &real, "Xan").await, too_many());
    assert_eq!(send(&server, here, &none, "Xan").await, too_many());
    // It can still open one, and others can still join.
    assert_eq!(send(&server, here, "/api/rooms", "Xan").await, CREATED);
    assert_eq!(send(&server, somewhere(), &real, "Xan").await, CREATED);
    table.screens[0].settle().await;
}

#[tokio::test]
async fn one_connection_can_open_only_so_many_shared_recaps() {
    let server = limited(Limits {
        recaps_an_hour: 2,
        ..common::NO_LIMITS
    })
    .await;
    let here = somewhere();
    let none = format!("/api/recaps/{}", "0".repeat(64));
    // Tries that lead nowhere count, and so does stepping through one.
    assert_eq!(open(&server, here, &none).await, StatusCode::NOT_FOUND);
    let replay = format!("{none}/replay");
    assert_eq!(open(&server, here, &replay).await, StatusCode::NOT_FOUND);
    assert_eq!(
        open(&server, here, &none).await,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(
        open(&server, somewhere(), &none).await,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn nothing_with_a_limit_is_let_through_while_it_cant_be_counted() {
    let mut server = Server::start().await;
    let nowhere = common::config_with("postgres://nobody@127.0.0.1:1/none", common::NO_VALKEY);
    server.state.valkey = Valkey::connect_lazy(&nowhere.valkey).unwrap();
    let refused = (StatusCode::SERVICE_UNAVAILABLE, json!("unavailable"));
    assert_eq!(
        send(&server, somewhere(), "/api/rooms", "Nia").await,
        refused
    );
}

/// Each room has its own limit, so an account could otherwise go from room to room reporting.
#[tokio::test]
async fn one_account_can_make_only_so_many_reports_a_day_whichever_rooms_theyre_in() {
    let server = Server::start().await;
    let (busy, other) = (server.sign_up("busy").await, server.sign_up("other").await);
    let mut table = server.lobby().await;
    for (who, seat) in [(&busy, 1), (&other, 2)] {
        let (status, body) = server.keep(who, &table.seats[seat]).await;
        assert!(status.is_success(), "{body}");
    }
    table.screens[1].report(person(3), "spam").await;
    // 29 more today and one before that, all in other rooms.
    sqlx::query(
        "INSERT INTO reports
         SELECT (jsonb_populate_record(r, jsonb_build_object(
             'id', gen_random_uuid(), 'room', 'room-' || n,
             'created_at', now() - CASE n WHEN 30 THEN interval '25 hours' ELSE interval '2 hours' END
         ))).* FROM reports r, generate_series(1, 30) n",
    )
    .execute(&server.owner)
    .await
    .unwrap();
    assert_eq!(table.screens[1].refused(person(4)).await, "too-many");
    // Nobody else is held to it.
    table.screens[2].report(person(3), "spam").await;
    // As the day passes, they can report again.
    server
        .sql("UPDATE reports SET created_at = created_at - interval '23 hours' WHERE room = 'room-1'")
        .await;
    table.screens[1].report(person(4), "spam").await;
}

#[tokio::test]
async fn the_rules_know_how_old_an_account_is() {
    let server = Server::start().await;
    let ana = server.sign_up("ana").await.account;
    let hours = async || {
        let tenant = &server.state.tenant.id;
        let mut tx = db::begin(&server.state.db, tenant).await.unwrap();
        let row = store::account(&mut tx, tenant, ana).await.unwrap();
        let person = person_of(&mut tx, tenant, &row.unwrap()).await.unwrap();
        person.account_hours
    };
    assert_eq!(hours().await, Some(0));
    server
        .sql("UPDATE accounts SET created_at = now() - interval '23 hours 59 minutes'")
        .await;
    assert_eq!(hours().await, Some(23), "not rounded up to a day");
    server
        .sql("UPDATE accounts SET created_at = now() - interval '24 hours'")
        .await;
    assert_eq!(hours().await, Some(24));
}
