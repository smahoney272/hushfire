//! Rate limits for each connection, in Valkey, on what costs the instance something: opening rooms,
//! joining them and making accounts ([ADR 0050](../../../docs/adr/0050-rate-limits.md)). Signing in
//! has its own beside them ([`crate::account::limit`]).
//!
//! - **Many people can share one address,** such as a club on a venue's Wi-Fi, so the limits are far
//!   more than one person needs, and an operator can raise them.
//! - **An address isn't kept.** It's counted under a hash of its
//!   [`bucket`](ClientAddress::bucket), and the count runs out with its window. A request whose
//!   address the server doesn't know isn't limited here.
//! - **If Valkey doesn't answer, the answer is no,** like everything else that needs it.

use std::time::Duration;

use serde::Deserialize;

use crate::AppState;
use crate::account::secret;
use crate::client::ClientAddress;
use crate::valkey::ValkeyError;

/// How much one connection can do, from `[limits]` in the instance file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Limits {
    /// How many rooms it can open in an hour.
    pub rooms_an_hour: u32,
    /// How many times it can join a room in an hour.
    pub joins_an_hour: u32,
    /// How many accounts it can make in a day.
    pub accounts_a_day: u32,
    /// How many times it can have a pack for a space checked in an hour.
    pub packs_an_hour: u32,
    /// How many times it can open or step through a recap that was shared by its link in an hour.
    pub recaps_an_hour: u32,
    /// How many spaces an account can own. With none, only operators make them.
    pub spaces_an_account: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            rooms_an_hour: 30,
            joins_an_hour: 300,
            accounts_a_day: 50,
            packs_an_hour: 60,
            recaps_an_hour: 300,
            spaces_an_account: 5,
        }
    }
}

/// Something with a limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limited {
    /// Opening a room.
    Room,
    /// Joining one.
    Join,
    /// Making an account.
    Account,
    /// Checking a pack for a space, or adding one.
    Pack,
    /// Opening a recap by its link, or stepping through it.
    Recap,
}

impl Limited {
    const fn name(self) -> &'static str {
        match self {
            Self::Room => "rooms",
            Self::Join => "joins",
            Self::Account => "accounts",
            Self::Pack => "packs",
            Self::Recap => "recaps",
        }
    }

    const fn window(self) -> Duration {
        match self {
            Self::Room | Self::Join | Self::Pack | Self::Recap => Duration::from_hours(1),
            Self::Account => Duration::from_hours(24),
        }
    }
}

impl Limits {
    fn most(&self, what: Limited) -> u64 {
        u64::from(match what {
            Limited::Room => self.rooms_an_hour,
            Limited::Join => self.joins_an_hour,
            Limited::Account => self.accounts_a_day,
            Limited::Pack => self.packs_an_hour,
            Limited::Recap => self.recaps_an_hour,
        })
    }
}

/// The Valkey key for a connection's count of `what`.
pub(crate) fn key(state: &AppState, client: ClientAddress, what: &str) -> Option<String> {
    let bucket = client.bucket()?;
    let hashed = <sha2::Sha256 as sha2::Digest>::digest(bucket.as_bytes());
    Some(
        state
            .tenant
            .id
            .key(&format!("ip-{what}:{}", secret::hex(&hashed))),
    )
}

/// Counts a connection doing `what` once more, and returns whether it may.
///
/// # Errors
///
/// Returns an error if Valkey doesn't answer.
pub async fn spend(
    state: &AppState,
    client: ClientAddress,
    what: Limited,
) -> Result<bool, ValkeyError> {
    let Some(key) = key(state, client, what.name()) else {
        return Ok(true);
    };
    let done = state.valkey.count(&key, what.window()).await?;
    let most = state.limits.most(what);
    if done == most + 1 {
        tracing::warn!(
            what = what.name(),
            most,
            "a connection reached its limit. If many people share it, raise it under [limits]"
        );
    }
    Ok(done <= most)
}

/// Whether a connection could do `what` now, without counting it.
///
/// # Errors
///
/// Returns an error if Valkey doesn't answer.
pub async fn left(
    state: &AppState,
    client: ClientAddress,
    what: Limited,
) -> Result<bool, ValkeyError> {
    let Some(key) = key(state, client, what.name()) else {
        return Ok(true);
    };
    Ok(state.valkey.peek_count(&key).await? < state.limits.most(what))
}
