//! Typed, versioned instance configuration (ADR 0004).
//!
//! An instance is configured by one TOML file plus a few environment variables. The file holds
//! everything that identifies the instance to its users: name, links, theme, attribution and the
//! enabled games. Secrets, such as the database and Valkey URLs, come from the environment so the
//! file can be committed or mounted read-only.
//!
//! [`InstanceConfig::public`] is the part a browser may see. It is the only view of the
//! configuration that leaves the server.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::limits::Limits;
use crate::moderation::audit::USUAL_DAYS;
use crate::names::{InvalidNames, Names};
use crate::packs::PackRules;
use crate::room::words::ListedSites;
use crate::tenant::TenantId;
use crate::updates::UpdatesConfig;

mod brand;
mod contrast;
mod copy;
mod file;
mod rules;
mod services;
mod validate;

pub use brand::{
    Attribution, AttributionDisplay, Content, Icons, Identity, Links, Theme, ThemeChoice,
    ThemeToken,
};
pub(crate) use contrast::background;
use file::{RawConfig, VersionOnly};
pub use rules::{AccountsConfig, OnlineRooms, RoomsConfig, SafetyConfig, SignInMethod};
pub use services::{
    DatabaseConfig, DiscordConfig, MailConfig, MailTransport, MigrationMode, NodesConfig,
    ServerConfig, ValkeyConfig, VoiceConfig,
};

/// The configuration format version this build reads.
pub const CURRENT_VERSION: u32 = 1;

/// Environment variable naming the configuration file.
pub const ENV_CONFIG_PATH: &str = "HUSHFIRE_CONFIG";
/// Environment variable holding the Postgres connection URL. Takes precedence over the file.
pub const ENV_DATABASE_URL: &str = "DATABASE_URL";
/// Environment variable holding the Postgres URL that migrations connect with, as the role that
/// owns the tables. Takes precedence over the file. The server itself never uses it to serve.
pub const ENV_DATABASE_MIGRATION_URL: &str = "DATABASE_MIGRATION_URL";
/// Environment variable overriding `server.listen`.
pub const ENV_LISTEN: &str = "HUSHFIRE_LISTEN";
/// Environment variable naming the folder with a release of the web app, for the server to serve it. The container
/// image sets it. Without it, the server answers only what the app asks.
pub const ENV_APP: &str = "HUSHFIRE_APP";
/// Environment variable holding the Valkey connection URL. Required: every instance runs Valkey
/// ([instances.md section 6](../../../../docs/design/instances.md#parts-and-providers)). It's read
/// only from the environment, because the URL carries Valkey's password.
pub const ENV_VALKEY_URL: &str = "VALKEY_URL";
/// Environment variable holding the SMTP URL email is sent through, such as
/// `smtps://user:password@mail.example.org`. Read only from the environment, because it carries the
/// password.
pub const ENV_SMTP_URL: &str = "SMTP_URL";
/// Environment variable holding the Discord application's client secret, for Discord sign-in. Read
/// only from the environment, because it's a secret.
pub const ENV_DISCORD_CLIENT_SECRET: &str = "DISCORD_CLIENT_SECRET";
/// Environment variable holding the token of the Discord application's bot, for rooms that talk on Discord. Read only
/// from the environment, because it's a secret.
pub const ENV_DISCORD_BOT_TOKEN: &str = "DISCORD_BOT_TOKEN";
/// Environment variable holding the LiveKit server's API secret, for voice. Read only from the
/// environment, because it's a secret.
pub const ENV_LIVEKIT_API_SECRET: &str = "LIVEKIT_API_SECRET";

/// Environment variable holding where an instance's other servers reach this one, in place of `nodes.address`: every
/// server can then have the same file.
pub const ENV_NODE_ADDRESS: &str = "HUSHFIRE_NODE_ADDRESS";
/// Environment variable holding the key that an instance's servers show each other. Read only from the environment,
/// because it's a secret.
pub const ENV_NODES_KEY: &str = "HUSHFIRE_NODES_KEY";

/// Why a configuration could not be loaded.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The file could not be read.
    #[error("could not read configuration file {path}: {source}")]
    Read {
        /// The file that was read.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
    /// The file is not valid TOML, or doesn't match the schema.
    #[error("configuration is not valid: {0}")]
    Parse(#[from] toml::de::Error),
    /// The file declares a version this build can't read.
    #[error(
        "configuration version {found} is not supported; this build reads version {CURRENT_VERSION}"
    )]
    UnsupportedVersion {
        /// The version the file declares.
        found: u32,
    },
    /// A value is present but not acceptable.
    #[error("configuration field `{field}` is not valid: {reason}")]
    Invalid {
        /// Dotted path of the field.
        field: String,
        /// What is wrong with it.
        reason: String,
    },
    /// No database URL was given in the file or the environment.
    #[error("no database URL: set {ENV_DATABASE_URL} or `database.url`")]
    MissingDatabaseUrl,
    /// Email sign-in is on, and there's no way to send email.
    #[error(
        "email sign-in is on, but there's no `[mail]` section: add one, or take \"email\" out of `accounts.methods`"
    )]
    MissingMail,
    /// Mail is sent by SMTP, and there's no SMTP URL.
    #[error("`mail.provider` is \"smtp\", but {ENV_SMTP_URL} isn't set")]
    MissingSmtpUrl,
    /// Discord sign-in is on, and there's no Discord application.
    #[error(
        "Discord sign-in is on, but there's no `[discord]` section: add one with your application's `client_id`, or take \"discord\" out of `accounts.methods`"
    )]
    MissingDiscord,
    /// There's a Discord application, and no secret for it.
    #[error("there's a `[discord]` section, but {ENV_DISCORD_CLIENT_SECRET} isn't set")]
    MissingDiscordSecret,
    /// There's a Discord bot, and no token for it.
    #[error("`discord.bot` is on, but {ENV_DISCORD_BOT_TOKEN} isn't set")]
    MissingDiscordBot,
    /// There's a voice server, and no secret for it.
    #[error("there's a `[voice]` section, but {ENV_LIVEKIT_API_SECRET} isn't set")]
    MissingVoiceSecret,
    /// There can be several servers, and there's no key for them.
    #[error("there's a `[nodes]` section, but {ENV_NODES_KEY} isn't set")]
    MissingNodesKey,
    /// No Valkey URL was given in the environment.
    #[error(
        "no Valkey URL: set {ENV_VALKEY_URL}, such as redis://:password@valkey:6379. Every instance needs Valkey"
    )]
    MissingValkeyUrl,
}

/// A string that is never printed. Its `Debug` and `Display` output is redacted.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    /// Wraps a secret value.
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// The secret value. Call this only where the value is used, never to log it.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(<redacted>)")
    }
}

/// A fully loaded and validated instance configuration.
#[derive(Debug, Clone)]
pub struct InstanceConfig {
    /// The tenant this deployment serves (ADR 0027). Version 1 serves one.
    pub tenant: TenantId,
    /// Network settings.
    pub server: ServerConfig,
    /// Storage settings.
    pub database: DatabaseConfig,
    /// Where Valkey is.
    pub valkey: ValkeyConfig,
    /// How email is sent, if it is.
    pub mail: Option<MailConfig>,
    /// The Discord application people sign in through, if they do.
    pub discord: Option<DiscordConfig>,
    /// The server that carries voice in rooms, if they have it.
    pub voice: Option<Box<VoiceConfig>>,
    /// How its servers reach each other, if there can be several.
    pub nodes: Option<Box<NodesConfig>>,
    /// Which names and other text can be used (ADR 0048).
    pub names: Names,
    /// The sites whose links work in every chat (ADR 0064).
    pub links: ListedSites,
    /// How much one connection can do (ADR 0050).
    pub limits: Limits,
    /// Which packs can be installed here (ADR 0100).
    pub packs: PackRules,
    /// Whether and where to look for newer releases.
    pub updates: Box<UpdatesConfig>,
    /// The web app this server sends, if it does.
    pub app: Option<Box<AppConfig>>,
    /// What users see: identity, links, theme and content.
    pub public: PublicConfig,
}

/// The web app, for a server that sends it ([ADR 0172](../../../../docs/adr/0172-serving-the-app.md)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    /// The folder with a release of it, from [`ENV_APP`].
    pub folder: PathBuf,
    /// The folder the instance file is in, where its pictures are.
    pub beside: Option<PathBuf>,
    /// The instance's own words, as the Fluent file for each language.
    pub copy: BTreeMap<String, String>,
}

/// The part of the configuration a browser may see.
///
/// This is the one definition of the public instance format. The server reads it from the
/// instance file and serves it as JSON at `GET /api/instance`; the web app has it from the server, or
/// reads the same file when it's built for one instance. The fixtures in `crates/hushfire-server/fixtures/instance` pin the JSON form, and
/// both sides are tested against them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicConfig {
    /// Name and description.
    pub identity: Identity,
    /// Favicon and app icons.
    #[serde(default)]
    pub icons: Icons,
    /// Where users find the source, terms and support.
    pub links: Links,
    /// The "Powered by Hushfire" line.
    #[serde(default)]
    pub attribution: Attribution,
    /// The starting theme and the instance's colour overrides.
    #[serde(default)]
    pub theme: Theme,
    /// Locale and games.
    #[serde(default)]
    pub content: Content,
    /// Playing online.
    #[serde(default)]
    pub rooms: RoomsConfig,
    /// Who may play, by age ([safety.md](../../../../docs/design/safety.md)). Public, because each
    /// instance publishes where it departs from Hushfire's defaults.
    #[serde(default)]
    pub safety: SafetyConfig,
    /// Accounts and how people sign in ([ADR 0026](../../../../docs/adr/0026-accounts-and-sign-in.md)).
    #[serde(default)]
    pub accounts: AccountsConfig,
}

impl PublicConfig {
    /// What an operator should tell people and hasn't, by its name in the file. An instance runs
    /// without them, but the server's log and the Safety settings page say they're missing.
    #[must_use]
    pub fn missing(&self) -> Vec<&'static str> {
        let links = &self.links;
        [
            ("identity.operator", self.identity.operator.is_some()),
            ("links.terms", links.terms.is_some()),
            ("links.privacy", links.privacy.is_some()),
            ("links.community_rules", links.community_rules.is_some()),
            ("links.support", links.support.is_some()),
        ]
        .into_iter()
        .filter_map(|(field, set)| (!set).then_some(field))
        .collect()
    }
}

const DEFAULT_MAX_CONNECTIONS: u32 = 10;
const CONNECTION_WAIT: Duration = Duration::from_secs(2);

impl InstanceConfig {
    /// Loads the file named by `HUSHFIRE_CONFIG` and applies environment overrides.
    ///
    /// # Errors
    ///
    /// Returns a [`ConfigError`] if the file can't be read, parsed or validated.
    pub fn from_env() -> Result<Self, ConfigError> {
        let path = std::env::var_os(ENV_CONFIG_PATH)
            .map_or_else(|| PathBuf::from("instance.toml"), PathBuf::from);
        Self::from_file(&path, |key| std::env::var(key).ok())
    }

    /// Loads a file, reading environment overrides through `env`.
    ///
    /// # Errors
    ///
    /// Returns a [`ConfigError`] if the file can't be read, parsed or validated.
    pub fn from_file(
        path: &Path,
        env: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, ConfigError> {
        let text = std::fs::read_to_string(path).map_err(|source| ConfigError::Read {
            path: path.to_owned(),
            source,
        })?;
        let mut config = Self::load(&text, env, |beside| {
            std::fs::read_to_string(path.with_file_name(beside))
        })?;
        if let Some(app) = &mut config.app {
            app.beside = Some(path.with_file_name(""));
        }
        Ok(config)
    }

    /// Parses configuration text, reading environment overrides through `env`. Text has no files
    /// beside it, so it can't have a `[copy]` section.
    ///
    /// # Errors
    ///
    /// Returns a [`ConfigError`] if the text can't be parsed or validated.
    pub fn from_toml(
        text: &str,
        env: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, ConfigError> {
        Self::load(text, env, |_| Err(std::io::ErrorKind::NotFound.into()))
    }

    /// Parses configuration text, reading the files it names through `read`.
    fn load(
        text: &str,
        env: impl Fn(&str) -> Option<String>,
        read: impl Fn(&str) -> std::io::Result<String>,
    ) -> Result<Self, ConfigError> {
        let VersionOnly { version } = toml::from_str::<VersionOnly>(text)?;
        if version != CURRENT_VERSION {
            return Err(ConfigError::UnsupportedVersion { found: version });
        }
        let raw: RawConfig = toml::from_str(text)?;

        let listen = match env(ENV_LISTEN) {
            Some(value) => value.parse().map_err(|_| ConfigError::Invalid {
                field: ENV_LISTEN.to_owned(),
                reason: format!("`{value}` is not a socket address"),
            })?,
            None => raw.server.listen,
        };
        let url = env(ENV_DATABASE_URL)
            .map(Secret::new)
            .or(raw.database.url)
            .ok_or(ConfigError::MissingDatabaseUrl)?;
        let migration_url = env(ENV_DATABASE_MIGRATION_URL)
            .map(Secret::new)
            .or(raw.database.migration_url);
        let max_connections = raw
            .database
            .max_connections
            .unwrap_or(DEFAULT_MAX_CONNECTIONS);
        let valkey_url = env(ENV_VALKEY_URL)
            .map(Secret::new)
            .ok_or(ConfigError::MissingValkeyUrl)?;

        let mail = raw.mail.map(|mail| mail.read(&env)).transpose()?;
        let discord = raw.discord.map(|app| app.read(&env)).transpose()?;
        let voice = raw
            .voice
            .map(|voice| voice.read(&env).map(Box::new))
            .transpose()?;
        let nodes = raw
            .nodes
            .map(|nodes| nodes.read(&env).map(Box::new))
            .transpose()?;

        let own = copy::read(&raw.copy, read)?;
        let app = env(ENV_APP).map(|folder| {
            Box::new(AppConfig {
                folder: folder.into(),
                beside: None,
                copy: own.sources,
            })
        });
        let names = Names::new(&raw.names)
            .and_then(|names| names.with_narrators(&own.narrators))
            .map_err(|error| ConfigError::Invalid {
                field: match error {
                    InvalidNames::Team(_) => "copy".to_owned(),
                    _ => "names".to_owned(),
                },
                reason: error.to_string(),
            })?;

        let links = ListedSites::new(&raw.chat.links).map_err(|error| ConfigError::Invalid {
            field: "chat.links".to_owned(),
            reason: error.to_string(),
        })?;

        let packs = raw.packs.rules()?;

        let config = Self {
            tenant: raw.instance.tenant,
            server: ServerConfig {
                listen,
                public_url: raw.server.public_url,
                client_address: raw.server.client_address,
                place_database: raw.server.place_database,
                metrics: raw.server.metrics,
                traces: raw.server.traces,
            },
            database: DatabaseConfig {
                url,
                migration_url,
                max_connections,
                connection_wait: CONNECTION_WAIT,
                migrations: raw.database.migrations,
                keep_audit_log_days: raw.database.keep_audit_log_days.unwrap_or(USUAL_DAYS),
            },
            valkey: ValkeyConfig { url: valkey_url },
            mail,
            discord,
            voice,
            nodes,
            names,
            links,
            limits: raw.limits,
            packs,
            updates: raw.updates,
            app,
            public: raw.public,
        };
        config.validate()?;
        Ok(config)
    }
}

#[cfg(test)]
mod tests;
