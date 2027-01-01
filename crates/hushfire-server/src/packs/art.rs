//! The pictures in packs an operator installed ([ADR 0109](../../../../docs/adr/0109-pack-pictures.md)).
//!
//! Visibility: anyone can fetch one, as anyone can fetch its pack. A space's own pack never has its pictures kept.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS,
};
use axum::response::{IntoResponse, Response};
use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use hushfire_board::check::{Checked, Compiled};
use hushfire_packs::PackFiles;

use super::protocol::PackPicture;
use crate::AppState;
use crate::db::{self, TenantTx};
use crate::tenant::TenantId;

/// Lets an SVG opened by itself draw, and nothing else: no scripts, and nothing from anywhere.
const ONLY_DRAWS: &str = "default-src 'none'; style-src 'unsafe-inline'; sandbox";

/// A picture in an uploaded pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Picture {
    /// Its name in `art/`.
    name: String,
    media_type: &'static str,
    bytes: Vec<u8>,
}

/// The pictures of a pack that compiled, out of its files.
pub(super) fn pictures_in(mut files: PackFiles, checked: &Checked) -> Vec<Picture> {
    let art = checked.pack.iter().flat_map(|compiled| &compiled.pack.art);
    art.filter_map(|(name, _)| {
        Some(Picture {
            name: name.to_string(),
            media_type: name.media_type().as_str(),
            bytes: files.remove(&format!("art/{name}"))?,
        })
    })
    .collect()
}

/// Each picture whole, for the operator who's checking them.
pub(crate) fn to_look_at(pictures: &[Picture]) -> Vec<PackPicture> {
    let looked = pictures.iter().map(|picture| PackPicture {
        name: picture.name.clone(),
        address: format!(
            "data:{};base64,{}",
            picture.media_type,
            BASE64_STANDARD.encode(&picture.bytes)
        ),
    });
    looked.collect()
}

/// Keeps the pictures of a pack that's just been stored.
pub(crate) async fn keep(
    tx: &mut TenantTx,
    tenant: &TenantId,
    pack: &Compiled,
    pictures: &[Picture],
) -> Result<(), sqlx::Error> {
    for picture in pictures {
        sqlx::query(
            "INSERT INTO pack_art (tenant, fingerprint, name, media_type, bytes)
             VALUES ($1, $2, $3, $4, $5) ON CONFLICT DO NOTHING",
        )
        .bind(tenant.as_str())
        .bind(pack.fingerprint.as_str())
        .bind(&picture.name)
        .bind(picture.media_type)
        .bind(&picture.bytes)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

/// `GET /api/packs/{fingerprint}/art/{name}`: a picture in an installed pack. What's at an address never changes, so
/// browsers keep it.
///
/// # Errors
///
/// Answers `404` if there's no such picture, or its pack is a space's own, and `503` if it can't be read.
pub(crate) async fn picture(
    State(state): State<AppState>,
    Path((fingerprint, name)): Path<(String, String)>,
) -> Result<Response, StatusCode> {
    let found = read(&state, &fingerprint, &name).await;
    let (media_type, bytes) = found
        .map_err(|error| {
            tracing::error!(%error, "a pack's picture can't be read");
            StatusCode::SERVICE_UNAVAILABLE
        })?
        .ok_or(StatusCode::NOT_FOUND)?;
    let headers = [
        (CONTENT_TYPE, media_type.as_str()),
        (CACHE_CONTROL, "public, max-age=31536000, immutable"),
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (CONTENT_SECURITY_POLICY, ONLY_DRAWS),
    ];
    Ok((headers, bytes).into_response())
}

async fn read(
    state: &AppState,
    fingerprint: &str,
    name: &str,
) -> Result<Option<(String, Vec<u8>)>, sqlx::Error> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await?;
    let found = sqlx::query_as(
        "SELECT media_type, bytes FROM pack_art
         WHERE tenant = $1 AND fingerprint = $2 AND name = $3",
    )
    .bind(tenant.as_str())
    .bind(fingerprint)
    .bind(name)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(found)
}
