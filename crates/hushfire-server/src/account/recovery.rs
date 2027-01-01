//! Recovery codes, the way into an account that has no email: signing in with one, and replacing
//! them.

use axum::Json;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use uuid::Uuid;

use crate::account::protocol::{AccountRefused, RecoveryCode, RecoveryCodes};
use crate::account::secret::{Code, RECOVERY_CODE_LEN};
use crate::account::session::CurrentSession;
use crate::account::store::RECOVERY_CODES;
use crate::client::ClientAddress;
use crate::db::TenantTx;
use crate::tenant::TenantId;
use crate::{AppState, db};

use super::{AccountError, Arrival, limit, no, sign_in, signed_in_response, store, unavailable};

/// `POST /api/auth/recovery`: signs in with a recovery code, which then can't be used again.
///
/// # Errors
///
/// Refuses a code that's wrong or used, and a connection that has given too many wrong.
pub async fn recover(
    State(state): State<AppState>,
    client: ClientAddress,
    headers: HeaderMap,
    Json(given): Json<RecoveryCode>,
) -> Result<Response, AccountError> {
    limit::may_try(&state, client).await?;
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let found = match Code::parse(&given.code, RECOVERY_CODE_LEN) {
        Some(code) => store::use_recovery_code(&mut tx, tenant, &code.hash())
            .await
            .map_err(unavailable)?,
        None => None,
    };
    let found = found.ok_or(no(AccountRefused::WrongRecoveryCode));
    let account = limit::counted(&state, client, found).await?;
    let place = state.accounts.place(client);
    let arrival = Arrival::new(&headers, place.as_deref());
    let (cookie, signed_in) = sign_in(&mut tx, tenant, account, arrival, None).await?;
    tx.commit().await.map_err(unavailable)?;
    Ok(signed_in_response(signed_in, cookie))
}

/// `POST /api/account/recovery-codes`: ten new recovery codes, replacing the old ones.
///
/// # Errors
///
/// Refuses a request that isn't signed in.
pub async fn new_recovery_codes(
    State(state): State<AppState>,
    current: CurrentSession,
) -> Result<Json<RecoveryCodes>, AccountError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let codes = replace_recovery_codes(&mut tx, tenant, current.account).await?;
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(RecoveryCodes { codes }))
}

/// Makes ten recovery codes for an account, replacing any it had. Returns them as shown.
pub(super) async fn replace_recovery_codes(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<String>, AccountError> {
    let mut codes = Vec::with_capacity(RECOVERY_CODES);
    let mut hashes = Vec::with_capacity(RECOVERY_CODES);
    for _ in 0..RECOVERY_CODES {
        let code = Code::random(RECOVERY_CODE_LEN).map_err(unavailable)?;
        hashes.push(code.hash());
        codes.push(code.display());
    }
    store::replace_recovery_codes(tx, tenant, account, &hashes)
        .await
        .map_err(unavailable)?;
    Ok(codes)
}
