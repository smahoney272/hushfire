//! The words moderators can start a statement of reasons from, and the counts for a transparency report
//! ([ADR 0176](../../../../docs/adr/0176-statement-words-and-transparency-counts.md)).

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde_json::json;

use super::protocol::{ChangingWords, ConsoleRefused};
use super::{Operator, Refused, no, unavailable};
use crate::moderation::audit::{NewEntry, log};
use crate::moderation::counts::{self, MonthCount};
use crate::moderation::{Actor, Audited, MeasureKind, Role, Scope, Someone, words};
use crate::{AppState, db};

/// `POST /api/console/words`: changes the words for a rule, or goes back to the app's own.
///
/// # Errors
///
/// Refuses anyone but an operator, words that are too long, and an action nobody is sent a statement for.
pub(super) async fn change(
    State(state): State<AppState>,
    Operator(by): Operator,
    Json(asked): Json<ChangingWords>,
) -> Result<StatusCode, Refused> {
    let ChangingWords {
        language,
        kind,
        rule,
        words,
    } = asked;
    let new = words.as_deref().map(str::trim).filter(|w| !w.is_empty());
    if new.is_some_and(|new| new.chars().count() > words::MOST) {
        return Err(no(ConsoleRefused::TooLong));
    }
    let named = |c: char| c.is_ascii_alphanumeric() || c == '-';
    let known = (2..=35).contains(&language.len()) && language.chars().all(named);
    if !known || kind == Some(MeasureKind::Note) {
        return Err(no(ConsoleRefused::OutOfDate));
    }
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let changed = words::change(&mut tx, tenant, &language, (kind, rule), new).await;
    if changed.map_err(unavailable)? {
        let entry = NewEntry {
            scope: Scope::Instance,
            by: Actor::Person(Someone::Account(by), Role::Operator),
            action: Audited::StatementChanged,
            target: None,
            thing: None,
            before: None,
            after: Some(json!({ "kind": kind, "rule": rule, "language": language, "words": new })),
            reason: None,
            report: None,
        };
        log(&mut tx, tenant, &entry).await.map_err(unavailable)?;
    }
    tx.commit().await.map_err(unavailable)?;
    Ok(StatusCode::NO_CONTENT)
}

/// `GET /api/console/transparency`: what was reported and decided in each month that has ended, the latest first.
///
/// # Errors
///
/// Refuses anyone but an operator.
pub(super) async fn transparency(
    State(state): State<AppState>,
    _: Operator,
) -> Result<Json<Vec<MonthCount>>, Refused> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let all = counts::all(&mut tx, tenant).await;
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(all.map_err(unavailable)?))
}
