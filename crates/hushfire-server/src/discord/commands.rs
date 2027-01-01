//! What people can ask our bot by typing `/` on Discord
//! ([ADR 0158](../../../../docs/adr/0158-commands-on-discord.md)).
//!
//! Discord sends each command to our own web address, signed, so there's no connection to keep open.
//!
//! Visibility: a command answers with what anyone could see without an account, and only whoever typed it sees the
//! answer.

use std::sync::{Arc, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::Json;
use axum::Router;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use ring::signature::{ED25519, UnparsedPublicKey};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Bot, plain};
use crate::AppState;
use crate::account::secret::unhex;
use crate::listings::protocol::FeedGame;
use crate::safety::Audience;

/// Where Discord sends them.
const PATH: &str = "/api/discord/commands";

/// The most Discord sends for one, with room to spare.
const LARGEST: usize = 64 * 1024;

/// How old one can be, in seconds, so that a copy of it can't be sent again later.
const OLDEST: i64 = 5 * 60;

/// How many games `/games` lists.
const GAMES: usize = 5;

/// How long to wait before trying to set them up again, each time, and then for as long as the last.
const TRIES_AGAIN: [Duration; 4] = [
    Duration::from_secs(5),
    Duration::from_mins(1),
    Duration::from_mins(10),
    Duration::from_hours(1),
];

/// Discord's numbers for what it sends and what it's answered.
const PING: u8 = 1;
const COMMAND: u8 = 2;
const ANSWER: u8 = 4;

/// Only whoever typed the command sees the answer, and links in it show nothing more.
const ONLY_FOR_THEM: u64 = 1 << 6 | 1 << 2;

/// The commands of the instance's bot.
#[derive(Debug, Clone, Default)]
pub struct Commands(Option<Arc<Known>>);

#[derive(Debug)]
struct Known {
    bot: Bot,
    /// What Discord signs with, once it's said.
    key: OnceLock<Vec<u8>>,
}

impl Commands {
    /// Those of `bot`.
    #[must_use]
    pub fn of(bot: Bot) -> Self {
        let key = OnceLock::new();
        Self(Some(Arc::new(Known { bot, key })))
    }

    /// Tells Discord what they are and where to send them, however long it takes to answer.
    pub(crate) async fn set_up(self, state: AppState) {
        let (Some(known), Some(origin)) = (&self.0, &state.accounts.origin) else {
            return;
        };
        let to = format!("{origin}{PATH}");
        let commands = offered(&state);
        for tries in 0_usize.. {
            match known.set_up(&commands, &to).await {
                Ok(()) => {
                    tracing::info!("people can type the bot's commands on Discord");
                    return;
                }
                Err(error) => {
                    tracing::warn!(%error, %to, "Discord didn't take the bot's commands. It has to reach the address");
                }
            }
            let last = TRIES_AGAIN.len() - 1;
            tokio::time::sleep(TRIES_AGAIN[tries.min(last)]).await;
        }
    }

    /// Whether Discord sent this, and lately.
    fn is_from_discord(&self, headers: &HeaderMap, body: &[u8]) -> bool {
        let key = self.0.as_ref().and_then(|known| known.key.get());
        let header = |name: &str| headers.get(name)?.to_str().ok();
        let (Some(key), Some(signed), Some(at)) = (
            key,
            header("x-signature-ed25519").and_then(unhex),
            header("x-signature-timestamp"),
        ) else {
            return false;
        };
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.map_or(0, |now| now.as_secs().cast_signed());
        let is_new = at.parse::<i64>().is_ok_and(|at| (now - at).abs() <= OLDEST);
        let said = [at.as_bytes(), body].concat();
        is_new
            && UnparsedPublicKey::new(&ED25519, key)
                .verify(&said, &signed)
                .is_ok()
    }
}

impl Known {
    async fn set_up(&self, commands: &Value, to: &str) -> Result<(), super::BotError> {
        let ours = self.bot.application().await?;
        // Known first, because Discord tries the address before it takes it.
        let _ = self.key.set(ours.key);
        self.bot.offer(commands).await?;
        if ours.sends_to.as_deref() != Some(to) {
            self.bot.send_to(to).await?;
        }
        Ok(())
    }
}

/// The commands, as Discord wants them.
fn offered(state: &AppState) -> Value {
    let command = |name: &str, about: &str| {
        // Only on servers, for which the bot was added.
        json!({ "name": name, "type": 1, "description": about, "contexts": [0], "integration_types": [0] })
    };
    let mut all = vec![command("play", "Open a room for a game")];
    if crate::listings::has_feed(state) {
        all.push(command("games", "See the next games that anyone can join"));
    }
    Value::Array(all)
}

/// Where Discord sends the commands, if the bot has any.
pub(crate) fn routes(state: &AppState) -> Router<AppState> {
    if state.commands.0.is_none() {
        return Router::new();
    }
    Router::new().route(PATH, post(typed).layer(DefaultBodyLimit::max(LARGEST)))
}

/// What Discord sends when someone types a command, as far as we read it.
#[derive(Deserialize)]
struct Typed {
    #[serde(rename = "type")]
    kind: u8,
    data: Option<Data>,
}

#[derive(Deserialize)]
struct Data {
    name: String,
}

/// `POST /api/discord/commands`: someone has typed a command, or Discord is trying the address.
async fn typed(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> Response {
    if !state.commands.is_from_discord(&headers, &body) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let Ok(typed) = serde_json::from_slice::<Typed>(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let words = match (typed.kind, typed.data) {
        (PING, _) => return Json(json!({ "type": PING })).into_response(),
        (COMMAND, Some(data)) => match data.name.as_str() {
            "play" => play(&state),
            "games" => games(&state).await,
            _ => return StatusCode::BAD_REQUEST.into_response(),
        },
        _ => return StatusCode::BAD_REQUEST.into_response(),
    };
    let answer = json!({
        "content": words,
        "flags": ONLY_FOR_THEM,
        "allowed_mentions": { "parse": [] },
    });
    Json(json!({ "type": ANSWER, "data": answer })).into_response()
}

fn play(state: &AppState) -> String {
    let origin = state.accounts.origin.as_deref().unwrap_or_default();
    let name = plain(&state.tenant.settings.identity.name);
    format!(
        "Open a room on {name}: <{origin}/>\nThen send the others its link. In the room, \"Talk on Discord\" has everyone talk here."
    )
}

async fn games(state: &AppState) -> String {
    let origin = state.accounts.origin.as_deref().unwrap_or_default();
    let Ok(all) = crate::listings::in_the_feed(state).await else {
        return "The games can't be read just now. Try again in a minute.".to_owned();
    };
    // Discord says nothing of who's old enough.
    let mut all = all.iter().filter(|g| g.audience != Audience::AdultsOnly);
    let next: Vec<String> = all.by_ref().take(GAMES).map(line).collect();
    if next.is_empty() {
        return format!(
            "No games are listed for everyone now. You can look for others at <{origin}/games>."
        );
    }
    let more = if all.next().is_some() {
        format!("\nMore are at <{origin}/games>.")
    } else {
        String::new()
    };
    format!(
        "The next games, with times in your own time zone:\n{}{more}",
        next.join("\n")
    )
}

/// One game, on a line of its own.
fn line(game: &FeedGame) -> String {
    let free = match game.free {
        0 => "full".to_owned(),
        1 => "1 chair free".to_owned(),
        free => format!("{free} chairs free"),
    };
    let (title, at) = (plain(&game.title), game.starts_at);
    format!("- [{title}](<{}>), <t:{at}:f>, {free}", game.url)
}
