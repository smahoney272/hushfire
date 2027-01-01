//! Rooms that talk on Discord ([ADR 0111](../../../docs/adr/0111-discord-voice-bot.md)), against a stand-in for
//! Discord and a real Postgres and Valkey (Docker must be running, unless `pnpm check` shares them): that our bot moves
//! and mutes only whom it should, that nothing hidden reaches it, and that it leaves nothing behind.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

#[path = "common/team.rs"]
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod team;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use axum::response::{IntoResponse as _, Response};
use hushfire_server::account::store::{self, MethodKind};
use hushfire_server::config::{DiscordConfig, Secret, SignInMethod, VoiceConfig};
use hushfire_server::db;
use serde_json::{Value, json};
use tokio::net::TcpListener;

use team::*;

const ROLES: [&str; 5] = ["werewolf", "seer", "protector", "hunter", "villager"];
const NARRATOR: usize = 0;
const WOLF: usize = 1;
const SEER: usize = 2;
const DEE: usize = 3;

const OWLS: &str = "500";
const VIEW: u64 = 1 << 10;
const CONNECT: u64 = 1 << 20;
const SPEAK: u64 = 1 << 21;

/// Discord, as far as the bot can see. Everyone here is in the server "Owls", which the Narrator, 100, owns. A player's
/// id is 100 and their number in the room.
#[derive(Default)]
struct World {
    /// Who's in which channel, and whether they're server-muted.
    voice: BTreeMap<String, (String, bool)>,
    /// Each channel's name, and whether nobody may speak in it.
    channels: BTreeMap<String, (String, bool)>,
    /// Who each channel keeps from speaking, one by one, and which ones only the bot brings people into.
    hushed: BTreeMap<String, BTreeSet<String>>,
    shut: BTreeSet<String>,
    /// Those only a role's holders can see, each role, and who has it.
    hidden: BTreeSet<String>,
    roles: BTreeMap<String, BTreeSet<String>>,
    /// What the bot has written, and where.
    written: Vec<(String, String)>,
    /// Those a channel's permissions keep from speaking. Discord looks only as they come in.
    unheard: BTreeSet<String>,
    made: u32,
    /// What it was asked to change, in order.
    log: Vec<String>,
    /// How many more times to say that it's been asked too much.
    busy: u32,
}

impl World {
    /// Someone comes into a channel, where its permissions then hold them unless they own the server.
    fn enters(&mut self, who: &str, channel: &str) {
        let quiet = self.channels.get(channel).is_some_and(|(_, quiet)| *quiet);
        let hushed = self.hushed.get(channel).is_some_and(|h| h.contains(who));
        if (quiet || hushed) && who != "100" {
            self.unheard.insert(who.to_owned());
        } else {
            self.unheard.remove(who);
        }
    }

    /// Makes a channel.
    fn makes(&mut self, body: &Value) -> Value {
        self.made += 1;
        let id = (700 + self.made).to_string();
        // What a role or a person is allowed or denied in it.
        let bits = |who: &str, what: &str| -> u64 {
            let all = body["permission_overwrites"].as_array();
            let theirs = all.and_then(|all| all.iter().find(|o| o["id"] == who));
            let bits = theirs.and_then(|o| o[what].as_str());
            bits.map_or(0, |bits| bits.parse().unwrap())
        };
        let denied = bits(OWLS, "deny");
        let quiet = denied & SPEAK != 0;
        let name = body["name"].as_str().unwrap().to_owned();
        if denied & (CONNECT | VIEW) != 0 {
            // The bot has to be able to go there itself, or it couldn't move anyone in.
            assert_eq!(bits("1", "allow"), CONNECT | VIEW);
        }
        if denied & CONNECT != 0 {
            self.shut.insert(id.clone());
        }
        if denied & VIEW != 0 {
            assert_eq!(bits("900", "allow"), VIEW);
            self.hidden.insert(id.clone());
        }
        self.channels.insert(id.clone(), (name, quiet));
        json!({ "id": id })
    }

    /// Those in voice who can speak where they are.
    fn speaking(&self) -> Vec<&str> {
        let heard = |who: &&String| !self.voice[*who].1 && !self.unheard.contains(*who);
        self.voice
            .keys()
            .filter(heard)
            .map(String::as_str)
            .collect()
    }

    /// What the channel someone is in is called.
    fn place(&self, who: usize) -> &str {
        let channel = &self.voice[&member(who)].0;
        self.channels.get(channel).map_or("elsewhere", |c| &c.0)
    }
}

type Shared = Arc<Mutex<World>>;

struct Discord {
    world: Shared,
    config: DiscordConfig,
}

fn no(status: StatusCode, code: u32) -> Response {
    (status, axum::Json(json!({ "code": code }))).into_response()
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "axum gives each handler its own"
)]
fn answer(world: &Shared, method: Method, uri: Uri, headers: HeaderMap, body: Bytes) -> Response {
    if headers.get("authorization").and_then(|a| a.to_str().ok()) != Some("Bot bot-token") {
        return no(StatusCode::UNAUTHORIZED, 0);
    }
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let path = uri.path().strip_prefix("/api/v10/").unwrap();
    let parts: Vec<&str> = path.split('/').collect();
    let mut world = world.lock().unwrap();
    if method != Method::GET {
        if world.busy > 0 {
            world.busy -= 1;
            let wait = json!({ "retry_after": 0.05 });
            return (StatusCode::TOO_MANY_REQUESTS, axum::Json(wait)).into_response();
        }
        world.log.push(format!("{method} {path} {body}"));
    }
    let everything = u64::from(u32::MAX).to_string();
    let said = match (method.as_str(), parts.as_slice()) {
        ("GET", ["users", "@me"]) => json!({ "id": "1" }),
        ("GET", ["users", "@me", "guilds"]) => json!([
            { "id": OWLS, "name": "Owls", "permissions": everything },
            // The bot is here, but can't move anyone.
            { "id": "600", "name": "Rooks", "permissions": "0" },
        ]),
        ("GET", ["guilds", _]) => json!({
            "owner_id": "100",
            "roles": [{ "id": OWLS, "permissions": SPEAK.to_string() }],
        }),
        ("GET", ["guilds", _, "members", _]) => json!({ "roles": [] }),
        ("GET", ["guilds", _, "voice-states", who]) => match world.voice.get(*who) {
            Some((channel, mute)) => json!({ "channel_id": channel, "mute": mute }),
            None => return no(StatusCode::NOT_FOUND, 10_065),
        },
        ("PATCH", ["guilds", _, "members", who]) => {
            let Some((channel, mute)) = world.voice.get_mut(*who) else {
                return no(StatusCode::BAD_REQUEST, 40_032);
            };
            if let Some(to) = body["channel_id"].as_str() {
                to.clone_into(channel);
            }
            *mute = body["mute"].as_bool().unwrap_or(*mute);
            if let Some(to) = body["channel_id"].as_str() {
                world.enters(who, to);
            }
            json!({})
        }
        ("POST", ["guilds", _, "channels"]) => world.makes(&body),
        ("POST", ["guilds", _, "roles"]) => {
            assert_eq!(body, json!({ "name": "Playing", "permissions": "0" }));
            world.roles.insert("900".to_owned(), BTreeSet::new());
            json!({ "id": "900" })
        }
        ("DELETE", ["guilds", _, "roles", id]) => {
            world.roles.remove(*id).unwrap();
            json!({})
        }
        ("PUT", ["guilds", _, "members", who, "roles", id]) => {
            let holds = world.roles.get_mut(*id).unwrap();
            assert!(holds.insert((*who).to_owned()));
            json!({})
        }
        ("DELETE", ["guilds", _, "members", who, "roles", id]) => {
            assert!(world.roles.get_mut(*id).unwrap().remove(*who));
            json!({})
        }
        ("POST", ["channels", id, "messages"]) => {
            // Nobody is ever mentioned or notified.
            assert_eq!(body["allowed_mentions"], json!({ "parse": [] }));
            assert_eq!(body["flags"], json!(1 << 12));
            let words = body["content"].as_str().unwrap().to_owned();
            world.written.push(((*id).to_owned(), words));
            json!({ "id": "1" })
        }
        ("GET", ["channels", id]) => {
            let hushed = world.hushed.get(*id).into_iter().flatten();
            let theirs = hushed.map(|w| json!({ "id": w, "type": 1, "deny": SPEAK.to_string() }));
            json!({ "permission_overwrites": theirs.collect::<Vec<_>>() })
        }
        ("PUT", ["channels", id, "permissions", who]) => {
            assert_eq!(body, json!({ "type": 1, "deny": SPEAK.to_string() }));
            let hushed = world.hushed.entry((*id).to_owned()).or_default();
            hushed.insert((*who).to_owned());
            json!({})
        }
        ("DELETE", ["channels", id, "permissions", who]) => {
            world.hushed.get_mut(*id).unwrap().remove(*who);
            json!({})
        }
        ("DELETE", ["channels", id]) => {
            if world.channels.remove(*id).is_none() {
                return no(StatusCode::NOT_FOUND, 10_003);
            }
            world.voice.retain(|_, (channel, _)| channel != id);
            json!({})
        }
        other => panic!("the bot asked for something else: {other:?}"),
    };
    axum::Json(said).into_response()
}

async fn discord() -> Discord {
    let world = Shared::default();
    let app = axum::Router::new()
        .fallback(
            |State(world): State<Shared>, method, uri, headers, body| async move {
                answer(&world, method, uri, headers, body)
            },
        )
        .with_state(world.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await });
    let config = DiscordConfig {
        client_id: "12".to_owned(),
        client_secret: Secret::new("secret"),
        bot: Some(Secret::new("bot-token")),
        commands: false,
        site: format!("http://{address}").parse().unwrap(),
    };
    Discord { world, config }
}

impl Discord {
    fn see<T>(&self, look: impl Fn(&World) -> T) -> T {
        look(&self.world.lock().unwrap())
    }

    /// Waits for something to be so.
    async fn until(&self, what: &str, so: impl Fn(&World) -> bool) {
        for _ in 0..600 {
            if self.see(&so) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!(
            "never: {what}. It was asked {:#?}",
            self.see(|w| w.log.clone())
        );
    }

    /// The channel called something.
    fn channel(&self, name: &str) -> String {
        self.see(|w| {
            let mut all = w.channels.iter();
            all.find(|(_, (called, _))| called == name)
                .unwrap()
                .0
                .clone()
        })
    }

    /// Someone comes into a channel by themselves.
    fn comes(&self, who: usize, channel: &str) {
        let mut world = self.world.lock().unwrap();
        world.voice.insert(member(who), (channel.to_owned(), false));
        world.enters(&member(who), channel);
    }

    /// What it was asked about people since `from`: their ids, in order.
    fn moved(&self, from: usize) -> Vec<String> {
        self.see(|w| {
            let since = w.log[from..].iter().filter(|l| l.starts_with("PATCH"));
            since
                .map(|l| l.split('/').nth(3).unwrap()[..3].to_owned())
                .collect()
        })
    }
}

fn member(who: usize) -> String {
    (100 + who).to_string()
}

async fn with_bot() -> (Server, Discord) {
    with_bot_and(None).await
}

/// The same, on an instance that may have voice in the app as well.
async fn with_bot_and(voice: Option<VoiceConfig>) -> (Server, Discord) {
    let discord = discord().await;
    let config = discord.config.clone();
    let server = Server::start_with(|instance| {
        instance.voice = voice.map(Box::new);
        instance.discord = Some(config);
        instance.public.accounts.methods.push(SignInMethod::Discord);
    });
    (server.await, discord)
}

impl Table {
    async fn settle(&mut self) {
        for _ in 0..2 {
            for screen in &mut self.screens {
                screen.settle().await;
            }
        }
    }

    async fn ask(&mut self, who: usize, ask: Value) {
        self.screens[who].say(&json!({ "discord": ask })).await;
        self.settle().await;
    }

    async fn answer(&mut self, who: usize, prompt: &str, answer: Value) {
        let screen = &mut self.screens[who];
        let view = &screen.last("view").unwrap()["view"];
        let prompts = view["narrator"]["prompts"].as_array();
        let mut prompts = prompts
            .or(view["you"]["prompts"].as_array())
            .unwrap()
            .iter();
        let named = prompts.find(|p| p["id"] == prompt || p["label"] == prompt);
        let id = named.unwrap_or_else(|| panic!("no `{prompt}`"))["id"].clone();
        let answer = json!({ "prompt": id, "answer": answer });
        screen
            .say(&json!({ "answer": { "reference": 7, "answer": answer } }))
            .await;
        while screen.read().await.unwrap()["reply"]["reference"] != 7 {}
        self.settle().await;
    }

    async fn act(&mut self, action: Value) {
        let screen = &mut self.screens[NARRATOR];
        screen
            .say(&json!({ "act": { "reference": 8, "action": action } }))
            .await;
        while screen.read().await.unwrap()["reply"]["reference"] != 8 {}
        self.settle().await;
    }

    async fn side(&mut self, who: usize, ask: Value) {
        self.screens[who].say(&json!({ "side": ask })).await;
        self.settle().await;
    }

    /// The Narrator lets a player do this much in voice.
    async fn lets(&mut self, who: usize, may: &str) {
        let ask = json!({ "let": { "about": { "person": who }, "may": may } });
        self.screens[NARRATOR].say(&json!({ "voice": ask })).await;
        self.settle().await;
    }

    async fn reach_night(&mut self) {
        self.settle().await;
        for (seat, role) in ROLES.iter().enumerate() {
            let dealt = json!({ "options": [role] });
            self.answer(NARRATOR, &format!("assign-{seat}"), dealt)
                .await;
        }
        self.answer(NARRATOR, "reveal", json!("acknowledge")).await;
        for player in 1..=5 {
            self.answer(player, "see-role", json!("acknowledge")).await;
        }
    }

    /// What someone was last told of the room's talk on Discord.
    fn told(&self, who: usize) -> Value {
        self.screens[who].last("discord").unwrap_or(Value::Null)
    }

    /// Gives these people accounts that sign in with Discord.
    async fn sign_in(&self, server: &Server, who: &[usize]) {
        for who in who {
            let name = format!("p{who}");
            let account = server.sign_up(&name).await.account;
            let tenant = &server.state.tenant.id;
            let mut tx = db::begin(&server.state.db, tenant).await.unwrap();
            store::add_method(&mut tx, tenant, account, MethodKind::Discord, &member(*who))
                .await
                .unwrap()
                .unwrap();
            tx.commit().await.unwrap();
            sqlx::query("UPDATE room_people SET account = $1 WHERE person = $2")
                .bind(account)
                .bind(i32::try_from(*who).unwrap())
                .execute(&server.owner)
                .await
                .unwrap();
        }
    }

    /// The room talks on Discord, with these people in its square.
    async fn talks(&mut self, server: &Server, discord: &Discord, who: &[usize]) {
        // Whoever leads the room has to manage the server, wherever they talk.
        if !who.contains(&NARRATOR) {
            self.sign_in(server, &[NARRATOR]).await;
        }
        self.sign_in(server, who).await;
        self.ask(NARRATOR, json!({ "use": { "server": OWLS } }))
            .await;
        discord
            .until("three channels", |w| w.channels.len() == 3)
            .await;
        while self.told(NARRATOR)["place"].is_null() {
            self.screens[NARRATOR].read().await.unwrap();
        }
        let square = discord.channel("Table");
        for who in who {
            self.ask(*who, json!("join")).await;
            discord.comes(*who, &square);
        }
        self.settle().await;
    }
}

#[tokio::test]
async fn a_room_isnt_told_of_discord_where_there_is_no_bot() {
    let server = Server::start().await;
    let mut table = server.lobby().await;
    table.ask(NARRATOR, json!("servers")).await;
    for who in 0..table.screens.len() {
        assert_eq!(table.told(who), Value::Null);
    }
    assert!(table.screens[NARRATOR].last("discord-refused").is_none());
}

#[tokio::test]
async fn whoever_leads_the_room_chooses_among_the_servers_they_manage() {
    let (server, discord) = with_bot().await;
    let mut table = server.lobby().await;
    table.settle().await;
    assert_eq!(table.told(DEE), json!({}));
    table.ask(NARRATOR, json!("servers")).await;
    let refused = table.screens[NARRATOR].last("discord-refused").unwrap();
    assert_eq!(refused["reason"], "no-discord");

    table.sign_in(&server, &[NARRATOR, WOLF]).await;
    table.ask(NARRATOR, json!("servers")).await;
    let servers = table.screens[NARRATOR].until("discord-servers").await;
    assert_eq!(servers["servers"], json!([{ "id": OWLS, "name": "Owls" }]));
    assert!(servers["invite"].as_str().unwrap().contains("client_id=12"));

    // A player can't, nor can anyone have a server that isn't theirs.
    table.ask(WOLF, json!({ "use": { "server": OWLS } })).await;
    table
        .ask(NARRATOR, json!({ "use": { "server": "600" } }))
        .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(discord.see(|w| w.log.is_empty()));
    assert!(table.screens[WOLF].last("discord-servers").is_none());
}

#[tokio::test]
async fn everyone_is_told_where_the_room_talks_and_who_does() {
    let (server, discord) = with_bot().await;
    let mut table = server.lobby().await;
    table.talks(&server, &discord, &[NARRATOR, WOLF]).await;
    // Someone with no Discord account here plays on in writing.
    table.ask(SEER, json!("join")).await;
    let refused = table.screens[SEER].last("discord-refused").unwrap();
    assert_eq!(refused["reason"], "no-discord");
    let square = discord.channel("Table");
    for who in 0..table.screens.len() {
        let told = table.told(who);
        assert_eq!(told["place"]["server"], "Owls");
        let link = told["place"]["link"].as_str().unwrap();
        assert!(link.ends_with(&format!("/channels/{OWLS}/{square}")));
        let people = json!([{ "id": 0, "name": "Nia" }, { "id": 1, "name": "Ana" }]);
        assert_eq!(told["people"], people);
    }
    let night = discord.channel("Night");
    let quiet = |channel: &str| discord.see(|w| w.channels[channel].1);
    assert!(quiet(&night) && !quiet(&square));

    // Nobody else learns that the Narrator has kept someone from talking.
    let before = table.screens[SEER].heard.len();
    table.lets(WOLF, "listen").await;
    assert_eq!(table.screens[SEER].heard.len(), before);
    let kept: Option<String> =
        sqlx::query_scalar("SELECT voice_may FROM room_people WHERE person = 1")
            .fetch_one(&server.owner)
            .await
            .unwrap();
    assert_eq!(kept.as_deref(), Some("listen"));

    table.ask(WOLF, json!("leave")).await;
    let people = json!([{ "id": 0, "name": "Nia" }]);
    assert_eq!(table.told(SEER)["people"], people);
    // Nobody can stop it but whoever leads the room.
    table.ask(WOLF, json!("stop")).await;
    table.ask(NARRATOR, json!("stop")).await;
    discord
        .until("no channels", |w| w.channels.is_empty())
        .await;
}

#[tokio::test]
async fn a_room_has_voice_in_the_app_only_while_it_isnt_on_discord() {
    // Nothing answers there, and nothing needs to: passes are made here.
    let voice = VoiceConfig {
        url: "ws://localhost:7880".parse().unwrap(),
        api_url: "http://127.0.0.1:9".parse().unwrap(),
        api_key: "key".to_owned(),
        api_secret: Secret::new("only for these tests"),
    };
    let (server, discord) = with_bot_and(Some(voice)).await;
    let mut table = server.lobby().await;
    let join = json!({ "voice": "join" });
    table.screens[DEE].say(&join).await;
    table.screens[DEE].until("voice-pass").await;
    table.talks(&server, &discord, &[NARRATOR]).await;
    table.screens[DEE].say(&join).await;
    let refused = table.screens[DEE].until("voice-refused").await;
    assert_eq!(refused["reason"], "not-here");

    table.ask(NARRATOR, json!("stop")).await;
    discord
        .until("no channels", |w| w.channels.is_empty())
        .await;
    while !table.told(DEE)["place"].is_null() {
        table.screens[DEE].read().await.unwrap();
    }
    table.settle().await;
    // It's back, with nobody in it.
    let voice = table.screens[DEE].last("voice").unwrap();
    assert_eq!(voice["people"].as_array().map_or(0, Vec::len), 0);
    table.screens[DEE].say(&join).await;
    table.settle().await;
    assert!(!table.screens[DEE].last("voice").unwrap()["route"].is_null());
}

#[tokio::test]
async fn at_night_everyone_moves_where_nobody_speaks_and_the_owner_is_muted() {
    let (server, discord) = with_bot().await;
    let mut table = server.playing().await;
    let everyone = [NARRATOR, WOLF, SEER, DEE];
    table.talks(&server, &discord, &everyone).await;
    // Dee has gone to talk to somebody else, which is theirs to do.
    discord.comes(DEE, "elsewhere");
    let (square, night) = (discord.channel("Table"), discord.channel("Night"));
    let in_night = |w: &World| w.voice.values().filter(|(at, _)| *at == night).count();
    table.reach_night().await;
    discord.until("three moved", |w| in_night(w) == 3).await;
    let muted = |w: &World| -> Vec<String> {
        let all = w.voice.iter().filter(|(_, (_, mute))| *mute);
        all.map(|(who, _)| who.clone()).collect()
    };
    assert_eq!(discord.see(muted), [member(NARRATOR)]);
    assert_eq!(
        discord.see(|w| w.voice[&member(DEE)].0.clone()),
        "elsewhere"
    );
    let link = table.told(SEER)["place"]["link"].clone();
    assert!(link.as_str().unwrap().ends_with(&night));
    assert_eq!(table.told(SEER)["place"]["night"], json!(true));

    // Who's awake, and that the Narrator talks to someone, never reach Discord.
    let before = discord.see(|w| w.log.len());
    let talk = json!({ "talk": { "seats": [1, 3], "on": true } });
    table.screens[NARRATOR].say(&talk).await;
    table.settle().await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(discord.see(|w| w.log.len()), before);

    // The game goes back to before the night, so everyone talks again.
    table.act(json!("undo")).await;
    let in_square = |w: &World| w.voice.values().filter(|(at, _)| *at == square).count();
    discord.until("three back", |w| in_square(w) == 3).await;
    assert_eq!(discord.see(muted), Vec::<String>::new());
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM discord_mutes")
        .fetch_one(&server.owner)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn a_move_discord_puts_off_is_made_when_it_says() {
    let (server, discord) = with_bot().await;
    let mut table = server.playing().await;
    table.talks(&server, &discord, &[WOLF, SEER]).await;
    discord.world.lock().unwrap().busy = 2;
    let from = discord.see(|w| w.log.len());
    table.reach_night().await;
    let night = discord.channel("Night");
    let there = |w: &World| w.voice.values().all(|(at, _)| *at == night);
    discord.until("both moved", there).await;
    let mut moved = discord.moved(from);
    moved.sort();
    assert_eq!(moved, [member(WOLF), member(SEER)]);
    // Nobody waited for it, and nobody is told that it failed.
    assert_eq!(table.told(DEE)["failing"], Value::Null);
}

#[tokio::test]
async fn whoever_was_left_muted_can_speak_once_they_are_back_in_voice() {
    let (server, discord) = with_bot().await;
    server
        .sql(
            "INSERT INTO discord_mutes (tenant, guild, member, room)
             SELECT tenant, '500', '101', 'gone' FROM (SELECT 'main' AS tenant) AS t;
             INSERT INTO discord_tables (tenant, room, guild, guild_name, category, square)
             VALUES ('main', 'gone', '500', 'Owls', '801', '802')",
        )
        .await;
    {
        let mut world = discord.world.lock().unwrap();
        for (id, name) in [("801", "Game"), ("802", "Table"), ("803", "Theirs")] {
            world
                .channels
                .insert(id.to_owned(), (name.to_owned(), false));
        }
    }
    let left = async || -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM discord_mutes")
            .fetch_one(&server.owner)
            .await
            .unwrap()
    };
    server.state.rooms.tidy_discord().await.unwrap();
    // The bot's own channels are gone, and no others.
    let names = |w: &World| -> Vec<String> { w.channels.keys().cloned().collect() };
    assert_eq!(discord.see(names), ["803"]);
    assert_eq!(left().await, 1);
    let there = ("803".to_owned(), true);
    discord
        .world
        .lock()
        .unwrap()
        .voice
        .insert("101".to_owned(), there);
    server.state.rooms.tidy_discord().await.unwrap();
    assert_eq!(
        discord.see(|w| w.voice["101"].clone()),
        ("803".to_owned(), false)
    );
    assert_eq!(left().await, 0);
}

#[tokio::test]
async fn a_side_room_is_a_channel_when_everyone_in_it_may_talk_there() {
    let (server, discord) = with_bot().await;
    let mut table = server.playing().await;
    let on = json!({ "switch-channel": { "channel": "side-rooms", "on": true } });
    table.act(on).await;
    let everyone = [NARRATOR, WOLF, SEER, DEE];
    table.talks(&server, &discord, &everyone).await;
    // Alone, Ana waits in the square, where she can still talk.
    table.side(WOLF, json!({ "start": { "with": [1] } })).await;
    table.side(SEER, json!({ "enter": { "room": 1 } })).await;
    let together = |w: &World| [WOLF, SEER].iter().all(|who| w.place(*who) == "Room 1");
    discord.until("both in the room", together).await;
    assert_eq!(discord.see(|w| w.place(DEE).to_owned()), "Table");
    let room = discord.channel("Room 1");
    assert!(discord.see(|w| w.shut.contains(&room)));

    // Eli has no Discord account here. He comes in, so everyone in the room writes.
    table
        .side(WOLF, json!({ "set-door": { "door": "open" } }))
        .await;
    table.side(4, json!({ "enter": { "room": 1 } })).await;
    let back = |w: &World| everyone.iter().all(|who| w.place(*who) == "Table");
    discord.until("all back", back).await;
    discord
        .until("no channel for it", |w| !w.channels.contains_key(&room))
        .await;
    assert_eq!(discord.see(|w| w.speaking().len()), 4);
}

#[tokio::test]
async fn whoever_the_square_doesnt_hear_cant_speak_there_on_discord() {
    let (server, discord) = with_bot().await;
    let mut table = server.playing().await;
    table.reach_night().await;
    table.act(json!("undo")).await;
    let everyone = [NARRATOR, WOLF, SEER, DEE];
    table.talks(&server, &discord, &everyone).await;
    let speaking = |who: &'static [&'static str]| move |w: &World| w.speaking() == who;
    assert!(discord.see(speaking(&["100", "101", "102", "103"])));

    // Someone who has died is kept from speaking, and so is someone the Narrator limits.
    table
        .act(json!({ "set-alive": { "seat": 1, "alive": false } }))
        .await;
    discord
        .until("the dead are quiet", speaking(&["100", "101", "103"]))
        .await;
    table.lets(DEE, "listen").await;
    discord
        .until("Dee is quiet", speaking(&["100", "101"]))
        .await;
    assert_eq!(discord.see(|w| w.place(DEE).to_owned()), "Table");
    // Only the Narrator is told of it by the app.
    let limits = json!([{ "person": 3, "name": "Dee", "may": "listen" }]);
    assert_eq!(table.told(NARRATOR)["limits"], limits);
    for who in [WOLF, SEER, DEE, 4] {
        assert_eq!(table.told(who)["limits"], Value::Null);
    }

    // It's all lifted again, for each of them.
    table.lets(DEE, "talk").await;
    table
        .act(json!({ "set-alive": { "seat": 1, "alive": true } }))
        .await;
    discord
        .until("all can speak", speaking(&["100", "101", "102", "103"]))
        .await;
    assert!(discord.see(|w| w.hushed.values().all(BTreeSet::is_empty)));
}

#[tokio::test]
async fn channels_can_be_kept_to_those_who_play() {
    let (server, discord) = with_bot().await;
    let mut table = server.lobby().await;
    table.sign_in(&server, &[NARRATOR, WOLF]).await;
    let ask = json!({ "use": { "server": OWLS, "players_only": true } });
    table.ask(NARRATOR, ask).await;
    discord
        .until("three channels", |w| w.channels.len() == 3)
        .await;
    // Not the category, which shows nobody.
    let hidden = |w: &World| -> Vec<String> {
        let names = w.hidden.iter().map(|id| w.channels[id].0.clone());
        names.collect()
    };
    assert_eq!(discord.see(hidden), ["Table", "Night"]);

    table.ask(NARRATOR, json!("join")).await;
    table.ask(WOLF, json!("join")).await;
    let holds = |who: &'static [&'static str]| {
        move |w: &World| w.roles.values().any(|r| r.iter().eq(who.iter()))
    };
    discord.until("both can see", holds(&["100", "101"])).await;
    table.ask(WOLF, json!("leave")).await;
    discord.until("one can see", holds(&["100"])).await;
    table.ask(NARRATOR, json!("stop")).await;
    discord
        .until("nothing left", |w| {
            w.channels.is_empty() && w.roles.is_empty()
        })
        .await;
}

#[tokio::test]
async fn the_bot_says_in_the_square_only_what_everyone_was_told() {
    let (server, discord) = with_bot().await;
    let mut table = server.playing().await;
    table.talks(&server, &discord, &[NARRATOR, WOLF]).await;
    // It says nothing as it comes, and nothing of a wake or a private talk.
    assert!(discord.see(|w| w.written.is_empty()));
    table.reach_night().await;
    discord.until("night", |w| w.written.len() == 1).await;
    let talk = json!({ "talk": { "seats": [1, 3], "on": true } });
    table.screens[NARRATOR].say(&talk).await;
    table.settle().await;
    table.act(json!("undo")).await;
    discord.until("day", |w| w.written.len() == 2).await;
    let square = discord.channel("Table");
    let written = discord.see(|w| w.written.clone());
    assert!(written.iter().all(|(place, _)| *place == square));
    assert!(written[0].1.starts_with("Night falls"));
    assert!(written[1].1.starts_with("It's day"));
}
