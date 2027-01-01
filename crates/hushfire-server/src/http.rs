//! Plain HTTP endpoints: health checks, the instance's public configuration and its safety settings.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Serialize;

use crate::config::PublicConfig;
use crate::safety::{SafetyPage, safeguarding};
use crate::{AppState, db};

/// The body of a health check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Health {
    /// Overall result.
    pub status: HealthStatus,
}

/// Whether the server can do its job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    /// Everything it depends on answers.
    Ok,
    /// Something it depends on doesn't answer.
    Unavailable,
}

/// `GET /health/live`: the process is running. Never touches the database or Valkey, so an
/// orchestrator doesn't restart the server because either is briefly down.
pub async fn live() -> Json<Health> {
    Json(Health {
        status: HealthStatus::Ok,
    })
}

/// `GET /health/ready`: the server can serve requests, which means the database and Valkey both
/// answer.
pub async fn ready(State(state): State<AppState>) -> (StatusCode, Json<Health>) {
    let (db, valkey) = tokio::join!(crate::db::ping(&state.db), state.valkey.ping());
    if let Err(error) = &db {
        tracing::warn!(%error, "readiness check failed: database");
    }
    if let Err(error) = &valkey {
        tracing::warn!(%error, "readiness check failed: valkey");
    }
    match (db, valkey) {
        (Ok(()), Ok(())) => (
            StatusCode::OK,
            Json(Health {
                status: HealthStatus::Ok,
            }),
        ),
        _ => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(Health {
                status: HealthStatus::Unavailable,
            }),
        ),
    }
}

/// `GET /api/instance`: what the app needs to brand itself: the tenant's settings. Only the public
/// part of the configuration is ever sent. The safety rules and the games are the ones this server
/// last read, so this answers while the database is down. Nothing is decided by them here.
pub async fn instance(State(state): State<AppState>) -> Json<PublicConfig> {
    let mut public = state.tenant.settings.as_ref().clone();
    let rules = state.rules.last_read();
    let settings = rules.settings();
    public.safety.minimum_age = settings.minimum_age;
    public.safety.audiences = settings.audiences.into();
    public.safety.photos = rules.has_photos();
    public.rooms.audience = rules.usual_room();
    public.content.enabled_games = state.games.last_read();
    public.content.packs = state.games.packs();
    Json(public)
}

/// `GET /api/safety`: the settings in force, for the public Safety settings page. Unlike
/// [`instance`], it reads them each time, because a page people judge an instance by can't show
/// settings that have since been loosened.
///
/// # Errors
///
/// Answers `503` if they can't be read.
pub async fn safety(State(state): State<AppState>) -> Result<Json<SafetyPage>, StatusCode> {
    let unavailable = |error: &dyn std::error::Error| {
        tracing::error!(%error, "the safety settings can't be shown");
        StatusCode::SERVICE_UNAVAILABLE
    };
    let stored = state.rules.all_stored().await;
    let (stored, by_country) = stored.map_err(|e| unavailable(&e))?;
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant)
        .await
        .map_err(|e| unavailable(&e))?;
    let list = safeguarding::checklist(&mut tx, tenant).await;
    tx.commit().await.map_err(|e| unavailable(&e))?;
    let list = list.map_err(|e| unavailable(&e))?;
    let countries = by_country.beyond(stored.settings);
    let page = SafetyPage::of(stored.settings, list, countries).map_err(|e| unavailable(&e))?;
    Ok(Json(page))
}
