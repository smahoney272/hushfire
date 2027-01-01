//! Signing in, signing up and adding an address by email: one message with a code and a link that
//! carry the same secret.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use uuid::Uuid;

use crate::account::protocol::{
    AccountRefused, AccountView, EmailCode, EmailRequest, EmailSent, Verified,
};
use crate::account::secret::{Code, EMAIL_CODE_LEN, Token, normalise_address, same};
use crate::account::session::CurrentSession;
use crate::account::store::{Challenge, EMAIL_CODE_MINUTES, MethodKind};
use crate::client::ClientAddress;
use crate::db::TenantTx;
use crate::mail::{Letter, Why};
use crate::tenant::TenantId;
use crate::{AppState, db};

use super::manage::{email_addresses, notify, view};
use super::{
    AccountError, Arrival, MAIL_LIMIT, MAIL_WINDOW, Pending, SIGNUP_TTL, limit, must_be_open, no,
    secret, sign_in, signed_in_response, store, unavailable,
};

/// `POST /api/auth/email`: sends a code to an address, to sign in or sign up. The answer is the
/// same whether or not the address has an account.
///
/// # Errors
///
/// Refuses an address that isn't one, or one sent too many codes lately.
pub async fn send_email_code(
    State(state): State<AppState>,
    client: ClientAddress,
    Json(asked): Json<EmailRequest>,
) -> Result<(StatusCode, Json<EmailSent>), AccountError> {
    let address = normalise_address(&asked.address).ok_or(no(AccountRefused::BadAddress))?;
    let challenge = send_code(&state, client, &address, None).await?;
    Ok((StatusCode::ACCEPTED, Json(EmailSent { challenge })))
}

/// `POST /api/auth/email/verify`: checks a code. A right one signs in to the address's account,
/// or, if it has none, gives a sign-up to finish with the person's age.
///
/// # Errors
///
/// Refuses a wrong code, one that has run out, and a connection that has given too many wrong.
pub async fn verify_email_code(
    State(state): State<AppState>,
    client: ClientAddress,
    headers: HeaderMap,
    Json(given): Json<EmailCode>,
) -> Result<Response, AccountError> {
    let tenant = &state.tenant.id;
    limit::may_try(&state, client).await?;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let checked = limit::counted(&state, client, check_code(&mut tx, tenant, &given).await).await;
    let challenge = match checked {
        Ok(challenge) if challenge.account.is_none() => challenge,
        // A code to add an address can't be used to sign in.
        Ok(_) => Err(no(AccountRefused::CodeExpired))?,
        Err(error) => {
            tx.commit().await.map_err(unavailable)?;
            return Err(error);
        }
    };
    let found = store::use_method(&mut tx, tenant, MethodKind::Email, &challenge.address)
        .await
        .map_err(unavailable)?;
    if let Some(account) = found {
        let place = state.accounts.place(client);
        let arrival = Arrival::new(&headers, place.as_deref());
        let (cookie, signed_in) = sign_in(&mut tx, tenant, account, arrival, None).await?;
        tx.commit().await.map_err(unavailable)?;
        return Ok(signed_in_response(Verified::SignedIn(signed_in), cookie));
    }
    tx.commit().await.map_err(unavailable)?;
    must_be_open(&state, &headers).await?;
    let signup = Token::random().map_err(unavailable)?;
    let pending = Pending {
        kind: MethodKind::Email.as_str().to_owned(),
        subject: challenge.address,
        display: None,
    };
    let pending = serde_json::to_string(&pending).map_err(unavailable)?;
    let key = tenant.key(&format!("signup:{}", signup.hash_hex()));
    state
        .valkey
        .put(&key, &pending, SIGNUP_TTL)
        .await
        .map_err(unavailable)?;
    let verified = Verified::NewAccount {
        signup: signup.expose().to_owned(),
    };
    Ok(Json(verified).into_response())
}

/// `POST /api/account/methods/email`: sends a code to an address, to add it to the account.
///
/// # Errors
///
/// Refuses a request that isn't signed in, an address that isn't one, and one sent too many codes.
pub async fn send_add_email_code(
    State(state): State<AppState>,
    current: CurrentSession,
    client: ClientAddress,
    Json(asked): Json<EmailRequest>,
) -> Result<(StatusCode, Json<EmailSent>), AccountError> {
    let address = normalise_address(&asked.address).ok_or(no(AccountRefused::BadAddress))?;
    let challenge = send_code(&state, client, &address, Some(current.account)).await?;
    Ok((StatusCode::ACCEPTED, Json(EmailSent { challenge })))
}

/// `POST /api/account/methods/email/verify`: adds a confirmed address to the account, and tells
/// the account's other addresses.
///
/// # Errors
///
/// Refuses a wrong or expired code, and an address that's already a way into an account.
pub async fn add_email(
    State(state): State<AppState>,
    current: CurrentSession,
    client: ClientAddress,
    Json(given): Json<EmailCode>,
) -> Result<Json<AccountView>, AccountError> {
    let tenant = &state.tenant.id;
    limit::may_try(&state, client).await?;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let checked = limit::counted(&state, client, check_code(&mut tx, tenant, &given).await).await;
    let challenge = match checked {
        Ok(challenge) if challenge.account == Some(current.account) => challenge,
        Ok(_) => Err(no(AccountRefused::CodeExpired))?,
        Err(error) => {
            tx.commit().await.map_err(unavailable)?;
            return Err(error);
        }
    };
    let others = email_addresses(&mut tx, tenant, current.account).await?;
    let added = store::add_method(
        &mut tx,
        tenant,
        current.account,
        MethodKind::Email,
        &challenge.address,
    )
    .await
    .map_err(unavailable)?;
    if added.is_none() {
        tx.commit().await.map_err(unavailable)?;
        return Err(no(AccountRefused::AlreadyUsed));
    }
    let view = view(&mut tx, tenant, current.account).await?;
    tx.commit().await.map_err(unavailable)?;
    let name = &state.tenant.settings.identity.name;
    let letter =
        Letter::new(format!("A new way into your {name} account"), Why::Account).says(format!(
            "The email address {} can now sign in to your {name} account.\n\n\
             If this wasn't you, sign in and remove it, and end the sessions you don't know.",
            challenge.address
        ));
    notify(&state, &others, &letter).await;
    Ok(Json(view))
}

/// Checks an email code, counting a wrong try. A right code is used up.
async fn check_code(
    tx: &mut TenantTx,
    tenant: &TenantId,
    given: &EmailCode,
) -> Result<Challenge, AccountError> {
    let id = given.challenge;
    let found = store::challenge(tx, tenant, id)
        .await
        .map_err(unavailable)?;
    let Some(challenge) = found.filter(|c| c.live && c.tries_left > 0) else {
        return Err(no(AccountRefused::CodeExpired));
    };
    let right = Code::parse(&given.code, EMAIL_CODE_LEN)
        .is_some_and(|code| same(&code.hash_for(id), &challenge.secret_hash));
    if right {
        store::delete_challenge(tx, tenant, id)
            .await
            .map_err(unavailable)?;
        return Ok(challenge);
    }
    let left = store::wrong_try(tx, tenant, id)
        .await
        .map_err(unavailable)?;
    match u8::try_from(left) {
        Ok(0) | Err(_) => Err(no(AccountRefused::CodeExpired)),
        Ok(left) => Err(AccountError::WrongCode(left)),
    }
}

/// Makes and sends an email code: to sign in, or to add the address to `account`.
async fn send_code(
    state: &AppState,
    client: ClientAddress,
    address: &str,
    account: Option<Uuid>,
) -> Result<Uuid, AccountError> {
    let tenant = &state.tenant.id;
    let (Some(mailer), Some(site)) = (&state.accounts.mailer, &state.accounts.site) else {
        return Err(no(AccountRefused::NotOffered));
    };
    // Per connection first, so one connection spraying codes doesn't use up an address's own
    // allowance.
    limit::mail(state, client).await?;
    // Per address, so nobody can fill someone's inbox.
    let hashed = <sha2::Sha256 as sha2::Digest>::digest(address.as_bytes());
    let limit = tenant.key(&format!("mail:{}", secret::hex(&hashed)));
    let sent = state
        .valkey
        .count(&limit, MAIL_WINDOW)
        .await
        .map_err(unavailable)?;
    if sent > MAIL_LIMIT {
        return Err(no(AccountRefused::TooMany));
    }
    let challenge = Uuid::new_v4();
    let code = Code::random(EMAIL_CODE_LEN).map_err(unavailable)?;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    store::create_challenge(
        &mut tx,
        tenant,
        challenge,
        &code.hash_for(challenge),
        address,
        account,
    )
    .await
    .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    let mut link = site.clone();
    link.set_path("/sign-in/email");
    link.set_fragment(Some(&format!("{challenge}.{}", code.display())));
    let name = &state.tenant.settings.identity.name;
    let (subject, purpose, go) = match account {
        None => (format!("Your code for {name}"), "sign in to", "Sign in"),
        Some(_) => (
            format!("Confirm your address for {name}"),
            "add this address to your account on",
            "Add this address",
        ),
    };
    let letter = Letter::new(subject, Why::Asked)
        .code(
            code.display(),
            format!("It works for {EMAIL_CODE_MINUTES} minutes."),
        )
        .link(
            format!("Or open this link on the device you asked from, to {purpose} {name}"),
            go,
            link,
        )
        .says(
            "If you didn't ask for this, you can ignore it. Nobody can use the address without the \
             code.",
        );
    let to = address.parse().map_err(unavailable)?;
    mailer
        .send(letter.to(to, &state.tenant.settings, site))
        .await
        .map_err(unavailable)?;
    Ok(challenge)
}
