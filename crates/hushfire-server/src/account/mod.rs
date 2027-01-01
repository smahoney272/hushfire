//! Accounts and signing in ([ADR 0026](../../../../docs/adr/0026-accounts-and-sign-in.md)).
//!
//! An account is entered by any of its sign-in methods. Today that's email: one message with a
//! code and a link carrying the same secret. Signing in starts a session, held in a cookie
//! ([`session`]). Accounts without email get recovery codes. Deleting an account waits seven days,
//! during which the account is signed out and hidden, and signing in again cancels it.
//!
//! Every query runs in the tenant's transaction ([`crate::db::begin`]), and every Valkey key starts
//! with the tenant. Secrets are kept only as hashes.

pub mod age;
mod blocks;
pub mod country;
pub mod discord;
pub mod kudos;
pub mod limit;
pub mod passkey;
pub mod photo;
pub mod profile;
pub mod protocol;
pub mod secret;
pub mod session;
pub mod store;

use std::sync::Arc;
use std::time::Duration;

use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router, middleware};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use url::Url;
use uuid::Uuid;

use self::protocol::{AccountRefusal, AccountRefused, SignUp, SignedIn};
use self::secret::Token;
use self::store::MethodKind;
use crate::AppState;
use crate::client::ClientAddress;
use crate::config::{OnlineRooms, SignInMethod};
use crate::db::{self, TenantTx};
use crate::kept;
use crate::limits::{self, Limited};
use crate::mail::Mailer;
use crate::moderation::photos;
use crate::place::Places;
use crate::safety::{Age, AgeError, Born, Country, Decision, Month, Person, Question};
use crate::setup;
use crate::tenant::TenantId;

mod email;
pub(crate) mod manage;
mod recovery;
mod seats;
mod session_routes;

pub use email::{add_email, send_add_email_code, send_email_code, verify_email_code};
use manage::view;
pub use manage::{account, data, delete_account, remove_method};
pub(crate) use manage::{email_addresses, notify};
use recovery::replace_recovery_codes;
pub use recovery::{new_recovery_codes, recover};
pub use seats::{arriving, person};
pub use seats::{keep_seat, rooms};
pub use session_routes::{
    end_other_sessions, end_session, redeem_ticket, sessions, sign_out, ticket,
};

/// How long a WebSocket ticket works.
pub const TICKET_TTL: Duration = Duration::from_secs(30);
/// How long a confirmed address waits for its age to be given, to make an account.
pub const SIGNUP_TTL: Duration = Duration::from_mins(15);
/// How many email codes one address can be sent in [`MAIL_WINDOW`].
pub const MAIL_LIMIT: u64 = 5;
/// The window [`MAIL_LIMIT`] counts in.
pub const MAIL_WINDOW: Duration = Duration::from_hours(1);
/// How often old accounts, sessions and codes are swept away.
pub const SWEEP_EVERY: Duration = Duration::from_hours(1);

/// What signing in needs besides the database: how to send email, and the instance's own address.
#[derive(Debug, Clone, Default)]
pub struct Accounts {
    /// Sends codes and notices. `None` when the instance has no `[mail]`.
    pub mailer: Option<Mailer>,
    /// The instance's address, for links in email.
    pub site: Option<Url>,
    /// The instance's origin, such as `https://play.example.org`. Requests that change something
    /// must come from it. With none, they're all refused.
    pub origin: Option<String>,
    /// Checks passkeys, when the instance offers them.
    pub passkeys: Option<passkey::Passkeys>,
    /// Signs in through Discord, when the instance offers it.
    pub discord: Option<discord::Discord>,
    /// Finds the rough place shown beside each session, if the instance has a place database.
    pub places: Option<Arc<Places>>,
}

impl Accounts {
    /// For an instance at `site`, sending mail with `mailer`.
    #[must_use]
    pub fn new(site: Url, mailer: Option<Mailer>) -> Self {
        Self {
            origin: Some(site.origin().ascii_serialization()),
            site: Some(site),
            mailer,
            passkeys: None,
            discord: None,
            places: None,
        }
    }

    /// Shows the rough place each session was last used from, found in `places`.
    #[must_use]
    pub fn with_places(mut self, places: Places) -> Self {
        self.places = Some(Arc::new(places));
        self
    }

    /// Roughly where a request comes from, if the instance can tell.
    #[must_use]
    pub fn place(&self, client: ClientAddress) -> Option<String> {
        self.places.as_ref()?.find(client.0?)
    }

    /// Offers Discord sign-in too, through the application in `config`, with Discord at `base`
    /// ([`discord::DISCORD`], except in tests).
    ///
    /// # Errors
    ///
    /// Fails if the instance has no address, or Discord's can't be used.
    pub fn with_discord(
        mut self,
        config: &crate::config::DiscordConfig,
        base: &Url,
    ) -> Result<Self, discord::DiscordSetupError> {
        let site = self.site.as_ref().ok_or(discord::DiscordSetupError::Base)?;
        self.discord = Some(discord::Discord::new(config, site, base)?);
        Ok(self)
    }

    /// Offers passkeys too, for an instance people see named `name`.
    ///
    /// # Errors
    ///
    /// Fails if the instance's address has no domain name.
    pub fn with_passkeys(
        mut self,
        name: &str,
    ) -> Result<Self, webauthn_rs::prelude::WebauthnError> {
        let site = self
            .site
            .as_ref()
            .ok_or(webauthn_rs::prelude::WebauthnError::Configuration)?;
        self.passkeys = Some(passkey::Passkeys::new(site, name)?);
        Ok(self)
    }
}

/// Why an account request failed, as the app is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountError {
    /// Refused, for this reason.
    Refused(AccountRefused),
    /// The code was wrong, and has this many tries left.
    WrongCode(u8),
}

impl IntoResponse for AccountError {
    fn into_response(self) -> Response {
        let (reason, tries_left) = match self {
            Self::Refused(reason) => (reason, None),
            Self::WrongCode(left) => (AccountRefused::WrongCode, Some(left)),
        };
        let status = match reason {
            AccountRefused::BadAddress
            | AccountRefused::WrongCode
            | AccountRefused::BadDate
            | AccountRefused::WrongRecoveryCode
            | AccountRefused::PasskeyFailed
            | AccountRefused::BadName
            | AccountRefused::BadProfile
            | AccountRefused::BadSetup
            | AccountRefused::NameBlocked
            | AccountRefused::PronounsBlocked
            | AccountRefused::Impersonates
            | AccountRefused::NameChanged
            | AccountRefused::BadPhoto
            | AccountRefused::PhotoTakenDown => StatusCode::BAD_REQUEST,
            AccountRefused::PhotoTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            AccountRefused::CodeExpired
            | AccountRefused::SignupExpired
            | AccountRefused::PasskeyExpired
            | AccountRefused::DiscordExpired => StatusCode::GONE,
            AccountRefused::DiscordFailed => StatusCode::BAD_GATEWAY,
            AccountRefused::Refused
            | AccountRefused::NotOpen
            | AccountRefused::WrongOrigin
            | AccountRefused::NotThisRoom
            | AccountRefused::Banned => StatusCode::FORBIDDEN,
            AccountRefused::SignedOut => StatusCode::UNAUTHORIZED,
            AccountRefused::AlreadyUsed
            | AccountRefused::LastMethod
            | AccountRefused::SeatTaken
            | AccountRefused::TooManySetups
            | AccountRefused::RunsInstance
            | AccountRefused::AlreadySeated => StatusCode::CONFLICT,
            AccountRefused::NotFound
            | AccountRefused::NotOffered
            | AccountRefused::PasskeyUnknown => StatusCode::NOT_FOUND,
            AccountRefused::TooMany | AccountRefused::TooManyAccounts => {
                StatusCode::TOO_MANY_REQUESTS
            }
            AccountRefused::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        };
        (status, Json(AccountRefusal { reason, tries_left })).into_response()
    }
}

pub(crate) const fn no(reason: AccountRefused) -> AccountError {
    AccountError::Refused(reason)
}

pub(crate) fn unavailable(error: impl std::fmt::Display) -> AccountError {
    tracing::error!(%error, "an account request failed");
    no(AccountRefused::Unavailable)
}

/// The routes for accounts, if the instance has them. Every request that changes something must
/// come from the instance's own page.
pub fn routes(state: &AppState) -> Router<AppState> {
    let accounts = &state.tenant.settings.accounts;
    if !accounts.on() {
        return Router::new();
    }
    let mut router = Router::new()
        .route("/api/auth/recovery", post(recover))
        .route("/api/auth/signup", post(sign_up))
        .route("/api/auth/sign-out", post(sign_out))
        .route("/api/auth/ticket", post(ticket))
        .route("/api/account", get(account))
        .route("/api/account/data", get(data))
        .route("/api/account/age", post(age::correct))
        .route("/api/account/country", post(country::choose))
        .route("/api/account/profile", put(profile::change))
        .route(
            "/api/account/photo",
            put(photo::upload)
                .layer(DefaultBodyLimit::max(photo::MOST_UPLOADED))
                .delete(photo::remove),
        )
        .route("/api/photos/{photo}", get(photo::serve))
        .route("/api/photos/{photo}/report", post(photos::report))
        .route("/api/account/sessions", get(sessions))
        .route("/api/account/sessions/{session}", delete(end_session))
        .route("/api/account/sessions/end-others", post(end_other_sessions))
        .route("/api/account/recovery-codes", post(new_recovery_codes))
        .route("/api/account/methods/{method}", delete(remove_method))
        .route("/api/account/deletion", post(delete_account))
        .merge(kept::account_routes());
    if state.tenant.settings.rooms.online != OnlineRooms::Off {
        router = router
            .route("/api/account/blocks", get(blocks::list))
            .route("/api/account/kudos", get(kudos::own))
            .route("/api/account/blocks/{block}", delete(blocks::undo))
            .route("/api/account/rooms", get(rooms))
            .route("/api/account/rooms/{room}", post(keep_seat));
    }
    if accounts.offers(SignInMethod::Email) {
        router = router
            .route("/api/auth/email", post(send_email_code))
            .route("/api/auth/email/verify", post(verify_email_code))
            .route("/api/account/methods/email", post(send_add_email_code))
            .route("/api/account/methods/email/verify", post(add_email));
    }
    if accounts.offers(SignInMethod::Discord) {
        router = router
            .route("/api/auth/discord", post(discord::start_sign_in))
            .route("/api/auth/discord/verify", post(discord::verify))
            .route("/api/account/methods/discord", post(discord::start_adding));
    }
    if accounts.offers(SignInMethod::Passkey) {
        router = router
            .route("/api/auth/passkey", post(passkey::start_sign_in))
            .route("/api/auth/passkey/verify", post(passkey::sign_in))
            .route("/api/auth/passkey/signup", post(passkey::start_sign_up))
            .route("/api/auth/passkey/signup/verify", post(passkey::sign_up))
            .route("/api/account/methods/passkey", post(passkey::start_adding))
            .route("/api/account/methods/passkey/verify", post(passkey::add));
    }
    router.route_layer(middleware::from_fn_with_state(
        state.clone(),
        session::same_origin,
    ))
}

/// A sign-up waiting for its age: the method it will be made with.
#[derive(Debug, Serialize, Deserialize)]
struct Pending {
    kind: String,
    subject: String,
    /// What the method is shown as, if its subject isn't: a Discord account's name.
    #[serde(default)]
    display: Option<String>,
}

/// `POST /api/auth/signup`: makes an account for a confirmed address, once the person has given
/// their age, and signs in to it.
///
/// # Errors
///
/// Refuses a sign-up that has run out, a date that isn't one, anyone the instance's age rules
/// keep out, and a connection that has made too many accounts.
pub async fn sign_up(
    State(state): State<AppState>,
    client: ClientAddress,
    headers: HeaderMap,
    Json(given): Json<SignUp>,
) -> Result<Response, AccountError> {
    let tenant = &state.tenant.id;
    let signup = Token::parse(&given.signup).ok_or(no(AccountRefused::SignupExpired))?;
    let key = tenant.key(&format!("signup:{}", signup.hash_hex()));
    let pending = state.valkey.take(&key).await.map_err(unavailable)?;
    let pending: Pending = pending
        .and_then(|text| serde_json::from_str(&text).ok())
        .ok_or(no(AccountRefused::SignupExpired))?;
    let kind = match pending.kind.as_str() {
        "email" => MethodKind::Email,
        "discord" => MethodKind::Discord,
        _ => return Err(no(AccountRefused::SignupExpired)),
    };
    let country = country::of_connection(&state, client);
    let age = admitted(&state, given.born, country).await?;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    // Someone may have made an account with the method meanwhile, in another tab.
    let existing = store::use_method(&mut tx, tenant, kind, &pending.subject)
        .await
        .map_err(unavailable)?;
    let (account, codes) = if let Some(account) = existing {
        (account, None)
    } else {
        count_made(&state, client, &headers).await?;
        let account = store::create_account(&mut tx, tenant, Uuid::new_v4(), given.born, age)
            .await
            .map_err(unavailable)?;
        store::set_country(&mut tx, tenant, account, country)
            .await
            .map_err(unavailable)?;
        let method = store::add_method(&mut tx, tenant, account, kind, &pending.subject)
            .await
            .map_err(unavailable)?
            .ok_or(no(AccountRefused::AlreadyUsed))?;
        if let Some(display) = &pending.display {
            store::set_display(&mut tx, tenant, method, display)
                .await
                .map_err(unavailable)?;
        }
        // An account without email has no other way back in.
        let codes = match kind {
            MethodKind::Email => None,
            _ => Some(replace_recovery_codes(&mut tx, tenant, account).await?),
        };
        (account, codes)
    };
    let place = state.accounts.place(client);
    let arrival = Arrival::new(&headers, place.as_deref());
    let (cookie, signed_in) = sign_in(&mut tx, tenant, account, arrival, codes).await?;
    tx.commit().await.map_err(unavailable)?;
    let mut response = signed_in_response(signed_in, cookie);
    *response.status_mut() = StatusCode::CREATED;
    Ok(response)
}

/// Refuses anyone who can't make an account now, whoever they are, before anything is asked of them.
async fn may_make(
    state: &AppState,
    client: ClientAddress,
    headers: &HeaderMap,
) -> Result<(), AccountError> {
    must_be_open(state, headers).await?;
    let left = limits::left(state, client, Limited::Account).await;
    allowed(left.map_err(unavailable)?)
}

/// Refuses a new account on an instance that isn't set up, but for whoever is setting it up.
async fn must_be_open(state: &AppState, headers: &HeaderMap) -> Result<(), AccountError> {
    if setup::may_sign_up(state, headers).await? {
        Ok(())
    } else {
        Err(no(AccountRefused::NotOpen))
    }
}

/// Counts an account a connection is making, and refuses one too many.
async fn count_made(
    state: &AppState,
    client: ClientAddress,
    headers: &HeaderMap,
) -> Result<(), AccountError> {
    must_be_open(state, headers).await?;
    let counted = limits::spend(state, client, Limited::Account).await;
    allowed(counted.map_err(unavailable)?)
}

const fn allowed(allowed: bool) -> Result<(), AccountError> {
    if allowed {
        Ok(())
    } else {
        Err(no(AccountRefused::TooManyAccounts))
    }
}

/// The age someone gave, if the instance lets them have an account from where they are.
async fn admitted(
    state: &AppState,
    born: Born,
    country: Option<Country>,
) -> Result<Age, AccountError> {
    let age = Age::declared(born, Month::now()).map_err(|error| match error {
        AgeError::BadDate => no(AccountRefused::BadDate),
        // Said the same way as any other rule that keeps someone out.
        AgeError::Under13 => no(AccountRefused::Refused),
    })?;
    let policy = state.rules.read().await.map_err(unavailable)?;
    let who = Person {
        country,
        ..Person::guest(age)
    };
    match policy.decide(who, Question::MakeAccount) {
        Decision::Allow => Ok(age),
        Decision::Safer(_) | Decision::Refuse(_) => Err(no(AccountRefused::Refused)),
    }
}

/// Removes, every [`SWEEP_EVERY`], accounts whose wait is over, and sessions and codes that have
/// run out. Runs until the server stops.
pub async fn sweep_forever(db: PgPool, tenant: TenantId) {
    let mut every = tokio::time::interval(SWEEP_EVERY);
    loop {
        every.tick().await;
        match store::sweep(&db, &tenant).await {
            Ok(swept) if swept.accounts > 0 => {
                tracing::info!(%tenant, accounts = swept.accounts, "deleted accounts");
            }
            Ok(_) => {}
            Err(error) => tracing::warn!(%tenant, %error, "could not sweep accounts"),
        }
    }
}

/// Starts a session for an account. Returns the cookie and what the app is told.
/// What a new session is shown with in the account's list: the device and the rough place.
#[derive(Debug, Clone, Copy)]
struct Arrival<'a> {
    device: &'static str,
    place: Option<&'a str>,
}

impl<'a> Arrival<'a> {
    fn new(headers: &HeaderMap, place: Option<&'a str>) -> Self {
        Self {
            device: session::device(headers),
            place,
        }
    }
}

async fn sign_in(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
    arrival: Arrival<'_>,
    recovery_codes: Option<Vec<String>>,
) -> Result<(axum::http::HeaderValue, SignedIn), AccountError> {
    let token = Token::random().map_err(unavailable)?;
    let (_, deletion_cancelled) = store::start_session(
        tx,
        tenant,
        account,
        &token.hash(),
        arrival.device,
        arrival.place,
    )
    .await
    .map_err(unavailable)?;
    let account = view(tx, tenant, account).await?;
    let signed_in = SignedIn {
        account,
        deletion_cancelled,
        recovery_codes,
    };
    Ok((session::set_cookie(&token), signed_in))
}

fn signed_in_response(body: impl Serialize, cookie: axum::http::HeaderValue) -> Response {
    session::with_cookie(Json(body).into_response(), cookie)
}
