//! A photo of someone's own for their profile ([ADR 0060](../../../../../docs/adr/0060-uploaded-photos.md)).
//!
//! Visibility: only accounts that are 18 or over can have one, and only people who are 18 or over are told of
//! it, by the policy engine's [`Policy::shows_photos`](crate::safety::Policy::shows_photos). Everyone else sees
//! the picture they'd see without it. Whoever is told of one has its id, which nobody can guess.

mod shrink;

use std::time::Duration;

use axum::Json;
use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{Path, State};
use axum::http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS,
};
use axum::http::{HeaderName, StatusCode};
use axum::response::{IntoResponse, Response};
use sha2::{Digest, Sha256};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::protocol::{AccountRefused, AccountView};
use super::session::CurrentSession;
use super::{AccountError, no, store, unavailable, view};
use crate::safety::AgeBand;
use crate::tenant::TenantId;
use crate::{AppState, db};

pub use shrink::{NotAPhoto, SIDE};

type Tx<'a> = Transaction<'a, Postgres>;

/// The largest file someone can upload, in bytes.
pub const MOST_UPLOADED: usize = 10 * 1024 * 1024;
/// How many times an account can upload one in [`WINDOW`].
pub const LIMIT: u64 = 10;
/// The window [`LIMIT`] counts in.
pub const WINDOW: Duration = Duration::from_hours(1);

/// `PUT /api/account/photo`: puts the photo in the request's body on the signed-in account's profile, in place
/// of any it had. The file itself isn't kept.
///
/// # Errors
///
/// Refuses anyone who can't have one here, a file that's too large or isn't a photo, one a moderator took down,
/// and an account that has sent too many.
pub async fn upload(
    State(state): State<AppState>,
    current: CurrentSession,
    file: Result<Bytes, BytesRejection>,
) -> Result<Json<AccountView>, AccountError> {
    let tenant = &state.tenant.id;
    let account = current.account;
    let policy = state.rules.read().await.map_err(unavailable)?;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let who = view(&mut tx, tenant, account).await?;
    tx.commit().await.map_err(unavailable)?;
    if !policy.has_photos() || who.age_band != AgeBand::Adult.as_str() || who.banned {
        return Err(no(AccountRefused::NotOffered));
    }
    let file = file.map_err(|rejected| match rejected.status() {
        StatusCode::PAYLOAD_TOO_LARGE => no(AccountRefused::PhotoTooLarge),
        _ => no(AccountRefused::BadPhoto),
    })?;
    let key = tenant.key(&format!("photos:{account}"));
    let sent = state.valkey.count(&key, WINDOW).await;
    if sent.map_err(unavailable)? > LIMIT {
        return Err(no(AccountRefused::TooMany));
    }
    let jpeg = shrink::shrink(file.into())
        .await
        .map_err(|NotAPhoto| no(AccountRefused::BadPhoto))?;
    let digest = Sha256::digest(&jpeg);
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let taken: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM taken_photos WHERE tenant = $1 AND digest = $2)",
    )
    .bind(tenant.as_str())
    .bind(&digest[..])
    .fetch_one(&mut *tx)
    .await
    .map_err(unavailable)?;
    if taken {
        return Err(no(AccountRefused::PhotoTakenDown));
    }
    keep(&mut tx, tenant, account, &jpeg, &digest)
        .await
        .map_err(unavailable)?;
    let view = view(&mut tx, tenant, account).await?;
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(view))
}

async fn keep(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    jpeg: &[u8],
    digest: &[u8],
) -> Result<(), sqlx::Error> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO photos (tenant, id, account, jpeg, digest) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(account)
    .bind(jpeg)
    .bind(digest)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "INSERT INTO profiles (tenant, account, photo) VALUES ($1, $2, $3)
         ON CONFLICT (tenant, account) DO UPDATE SET photo = excluded.photo
         WHERE profiles.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(id)
    .execute(&mut **tx)
    .await?;
    sweep(tx, tenant).await
}

/// `DELETE /api/account/photo`: deletes the signed-in account's photos, from the rooms it's in too.
///
/// # Errors
///
/// Refuses a request that isn't signed in.
pub async fn remove(
    State(state): State<AppState>,
    current: CurrentSession,
) -> Result<Json<AccountView>, AccountError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    sqlx::query("DELETE FROM photos WHERE tenant = $1 AND account = $2")
        .bind(tenant.as_str())
        .bind(current.account)
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
    let rooms: Vec<String> =
        sqlx::query_scalar("SELECT room FROM room_people WHERE tenant = $1 AND account = $2")
            .bind(tenant.as_str())
            .bind(current.account)
            .fetch_all(&mut *tx)
            .await
            .map_err(unavailable)?;
    let view = view(&mut tx, tenant, current.account).await?;
    tx.commit().await.map_err(unavailable)?;
    state.rooms.refresh_all(&rooms).await;
    Ok(Json(view))
}

/// `GET /api/photos/{photo}`: a photo, for whoever has been told of it.
///
/// # Errors
///
/// Answers `404` if there's no such photo now, its account is being deleted, or the instance has turned them
/// off.
pub async fn serve(
    State(state): State<AppState>,
    Path(photo): Path<Uuid>,
) -> Result<Response, AccountError> {
    let policy = state.rules.read().await.map_err(unavailable)?;
    if !policy.has_photos() {
        return Err(no(AccountRefused::NotFound));
    }
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let jpeg: Option<Vec<u8>> = sqlx::query_scalar(
        "SELECT p.jpeg FROM photos AS p
         JOIN accounts AS a ON a.tenant = $1 AND a.id = p.account AND a.deletion_due IS NULL
         WHERE p.tenant = $1 AND p.id = $2",
    )
    .bind(tenant.as_str())
    .bind(photo)
    .fetch_optional(&mut *tx)
    .await
    .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    // Briefly, so one that's taken down is soon gone from everyone's screen.
    let jpeg = jpeg.ok_or(no(AccountRefused::NotFound))?;
    Ok(answer(jpeg, "private, max-age=300"))
}

/// A photo, and nothing a browser could take for anything else.
pub(crate) fn answer(jpeg: Vec<u8>, cache: &'static str) -> Response {
    let headers = [
        (CONTENT_TYPE, "image/jpeg"),
        (CACHE_CONTROL, cache),
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (CONTENT_SECURITY_POLICY, "default-src 'none'; sandbox"),
        (
            HeaderName::from_static("cross-origin-resource-policy"),
            "same-origin",
        ),
    ];
    (headers, jpeg).into_response()
}

/// The photo on an account's profile.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Option<Uuid>, sqlx::Error> {
    let found: Option<Option<Uuid>> =
        sqlx::query_scalar("SELECT photo FROM profiles WHERE tenant = $1 AND account = $2")
            .bind(tenant.as_str())
            .bind(account)
            .fetch_optional(&mut **tx)
            .await?;
    Ok(found.flatten())
}

/// Whether an account is old enough to be shown photos.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn may_see(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    shows: impl FnOnce(AgeBand) -> bool,
) -> Result<bool, sqlx::Error> {
    let account = store::account(tx, tenant, account).await?;
    Ok(account.is_some_and(|account| shows(account.age.band)))
}

/// Deletes photos that are on no profile and in no room now.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn sweep(tx: &mut Tx<'_>, tenant: &TenantId) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM photos AS p WHERE p.tenant = $1
           AND NOT EXISTS (SELECT 1 FROM profiles AS f WHERE f.tenant = $1 AND f.photo = p.id)
           AND NOT EXISTS (SELECT 1 FROM room_people AS q WHERE q.tenant = $1 AND q.photo = p.id)",
    )
    .bind(tenant.as_str())
    .execute(&mut **tx)
    .await?;
    Ok(())
}
