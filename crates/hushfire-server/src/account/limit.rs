//! Limits on sign-in per connection, in Valkey (`SAF11`). They sit beside the limits per address
//! and per code, and stop one connection from sending codes to many addresses or guessing at many
//! codes.
//!
//! Only what costs something or guesses is counted: codes sent, and wrong codes, recovery codes
//! and passkeys. Signing in that works isn't, so a club on one venue's Wi-Fi can all sign in at
//! once. A request whose address the server doesn't know isn't limited here.
//!
//! Each address is counted under a hash of its [`bucket`](ClientAddress::bucket), so Valkey holds
//! no plain addresses, and the count runs out with its window.

use std::time::Duration;

use super::protocol::AccountRefused;
use super::{AccountError, no, unavailable};
use crate::AppState;
use crate::client::ClientAddress;
use crate::limits::key;

/// How many email codes one connection can have sent in [`MAIL_WINDOW`], to any addresses.
pub const MAIL_LIMIT: u64 = 10;
/// The window [`MAIL_LIMIT`] counts in.
pub const MAIL_WINDOW: Duration = Duration::from_hours(1);
/// How many wrong codes, recovery codes or passkeys one connection can give in [`TRY_WINDOW`]
/// before it has to wait.
pub const TRY_LIMIT: u64 = 10;
/// The window [`TRY_LIMIT`] counts in.
pub const TRY_WINDOW: Duration = Duration::from_mins(15);

/// Counts one more email code sent from this connection.
///
/// # Errors
///
/// Refuses with [`AccountRefused::TooMany`] once the connection has had [`MAIL_LIMIT`] sent.
pub async fn mail(state: &AppState, client: ClientAddress) -> Result<(), AccountError> {
    let Some(key) = key(state, client, "mail") else {
        return Ok(());
    };
    let sent = state
        .valkey
        .count(&key, MAIL_WINDOW)
        .await
        .map_err(unavailable)?;
    if sent > MAIL_LIMIT {
        tracing::info!("a connection asked for too many email codes");
        return Err(no(AccountRefused::TooMany));
    }
    Ok(())
}

/// Checks the connection may try a code, recovery code or passkey, before it's checked, so a
/// refused try doesn't use up one of a code's own tries.
///
/// # Errors
///
/// Refuses with [`AccountRefused::TooMany`] once the connection has given [`TRY_LIMIT`] wrong.
pub async fn may_try(state: &AppState, client: ClientAddress) -> Result<(), AccountError> {
    let Some(key) = key(state, client, "tries") else {
        return Ok(());
    };
    let wrong = state.valkey.peek_count(&key).await.map_err(unavailable)?;
    if wrong >= TRY_LIMIT {
        return Err(no(AccountRefused::TooMany));
    }
    Ok(())
}

/// Counts a wrong try from the connection, if `result` is one, and passes `result` on.
///
/// # Errors
///
/// Returns `result`'s error, or an error if Valkey doesn't answer.
pub async fn counted<T>(
    state: &AppState,
    client: ClientAddress,
    result: Result<T, AccountError>,
) -> Result<T, AccountError> {
    let wrong = matches!(
        result,
        Err(AccountError::WrongCode(_)
            | AccountError::Refused(
                AccountRefused::WrongCode
                    | AccountRefused::CodeExpired
                    | AccountRefused::WrongRecoveryCode
                    | AccountRefused::PasskeyFailed
                    | AccountRefused::PasskeyUnknown
            ))
    );
    if wrong && let Some(key) = key(state, client, "tries") {
        let tries = state
            .valkey
            .count(&key, TRY_WINDOW)
            .await
            .map_err(unavailable)?;
        if tries == TRY_LIMIT {
            tracing::info!("a connection gave too many wrong sign-in codes or passkeys");
        }
    }
    result
}
