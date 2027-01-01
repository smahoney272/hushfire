//! Signing in with Discord ([ADR 0026](../../../../docs/adr/0026-accounts-and-sign-in.md)).
//!
//! OAuth 2 with PKCE, asking only for the `identify` scope: Discord's user id and name, never the
//! email address. The browser goes to Discord's page and comes back to `/sign-in/discord` with a
//! code, which the app sends here. The server swaps it for a token, asks Discord who it belongs
//! to, and forgets the token.
//!
//! What a sign-in waits on is kept in Valkey for ten minutes and used once. A cookie ties it to
//! the browser that began it, so nobody can send someone a link that signs them in to an account
//! that isn't theirs.

use std::time::Duration;

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use oauth2::basic::BasicClient;
use oauth2::{
    AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken, EndpointNotSet, EndpointSet,
    PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, Scope, TokenResponse, TokenUrl,
};
use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

use super::manage::{email_addresses, label, notify, view};
use super::protocol::{AccountRefused, DiscordCode, DiscordStart, DiscordVerified};
use super::secret::Token;
use super::session::{self, CurrentSession};
use super::store::{self, MethodKind};
use super::{
    AccountError, Arrival, Pending, SIGNUP_TTL, must_be_open, no, sign_in as start_session,
    unavailable,
};
use crate::AppState;
use crate::client::ClientAddress;
use crate::config::DiscordConfig;
use crate::db;
use crate::mail::{Letter, Why};
use crate::tenant::TenantId;

/// How long a Discord sign-in waits for the browser to come back.
pub const FLOW_TTL: Duration = Duration::from_mins(10);
/// The cookie that ties a Discord sign-in to its browser.
pub const FLOW_COOKIE: &str = "__Host-discord";
/// Where Discord is. Tests point this at a stand-in.
pub const DISCORD: &str = "https://discord.com";
/// The longest a Discord name is kept, in characters.
const NAME_MAX: usize = 100;

type Client = BasicClient<EndpointSet, EndpointNotSet, EndpointNotSet, EndpointNotSet, EndpointSet>;

/// Signs people in through one Discord application.
#[derive(Debug, Clone)]
pub struct Discord {
    client_id: String,
    client_secret: crate::config::Secret,
    authorize: Url,
    token: Url,
    me: Url,
    redirect: Url,
    http: reqwest::Client,
}

impl Discord {
    /// For the application in `config`, for an instance at `site`, with Discord at `base`
    /// ([`DISCORD`], except in tests).
    ///
    /// # Errors
    ///
    /// Fails if `base` can't have paths, or the HTTP client can't be made.
    pub fn new(config: &DiscordConfig, site: &Url, base: &Url) -> Result<Self, DiscordSetupError> {
        let at = |path: &str| base.join(path).map_err(|_| DiscordSetupError::Base);
        let mut redirect = site.clone();
        redirect.set_path("/sign-in/discord");
        let http = reqwest::Client::builder()
            // Never follow a redirect from the token endpoint (RFC 6749 section 4.1.3's advice).
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|_| DiscordSetupError::Http)?;
        Ok(Self {
            client_id: config.client_id.clone(),
            client_secret: config.client_secret.clone(),
            authorize: at("/oauth2/authorize")?,
            token: at("/api/oauth2/token")?,
            me: at("/api/users/@me")?,
            redirect,
            http,
        })
    }

    fn client(&self) -> Client {
        BasicClient::new(ClientId::new(self.client_id.clone()))
            .set_client_secret(ClientSecret::new(self.client_secret.expose().to_owned()))
            .set_auth_uri(AuthUrl::from_url(self.authorize.clone()))
            .set_token_uri(TokenUrl::from_url(self.token.clone()))
            .set_redirect_uri(RedirectUrl::from_url(self.redirect.clone()))
    }

    /// Swaps a code for a token, and asks Discord whose it is.
    async fn who(&self, code: &str, verifier: String) -> Result<DiscordUser, AccountError> {
        let failed = |error: &dyn std::fmt::Display| {
            tracing::warn!(%error, "Discord didn't confirm a sign-in");
            no(AccountRefused::DiscordFailed)
        };
        let token = self
            .client()
            .exchange_code(AuthorizationCode::new(code.to_owned()))
            .set_pkce_verifier(PkceCodeVerifier::new(verifier))
            .request_async(&self.http)
            .await
            .map_err(|e| failed(&e))?;
        let user: DiscordUser = self
            .http
            .get(self.me.clone())
            .bearer_auth(token.access_token().secret())
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| failed(&e))?
            .json()
            .await
            .map_err(|e| failed(&e))?;
        if user.id.is_empty() || !user.id.bytes().all(|b| b.is_ascii_digit()) {
            return Err(failed(&"a user id that isn't one"));
        }
        Ok(user)
    }
}

/// Why Discord sign-in couldn't be set up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DiscordSetupError {
    /// Discord's address can't have paths.
    #[error("Discord's address can't be used")]
    Base,
    /// The HTTP client couldn't be made.
    #[error("no HTTP client for Discord")]
    Http,
}

/// Who someone is on Discord, as far as the `identify` scope says.
#[derive(Debug, Clone, Deserialize)]
struct DiscordUser {
    id: String,
    username: String,
    global_name: Option<String>,
}

impl DiscordUser {
    /// The name they show on Discord.
    fn name(&self) -> String {
        let name = self
            .global_name
            .as_deref()
            .filter(|n| !n.trim().is_empty())
            .unwrap_or(&self.username);
        let name: String = name
            .chars()
            .filter(|c| !c.is_control())
            .take(NAME_MAX)
            .collect();
        if name.trim().is_empty() {
            "Discord".to_owned()
        } else {
            name
        }
    }
}

/// A Discord sign-in waiting for the browser to come back.
#[derive(Serialize, Deserialize)]
struct Flow {
    verifier: String,
    /// The hash of the browser's [`FLOW_COOKIE`].
    browser: String,
    /// The account to add the Discord account to, or none to sign in.
    adding_to: Option<Uuid>,
}

/// `POST /api/auth/discord`: where to send the browser to sign in with Discord.
///
/// # Errors
///
/// Fails if Valkey can't be reached.
pub async fn start_sign_in(State(state): State<AppState>) -> Result<Response, AccountError> {
    start(&state, None).await
}

/// `POST /api/account/methods/discord`: where to send the browser to add a Discord account.
///
/// # Errors
///
/// Refuses a request that isn't signed in.
pub async fn start_adding(
    State(state): State<AppState>,
    current: CurrentSession,
) -> Result<Response, AccountError> {
    start(&state, Some(current.account)).await
}

/// `POST /api/auth/discord/verify`: finishes a Discord sign-in. It signs in to the Discord
/// account's account, gives a sign-up for one that has none, or adds it to the signed-in account.
///
/// # Errors
///
/// Refuses a sign-in that has run out, began in another browser, or that Discord didn't confirm,
/// and a Discord account that's already a way into another account.
pub async fn verify(
    State(state): State<AppState>,
    client: ClientAddress,
    headers: HeaderMap,
    Json(given): Json<DiscordCode>,
) -> Result<Response, AccountError> {
    let discord = discord(&state)?;
    let tenant = &state.tenant.id;
    let expired = no(AccountRefused::DiscordExpired);
    let key = key(tenant, &given.state);
    let flow: Flow = state
        .valkey
        .take(&key)
        .await
        .map_err(unavailable)?
        .and_then(|text| serde_json::from_str(&text).ok())
        .ok_or(expired)?;
    let browser = session::cookie(&headers, FLOW_COOKIE).ok_or(expired)?;
    if browser.hash_hex() != flow.browser {
        return Err(expired);
    }
    let user = discord.who(&given.code, flow.verifier).await?;
    let name = user.name();
    let answer = match flow.adding_to {
        Some(account) => add(&state, &headers, account, &user.id, &name).await?,
        None => sign_in(&state, &headers, client, &user.id, &name).await?,
    };
    Ok(session::with_cookie(
        answer,
        session::clear_flow_cookie(FLOW_COOKIE),
    ))
}

async fn start(state: &AppState, adding_to: Option<Uuid>) -> Result<Response, AccountError> {
    let discord = discord(state)?;
    let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
    let (url, csrf) = discord
        .client()
        .authorize_url(CsrfToken::new_random)
        .add_scope(Scope::new("identify".to_owned()))
        .set_pkce_challenge(challenge)
        .url();
    let browser = Token::random().map_err(unavailable)?;
    let flow = Flow {
        verifier: verifier.secret().clone(),
        browser: browser.hash_hex(),
        adding_to,
    };
    let kept = serde_json::to_string(&flow).map_err(unavailable)?;
    state
        .valkey
        .put(&key(&state.tenant.id, csrf.secret()), &kept, FLOW_TTL)
        .await
        .map_err(unavailable)?;
    let response = Json(DiscordStart { url: url.into() }).into_response();
    let cookie = session::set_flow_cookie(FLOW_COOKIE, &browser, FLOW_TTL.as_secs());
    Ok(session::with_cookie(response, cookie))
}

/// Signs in to the Discord account's account, or gives a sign-up if it has none.
async fn sign_in(
    state: &AppState,
    headers: &HeaderMap,
    client: ClientAddress,
    id: &str,
    name: &str,
) -> Result<Response, AccountError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let found = store::use_method_showing(&mut tx, tenant, MethodKind::Discord, id, name)
        .await
        .map_err(unavailable)?;
    if let Some(account) = found {
        let place = state.accounts.place(client);
        let arrival = Arrival::new(headers, place.as_deref());
        let (cookie, signed_in) = start_session(&mut tx, tenant, account, arrival, None).await?;
        tx.commit().await.map_err(unavailable)?;
        let body = Json(DiscordVerified::SignedIn(signed_in)).into_response();
        return Ok(session::with_cookie(body, cookie));
    }
    tx.commit().await.map_err(unavailable)?;
    must_be_open(state, headers).await?;
    let signup = Token::random().map_err(unavailable)?;
    let pending = Pending {
        kind: MethodKind::Discord.as_str().to_owned(),
        subject: id.to_owned(),
        display: Some(name.to_owned()),
    };
    let pending = serde_json::to_string(&pending).map_err(unavailable)?;
    state
        .valkey
        .put(
            &tenant.key(&format!("signup:{}", signup.hash_hex())),
            &pending,
            SIGNUP_TTL,
        )
        .await
        .map_err(unavailable)?;
    let verified = DiscordVerified::NewAccount {
        signup: signup.expose().to_owned(),
    };
    Ok(Json(verified).into_response())
}

/// Adds the Discord account to the account that began this, if it's still the one signed in.
async fn add(
    state: &AppState,
    headers: &HeaderMap,
    account: Uuid,
    id: &str,
    name: &str,
) -> Result<Response, AccountError> {
    let current = session::current(state, headers)
        .await?
        .ok_or(no(AccountRefused::SignedOut))?;
    if current.account != account {
        return Err(no(AccountRefused::DiscordExpired));
    }
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let method = store::add_method(&mut tx, tenant, account, MethodKind::Discord, id)
        .await
        .map_err(unavailable)?;
    let Some(method) = method else {
        tx.commit().await.map_err(unavailable)?;
        return Err(no(AccountRefused::AlreadyUsed));
    };
    store::set_display(&mut tx, tenant, method, name)
        .await
        .map_err(unavailable)?;
    let told = email_addresses(&mut tx, tenant, account).await?;
    let view = view(&mut tx, tenant, account).await?;
    tx.commit().await.map_err(unavailable)?;
    let site = &state.tenant.settings.identity.name;
    let what = label(MethodKind::Discord.as_str(), id, Some(name));
    let letter =
        Letter::new(format!("A new way into your {site} account"), Why::Account).says(format!(
            "{what} can now sign in to your {site} account.\n\n\
             If this wasn't you, sign in and remove it, and end the sessions you don't know."
        ));
    notify(state, &told, &letter).await;
    Ok((StatusCode::OK, Json(DiscordVerified::Added(view))).into_response())
}

fn discord(state: &AppState) -> Result<&Discord, AccountError> {
    state
        .accounts
        .discord
        .as_ref()
        .ok_or(no(AccountRefused::NotOffered))
}

fn key(tenant: &TenantId, state: &str) -> String {
    let hashed = <sha2::Sha256 as sha2::Digest>::digest(state.as_bytes());
    tenant.key(&format!("discord:{}", super::secret::hex(&hashed)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_the_display_name_or_the_username() {
        let user = |global: Option<&str>| DiscordUser {
            id: "1".to_owned(),
            username: "nelly".to_owned(),
            global_name: global.map(str::to_owned),
        };
        assert_eq!(user(Some("Nelly")).name(), "Nelly");
        assert_eq!(user(None).name(), "nelly");
        assert_eq!(user(Some("  ")).name(), "nelly");
        assert_eq!(
            user(Some(&"x".repeat(300))).name().chars().count(),
            NAME_MAX
        );
    }
}
