//! Asking a moderator to allow a name or pronouns the check refused
//! ([ADR 0048](../../../../docs/adr/0048-name-and-text-checks.md)). Nobody needs an account for it.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};

use super::{Part, Verdict, store};
use crate::client::ClientAddress;
use crate::limits;
use crate::moderation::Category;
use crate::moderation::form::{LIMIT, Refused, ReportMade, WINDOW, refuse, unavailable};
use crate::moderation::store::announce;
use crate::room::identity;
use crate::room::protocol::{ReportRefused, Words};
use crate::safety::NameRules;
use crate::{AppState, db};

/// `POST /api/names/reviews`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct AskingReview {
    /// Which was refused.
    pub part: Part,
    /// It.
    pub text: String,
    /// Why it's fine, if they want to say. At most [`Words::MOST_IN_A_ROOM`] characters.
    pub words: Words,
}

/// `POST /api/names/reviews`: asks a moderator to allow a name or pronouns. Whoever has the
/// answer's id can see what was decided, as with any report.
///
/// # Errors
///
/// Returns a [`ReportRefusal`](crate::moderation::form::ReportRefusal) if it isn't refused in any
/// room or space here, it says too much, the connection has asked for too many, or it can't be kept now.
pub async fn send(
    State(state): State<AppState>,
    client: ClientAddress,
    Json(given): Json<AskingReview>,
) -> Result<(StatusCode, Json<ReportMade>), Refused> {
    let words = given.words.0.trim();
    if words.chars().count() > Words::MOST_IN_A_ROOM {
        return Err(refuse(ReportRefused::TooLong));
    }
    let text = identity::tidy(&given.text);
    let verdict = match given.part {
        Part::Name => state.names.name(&text, NameRules::Strict, false),
        Part::Pronouns => state.names.text(&text, NameRules::Strict),
    };
    if !identity::fits(&text) || verdict == Verdict::Allow {
        return Err(refuse(ReportRefused::NotRefused));
    }
    if let Some(key) = limits::key(&state, client, "name-reviews") {
        let sent = state.valkey.count(&key, WINDOW).await;
        if sent.map_err(unavailable)? > LIMIT {
            return Err(refuse(ReportRefused::TooMany));
        }
    }
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    if store::is_allowed(&mut tx, tenant, &text)
        .await
        .map_err(unavailable)?
    {
        return Err(refuse(ReportRefused::NotRefused));
    }
    let report = store::ask(&mut tx, tenant, given.part, &text, words)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    announce(report, Category::Other);
    Ok((StatusCode::CREATED, Json(ReportMade { report })))
}
