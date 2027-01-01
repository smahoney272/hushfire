//! Listed games posted to a channel on Discord ([ADR 0159](../../../docs/adr/0159-listings-on-discord.md)), against a
//! stand-in for Discord: who chooses the channel, exactly what a post says, and what's never posted.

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

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use axum::Json;
use axum::body::Bytes;
use axum::http::{Method, StatusCode, Uri};
use axum::response::{IntoResponse as _, Response};
use hushfire_server::config::{DiscordConfig, InstanceConfig, Secret, SignInMethod};
use hushfire_server::listings::post_on_discord;
use listed::{Listing, game_saying};
use serde_json::{Value, json};
use team::{ORIGIN, SignedIn};
use tokio::net::TcpListener;

/// The server "Owls", its channel for games, one marked for adults, and one the bot can't write in.
const OWLS: &str = "500";
const GAMES: &str = "601";
const ADULTS: &str = "602";
const SECRET: &str = "603";
/// Who owns it, on Discord.
const OWNER: &str = "100";

/// Discord, as far as posting needs it.
#[derive(Default)]
struct World {
    /// What's posted: the channel and the words, by the message's id.
    posts: BTreeMap<u32, (String, String)>,
    nonces: BTreeMap<String, u32>,
    made: u32,
    /// Whether the bot has been shut out of every channel.
    shut: bool,
}

type Shared = Arc<Mutex<World>>;

fn no(status: StatusCode, code: u32) -> Response {
    (status, Json(json!({ "code": code, "message": "No" }))).into_response()
}

fn channel(id: &str, name: &str, kind: u8) -> Value {
    json!({ "id": id, "name": name, "type": kind, "nsfw": id == ADULTS })
}

fn answer(world: &Shared, method: &Method, uri: &Uri, body: &Bytes) -> Response {
    let mut world = world.lock().unwrap();
    let path = uri.path().strip_prefix("/api/v10/").unwrap();
    let path: Vec<&str> = path.split('/').collect();
    let body: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    let words = || body["content"].as_str().unwrap().to_owned();
    if method == Method::POST || method == Method::PATCH {
        // Nobody is ever mentioned.
        assert_eq!(body["allowed_mentions"], json!({ "parse": [] }));
    }
    let said = match (method.as_str(), path.as_slice()) {
        ("GET", ["users", "@me", "guilds"]) => {
            json!([{ "id": OWLS, "name": "Owls", "permissions": "8" }])
        }
        ("GET", ["guilds", OWLS]) => json!({ "id": OWLS, "owner_id": OWNER, "roles": [] }),
        ("GET", ["guilds", OWLS, "members", _]) => json!({ "roles": [] }),
        ("GET", ["guilds", OWLS, "roles"]) => json!([]),
        ("GET", ["guilds", OWLS, "channels"]) => json!([
            channel("600", "Voice", 2),
            channel(GAMES, "games", 0),
            channel(ADULTS, "late-games", 0),
            channel(SECRET, "staff", 5),
        ]),
        ("GET", ["channels", id]) => channel(id, "games", 0),
        ("POST" | "PATCH" | "DELETE", ["channels", id, ..]) if world.shut || *id == SECRET => {
            return no(StatusCode::FORBIDDEN, 50001);
        }
        ("POST", ["channels", id, "messages"]) => {
            let nonce = body["nonce"].as_str().map(str::to_owned);
            let again = nonce.as_ref().and_then(|n| world.nonces.get(n)).copied();
            let message = again.unwrap_or(world.made + 1);
            if again.is_none() {
                world.made = message;
                world.posts.insert(message, ((*id).to_owned(), words()));
                nonce.map(|nonce| world.nonces.insert(nonce, message));
            }
            json!({ "id": message.to_string() })
        }
        ("PATCH", ["channels", _, "messages", id]) => {
            let Some(post) = world.posts.get_mut(&id.parse().unwrap()) else {
                return no(StatusCode::NOT_FOUND, 10008);
            };
            post.1 = words();
            json!({ "id": id })
        }
        ("DELETE", ["channels", _, "messages", id]) => {
            if world.posts.remove(&id.parse().unwrap()).is_none() {
                return no(StatusCode::NOT_FOUND, 10008);
            }
            json!({})
        }
        _ => return no(StatusCode::NOT_FOUND, 0),
    };
    Json(said).into_response()
}

/// A space that lists games, on an instance with a bot. Ana, who owns it, owns "Owls" on Discord.
struct Board {
    listing: Listing,
    world: Shared,
}

impl Board {
    async fn new() -> Self {
        let world = Shared::default();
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
            config.tenant = team::own_tenant();
            config.discord = Some(discord);
            config.public.accounts.methods.push(SignInMethod::Discord);
        };
        let listing = Box::pin(Listing::with(set)).await;
        listing
            .club
            .server
            .sql(
                "INSERT INTO account_methods (tenant, id, account, kind, subject)
                 SELECT tenant, gen_random_uuid(), account, 'discord', '100' FROM account_methods WHERE subject = 'ana@example.org'",
            )
            .await;
        Self { listing, world }
    }

    fn at(&self) -> String {
        format!("/api/spaces/{}/discord", self.listing.club.space)
    }

    async fn view(&self, who: &SignedIn) -> Value {
        let (status, view) = self.listing.club.server.get(&self.at(), who).await;
        assert_eq!(status, StatusCode::OK, "{view}");
        view
    }

    /// Ana has the space's games posted to a channel.
    async fn choose(&self, channel: &str) {
        let body = json!({ "server": OWLS, "channel": channel });
        let club = &self.listing.club;
        club.server.done(&self.at(), &club.ana, body).await;
    }

    /// What's posted once it's all up to date, besides the bot's first words in a channel.
    async fn posts(&self) -> Vec<(String, String)> {
        post_on_discord(&self.listing.club.server.state).await;
        let world = self.world.lock().unwrap();
        let games = world
            .posts
            .values()
            .filter(|(_, words)| !words.starts_with("Games listed on"));
        games.cloned().collect()
    }

    /// The channels of the posts, and the games' titles.
    async fn titles(&self) -> Vec<(String, String)> {
        let posts = self.posts().await.into_iter();
        let mut titles: Vec<_> = posts
            .map(|(channel, words)| {
                let title = words.split("**").nth(1).unwrap();
                (channel, title.to_owned())
            })
            .collect();
        titles.sort();
        titles
    }
}

fn in_channel(channel: &str, titles: &[&str]) -> Vec<(String, String)> {
    let titles = titles.iter();
    titles
        .map(|title| (channel.to_owned(), (*title).to_owned()))
        .collect()
}

#[tokio::test]
async fn whoever_changes_the_settings_and_manages_the_server_chooses_the_channel() {
    let board = Board::new().await;
    let club = &board.listing.club;
    let server = &club.server;
    for who in [&club.nia, &club.bo] {
        assert_eq!(server.get(&board.at(), who).await.0, StatusCode::FORBIDDEN);
    }
    let sol = server.get(&board.at(), &board.listing.sol).await;
    assert_eq!(sol.0, StatusCode::NOT_FOUND);

    let view = board.view(&club.ana).await;
    assert_eq!(view["on"], Value::Null);
    let servers = async || {
        server
            .get(&format!("{}/servers", board.at()), &club.ana)
            .await
            .1
    };
    assert_eq!(servers().await, json!([{ "id": OWLS, "name": "Owls" }]));
    let channels = format!("{}/servers/{OWLS}", board.at());
    let (_, channels) = server.get(&channels, &club.ana).await;
    let names: Vec<_> = channels
        .as_array()
        .unwrap()
        .iter()
        .map(|c| &c["name"])
        .collect();
    assert_eq!(
        names,
        ["games", "late-games", "staff"],
        "none that's for voice"
    );
    assert_eq!(channels[1]["adults"], true);

    let told = async || server.space(&club.nia, &club.space).await["on_discord"].clone();
    assert_eq!(told().await, false);
    let ask = |server: &str, channel: &str| json!({ "server": server, "channel": channel });
    let refused = async |body| server.refused(&board.at(), &club.ana, body).await;
    assert_eq!(refused(ask("501", GAMES)).await, "not-found");
    assert_eq!(refused(ask(OWLS, "600")).await, "not-found");
    assert_eq!(refused(ask(OWLS, SECRET)).await, "discord-refused");
    assert_eq!(told().await, false);

    board.choose(GAMES).await;
    assert_eq!(told().await, true);
    let on = json!({ "server": "Owls", "channel": "games", "refused": false });
    assert_eq!(board.view(&club.ana).await["on"], on);

    // Someone who doesn't sign in with Discord finds no servers, and can still stop it.
    server
        .sql("DELETE FROM account_methods WHERE kind = 'discord'")
        .await;
    assert_eq!(servers().await, Value::Null);
    let stop = format!("{}/stop", board.at());
    server.done(&stop, &club.ana, json!({})).await;
    assert_eq!(told().await, false);
}

#[tokio::test]
async fn a_post_says_this_much_and_follows_its_game() {
    let board = Board::new().await;
    let (listing, club) = (&board.listing, &board.listing.club);
    let title = "[Ash](https://x.example) @everyone";
    let path = listing.made(game_saying(5, title, json!({}))).await;
    assert_eq!(board.posts().await, []);
    board.choose(GAMES).await;

    let (_, seen) = club.server.get(&path, &listing.sol).await;
    let id = path.rsplit('/').next().unwrap();
    let says = |free: u8| {
        let at = &seen["starts_at"];
        let title = r"\[Ash\]\(https\:\/\/x\.example\) \@everyone";
        let words = format!(
            "**{title}**\n<t:{at}:F>, <t:{at}:R>\n{free} of 12 chairs free\nSee it and take a chair: <{ORIGIN}/games/{id}>"
        );
        vec![(GAMES.to_owned(), words)]
    };
    assert_eq!(board.posts().await, says(12));
    // It's the same post when nothing has changed, and when a chair is taken.
    assert_eq!(board.posts().await, says(12));
    let wants = json!({ "called": "Sol", "note": "" });
    club.server
        .done(&format!("{path}/seat"), &listing.sol, wants)
        .await;
    assert_eq!(board.posts().await, says(11));

    // One that somebody takes down on Discord stays down.
    board.world.lock().unwrap().posts.clear();
    club.server
        .sql("UPDATE listings SET starts_at = starts_at + interval '1 hour'")
        .await;
    assert_eq!(board.posts().await, []);
    assert_eq!(board.posts().await, []);
}

#[tokio::test]
async fn it_posts_only_what_anyone_could_be_told_of() {
    let board = Board::new().await;
    let (listing, club) = (&board.listing, &board.listing.club);
    let shown = listing.made(game_saying(5, "Ash", json!({}))).await;
    listing
        .made(game_saying(3, "Friends", json!({ "taking": "invited" })))
        .await;
    listing.made(game_saying(4, "Soonest", json!({}))).await;
    // Another space's games aren't this one's.
    let adults = listing.adults().await;
    let late = format!("/api/spaces/{adults}/listings");
    club.server
        .done(&late, &club.ana, game_saying(9, "Late", json!({})))
        .await;
    board.choose(GAMES).await;
    assert_eq!(board.titles().await, in_channel(GAMES, &["Ash", "Soonest"]));

    // Games for adults go only where Discord keeps others out.
    let at = format!("/api/spaces/{adults}/discord");
    let to = |channel: &str| json!({ "server": OWLS, "channel": channel });
    club.server.done(&at, &club.ana, to(GAMES)).await;
    assert_eq!(board.titles().await, in_channel(GAMES, &["Ash", "Soonest"]));
    club.server.done(&at, &club.ana, to(ADULTS)).await;
    let mut all = in_channel(GAMES, &["Ash", "Soonest"]);
    all.extend(in_channel(ADULTS, &["Late"]));
    assert_eq!(board.titles().await, all);

    // One that's taken down goes, and so does one that starts.
    let remove = format!("{shown}/remove");
    club.server.done(&remove, &club.nia, json!({})).await;
    club.server
        .sql("UPDATE listings SET starts_at = now() WHERE says->>'title' = 'Late'")
        .await;
    assert_eq!(board.titles().await, in_channel(GAMES, &["Soonest"]));
    // They all go when the space stops listing games.
    listing.switch(false).await;
    assert_eq!(board.titles().await, []);
}

#[tokio::test]
async fn whoever_chose_is_told_when_the_bot_is_shut_out() {
    let board = Board::new().await;
    let club = &board.listing.club;
    board.choose(GAMES).await;
    board.world.lock().unwrap().shut = true;
    board.listing.made(game_saying(5, "Ash", json!({}))).await;
    assert_eq!(board.titles().await, []);
    assert_eq!(board.view(&club.ana).await["on"]["refused"], true);
    board.world.lock().unwrap().shut = false;
    assert_eq!(board.titles().await, in_channel(GAMES, &["Ash"]));
    assert_eq!(board.view(&club.ana).await["on"]["refused"], false);
}
