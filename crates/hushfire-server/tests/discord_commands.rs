//! Commands typed on Discord ([ADR 0158](../../../docs/adr/0158-commands-on-discord.md)), against a stand-in for Discord:
//! that only Discord can send them, and that they answer with nothing that needs an account to see.

#![allow(clippy::unwrap_used, reason = "tests may panic on setup failures")]

#[path = "common/club.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod club;
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod common;
#[path = "common/listed.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod listed;
#[path = "common/spaces.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod spaces;
#[path = "common/team.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod team;

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::body::{Body, Bytes};
use axum::http::{Method, Request, StatusCode, Uri};
use http_body_util::BodyExt as _;
use hushfire_server::account::secret::hex;
use hushfire_server::config::{DiscordConfig, InstanceConfig, Secret, SignInMethod};
use listed::{Listing, game_saying};
use ring::signature::{Ed25519KeyPair, KeyPair as _};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tower::ServiceExt as _;

const PATH: &str = "/api/discord/commands";

/// What Discord was asked to change, in order.
type Told = Arc<Mutex<Vec<(String, Value)>>>;

fn key() -> Ed25519KeyPair {
    Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap()
}

fn now() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.unwrap().as_secs()
}

async fn discord() -> (DiscordConfig, Told) {
    let told = Told::default();
    let notes = told.clone();
    let app =
        axum::Router::new().fallback(move |method: Method, uri: Uri, body: Bytes| async move {
            if method != Method::GET {
                let body = serde_json::from_slice(&body).unwrap();
                let asked = format!("{method} {}", uri.path());
                notes.lock().unwrap().push((asked, body));
            }
            let key = hex(key().public_key().as_ref());
            axum::Json(json!({ "id": "1", "verify_key": key, "interactions_endpoint_url": null }))
        });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await });
    let config = DiscordConfig {
        client_id: "12".to_owned(),
        client_secret: Secret::new("secret"),
        bot: Some(Secret::new("bot-token")),
        commands: true,
        site: format!("http://{address}").parse().unwrap(),
    };
    (config, told)
}

/// An instance whose bot has commands, once Discord knows them.
async fn listing(feed: bool) -> (Listing, Told) {
    let (discord, told) = discord().await;
    let set = |config: &mut InstanceConfig| {
        config.public.rooms.feed = feed;
        config.tenant = team::own_tenant();
        config.discord = Some(discord);
        config.public.accounts.methods.push(SignInMethod::Discord);
    };
    let listing = Box::pin(Listing::with(set)).await;
    for _ in 0..600 {
        if told.lock().unwrap().len() == 2 {
            return (listing, told);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("Discord was never told of the commands");
}

/// Sends what someone typed, signed over `signed`, and returns the answer.
async fn sends(listing: &Listing, at: u64, signed: &Value, body: &Value) -> (StatusCode, Value) {
    let signature = key().sign(format!("{at}{signed}").as_bytes());
    let request = Request::builder()
        .method(Method::POST)
        .uri(PATH)
        .header("content-type", "application/json")
        .header("x-signature-ed25519", hex(signature.as_ref()))
        .header("x-signature-timestamp", at.to_string())
        .body(Body::from(body.to_string()))
        .unwrap();
    let app = hushfire_server::router(listing.club.server.state.clone());
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

fn command(name: &str) -> Value {
    json!({ "type": 2, "data": { "name": name }, "member": { "user": { "id": "100" } } })
}

/// What someone who types a command is answered.
async fn types(listing: &Listing, name: &str) -> String {
    let command = command(name);
    let (status, answer) = sends(listing, now(), &command, &command).await;
    assert_eq!(status, StatusCode::OK);
    let data = &answer["data"];
    // Only they see it, and it mentions nobody.
    assert_eq!((&answer["type"], &data["flags"]), (&json!(4), &json!(68)));
    assert_eq!(data["allowed_mentions"], json!({ "parse": [] }));
    data["content"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn discord_is_told_the_commands_and_where_to_send_them() {
    let (_listing, told) = listing(false).await;
    let told = told.lock().unwrap().clone();
    let (asked, commands) = &told[0];
    assert_eq!(asked, "PUT /api/v10/applications/12/commands");
    let names: Vec<&Value> = commands
        .as_array()
        .unwrap()
        .iter()
        .map(|c| &c["name"])
        .collect();
    assert_eq!(names, ["play"], "there's no feed to list games from");
    let (asked, address) = &told[1];
    assert_eq!(asked, "PATCH /api/v10/applications/@me");
    let there = format!("{}{PATH}", team::ORIGIN);
    assert_eq!(address, &json!({ "interactions_endpoint_url": there }));
}

#[tokio::test]
async fn only_what_discord_has_just_signed_is_answered() {
    let (listing, _) = listing(false).await;
    let ping = json!({ "type": 1 });
    let good = sends(&listing, now(), &ping, &ping).await;
    assert_eq!(good, (StatusCode::OK, json!({ "type": 1 })));
    // Something else was signed, and something was signed too long ago.
    let other = sends(&listing, now(), &ping, &command("play")).await;
    assert_eq!(other.0, StatusCode::UNAUTHORIZED);
    let old = sends(&listing, now() - 600, &ping, &ping).await;
    assert_eq!(old.0, StatusCode::UNAUTHORIZED);
    let unsigned = listing.club.server.stranger(Method::POST, PATH, ping).await;
    assert_eq!(unsigned.0, StatusCode::UNAUTHORIZED);

    let play = types(&listing, "play").await;
    assert!(play.contains(&format!("<{}/>", team::ORIGIN)), "{play}");
}

#[tokio::test]
async fn games_lists_only_what_the_feed_tells_anyone() {
    let (listing, _) = listing(true).await;
    let none = types(&listing, "games").await;
    assert!(none.starts_with("No games"), "{none}");
    let title = "[Free](https://x.example) @everyone";
    listing.made(game_saying(24, title, json!({}))).await;
    let state = &listing.club.server.state;
    let afresh = async || {
        let key = state.tenant.id.key("feed");
        state.valkey.take(&key).await.unwrap();
    };
    // The space hasn't said that it can be told to anyone.
    afresh().await;
    assert!(types(&listing, "games").await.starts_with("No games"));
    let (server, ana) = (&listing.club.server, &listing.club.ana);
    let on = json!({ "on": true });
    server.change(ana, &listing.club.space, "in-feed", on).await;
    afresh().await;
    let games = types(&listing, "games").await;
    let title = r"[\[Free\]\(https\:\/\/x\.example\) \@everyone](<";
    assert!(games.contains(title), "{games}");
    assert!(
        games.contains("/games/") && games.contains("chairs free"),
        "{games}"
    );
}

#[tokio::test]
async fn an_instance_without_commands_has_no_such_address() {
    let set = |config: &mut InstanceConfig| config.tenant = team::own_tenant();
    let listing = Box::pin(Listing::with(set)).await;
    let ping = json!({ "type": 1 });
    let (status, _) = sends(&listing, now(), &ping, &ping).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
