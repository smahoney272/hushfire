//! First start: opening a new instance ([ADR 0053](../../../../docs/adr/0053-first-start.md)).
//!
//! An instance is closed until it has an operator who has chosen its safety settings: nobody can open
//! a room, or make an account without a code from the server's log ([`announce`]). Whoever has a code
//! gives it, makes an account or signs in, becomes an operator, and finishes. An instance without
//! accounts can't have an operator, so it's always open.

pub mod protocol;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router, middleware};
use sqlx::PgPool;
use uuid::Uuid;

use crate::AppState;
use crate::account::protocol::AccountRefused;
use crate::account::secret::{Code, RECOVERY_CODE_LEN, Token, hex};
use crate::account::session::{self, CurrentSession};
use crate::account::{AccountError, limit};
use crate::client::ClientAddress;
use crate::db;
use crate::moderation::audit::{NewEntry, log};
use crate::moderation::store::Tx;
use crate::moderation::{Actor, Audited, Role, Scope, Someone, team};
use crate::safety::{ChangeError, Preset};
use crate::tenant::TenantId;
use protocol::{
    FinishingSetup, PresetChoice, SetupChoices, SetupCode, SetupProgress, SetupRefusal,
    SetupRefused,
};

/// The cookie that says this browser has given a code.
pub const COOKIE_NAME: &str = "__Host-setup";
/// How long a browser that gave a code has to finish.
pub const PASS_TTL: Duration = Duration::from_hours(2);
/// How often a closed instance logs a new code. Each works for as long.
const ANNOUNCE_EVERY: Duration = Duration::from_hours(24);
/// How long to wait before trying again when the database doesn't answer.
const RETRY_EVERY: Duration = Duration::from_secs(10);

/// Whether the instance is known to be open. An open one never closes, so the database is asked only
/// until it is.
#[derive(Debug, Clone, Default)]
pub struct Opened(Arc<AtomicBool>);

/// Why a code couldn't be made.
#[derive(Debug, thiserror::Error)]
pub enum SetupError {
    /// The database failed.
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    /// The system has no randomness to give.
    #[error("no randomness: {0}")]
    Random(#[from] getrandom::Error),
}

/// Whether the instance is open.
///
/// # Errors
///
/// Returns an error if the database fails. Nothing should then be let through.
pub async fn is_open(state: &AppState) -> Result<bool, SetupError> {
    if !state.tenant.settings.accounts.on() || state.opened.0.load(Ordering::Relaxed) {
        return Ok(true);
    }
    let open = is_finished(&state.db, &state.tenant.id).await?;
    if open {
        state.opened.0.store(true, Ordering::Relaxed);
    }
    Ok(open)
}

/// Whether someone can make an account: anyone, once the instance is open, and until then whoever has
/// given the code.
///
/// # Errors
///
/// Returns an error if the database or Valkey fails.
pub async fn may_sign_up(state: &AppState, headers: &HeaderMap) -> Result<bool, AccountError> {
    if is_open(state).await.map_err(crate::account::unavailable)? {
        return Ok(true);
    }
    let given = given(state, headers).await;
    Ok(given.map_err(crate::account::unavailable)?.is_some())
}

/// Makes a code that works for a day, and forgets the ones that have run out.
///
/// # Errors
///
/// Returns an error if the database fails or the system has no randomness to give.
pub async fn new_code(db: &PgPool, tenant: &TenantId) -> Result<Code, SetupError> {
    let code = Code::random(RECOVERY_CODE_LEN)?;
    let mut tx = db::begin(db, tenant).await?;
    sqlx::query(
        "DELETE FROM setup_codes WHERE tenant = $1 AND made_at <= now() - interval '1 day'",
    )
    .bind(tenant.as_str())
    .execute(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO setup_codes (tenant, code_hash) VALUES ($1, $2)")
        .bind(tenant.as_str())
        .bind(code.hash())
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(code)
}

/// Logs a code each day until the instance is open. It waits for the database, which may not be
/// migrated yet.
pub async fn announce(state: AppState) {
    loop {
        let wait = match announced(&state).await {
            Ok(true) => return,
            Ok(false) => ANNOUNCE_EVERY,
            Err(error) => {
                tracing::warn!(%error, "can't tell whether this instance is set up yet");
                RETRY_EVERY
            }
        };
        tokio::time::sleep(wait).await;
    }
}

/// Logs a code, unless the instance is open. Returns whether it is.
async fn announced(state: &AppState) -> Result<bool, SetupError> {
    if is_open(state).await? {
        return Ok(true);
    }
    let code = new_code(&state.db, &state.tenant.id).await?;
    let site = state.accounts.origin.as_deref().unwrap_or_default();
    tracing::warn!(
        code = code.display(),
        "this instance isn't open yet: set it up at {site}/setup with this code, which works for a \
         day and makes whoever has it an operator"
    );
    Ok(false)
}

/// Records that the instance is set up, which opens it, and forgets its codes. Returns whether it
/// wasn't already.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn finish_setup(tx: &mut Tx<'_>, tenant: &TenantId) -> Result<bool, sqlx::Error> {
    let added =
        sqlx::query("INSERT INTO instance_setup (tenant, finished_at) VALUES ($1, now()) ON CONFLICT DO NOTHING")
            .bind(tenant.as_str())
            .execute(&mut **tx)
            .await?;
    sqlx::query("DELETE FROM setup_codes WHERE tenant = $1")
        .bind(tenant.as_str())
        .execute(&mut **tx)
        .await?;
    Ok(added.rows_affected() > 0)
}

/// Whether the instance has been set up.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn is_finished(db: &PgPool, tenant: &TenantId) -> Result<bool, SetupError> {
    let mut tx = db::begin(db, tenant).await?;
    let finished =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM instance_setup WHERE tenant = $1)")
            .bind(tenant.as_str())
            .fetch_one(&mut *tx)
            .await?;
    tx.commit().await?;
    Ok(finished)
}

/// The routes for setting up, if the instance has accounts. Every request that changes something
/// must come from the instance's own page.
pub fn routes(state: &AppState) -> Router<AppState> {
    let anyone = Router::new().route("/api/setup", get(progress));
    if !state.tenant.settings.accounts.on() {
        return anyone;
    }
    let setting_up = Router::new()
        .route("/api/setup/code", post(give_code))
        .route("/api/setup/operator", post(become_operator))
        .route("/api/setup/choices", get(choices))
        .route("/api/setup/finish", post(finish))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            session::same_origin,
        ));
    anyone.merge(setting_up)
}

/// A refusal, as the app is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refused(SetupRefused);

impl IntoResponse for Refused {
    fn into_response(self) -> Response {
        let status = match self.0 {
            SetupRefused::WrongCode => StatusCode::BAD_REQUEST,
            SetupRefused::TooMany => StatusCode::TOO_MANY_REQUESTS,
            SetupRefused::SignedOut => StatusCode::UNAUTHORIZED,
            SetupRefused::NotAllowed | SetupRefused::WrongOrigin => StatusCode::FORBIDDEN,
            SetupRefused::AlreadyOpen | SetupRefused::Loosens | SetupRefused::Stale => {
                StatusCode::CONFLICT
            }
            SetupRefused::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        };
        (status, Json(SetupRefusal { reason: self.0 })).into_response()
    }
}

fn unavailable(error: impl std::fmt::Display) -> Refused {
    tracing::error!(%error, "a setup request failed");
    Refused(SetupRefused::Unavailable)
}

const fn as_setup(error: AccountError) -> Refused {
    Refused(match error {
        AccountError::WrongCode(_) | AccountError::Refused(AccountRefused::WrongCode) => {
            SetupRefused::WrongCode
        }
        AccountError::Refused(AccountRefused::TooMany) => SetupRefused::TooMany,
        AccountError::Refused(AccountRefused::SignedOut) => SetupRefused::SignedOut,
        AccountError::Refused(_) => SetupRefused::Unavailable,
    })
}

async fn still_closed(state: &AppState) -> Result<(), Refused> {
    if is_open(state).await.map_err(unavailable)? {
        return Err(Refused(SetupRefused::AlreadyOpen));
    }
    Ok(())
}

/// `GET /api/setup`.
///
/// # Errors
///
/// Fails if the database or Valkey does.
pub async fn progress(
    State(state): State<AppState>,
    headers: HeaderMap,
    current: Result<CurrentSession, AccountError>,
) -> Result<Json<SetupProgress>, Refused> {
    let open = is_open(&state).await.map_err(unavailable)?;
    if open {
        return Ok(Json(SetupProgress {
            open,
            code_given: false,
            operator: false,
        }));
    }
    let code_given = given(&state, &headers).await.map_err(unavailable)?;
    let operator = match current {
        Ok(current) => is_operator(&state, current.account).await?,
        Err(_) => false,
    };
    Ok(Json(SetupProgress {
        open,
        code_given: code_given.is_some(),
        operator,
    }))
}

/// `POST /api/setup/code`: lets this browser make an account and become an operator, for a code that
/// works.
///
/// # Errors
///
/// Refuses a code that doesn't work, and a connection that has given too many.
pub async fn give_code(
    State(state): State<AppState>,
    client: ClientAddress,
    Json(given): Json<SetupCode>,
) -> Result<Response, Refused> {
    still_closed(&state).await?;
    limit::may_try(&state, client).await.map_err(as_setup)?;
    let code = Code::parse(&given.code, RECOVERY_CODE_LEN).map(|code| hex(&code.hash()));
    let checked = match code {
        Some(code) => check(&state, code).await.map_err(unavailable)?,
        None => None,
    };
    let checked = checked.ok_or(AccountError::Refused(AccountRefused::WrongCode));
    let code = limit::counted(&state, client, checked)
        .await
        .map_err(as_setup)?;
    let pass = Token::random().map_err(unavailable)?;
    state
        .valkey
        .put(&pass_key(&state, &pass), &code, PASS_TTL)
        .await
        .map_err(unavailable)?;
    let cookie = session::set_flow_cookie(COOKIE_NAME, &pass, PASS_TTL.as_secs());
    Ok(session::with_cookie(
        StatusCode::NO_CONTENT.into_response(),
        cookie,
    ))
}

/// `POST /api/setup/operator`: makes the account an operator, for a browser that has given a code.
///
/// # Errors
///
/// Refuses anyone who isn't signed in or hasn't given a code that still works.
pub async fn become_operator(
    State(state): State<AppState>,
    headers: HeaderMap,
    current: Result<CurrentSession, AccountError>,
) -> Result<StatusCode, Refused> {
    let account = current.map_err(as_setup)?.account;
    still_closed(&state).await?;
    let code = given(&state, &headers).await.map_err(unavailable)?;
    let code = code.ok_or(Refused(SetupRefused::WrongCode))?;
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let before = team::role_of(&mut tx, tenant, account)
        .await
        .map_err(unavailable)?;
    let made: bool = sqlx::query_scalar("SELECT make_first_operator($1, decode($2, 'hex'))")
        .bind(account)
        .bind(&code)
        .fetch_one(&mut *tx)
        .await
        .map_err(unavailable)?;
    if !made {
        return Err(Refused(SetupRefused::WrongCode));
    }
    if before != Some(Role::Operator) {
        let entry = NewEntry {
            scope: Scope::Instance,
            by: Actor::System,
            action: Audited::TeamChanged,
            target: Some(Someone::Account(account)),
            thing: None,
            before: before.map(|role| serde_json::json!({ "role": role.as_str() })),
            after: Some(serde_json::json!({ "role": Role::Operator.as_str() })),
            reason: Some("They gave the setup code from the server's log.".to_owned()),
            report: None,
        };
        log(&mut tx, tenant, &entry).await.map_err(unavailable)?;
    }
    tx.commit().await.map_err(unavailable)?;
    tracing::info!(%account, "the instance has an operator");
    Ok(StatusCode::NO_CONTENT)
}

/// `GET /api/setup/choices`.
///
/// # Errors
///
/// Refuses anyone but an operator, and once the instance is open.
pub async fn choices(
    State(state): State<AppState>,
    current: Result<CurrentSession, AccountError>,
) -> Result<Json<SetupChoices>, Refused> {
    operator(&state, current).await?;
    still_closed(&state).await?;
    let stored = state.rules.stored().await.map_err(unavailable)?;
    let presets = Preset::ALL
        .into_iter()
        .map(|preset| {
            let settings = preset.settings();
            let changes = stored.settings.changes_to(&settings)?;
            Ok(PresetChoice {
                preset,
                settings,
                loosens: changes
                    .into_iter()
                    .filter(|change| change.loosened)
                    .map(|change| change.setting)
                    .collect(),
            })
        })
        .collect::<Result<_, serde_json::Error>>()
        .map_err(unavailable)?;
    Ok(Json(SetupChoices {
        version: stored.version,
        now: stored.settings,
        presets,
    }))
}

/// `POST /api/setup/finish`: uses the preset, if one was chosen, and opens the instance.
///
/// # Errors
///
/// Refuses anyone but an operator, once the instance is open, settings that have changed since they
/// were shown, and a preset that loosens them without agreement.
pub async fn finish(
    State(state): State<AppState>,
    current: Result<CurrentSession, AccountError>,
    Json(chosen): Json<FinishingSetup>,
) -> Result<Response, Refused> {
    let account = operator(&state, current).await?;
    still_closed(&state).await?;
    if let Some(preset) = chosen.preset {
        state
            .rules
            .change(account, chosen.version, preset.settings(), chosen.loosen)
            .await
            .map_err(|error| match error {
                ChangeError::Loosens(_) => Refused(SetupRefused::Loosens),
                ChangeError::Stale => Refused(SetupRefused::Stale),
                other => unavailable(other),
            })?;
    } else if state.rules.stored().await.map_err(unavailable)?.version != chosen.version {
        return Err(Refused(SetupRefused::Stale));
    }
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    if finish_setup(&mut tx, tenant).await.map_err(unavailable)? {
        let entry = NewEntry {
            scope: Scope::Instance,
            by: Actor::Person(Someone::Account(account), Role::Operator),
            action: Audited::InstanceOpened,
            target: None,
            thing: None,
            before: None,
            after: None,
            reason: None,
            report: None,
        };
        log(&mut tx, tenant, &entry).await.map_err(unavailable)?;
    }
    tx.commit().await.map_err(unavailable)?;
    tracing::info!("the instance is open");
    Ok(session::with_cookie(
        StatusCode::NO_CONTENT.into_response(),
        session::clear_flow_cookie(COOKIE_NAME),
    ))
}

async fn operator(
    state: &AppState,
    current: Result<CurrentSession, AccountError>,
) -> Result<Uuid, Refused> {
    let account = current.map_err(as_setup)?.account;
    if is_operator(state, account).await? {
        Ok(account)
    } else {
        Err(Refused(SetupRefused::NotAllowed))
    }
}

async fn is_operator(state: &AppState, account: Uuid) -> Result<bool, Refused> {
    team::is_operator(&state.db, &state.tenant.id, account)
        .await
        .map_err(unavailable)
}

/// Why what a browser gave can't be looked up.
#[derive(Debug, thiserror::Error)]
enum LookupError {
    #[error(transparent)]
    Valkey(#[from] crate::valkey::ValkeyError),
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
}

/// The hash of the code this browser gave, in hex, if it still works.
async fn given(state: &AppState, headers: &HeaderMap) -> Result<Option<String>, LookupError> {
    let Some(pass) = session::cookie(headers, COOKIE_NAME) else {
        return Ok(None);
    };
    let Some(code) = state.valkey.peek(&pass_key(state, &pass)).await? else {
        return Ok(None);
    };
    Ok(check(state, code).await?)
}

fn pass_key(state: &AppState, pass: &Token) -> String {
    state.tenant.id.key(&format!("setup:{}", pass.hash_hex()))
}

/// Passes on a code's hash, in hex, if the code works.
async fn check(state: &AppState, code: String) -> Result<Option<String>, sqlx::Error> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await?;
    let works: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM setup_codes
             WHERE tenant = $1 AND code_hash = decode($2, 'hex')
               AND made_at > now() - interval '1 day'
         )",
    )
    .bind(tenant.as_str())
    .bind(&code)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(works.then_some(code))
}
