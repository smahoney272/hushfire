//! Reports from people who aren't in a room, with or without an account: a web form
//! ([safety.md section 4](../../../../docs/design/safety.md#4-reports)).

use std::time::Duration;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::store::{self, NewReport};
use super::{About, Category, Someone};
use crate::client::ClientAddress;
use crate::limits;
use crate::packs::taking;
use crate::room::protocol::{ReportRefused, Words};
use crate::room::store::MOST_REPORTS_A_DAY;
use crate::tenant::TenantId;
use crate::{AppState, db};

/// How many reports one connection can send in [`WINDOW`].
pub const LIMIT: u64 = 10;
/// The window [`LIMIT`] counts in.
pub const WINDOW: Duration = Duration::from_hours(1);
/// The longest place or way to reply, in characters.
const MOST_IN_A_LINE: usize = 300;

/// What someone sends with the web form.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[expect(
    missing_debug_implementations,
    reason = "what someone reported must not reach the server's logs"
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct WebReport {
    /// What's wrong.
    pub category: Category,
    /// What happened, in their words.
    pub words: Words,
    /// Where: a link or a name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub place: Option<String>,
    /// The game pack it's about, by its fingerprint, if it's about one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub pack: Option<String>,
    /// How to reply to them, if they want a reply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub contact: Option<String>,
}

/// What someone signed in says of a thing they saw outside a room: a photo, a listing or what someone wrote when they asked for a
/// seat.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[expect(
    missing_debug_implementations,
    reason = "what someone reported must not reach the server's logs"
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct ThingReport {
    /// What's wrong.
    pub category: Category,
    /// Anything they want to add.
    pub words: Words,
}

/// The words of a [`ThingReport`], if an account can send another today and they aren't too long.
pub(crate) async fn may_report(
    tx: &mut store::Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    words: &Words,
) -> Result<String, Refused> {
    let words = words.0.trim();
    if words.chars().count() > Words::MOST_IN_A_ROOM {
        return Err(refuse(ReportRefused::TooLong));
    }
    let made = store::made_today(tx, tenant, account).await;
    if made.map_err(unavailable)? >= MOST_REPORTS_A_DAY {
        return Err(refuse(ReportRefused::TooMany));
    }
    Ok(words.to_owned())
}

/// The answer to a report that was kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ReportMade {
    /// Its id. Whoever has it can see what was decided.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub report: Uuid,
}

/// Why a report from the web form wasn't kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ReportRefusal {
    /// Why.
    pub reason: ReportRefused,
}

/// A refusal, and its status.
pub(crate) type Refused = (StatusCode, Json<ReportRefusal>);

pub(crate) fn refuse(reason: ReportRefused) -> Refused {
    let status = match reason {
        ReportRefused::NoWords
        | ReportRefused::TooLong
        | ReportRefused::NotHere
        | ReportRefused::NotRefused => StatusCode::BAD_REQUEST,
        ReportRefused::TooMany => StatusCode::TOO_MANY_REQUESTS,
        ReportRefused::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
    };
    (status, Json(ReportRefusal { reason }))
}

pub(crate) fn unavailable(error: impl std::error::Error) -> Refused {
    tracing::error!(%error, "a report couldn't be kept");
    refuse(ReportRefused::Unavailable)
}

/// `POST /api/reports`: keeps a report in the operator's queue.
///
/// # Errors
///
/// Returns a [`ReportRefusal`] if it says nothing or too much, the pack it's about isn't here, the connection has sent too many,
/// or it can't be kept now.
pub async fn send(
    State(state): State<AppState>,
    client: ClientAddress,
    Json(given): Json<WebReport>,
) -> Result<(StatusCode, Json<ReportMade>), Refused> {
    let words = given.words.0.trim();
    if words.is_empty() {
        return Err(refuse(ReportRefused::NoWords));
    }
    let lines = [&given.place, &given.contact];
    let long = |line: &str| line.chars().count() > MOST_IN_A_LINE;
    if words.chars().count() > Words::MOST || lines.into_iter().flatten().any(|l| long(l)) {
        return Err(refuse(ReportRefused::TooLong));
    }
    if let Some(key) = limits::key(&state, client, "reports") {
        let sent = state.valkey.count(&key, WINDOW).await;
        if sent.map_err(unavailable)? > LIMIT {
            return Err(refuse(ReportRefused::TooMany));
        }
    }
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let mut about = About::Described;
    let mut subject = None;
    let mut evidence = serde_json::json!({
        "version": 1,
        "place": given.place,
        "contact": given.contact,
    });
    if let Some(pack) = given.pack {
        let found = taking::reported(&mut tx, tenant, &pack).await;
        let found = found.map_err(unavailable)?;
        let found = found.ok_or_else(|| refuse(ReportRefused::NotHere))?;
        evidence["pack"] = found.evidence;
        subject = found.added_by.map(Someone::Account);
        about = About::Pack(pack);
    }
    let report = NewReport {
        place: None,
        room: None,
        reporter: None,
        about,
        subject,
        photo: None,
        category: given.category,
        words: words.to_owned(),
        evidence,
    };
    let id = store::file_report(&mut tx, tenant, &report)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    store::announce(id, report.category);
    Ok((StatusCode::CREATED, Json(ReportMade { report: id })))
}
