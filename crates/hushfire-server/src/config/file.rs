//! The configuration file as it's written, before environment variables and defaults apply.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::PathBuf;

use serde::Deserialize;
use url::Url;

use crate::account::discord::DISCORD;
use crate::client::ClientAddressSource;
use crate::limits::Limits;
use crate::names::NamesConfig;
use crate::packs::{Licences, PackRules};
use crate::tenant::TenantId;
use crate::updates::UpdatesConfig;

use super::services::{
    DiscordConfig, MailConfig, MailTransport, MigrationMode, NodesConfig, VoiceConfig,
};
use super::validate::is_this_machine;
use super::{
    ConfigError, ENV_DISCORD_BOT_TOKEN, ENV_DISCORD_CLIENT_SECRET, ENV_LIVEKIT_API_SECRET,
    ENV_NODE_ADDRESS, ENV_NODES_KEY, ENV_SMTP_URL, PublicConfig, Secret,
};

/// The `[discord]` section as written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawDiscord {
    pub(super) client_id: String,
    #[serde(default)]
    pub(super) bot: bool,
    #[serde(default)]
    pub(super) commands: bool,
}

impl RawDiscord {
    /// The application, with its secret from the environment.
    pub(super) fn read(
        self,
        env: impl Fn(&str) -> Option<String>,
    ) -> Result<DiscordConfig, ConfigError> {
        let bot = if self.bot {
            let token = env(ENV_DISCORD_BOT_TOKEN).filter(|token| !token.is_empty());
            Some(Secret::new(token.ok_or(ConfigError::MissingDiscordBot)?))
        } else {
            None
        };
        Ok(DiscordConfig {
            bot,
            commands: self.commands,
            site: DISCORD.parse().map_err(|_| ConfigError::MissingDiscord)?,
            client_id: self.client_id,
            client_secret: env(ENV_DISCORD_CLIENT_SECRET)
                .filter(|secret| !secret.is_empty())
                .map(Secret::new)
                .ok_or(ConfigError::MissingDiscordSecret)?,
        })
    }
}

/// The `[voice]` section as written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawVoice {
    pub(super) url: Url,
    pub(super) api_url: Option<Url>,
    pub(super) api_key: String,
}

impl RawVoice {
    /// The voice server, with its secret from the environment.
    pub(super) fn read(
        self,
        env: impl Fn(&str) -> Option<String>,
    ) -> Result<VoiceConfig, ConfigError> {
        let invalid = |field: &str, reason: &str| ConfigError::Invalid {
            field: field.to_owned(),
            reason: reason.to_owned(),
        };
        let mut api_url = self.api_url.unwrap_or_else(|| self.url.clone());
        let (secure, scheme) = match self.url.scheme() {
            "wss" => (true, "https"),
            "ws" => (false, "http"),
            _ => return Err(invalid("voice.url", "starts with wss://")),
        };
        // Browsers give a page a microphone only over HTTPS, but for this machine.
        if !secure && !is_this_machine(&self.url) {
            return Err(invalid(
                "voice.url",
                "starts with wss:// unless it's this machine",
            ));
        }
        if matches!(api_url.scheme(), "ws" | "wss") {
            // The two can always be swapped.
            let _ = api_url.set_scheme(scheme);
        }
        if !matches!(api_url.scheme(), "http" | "https") {
            return Err(invalid("voice.api_url", "starts with http:// or https://"));
        }
        if self.api_key.is_empty() {
            return Err(invalid(
                "voice.api_key",
                "is the name of a key in LiveKit's settings",
            ));
        }
        Ok(VoiceConfig {
            url: self.url,
            api_url,
            api_key: self.api_key,
            api_secret: env(ENV_LIVEKIT_API_SECRET)
                .filter(|secret| !secret.is_empty())
                .map(Secret::new)
                .ok_or(ConfigError::MissingVoiceSecret)?,
        })
    }
}

/// The `[nodes]` section as written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawNodes {
    pub(super) address: Option<Url>,
    pub(super) listen: SocketAddr,
}

/// The shortest key servers can show each other.
const MIN_NODES_KEY: usize = 32;

impl RawNodes {
    /// How servers reach each other, with their key from the environment.
    pub(super) fn read(
        self,
        env: impl Fn(&str) -> Option<String>,
    ) -> Result<NodesConfig, ConfigError> {
        let invalid = |field: &str, reason: &str| ConfigError::Invalid {
            field: field.to_owned(),
            reason: reason.to_owned(),
        };
        let bad = "is where the other servers reach this one, such as http://10.0.0.11:8081";
        let address = match env(ENV_NODE_ADDRESS) {
            Some(given) => given.parse().map_err(|_| invalid(ENV_NODE_ADDRESS, bad))?,
            None => self.address.ok_or_else(|| invalid("nodes.address", bad))?,
        };
        if address.scheme() != "http" || address.path() != "/" || address.query().is_some() {
            return Err(invalid("nodes.address", bad));
        }
        let key = env(ENV_NODES_KEY)
            .filter(|key| !key.is_empty())
            .ok_or(ConfigError::MissingNodesKey)?;
        // It goes in a header.
        if key.len() < MIN_NODES_KEY || !key.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(invalid(
                ENV_NODES_KEY,
                "is at least 32 letters, digits and signs, made at random",
            ));
        }
        Ok(NodesConfig {
            address,
            listen: self.listen,
            key: Secret::new(key),
        })
    }
}

/// The `[mail]` section as written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawMail {
    pub(super) from: String,
    pub(super) provider: MailProvider,
}

impl RawMail {
    pub(super) fn read(
        self,
        env: impl Fn(&str) -> Option<String>,
    ) -> Result<MailConfig, ConfigError> {
        let from = self.from.parse().map_err(|_| ConfigError::Invalid {
            field: "mail.from".to_owned(),
            reason: "must be an address, such as `Hushfire <noreply@example.org>`".to_owned(),
        })?;
        let transport = match self.provider {
            MailProvider::Log => MailTransport::Log,
            MailProvider::Smtp => MailTransport::Smtp(
                env(ENV_SMTP_URL)
                    .map(Secret::new)
                    .ok_or(ConfigError::MissingSmtpUrl)?,
            ),
        };
        Ok(MailConfig { from, transport })
    }
}

/// What sends email, as the file names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum MailProvider {
    Smtp,
    Log,
}

/// The file as written, before validation and environment overrides.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawConfig {
    #[expect(
        dead_code,
        reason = "read earlier through `VersionOnly`; listed so the field is allowed"
    )]
    pub(super) version: u32,
    #[serde(default)]
    pub(super) instance: RawInstance,
    pub(super) server: RawServer,
    #[serde(default)]
    pub(super) database: RawDatabase,
    pub(super) mail: Option<RawMail>,
    pub(super) discord: Option<RawDiscord>,
    pub(super) voice: Option<RawVoice>,
    pub(super) nodes: Option<RawNodes>,
    #[serde(default)]
    pub(super) names: NamesConfig,
    #[serde(default)]
    pub(super) chat: RawChat,
    #[serde(default)]
    pub(super) limits: Limits,
    #[serde(default)]
    pub(super) packs: RawPacks,
    #[serde(default)]
    pub(super) updates: Box<UpdatesConfig>,
    /// The Fluent file with the instance's own words in each language, beside this one.
    #[serde(default)]
    pub(super) copy: BTreeMap<String, String>,
    #[serde(flatten)]
    pub(super) public: PublicConfig,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawChat {
    /// The sites whose links work in every chat.
    #[serde(default)]
    pub(super) links: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawPacks {
    /// The licences a pack can have to be installed, if the file says.
    pub(super) licences: Option<Vec<String>>,
    /// Whether spaces have packs of their own, if the file says.
    pub(super) in_spaces: Option<bool>,
    /// Whether people can publish setups for everyone, if the file says.
    pub(super) published_setups: Option<bool>,
}

impl RawPacks {
    pub(super) fn rules(&self) -> Result<PackRules, ConfigError> {
        let mut rules = PackRules::default();
        if let Some(ids) = &self.licences {
            rules.licences = Licences::new(ids).map_err(|error| ConfigError::Invalid {
                field: "packs.licences".to_owned(),
                reason: error.to_string(),
            })?;
        }
        rules.in_spaces = self.in_spaces.unwrap_or(rules.in_spaces);
        rules.published_setups = self.published_setups.unwrap_or(rules.published_setups);
        Ok(rules)
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawInstance {
    #[serde(default)]
    pub(super) tenant: TenantId,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawServer {
    #[serde(default = "default_listen")]
    pub(super) listen: SocketAddr,
    pub(super) public_url: Url,
    #[serde(default)]
    pub(super) client_address: ClientAddressSource,
    pub(super) place_database: Option<PathBuf>,
    pub(super) metrics: Option<SocketAddr>,
    pub(super) traces: Option<Url>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawDatabase {
    pub(super) url: Option<Secret>,
    pub(super) migration_url: Option<Secret>,
    pub(super) max_connections: Option<u32>,
    #[serde(default)]
    pub(super) migrations: MigrationMode,
    pub(super) keep_audit_log_days: Option<u16>,
}

pub(super) fn default_listen() -> SocketAddr {
    SocketAddr::from(([0, 0, 0, 0], 8080))
}

/// Only a version field, read first so an old or new file gets a clear error rather than a
/// confusing schema mismatch.
#[derive(Deserialize)]
pub(super) struct VersionOnly {
    pub(super) version: u32,
}
