//! Sessions in the browser: the cookie, the `Origin` check, and who a request is signed in as.
//!
//! The session token lives in a cookie the page's script can't read (`HttpOnly`), sent only over
//! HTTPS (`Secure`) and only to this address (the `__Host-` prefix), and not on requests other
//! sites start, except plain navigation (`SameSite=Lax`). Every request that changes something
//! also has to come from the instance's own address, by its `Origin` header.

use axum::extract::{FromRequestParts, Request, State};
use axum::http::header::{COOKIE, ORIGIN, SET_COOKIE, USER_AGENT};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, Method};
use axum::middleware::Next;
use axum::response::Response;
use uuid::Uuid;

use super::protocol::AccountRefused;
use super::secret::Token;
use super::store::{self, SESSION_MAX_DAYS};
use super::{AccountError, unavailable};
use crate::AppState;
use crate::client::ClientAddress;
use crate::db;

/// The session cookie's name.
pub const COOKIE_NAME: &str = "__Host-session";

/// The `Set-Cookie` header that gives the browser a session.
#[must_use]
pub fn set_cookie(token: &Token) -> HeaderValue {
    let max_age = i64::from(SESSION_MAX_DAYS) * 86_400;
    cookie_header(&format!(
        "{COOKIE_NAME}={}; Path=/; Max-Age={max_age}; HttpOnly; Secure; SameSite=Lax",
        token.expose()
    ))
}

/// The `Set-Cookie` header that takes the session away.
#[must_use]
pub fn clear_cookie() -> HeaderValue {
    cookie_header(&format!(
        "{COOKIE_NAME}=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Lax"
    ))
}

fn cookie_header(text: &str) -> HeaderValue {
    // Built only from a fixed name and hex digits, so it's always a valid header.
    HeaderValue::from_str(text).unwrap_or_else(|_| HeaderValue::from_static(""))
}

/// The session token a request carries in its cookie, if any.
#[must_use]
pub fn token(headers: &HeaderMap) -> Option<Token> {
    cookie(headers, COOKIE_NAME)
}

/// The secret a request carries in the cookie with this name, if any.
#[must_use]
pub fn cookie(headers: &HeaderMap, wanted: &str) -> Option<Token> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|cookies| cookies.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == wanted)
        .and_then(|(_, value)| Token::parse(value))
}

/// A cookie that ties a sign-in that leaves for another site, such as Discord's, to the browser
/// that began it. It's sent only to this site's own requests, so a link from elsewhere can't finish
/// someone else's sign-in in this browser.
#[must_use]
pub fn set_flow_cookie(name: &str, secret: &Token, max_age_secs: u64) -> HeaderValue {
    cookie_header(&format!(
        "{name}={}; Path=/; Max-Age={max_age_secs}; HttpOnly; Secure; SameSite=Strict",
        secret.expose()
    ))
}

/// The `Set-Cookie` header that takes a [`set_flow_cookie`] away.
#[must_use]
pub fn clear_flow_cookie(name: &str) -> HeaderValue {
    cookie_header(&format!(
        "{name}=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Strict"
    ))
}

/// Adds a `Set-Cookie` header to a response.
pub fn with_cookie(mut response: Response, cookie: HeaderValue) -> Response {
    response.headers_mut().append(SET_COOKIE, cookie);
    response
}

/// Roughly what kind of device a browser runs on, from how it describes itself. Shown in the
/// account's list of sessions, and nothing else.
#[must_use]
pub fn device(headers: &HeaderMap) -> &'static str {
    let Some(agent) = headers.get(USER_AGENT).and_then(|v| v.to_str().ok()) else {
        return "unknown";
    };
    if agent.contains("iPad") || (agent.contains("Android") && !agent.contains("Mobile")) {
        "tablet"
    } else if agent.contains("Mobile") || agent.contains("iPhone") {
        "phone"
    } else if agent.contains("Windows") || agent.contains("Macintosh") || agent.contains("Linux") {
        "computer"
    } else {
        "unknown"
    }
}

/// Refuses a request that changes something unless it comes from the instance's own address. This
/// is the defence against other sites' requests that `SameSite=Lax` doesn't cover.
///
/// # Errors
///
/// Returns [`AccountRefused::WrongOrigin`] for a request from anywhere else, or with no `Origin`.
pub async fn same_origin(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, AccountError> {
    let safe = matches!(
        *request.method(),
        Method::GET | Method::HEAD | Method::OPTIONS
    );
    if !safe && !is_ours(&state, request.headers()) {
        return Err(AccountError::Refused(AccountRefused::WrongOrigin));
    }
    Ok(next.run(request).await)
}

/// Whether a request comes from the instance's own page.
#[must_use]
pub fn is_ours(state: &AppState, headers: &HeaderMap) -> bool {
    let origin = headers.get(ORIGIN).and_then(|v| v.to_str().ok());
    origin.is_some() && origin == state.accounts.origin.as_deref()
}

/// The account a request is signed in as. Extracting it refuses a request with no good session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurrentSession {
    /// The account.
    pub account: Uuid,
    /// The session it came through.
    pub session: Uuid,
}

impl FromRequestParts<AppState> for CurrentSession {
    type Rejection = AccountError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let client = ClientAddress::of(parts, state);
        current_from(state, &parts.headers, client)
            .await?
            .ok_or(AccountError::Refused(AccountRefused::SignedOut))
    }
}

/// The account a request is signed in as, if it is.
///
/// # Errors
///
/// Fails if the database can't be reached.
pub async fn current(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<Option<CurrentSession>, AccountError> {
    current_from(state, headers, ClientAddress(None)).await
}

/// The account a request from `client` is signed in as, if it is. The session is marked used from
/// the client's rough place, if the instance can tell it.
///
/// # Errors
///
/// Fails if the database can't be reached.
pub async fn current_from(
    state: &AppState,
    headers: &HeaderMap,
    client: ClientAddress,
) -> Result<Option<CurrentSession>, AccountError> {
    let Some(token) = token(headers) else {
        return Ok(None);
    };
    let place = state.accounts.place(client);
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let found = store::check_session(&mut tx, tenant, &token.hash(), place.as_deref())
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    Ok(found.map(|(account, session)| CurrentSession { account, session }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut map = HeaderMap::new();
        for (name, value) in pairs {
            map.append(*name, HeaderValue::from_str(value).unwrap());
        }
        map
    }

    #[test]
    fn the_session_cookie_cant_be_read_by_script_or_sent_elsewhere() {
        let token = Token::random().unwrap();
        let cookie = set_cookie(&token);
        let text = cookie.to_str().unwrap();
        assert!(text.starts_with("__Host-session="));
        for part in ["HttpOnly", "Secure", "SameSite=Lax", "Path=/"] {
            assert!(text.contains(part), "{text}");
        }
        assert!(!text.contains("Domain"), "__Host- cookies have no Domain");
        assert!(clear_cookie().to_str().unwrap().contains("Max-Age=0"));
    }

    #[test]
    fn the_token_is_found_among_other_cookies() {
        let token = Token::random().unwrap();
        let found = super::token(&headers(&[
            ("cookie", "theme=night"),
            (
                "cookie",
                &format!("a=b; {COOKIE_NAME}={}; c=d", token.expose()),
            ),
        ]));
        assert_eq!(found.map(|t| t.hash()), Some(token.hash()));
        assert!(super::token(&headers(&[("cookie", "__Host-session=nothex")])).is_none());
        assert!(super::token(&headers(&[("cookie", "session=x")])).is_none());
        assert!(super::token(&HeaderMap::new()).is_none());
    }

    #[test]
    fn devices_are_told_apart_roughly() {
        let kind = |agent| device(&headers(&[("user-agent", agent)]));
        assert_eq!(
            kind("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) Mobile/15E148"),
            "phone"
        );
        assert_eq!(
            kind("Mozilla/5.0 (Linux; Android 15; Pixel 9) Mobile Safari"),
            "phone"
        );
        assert_eq!(
            kind("Mozilla/5.0 (Linux; Android 15; SM-X910) Safari"),
            "tablet"
        );
        assert_eq!(
            kind("Mozilla/5.0 (iPad; CPU OS 18_0 like Mac OS X)"),
            "tablet"
        );
        assert_eq!(
            kind("Mozilla/5.0 (Windows NT 10.0; Win64; x64)"),
            "computer"
        );
        assert_eq!(kind("curl/8.0"), "unknown");
        assert_eq!(device(&HeaderMap::new()), "unknown");
    }
}
