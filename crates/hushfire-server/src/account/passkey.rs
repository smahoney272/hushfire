//! Signing in with a passkey ([ADR 0026](../../../../docs/adr/0026-accounts-and-sign-in.md)).
//!
//! `webauthn-rs` does the checks. Passkeys are discoverable, so signing in needs nothing typed:
//! the browser offers the passkeys it has for this site, and the one chosen names its account.
//! Each ceremony's state waits in Valkey for five minutes and is used once.
//!
//! An account made with a passkey has no email, so it's given recovery codes.

use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;
use webauthn_rs::prelude::{
    CreationChallengeResponse, DiscoverableAuthentication, Passkey, PasskeyRegistration,
    PublicKeyCredential, RegisterPublicKeyCredential, Webauthn, WebauthnBuilder, WebauthnError,
};

use super::manage::{email_addresses, notify, view};
use super::protocol::{
    AccountRefused, AccountView, NewPasskey, PasskeyAnswer, PasskeyChallenge, PasskeySignUp,
};
use super::recovery::replace_recovery_codes;
use super::secret::{Token, hex, unhex};
use super::session::CurrentSession;
use super::store::{self, MethodKind};
use super::{
    AccountError, Arrival, admitted, count_made, country, limit, may_make, no,
    sign_in as start_session, signed_in_response, unavailable,
};
use crate::AppState;
use crate::client::ClientAddress;
use crate::db;
use crate::mail::{Letter, Why};
use crate::safety::Born;
use crate::tenant::TenantId;

/// How long a ceremony waits for the browser's answer.
pub const CEREMONY_TTL: Duration = Duration::from_mins(5);
/// The longest name a passkey can be given, in characters.
pub const NAME_MAX: usize = 64;

/// Checks passkeys for one instance.
#[derive(Debug, Clone)]
pub struct Passkeys(Arc<Webauthn>);

impl Passkeys {
    /// For an instance at `site`, which people see named `name`. Passkeys belong to the site's
    /// domain name. On this machine, any port is accepted, since the app's dev server and the
    /// server listen on different ones.
    ///
    /// # Errors
    ///
    /// Fails if `site` has no domain name.
    pub fn new(site: &Url, name: &str) -> Result<Self, WebauthnError> {
        let domain = site.domain().ok_or(WebauthnError::Configuration)?;
        let local = domain == "localhost" || domain.ends_with(".localhost");
        let webauthn = WebauthnBuilder::new(domain, site)?
            .rp_name(name)
            .allow_any_port(local)
            .timeout(CEREMONY_TTL)
            .build()?;
        Ok(Self(Arc::new(webauthn)))
    }
}

/// A ceremony waiting for the browser's answer.
#[derive(Serialize, Deserialize)]
enum Ceremony {
    SignIn(DiscoverableAuthentication),
    SignUp {
        state: PasskeyRegistration,
        account: Uuid,
        born: Born,
    },
    Add {
        state: PasskeyRegistration,
        account: Uuid,
    },
}

/// `POST /api/auth/passkey`: starts signing in with a passkey.
///
/// # Errors
///
/// Fails if Valkey can't be reached.
pub async fn start_sign_in(
    State(state): State<AppState>,
) -> Result<Json<PasskeyChallenge>, AccountError> {
    let passkeys = passkeys(&state)?;
    let (mut options, ceremony) = passkeys
        .0
        .start_discoverable_authentication()
        .map_err(unavailable)?;
    // The app asks when someone presses its button, rather than in the address field's autofill.
    options.mediation = None;
    let options = serde_json::to_value(options).map_err(unavailable)?;
    begin(&state, &Ceremony::SignIn(ceremony), options).await
}

/// `POST /api/auth/passkey/verify`: signs in with the passkey the browser answered with.
///
/// # Errors
///
/// Refuses an answer that doesn't check out, a ceremony that has run out, and a passkey that isn't
/// a way into any account here, and a connection that has given too many that didn't.
pub async fn sign_in(
    State(state): State<AppState>,
    client: ClientAddress,
    headers: HeaderMap,
    Json(answer): Json<PasskeyAnswer>,
) -> Result<Response, AccountError> {
    let passkeys = passkeys(&state)?;
    limit::may_try(&state, client).await?;
    let Ceremony::SignIn(ceremony) = finish(&state, &answer.ceremony).await? else {
        return Err(no(AccountRefused::PasskeyExpired));
    };
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let checked = async {
        let credential: PublicKeyCredential = serde_json::from_value(answer.credential)
            .map_err(|_| no(AccountRefused::PasskeyFailed))?;
        let (account, id) = passkeys
            .0
            .identify_discoverable_authentication(&credential)
            .map_err(|_| no(AccountRefused::PasskeyFailed))?;
        let stored = store::passkey(&mut tx, tenant, &hex(id))
            .await
            .map_err(unavailable)?
            .filter(|stored| stored.account == account)
            .ok_or(no(AccountRefused::PasskeyUnknown))?;
        let mut passkey: Passkey =
            serde_json::from_value(stored.credential).map_err(unavailable)?;
        let result = passkeys
            .0
            .finish_discoverable_authentication_v2(&credential, ceremony, &passkey)
            .map_err(|error| {
                tracing::info!(%error, "a passkey didn't check out");
                no(AccountRefused::PasskeyFailed)
            })?;
        let changed = match passkey.update_credential(&result) {
            Some(true) => Some(serde_json::to_value(&passkey).map_err(unavailable)?),
            _ => None,
        };
        Ok((account, stored.method, changed))
    }
    .await;
    let (account, method, changed) = limit::counted(&state, client, checked).await?;
    store::passkey_used(&mut tx, tenant, method, changed.as_ref())
        .await
        .map_err(unavailable)?;
    let place = state.accounts.place(client);
    let arrival = Arrival::new(&headers, place.as_deref());
    let (cookie, signed_in) = start_session(&mut tx, tenant, account, arrival, None).await?;
    tx.commit().await.map_err(unavailable)?;
    Ok(signed_in_response(signed_in, cookie))
}

/// `POST /api/auth/passkey/signup`: starts making an account with a passkey, once the person has
/// given their age.
///
/// # Errors
///
/// Refuses a date that isn't one, anyone the instance's age rules keep out, and a connection that has
/// made too many accounts, so nobody is left with a passkey for an account that was never made.
pub async fn start_sign_up(
    State(state): State<AppState>,
    client: ClientAddress,
    headers: HeaderMap,
    Json(given): Json<PasskeySignUp>,
) -> Result<Json<PasskeyChallenge>, AccountError> {
    let passkeys = passkeys(&state)?;
    may_make(&state, client, &headers).await?;
    admitted(&state, given.born, country::of_connection(&state, client)).await?;
    let account = Uuid::new_v4();
    let name = &state.tenant.settings.identity.name;
    let (options, registration) = passkeys
        .0
        .start_passkey_registration(account, name, name, None)
        .map_err(unavailable)?;
    let ceremony = Ceremony::SignUp {
        state: registration,
        account,
        born: given.born,
    };
    begin(&state, &ceremony, discoverable(&options)?).await
}

/// `POST /api/auth/passkey/signup/verify`: makes the account with the passkey the browser made,
/// gives it recovery codes, and signs in to it.
///
/// # Errors
///
/// Refuses an answer that doesn't check out, a ceremony that has run out, and a name that's too
/// long or blank.
pub async fn sign_up(
    State(state): State<AppState>,
    client: ClientAddress,
    headers: HeaderMap,
    Json(given): Json<NewPasskey>,
) -> Result<Response, AccountError> {
    let passkeys = passkeys(&state)?;
    let name = passkey_name(&given.name)?;
    let Ceremony::SignUp {
        state: registration,
        account,
        born,
    } = finish(&state, &given.ceremony).await?
    else {
        return Err(no(AccountRefused::PasskeyExpired));
    };
    let passkey = made(passkeys, &given.credential, &registration)?;
    let country = country::of_connection(&state, client);
    let age = admitted(&state, born, country).await?;
    count_made(&state, client, &headers).await?;
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    store::create_account(&mut tx, tenant, account, born, age)
        .await
        .map_err(unavailable)?;
    store::set_country(&mut tx, tenant, account, country)
        .await
        .map_err(unavailable)?;
    keep(&mut tx, tenant, account, &passkey, name).await?;
    let codes = replace_recovery_codes(&mut tx, tenant, account).await?;
    let place = state.accounts.place(client);
    let arrival = Arrival::new(&headers, place.as_deref());
    let (cookie, signed_in) = start_session(&mut tx, tenant, account, arrival, Some(codes)).await?;
    tx.commit().await.map_err(unavailable)?;
    let mut response = signed_in_response(signed_in, cookie);
    *response.status_mut() = StatusCode::CREATED;
    Ok(response)
}

/// `POST /api/account/methods/passkey`: starts adding a passkey to the account.
///
/// # Errors
///
/// Refuses a request that isn't signed in.
pub async fn start_adding(
    State(state): State<AppState>,
    current: CurrentSession,
) -> Result<Json<PasskeyChallenge>, AccountError> {
    let passkeys = passkeys(&state)?;
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let methods = store::methods(&mut tx, tenant, current.account)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    // The account's own passkeys, so a device that has one isn't asked to make another.
    let existing = methods
        .iter()
        .filter(|m| m.kind == MethodKind::Passkey.as_str())
        .filter_map(|m| unhex(&m.subject))
        .collect();
    let name = &state.tenant.settings.identity.name;
    let (options, registration) = passkeys
        .0
        .start_passkey_registration(current.account, name, name, Some(existing))
        .map_err(unavailable)?;
    let ceremony = Ceremony::Add {
        state: registration,
        account: current.account,
    };
    begin(&state, &ceremony, discoverable(&options)?).await
}

/// `POST /api/account/methods/passkey/verify`: adds the passkey the browser made, and tells the
/// account's addresses.
///
/// # Errors
///
/// Refuses a request that isn't signed in, an answer that doesn't check out, a ceremony that has
/// run out or was started by another account, and a name that's too long or blank.
pub async fn add(
    State(state): State<AppState>,
    current: CurrentSession,
    Json(given): Json<NewPasskey>,
) -> Result<Json<AccountView>, AccountError> {
    let passkeys = passkeys(&state)?;
    let name = passkey_name(&given.name)?;
    let Ceremony::Add {
        state: registration,
        account,
    } = finish(&state, &given.ceremony).await?
    else {
        return Err(no(AccountRefused::PasskeyExpired));
    };
    if account != current.account {
        return Err(no(AccountRefused::PasskeyExpired));
    }
    let passkey = made(passkeys, &given.credential, &registration)?;
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    keep(&mut tx, tenant, account, &passkey, name).await?;
    let told = email_addresses(&mut tx, tenant, account).await?;
    let view = view(&mut tx, tenant, account).await?;
    tx.commit().await.map_err(unavailable)?;
    let site = &state.tenant.settings.identity.name;
    let letter =
        Letter::new(format!("A new way into your {site} account"), Why::Account).says(format!(
            "A passkey named \u{201c}{name}\u{201d} can now sign in to your {site} account.\n\n\
             If this wasn't you, sign in and remove it, and end the sessions you don't know."
        ));
    notify(&state, &told, &letter).await;
    Ok(Json(view))
}

fn passkeys(state: &AppState) -> Result<&Passkeys, AccountError> {
    state
        .accounts
        .passkeys
        .as_ref()
        .ok_or(no(AccountRefused::NotOffered))
}

/// Keeps a ceremony's state, and gives the browser its options.
async fn begin(
    state: &AppState,
    ceremony: &Ceremony,
    options: serde_json::Value,
) -> Result<Json<PasskeyChallenge>, AccountError> {
    let token = Token::random().map_err(unavailable)?;
    let kept = serde_json::to_string(ceremony).map_err(unavailable)?;
    state
        .valkey
        .put(&key(&state.tenant.id, &token), &kept, CEREMONY_TTL)
        .await
        .map_err(unavailable)?;
    Ok(Json(PasskeyChallenge {
        ceremony: token.expose().to_owned(),
        options,
    }))
}

/// Takes a ceremony's state. It can't be used again.
async fn finish(state: &AppState, ceremony: &str) -> Result<Ceremony, AccountError> {
    let token = Token::parse(ceremony).ok_or(no(AccountRefused::PasskeyExpired))?;
    let kept = state
        .valkey
        .take(&key(&state.tenant.id, &token))
        .await
        .map_err(unavailable)?;
    kept.and_then(|text| serde_json::from_str(&text).ok())
        .ok_or(no(AccountRefused::PasskeyExpired))
}

fn key(tenant: &TenantId, token: &Token) -> String {
    tenant.key(&format!("passkey:{}", token.hash_hex()))
}

/// The options for making a passkey, asking for one the browser can find by itself, so signing in
/// needs no name typed.
fn discoverable(options: &CreationChallengeResponse) -> Result<serde_json::Value, AccountError> {
    let mut options = serde_json::to_value(options).map_err(unavailable)?;
    if let Some(selection) = options
        .pointer_mut("/publicKey/authenticatorSelection")
        .and_then(serde_json::Value::as_object_mut)
    {
        selection.insert("residentKey".to_owned(), "required".into());
        // The older name for the same thing, which WebAuthn asks to match.
        selection.insert("requireResidentKey".to_owned(), true.into());
    }
    Ok(options)
}

/// Checks the passkey the browser made.
fn made(
    passkeys: &Passkeys,
    credential: &serde_json::Value,
    registration: &PasskeyRegistration,
) -> Result<Passkey, AccountError> {
    let credential: RegisterPublicKeyCredential = serde_json::from_value(credential.clone())
        .map_err(|_| no(AccountRefused::PasskeyFailed))?;
    passkeys
        .0
        .finish_passkey_registration(&credential, registration)
        .map_err(|error| {
            tracing::info!(%error, "a new passkey didn't check out");
            no(AccountRefused::PasskeyFailed)
        })
}

/// Adds a passkey to an account as a way in.
async fn keep(
    tx: &mut db::TenantTx,
    tenant: &TenantId,
    account: Uuid,
    passkey: &Passkey,
    name: &str,
) -> Result<(), AccountError> {
    let subject = hex(passkey.cred_id());
    let method = store::add_method(tx, tenant, account, MethodKind::Passkey, &subject)
        .await
        .map_err(unavailable)?
        .ok_or(no(AccountRefused::AlreadyUsed))?;
    let credential = serde_json::to_value(passkey).map_err(unavailable)?;
    store::add_passkey(tx, tenant, method, &credential, name)
        .await
        .map_err(unavailable)
}

fn passkey_name(name: &str) -> Result<&str, AccountError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > NAME_MAX || name.chars().any(char::is_control) {
        return Err(no(AccountRefused::BadName));
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_goes_both_ways() {
        let bytes = [0_u8, 1, 0xab, 0xff];
        assert_eq!(unhex(&hex(&bytes)), Some(bytes.to_vec()));
        assert_eq!(unhex("abc"), None);
        assert_eq!(unhex("zz"), None);
    }

    #[test]
    fn names_are_short_and_printable() {
        assert_eq!(passkey_name("  My phone ").unwrap(), "My phone");
        assert!(passkey_name("   ").is_err());
        assert!(passkey_name(&"x".repeat(NAME_MAX + 1)).is_err());
        assert!(passkey_name("a\nb").is_err());
    }

    #[test]
    fn passkeys_need_a_domain_name() {
        let ip: Url = "http://127.0.0.1:8080".parse().unwrap();
        assert!(Passkeys::new(&ip, "Games").is_err());
        let local: Url = "http://localhost:8080".parse().unwrap();
        assert!(Passkeys::new(&local, "Games").is_ok());
    }
}
