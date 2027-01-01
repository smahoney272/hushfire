//! How often setups are played, and who likes them ([ADR 0143](../../../../docs/adr/0143-likes-and-plays.md)).
//!
//! Visibility: anyone shown a setup is told how often it's been played and how many like it, and whether they've done either
//! themself. Nobody is told who else has.

use std::collections::{BTreeMap, BTreeSet};

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use hushfire_board::SetupChanges;
use hushfire_engine::id::Name;
use serde::Serialize;
use uuid::Uuid;

use super::protocol::{Liking, PublishRefused};
use super::published::Cant;
use crate::AppState;
use crate::account::secret::hex;
use crate::moderation::store::Tx;
use crate::spaces::routes::{SignedIn, begin};
use crate::tenant::TenantId;

/// What a setup is known by, whatever it's called.
pub(crate) fn key(
    game: &str,
    modifiers: &BTreeSet<Name>,
    changes: &SetupChanges,
) -> Option<String> {
    let what = serde_json::to_vec(&(game, modifiers, changes)).ok()?;
    Some(hex(&<sha2::Sha256 as sha2::Digest>::digest(what)))
}

/// Notes that a game played like this is over, and which accounts played or ran it. One that isn't in the directory isn't
/// noted.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn note(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    (game, modifiers, changes): (&str, &BTreeSet<Name>, &SetupChanges),
    accounts: &[Uuid],
) -> Result<(), sqlx::Error> {
    let Some(key) = key(game, modifiers, changes) else {
        return Ok(());
    };
    let as_it_comes = modifiers.is_empty() && changes.is_empty();
    let noted = sqlx::query(
        "INSERT INTO setup_plays (tenant, played, game)
         SELECT $1, $2, $3 WHERE $4 OR EXISTS (
             SELECT 1 FROM published_setups WHERE tenant = $1 AND played = $2 AND hidden_by IS NULL)
         ON CONFLICT (tenant, played) DO UPDATE SET times = setup_plays.times + 1 WHERE setup_plays.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(&key)
    .bind(game)
    .bind(as_it_comes)
    .execute(&mut **tx)
    .await?;
    if noted.rows_affected() == 0 {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO setup_players (tenant, played, account)
         SELECT $1, $2, id FROM accounts WHERE tenant = $1 AND id = ANY($3)
         ORDER BY id ON CONFLICT DO NOTHING",
    )
    .bind(tenant.as_str())
    .bind(&key)
    .bind(accounts)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Forgets how often one was played, and who liked it.
pub(super) async fn forget(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    key: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM setup_plays WHERE tenant = $1 AND played = $2")
        .bind(tenant.as_str())
        .bind(key)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// What's said of one to someone.
#[derive(Debug, Clone, Copy, Default, sqlx::FromRow)]
pub(super) struct Liked {
    /// How many games.
    pub(super) times: i32,
    /// How many accounts like it.
    pub(super) likes: i64,
    /// Whether they like it, if they've played or run it.
    pub(super) mine: Option<bool>,
}

#[derive(sqlx::FromRow)]
struct LikedRow {
    played: String,
    #[sqlx(flatten)]
    liked: Liked,
}

/// What's said to an account of every setup that's been played.
pub(super) async fn of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    me: Uuid,
    keys: &[String],
) -> Result<BTreeMap<String, Liked>, sqlx::Error> {
    let rows: Vec<LikedRow> = sqlx::query_as(
        "SELECT s.played, s.times, m.liked AS mine,
                (SELECT count(*) FROM setup_players AS p
                 WHERE p.tenant = $1 AND p.played = s.played AND p.liked) AS likes
         FROM setup_plays AS s
         LEFT JOIN setup_players AS m ON m.tenant = $1 AND m.played = s.played AND m.account = $2
         WHERE s.tenant = $1 AND s.played = ANY($3)",
    )
    .bind(tenant.as_str())
    .bind(me)
    .bind(keys)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| (row.played, row.liked))
        .collect())
}

/// `POST /api/setups/like`: likes a setup they've played or run, or doesn't any more.
pub(super) async fn like(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Json(given): Json<Liking>,
) -> Result<StatusCode, Cant> {
    let mut tx = begin(&state).await?;
    let done = sqlx::query(
        "UPDATE setup_players SET liked = $4 WHERE tenant = $1 AND played = $2 AND account = $3",
    )
    .bind(state.tenant.id.as_str())
    .bind(&given.key)
    .bind(me)
    .bind(given.likes)
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() == 0 {
        return Err(Cant(PublishRefused::NotFound));
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// A setup an account has played or run, for its download.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct PlayedSetupData {
    /// The game.
    pub game: String,
    /// What it's called, unless it's as the game comes.
    pub name: Option<String>,
    /// Whether they like it.
    pub liked: bool,
}

/// The setups in the directory that an account has played or run.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn played_by(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<PlayedSetupData>, sqlx::Error> {
    sqlx::query_as(
        "SELECT s.game, p.name, m.liked FROM setup_players AS m
         JOIN setup_plays AS s ON s.tenant = $1 AND s.played = m.played
         LEFT JOIN published_setups AS p ON p.tenant = $1 AND p.played = m.played AND p.hidden_by IS NULL
         WHERE m.tenant = $1 AND m.account = $2 ORDER BY s.game, p.name NULLS FIRST",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}
