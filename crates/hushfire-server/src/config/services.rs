//! The settings only the server reads: where it listens, and the services it uses.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use serde::Deserialize;
use url::Url;

use crate::client::ClientAddressSource;

use super::Secret;

/// How the instance sends email: sign-in codes, and notices about an account's sign-in methods.
#[derive(Debug, Clone)]
pub struct MailConfig {
    /// Who the messages are from, such as `Hushfire <noreply@example.org>`.
    pub from: lettre::message::Mailbox,
    /// What sends them.
    pub transport: MailTransport,
}

/// The Discord application people sign in through, registered at
/// <https://discord.com/developers/applications>.
#[derive(Debug, Clone)]
pub struct DiscordConfig {
    /// The application's client id.
    pub client_id: String,
    /// The application's client secret, from [`ENV_DISCORD_CLIENT_SECRET`].
    pub client_secret: Secret,
    /// The token of its bot, from [`ENV_DISCORD_BOT_TOKEN`](super::ENV_DISCORD_BOT_TOKEN), if rooms can talk on Discord.
    pub bot: Option<Secret>,
    /// Whether people can type its commands on Discord.
    pub commands: bool,
    /// Where Discord is. Only tests have it elsewhere.
    pub site: Url,
}

/// The LiveKit server that carries voice in rooms ([ADR 0106](../../../../docs/adr/0106-two-tracks-each.md)).
#[derive(Debug, Clone)]
pub struct VoiceConfig {
    /// Where browsers reach it, such as `wss://voice.example.org`.
    pub url: Url,
    /// Where this server reaches it, over HTTP.
    pub api_url: Url,
    /// The name of its API key.
    pub api_key: String,
    /// The key itself, from [`ENV_LIVEKIT_API_SECRET`](super::ENV_LIVEKIT_API_SECRET).
    pub api_secret: Secret,
}

/// How the instance's servers reach each other, when it runs on several
/// ([ADR 0170](../../../../docs/adr/0170-rooms-on-several-servers.md)).
#[derive(Debug, Clone)]
pub struct NodesConfig {
    /// Where the others reach this server, such as `http://10.0.0.11:8081`. No two have the same.
    pub address: Url,
    /// Where this server listens for them.
    pub listen: SocketAddr,
    /// What they show each other, from [`ENV_NODES_KEY`](super::ENV_NODES_KEY).
    pub key: Secret,
}

/// What sends the instance's email.
#[derive(Debug, Clone)]
pub enum MailTransport {
    /// An SMTP server, at a URL from [`ENV_SMTP_URL`].
    Smtp(Secret),
    /// Nothing: each message is written to the server's log instead. Only for development, so
    /// only allowed when the instance's address is this machine.
    Log,
}

/// Network settings.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// Address the HTTP server binds to.
    pub listen: SocketAddr,
    /// The address users reach the instance at.
    pub public_url: Url,
    /// Where a request's address is learned: the connection, or the proxy in front.
    pub client_address: ClientAddressSource,
    /// A place database (an `.mmdb` file), for the rough place shown beside each session.
    /// With none, no place is shown.
    pub place_database: Option<PathBuf>,
    /// Address the metrics are served at, for the operator's monitoring. With none, they aren't.
    pub metrics: Option<SocketAddr>,
    /// Where an OpenTelemetry collector takes traces, for the operator's monitoring. With none, they aren't sent.
    pub traces: Option<Url>,
}

/// Storage settings.
#[derive(Debug, Clone)]
pub struct DatabaseConfig {
    /// Postgres connection URL the server serves with. Its role must own nothing and be unable
    /// to bypass row-level security ([`crate::db::connect_lazy`] checks).
    pub url: Secret,
    /// Postgres connection URL migrations run with, as the role that owns the tables. Needed to
    /// migrate, by the server at startup or by the `migrate` and `seed` commands.
    pub migration_url: Option<Secret>,
    /// Largest number of pooled connections.
    pub max_connections: u32,
    /// How long to wait for a connection before giving up. Operators can't set it, because a
    /// person is waiting too. Tests wait longer, since many share one busy Postgres.
    pub connection_wait: Duration,
    /// Whether the server applies pending migrations at startup.
    pub migrations: MigrationMode,
    /// How many days the audit log is kept for. After that, what an entry said is deleted.
    pub keep_audit_log_days: u16,
}

/// Where Valkey is. Every instance runs it, for presence, rate limits and routing rooms between
/// nodes.
#[derive(Debug, Clone)]
pub struct ValkeyConfig {
    /// Connection URL: `redis://` or `valkey://`, with the password, from [`ENV_VALKEY_URL`].
    pub url: Secret,
}

/// Whether the server migrates the database itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MigrationMode {
    /// Apply pending migrations at startup.
    #[default]
    OnStartup,
    /// Leave migrations to the operator.
    Manual,
}
