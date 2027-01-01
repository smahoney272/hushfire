//! What moderators can start a statement of reasons from
//! ([ADR 0176](../../../../docs/adr/0176-statement-words-and-transparency-counts.md)).
//!
//! The app has words of its own for each rule, translated like the rest of it. An operator can put others in their
//! place, for a rule or for one kind of action under it.

use axum::Json;
use axum::extract::{Query, State};
use serde::{Deserialize, Serialize};

use super::desk::{Answer, unavailable};
use super::store::decode;
use super::who::Handler;
use super::{Category, MeasureKind};
use crate::AppState;
use crate::db::{self, TenantTx};
use crate::tenant::TenantId;

/// The most characters they can have, as a moderator's reason can.
pub const MOST: usize = 1000;

/// `GET /api/moderation/words`: words an operator chose, for one language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct StatementWords {
    /// What's done, or nothing for anything done under the rule.
    pub kind: Option<MeasureKind>,
    /// The rule it's done under.
    pub rule: Category,
    /// The words.
    pub words: String,
}

/// Which language's words to send.
#[derive(Debug, Deserialize)]
pub struct InLanguage {
    language: String,
}

/// Anyone signed in may read them: they're what people are told, and hold nothing about anyone.
///
/// # Errors
///
/// Refuses anyone who isn't signed in.
pub async fn read(
    State(state): State<AppState>,
    _: Handler,
    Query(InLanguage { language }): Query<InLanguage>,
) -> Answer<Vec<StatementWords>> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let all = all(&mut tx, tenant, &language).await;
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(all.map_err(unavailable)?))
}

async fn all(
    tx: &mut TenantTx,
    tenant: &TenantId,
    language: &str,
) -> Result<Vec<StatementWords>, sqlx::Error> {
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT kind, rule, words FROM statement_words
         WHERE tenant = $1 AND language = $2 ORDER BY kind, rule",
    )
    .bind(tenant.as_str())
    .bind(language)
    .fetch_all(&mut **tx)
    .await?;
    rows.into_iter()
        .map(|(kind, rule, words)| {
            let kind = (!kind.is_empty()).then(|| MeasureKind::parse(&kind));
            Ok(StatementWords {
                kind: kind.transpose().map_err(decode)?,
                rule: Category::parse(&rule).map_err(decode)?,
                words,
            })
        })
        .collect()
}

/// Keeps words, or with none goes back to the app's own. Says whether that changed anything.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn change(
    tx: &mut TenantTx,
    tenant: &TenantId,
    language: &str,
    (kind, rule): (Option<MeasureKind>, Category),
    words: Option<&str>,
) -> Result<bool, sqlx::Error> {
    let query = if words.is_some() {
        "INSERT INTO statement_words AS w (tenant, language, kind, rule, words) VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (tenant, language, kind, rule) DO UPDATE
         SET words = excluded.words, changed_at = now() WHERE w.tenant = $1 AND w.words <> excluded.words"
    } else {
        "DELETE FROM statement_words
         WHERE tenant = $1 AND language = $2 AND kind = $3 AND rule = $4 AND $5::text IS NULL"
    };
    let changed = sqlx::query(query)
        .bind(tenant.as_str())
        .bind(language)
        .bind(kind.map_or("", MeasureKind::as_str))
        .bind(rule.as_str())
        .bind(words)
        .execute(&mut **tx)
        .await?;
    Ok(changed.rows_affected() > 0)
}
