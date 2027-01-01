//! What our bot writes in the text channels of Discord servers.

use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use super::api::{Bot, BotError, Snowflake};

/// The kinds of channel that words can be posted to: text, and announcements.
const WRITTEN: [u8; 2] = [0, 5];

/// The flag of a message that notifies nobody.
const NOTIFIES_NOBODY: u64 = 1 << 12;

/// A text channel of a Discord server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DiscordChannel {
    /// Its id.
    pub id: Snowflake,
    /// What it's called.
    pub name: String,
    /// Whether Discord shows it only to those who've said they're adults.
    pub adults: bool,
}

#[derive(Deserialize)]
struct SaidChannel {
    id: Snowflake,
    name: Option<String>,
    #[serde(rename = "type")]
    kind: u8,
    #[serde(default)]
    nsfw: bool,
}

impl SaidChannel {
    fn told(self) -> DiscordChannel {
        DiscordChannel {
            id: self.id,
            name: self.name.unwrap_or_default(),
            adults: self.nsfw,
        }
    }
}

impl Bot {
    /// Writes in a channel, without notifying anyone or mentioning them.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord refuses.
    pub async fn write(&self, channel: &Snowflake, words: &str) -> Result<(), BotError> {
        let body = json!({
            "content": words,
            "allowed_mentions": { "parse": [] },
            "flags": NOTIFIES_NOBODY,
        });
        let path = format!("/channels/{channel}/messages");
        self.ask(Method::POST, &path, Some(&body)).await.map(|_| ())
    }

    /// The channels of a server that words can be posted to, in the order Discord gives them.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord doesn't say.
    pub async fn channels_of(&self, guild: &Snowflake) -> Result<Vec<DiscordChannel>, BotError> {
        let all: Vec<SaidChannel> = self.read(&format!("/guilds/{guild}/channels")).await?;
        let written = all.into_iter().filter(|c| WRITTEN.contains(&c.kind));
        Ok(written.map(SaidChannel::told).collect())
    }

    /// One channel.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord doesn't say.
    pub async fn channel(&self, channel: &Snowflake) -> Result<DiscordChannel, BotError> {
        let said: SaidChannel = self.read(&format!("/channels/{channel}")).await?;
        Ok(said.told())
    }

    /// Posts words about something, mentioning nobody. Discord posts only once if it's asked twice about the same thing
    /// within a few minutes.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord refuses.
    pub async fn post(
        &self,
        channel: &Snowflake,
        words: &str,
        about: Uuid,
    ) -> Result<Snowflake, BotError> {
        // It's the same for the same thing in the same channel, and takes up to 25 characters.
        let (what, place) = (about.simple().to_string(), channel.as_str());
        let last = place.len().saturating_sub(12);
        let nonce = format!("{}{}", &what[..12], &place[last..]);
        let body = json!({
            "content": words,
            "allowed_mentions": { "parse": [] },
            "nonce": nonce,
            "enforce_nonce": true,
        });
        self.make(&format!("/channels/{channel}/messages"), &body)
            .await
    }

    /// Writes to someone privately. They have to share a server with the bot and take messages from its members.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord refuses.
    pub async fn tell(&self, who: &Snowflake, words: &str) -> Result<(), BotError> {
        let place = self
            .make("/users/@me/channels", &json!({ "recipient_id": who }))
            .await?;
        let body = json!({ "content": words, "allowed_mentions": { "parse": [] } });
        let path = format!("/channels/{place}/messages");
        self.ask(Method::POST, &path, Some(&body)).await.map(|_| ())
    }

    /// Changes what a post of the bot's says.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord refuses.
    pub async fn edit(
        &self,
        channel: &Snowflake,
        message: &Snowflake,
        words: &str,
    ) -> Result<(), BotError> {
        let body = json!({ "content": words, "allowed_mentions": { "parse": [] } });
        let path = format!("/channels/{channel}/messages/{message}");
        self.ask(Method::PATCH, &path, Some(&body))
            .await
            .map(|_| ())
    }

    /// Deletes a post of the bot's, if it's still there.
    ///
    /// # Errors
    ///
    /// Returns an error if Discord refuses.
    pub async fn delete_message(
        &self,
        channel: &Snowflake,
        message: &Snowflake,
    ) -> Result<(), BotError> {
        self.delete(&format!("/channels/{channel}/messages/{message}"))
            .await
    }
}
