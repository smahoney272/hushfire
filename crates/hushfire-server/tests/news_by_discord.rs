//! News by Discord message (ADR 0160), against a stand-in for Discord: who's written to, what it says, and what happens
//! when Discord won't let the bot write to them.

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

use axum::Json;
use axum::body::Bytes;
use axum::http::{Method, StatusCode, Uri};
use axum::response::{IntoResponse as _, Response};
use hushfire_server::config::{DiscordConfig, InstanceConfig, Secret, SignInMethod};
use hushfire_server::news::send_news;
use listed::{Listing, game_saying};
use serde_json::{Value, json};
use team::{ORIGIN, SignedIn};
use tokio::net::TcpListener;

const CHOICES: &str = "/api/news/choices";

/// Whom the bot has written to, and what. The second is whether they've closed their messages to it.
type World = Arc<Mutex<(Vec<(String, String)>, bool)>>;

fn answer(world: &World, method: &Method, uri: &Uri, body: &Bytes) -> Response {
    let mut world = world.lock().unwrap();
    let path = uri.path().strip_prefix("/api/v10/").unwrap();
    let path: Vec<&str> = path.split('/').collect();
    let body: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    match (method.as_str(), path.as_slice()) {
        ("POST", ["users", "@me", "channels"]) => {
            // The channel with someone is numbered after them.
            let who = body["recipient_id"].as_str().unwrap();
            Json(json!({ "id": format!("9{who}") })).into_response()
        }
        ("POST", ["channels", _, "messages"]) if world.1 => {
            let no = json!({ "code": 50007, "message": "Cannot send messages to this user" });
            (StatusCode::FORBIDDEN, Json(no)).into_response()
        }
        ("POST", ["channels", channel, "messages"]) => {
            assert_eq!(body["allowed_mentions"], json!({ "parse": [] }));
            let words = body["content"].as_str().unwrap().to_owned();
            assert!(words.chars().count() <= 2000);
            world.0.push((channel[1..].to_owned(), words));
            Json(json!({ "id": "1" })).into_response()
        }
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

/// An instance with a bot, where Nia signs in with Discord too.
async fn listing() -> (Listing, World) {
    let world = World::default();
    let theirs = world.clone();
    let app =
        axum::Router::new().fallback(move |method: Method, uri: Uri, body: Bytes| async move {
            answer(&theirs, &method, &uri, &body)
        });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await });
    let discord = DiscordConfig {
        client_id: "12".to_owned(),
        client_secret: Secret::new("secret"),
        bot: Some(Secret::new("bot-token")),
        commands: false,
        site: format!("http://{address}").parse().unwrap(),
    };
    let set = |config: &mut InstanceConfig| {
        config.discord = Some(discord);
        config.public.accounts.methods.push(SignInMethod::Discord);
    };
    let listing = Box::pin(Listing::with(set)).await;
    let sql = "INSERT INTO account_methods (tenant, id, account, kind, subject)
               SELECT tenant, gen_random_uuid(), account, 'discord', '100'
               FROM account_methods WHERE subject = 'nia@example.org'";
    listing.club.server.sql(sql).await;
    (listing, world)
}

fn chosen(pace: &str, way: &str) -> Value {
    let paces = json!({ "seats": pace, "answers": pace, "invitations": pace, "asking": pace, "reminders": pace, "changes": pace, "games": pace, "friends": pace, "messages": pace });
    json!({ "paces": paces, "quiet": null, "zone": "UTC", "way": way })
}

/// Sol asks for a chair in a game of Nia's.
async fn asks(listing: &Listing, title: &str) -> String {
    let request = json!({ "taking": "request" });
    let path = listing.made(game_saying(48, title, request)).await;
    let body = json!({ "called": "Sol", "note": "Hello" });
    let server = &listing.club.server;
    server
        .done(&format!("{path}/seat"), &listing.sol, body)
        .await;
    path
}

/// Ten minutes pass, and this is what the bot has written since it was last looked at.
async fn told(listing: &Listing, world: &World) -> Vec<(String, String)> {
    let server = &listing.club.server;
    server
        .sql(
            "UPDATE news SET at = at - interval '10 minutes';
             UPDATE news_choices SET since = since - interval '1 day', mailed_at = mailed_at - interval '10 minutes'",
        )
        .await;
    send_news(&server.state).await.unwrap();
    std::mem::take(&mut world.lock().unwrap().0)
}

async fn now(listing: &Listing, who: &SignedIn) -> Value {
    listing.club.server.get(CHOICES, who).await.1
}

#[tokio::test]
async fn news_goes_by_discord_message_to_whoever_chooses_it() {
    let (listing, world) = listing().await;
    let club = &listing.club;
    let (server, nia) = (&club.server, &club.nia);
    // Someone who doesn't sign in with Discord can't.
    let closed = listing.no(&listing.sol, CHOICES, chosen("at-once", "discord"));
    assert_eq!(closed.await, "discord-closed");
    assert_eq!(now(&listing, &listing.sol).await["discord"], false);
    assert_eq!(now(&listing, nia).await["discord"], true);

    // The bot says hello once, which shows that it can.
    for pace in ["daily", "at-once"] {
        server.done(CHOICES, nia, chosen(pace, "discord")).await;
    }
    let hello = std::mem::take(&mut world.lock().unwrap().0);
    assert_eq!(hello.len(), 1, "{hello:?}");
    assert_eq!(hello[0].0, "100");
    assert!(hello[0].1.starts_with("Your news from"), "{hello:?}");

    let emails = server.outbox.sent().len();
    let path = asks(&listing, "**Ash** @everyone").await;
    let told_nia = told(&listing, &world).await;
    let game = path.replace("/api/listings/", "/games/");
    let key: String = sqlx::query_scalar("SELECT stop_key FROM news_choices")
        .fetch_one(&server.owner)
        .await
        .unwrap();
    let says = format!(
        "**Someone is asking for a chair in \\*\\*Ash\\*\\* \\@everyone**\nOne person is waiting for your answer\\.\n\n\
         See it: <{ORIGIN}{game}>\nStop these messages: <{ORIGIN}/news/email#{key}>"
    );
    assert_eq!(told_nia, [("100".to_owned(), says)]);
    assert_eq!(
        server.outbox.sent().len(),
        emails,
        "it doesn't go by email too"
    );

    // Several go together, and what doesn't fit is counted.
    listing.played("sol").await;
    for title in ["A", "B", "C", "D", "E", "F"] {
        asks(&listing, title).await;
    }
    let several = told(&listing, &world).await;
    assert_eq!(several.len(), 1);
    let words = &several[0].1;
    assert_eq!(words.matches("Someone is asking").count(), 5, "{words}");
    assert!(words.contains("\n\nAnd 1 more.\n\n"), "{words}");
}

#[tokio::test]
async fn nothing_more_is_sent_once_discord_refuses() {
    let (listing, world) = listing().await;
    let club = &listing.club;
    let (server, nia) = (&club.server, &club.nia);
    world.lock().unwrap().1 = true;
    let closed = listing.no(nia, CHOICES, chosen("at-once", "discord")).await;
    assert_eq!(closed, "discord-closed");
    assert_eq!(now(&listing, nia).await["choices"]["way"], "email");

    world.lock().unwrap().1 = false;
    server
        .done(CHOICES, nia, chosen("at-once", "discord"))
        .await;
    world.lock().unwrap().1 = true;
    asks(&listing, "Ash").await;
    assert_eq!(told(&listing, &world).await.len(), 1, "only the hello");
    assert_eq!(now(&listing, nia).await["refused"], true);
    world.lock().unwrap().1 = false;
    asks(&listing, "Flint").await;
    assert_eq!(told(&listing, &world).await, []);

    // They choose it again, and what's happened since they first chose still comes.
    server
        .done(CHOICES, nia, chosen("at-once", "discord"))
        .await;
    assert_eq!(now(&listing, nia).await["refused"], false);
    let again = told(&listing, &world).await;
    assert_eq!(again.len(), 2, "a hello, and Flint: {again:?}");
    assert!(again[1].1.contains("Flint"));
}
