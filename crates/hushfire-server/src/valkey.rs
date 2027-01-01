//! Valkey: the connection and the readiness probe.
//!
//! Every instance runs Valkey, for presence, rate limits and routing rooms between nodes
//! ([instances.md section 6](../../../docs/design/instances.md#parts-and-providers)). Today it holds
//! short-lived sign-in secrets ([`crate::account`]). The server connects when it starts, refuses to
//! start if Valkey doesn't answer, and reports itself not ready while Valkey is unreachable.
//!
//! Every key is made by [`crate::tenant::TenantId::key`], so it starts with its tenant.

use std::fmt;
use std::time::Duration;

use redis::aio::{ConnectionManager, ConnectionManagerConfig};

use crate::config::ValkeyConfig;

/// How long a connection attempt, a command or a readiness check waits for Valkey.
pub const PING_TIMEOUT: Duration = Duration::from_secs(2);

/// Why a Valkey operation failed. Messages name Valkey's address, never its URL, because the URL
/// holds the password.
#[derive(Debug, thiserror::Error)]
pub enum ValkeyError {
    /// The URL couldn't be read.
    #[error("the Valkey URL is not valid: {0}")]
    Url(#[source] redis::RedisError),
    /// Valkey refused or failed a command, or couldn't be reached.
    #[error("Valkey at {address} did not answer: {source}")]
    Unreachable {
        /// Host and port, or socket path.
        address: String,
        /// The underlying error.
        source: redis::RedisError,
    },
    /// Valkey didn't answer in time.
    #[error("Valkey at {address} did not answer within {timeout:?}")]
    Timeout {
        /// Host and port, or socket path.
        address: String,
        /// How long it waited.
        timeout: Duration,
    },
}

/// A shared connection to Valkey. Cloning it is cheap, and every clone uses the same connection.
/// It reconnects by itself after Valkey restarts.
#[derive(Clone)]
pub struct Valkey {
    connection: ConnectionManager,
    address: String,
}

impl fmt::Debug for Valkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Valkey")
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}

impl Valkey {
    /// Prepares a connection. It's made on first use, like the database pool's, so this never
    /// waits for Valkey. Call it inside the Tokio runtime.
    ///
    /// # Errors
    ///
    /// Returns an error if the URL can't be read.
    pub fn connect_lazy(config: &ValkeyConfig) -> Result<Self, ValkeyError> {
        let client = redis::Client::open(config.url.expose()).map_err(ValkeyError::Url)?;
        let address = client.get_connection_info().addr().to_string();
        let settings = ConnectionManagerConfig::new()
            .set_connection_timeout(Some(PING_TIMEOUT))
            .set_response_timeout(Some(PING_TIMEOUT));
        let connection =
            ConnectionManager::new_lazy_with_config(client, settings).map_err(ValkeyError::Url)?;
        Ok(Self {
            connection,
            address,
        })
    }

    /// Where Valkey is: host and port, or a socket path. Safe to log.
    #[must_use]
    pub fn address(&self) -> &str {
        &self.address
    }

    /// Checks Valkey answers `PING` within [`PING_TIMEOUT`].
    ///
    /// # Errors
    ///
    /// Returns an error if it doesn't, or if it refuses the password.
    pub async fn ping(&self) -> Result<(), ValkeyError> {
        let mut connection = self.connection.clone();
        let reply = tokio::time::timeout(
            PING_TIMEOUT,
            redis::cmd("PING").query_async::<()>(&mut connection),
        )
        .await
        .map_err(|_| ValkeyError::Timeout {
            address: self.address.clone(),
            timeout: PING_TIMEOUT,
        })?;
        reply.map_err(|source| ValkeyError::Unreachable {
            address: self.address.clone(),
            source,
        })
    }

    /// Runs a command, waiting at most [`PING_TIMEOUT`].
    async fn run<T: redis::FromRedisValue>(&self, command: &redis::Cmd) -> Result<T, ValkeyError> {
        let mut connection = self.connection.clone();
        let reply = tokio::time::timeout(PING_TIMEOUT, command.query_async::<T>(&mut connection))
            .await
            .map_err(|_| ValkeyError::Timeout {
                address: self.address.clone(),
                timeout: PING_TIMEOUT,
            })?;
        reply.map_err(|source| ValkeyError::Unreachable {
            address: self.address.clone(),
            source,
        })
    }

    /// Runs a script on some keys, for what has to happen all at once.
    ///
    /// # Errors
    ///
    /// Returns an error if Valkey doesn't answer.
    pub async fn script<T: redis::FromRedisValue>(
        &self,
        script: &str,
        keys: &[String],
        args: &[String],
    ) -> Result<T, ValkeyError> {
        let mut command = redis::cmd("EVAL");
        command.arg(script).arg(keys.len()).arg(keys).arg(args);
        self.run(&command).await
    }

    /// Stores `value` under `key` for `ttl`, replacing whatever was there.
    ///
    /// # Errors
    ///
    /// Returns an error if Valkey doesn't answer.
    pub async fn put(&self, key: &str, value: &str, ttl: Duration) -> Result<(), ValkeyError> {
        let mut command = redis::cmd("SET");
        command.arg(key).arg(value).arg("PX").arg(millis(ttl));
        self.run::<()>(&command).await
    }

    /// Reads a value and leaves it there.
    ///
    /// # Errors
    ///
    /// Returns a [`ValkeyError`] if Valkey doesn't answer.
    pub async fn peek(&self, key: &str) -> Result<Option<String>, ValkeyError> {
        let mut command = redis::cmd("GET");
        command.arg(key);
        self.run(&command).await
    }

    /// Takes the value under `key`, so nobody else can: for secrets that work once.
    ///
    /// # Errors
    ///
    /// Returns an error if Valkey doesn't answer.
    pub async fn take(&self, key: &str) -> Result<Option<String>, ValkeyError> {
        let mut command = redis::cmd("GETDEL");
        command.arg(key);
        self.run(&command).await
    }

    /// The count under `key` so far in its window, without counting one more: for rate limits that
    /// count only failures, checked before trying.
    ///
    /// # Errors
    ///
    /// Returns an error if Valkey doesn't answer.
    pub async fn peek_count(&self, key: &str) -> Result<u64, ValkeyError> {
        let mut command = redis::cmd("GET");
        command.arg(key);
        let found: Option<u64> = self.run(&command).await?;
        Ok(found.unwrap_or(0))
    }

    /// Counts one more under `key`, starting a window of `window` at the first, and returns the
    /// count so far in the window: for rate limits.
    ///
    /// # Errors
    ///
    /// Returns an error if Valkey doesn't answer.
    pub async fn count(&self, key: &str, window: Duration) -> Result<u64, ValkeyError> {
        let mut command = redis::cmd("EVAL");
        command
            .arg(
                "local n = redis.call('INCR', KEYS[1]) \
                 if n == 1 then redis.call('PEXPIRE', KEYS[1], ARGV[1]) end \
                 return n",
            )
            .arg(1)
            .arg(key)
            .arg(millis(window));
        self.run(&command).await
    }
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}
