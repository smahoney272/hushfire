//! Handing a case over to the police or a reporting centre
//! ([ADR 0052](../../../../docs/adr/0052-handing-a-case-over.md)): an operator downloads its
//! evidence, and records whom it was reported to. Moderators can do neither, and aren't shown that
//! someone outside was told.

use std::time::{SystemTime, UNIX_EPOCH};

use axum::Json;
use axum::extract::{Path, State};
use axum::http::header::CACHE_CONTROL;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde_json::Value;
use sqlx::types::Json as Jsonb;
use uuid::Uuid;

use super::desk::{ModerationError, found, no, said, unavailable, view};
use super::protocol::{Because, CaseView, ModerationRefused, Referral, Referring};
use super::store::{Tx, decode};
use super::who::Moderator;
use super::{Audited, Authority, Role, audit, cases};
use crate::tenant::TenantId;
use crate::{AppState, db};

/// The version of the file. It goes up when a field changes its meaning or goes away.
pub const EVIDENCE_FORMAT: u32 = 1;

/// The most characters a reference can have.
const MOST_IN_A_REFERENCE: usize = 200;

/// How far a device's clock can be ahead of the server's, in seconds.
const CLOCKS_DIFFER: i64 = 10 * 60;

/// Why a case is held when it's reported to someone.
const REFERRED: &str = "It was reported to someone outside the instance.";

/// A time as the file writes it: ISO 8601, in UTC.
macro_rules! time {
    ($column:literal) => {
        concat!(
            "to_char(",
            $column,
            " AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')"
        )
    };
}

/// A case's evidence as an operator downloads it, for someone outside the instance to read. These
/// types are the file, field for field. It doesn't name the accounts of those who reported it, or of
/// moderators.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize)]
pub struct Evidence {
    /// [`EVIDENCE_FORMAT`].
    pub format: u32,
    /// When it was put together.
    pub made: String,
    /// The instance's address.
    pub instance: String,
    /// The case's id.
    pub case: Uuid,
    /// The room it happened in, if it was in one.
    pub room: Option<String>,
    /// Which of the room's games, counting from 1.
    pub game: Option<i32>,
    /// The account it's about.
    pub account: AccountEvidence,
    /// Its reports, the first first.
    pub reports: Vec<ReportEvidence>,
    /// What was done in the case, private notes included, the first first.
    pub actions: Vec<ActionEvidence>,
}

/// What's known about the account a case is about. Both are nothing if they had no account.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize)]
pub struct AccountEvidence {
    /// As it was when the case was last held.
    pub when_held: Option<Value>,
    /// As it is now, unless it's been deleted.
    pub now: Option<Value>,
}

/// One of a case's reports.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct ReportEvidence {
    /// When it was made.
    pub made: String,
    /// What was wrong.
    pub category: String,
    /// What the reporter wrote.
    pub words: String,
    /// What the reporter could see (ADR 0045). Its times are in seconds since 1970.
    pub evidence: Jsonb<Value>,
    /// Their photo then, if the reporter could see one: a JPEG, in base64.
    pub photo: Option<String>,
}

/// Something done in a case.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct ActionEvidence {
    /// What.
    pub kind: String,
    /// Why, in the moderator's words.
    pub reason: String,
    /// When.
    pub given: String,
    /// When it ends by itself, if it does.
    pub ends: Option<String>,
    /// When it was ended early, if it was.
    pub lifted: Option<String>,
}

/// Puts a case's evidence together.
async fn gather(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    case: Uuid,
    instance: String,
) -> Result<Evidence, sqlx::Error> {
    let (made, room, game, when_held, now): (
        String,
        Option<String>,
        Option<i32>,
        Option<Value>,
        Option<Value>,
    ) = sqlx::query_as(concat!(
        "SELECT ",
        time!("now()"),
        ", r.room, r.game, h.details, account_details($1, r.subject)
         FROM reports AS r
         LEFT JOIN held_accounts AS h ON h.tenant = $1 AND h.report = r.id
         WHERE r.tenant = $1 AND r.id = $2"
    ))
    .bind(tenant.as_str())
    .bind(case)
    .fetch_one(&mut **tx)
    .await?;
    let reports = sqlx::query_as(concat!(
        "SELECT ",
        time!("created_at"),
        " AS made, category, words, evidence,
             (SELECT translate(encode(p.jpeg, 'base64'), E'\\n', '') FROM report_photos AS p
              WHERE p.tenant = $1 AND p.report = reports.id) AS photo
         FROM reports
         WHERE tenant = $1 AND (id = $2 OR part_of = $2) ORDER BY created_at, id"
    ))
    .bind(tenant.as_str())
    .bind(case)
    .fetch_all(&mut **tx)
    .await?;
    let actions = sqlx::query_as(concat!(
        "SELECT kind, reason, ",
        time!("given_at"),
        " AS given, ",
        time!("ends_at"),
        " AS ends, ",
        time!("lifted_at"),
        " AS lifted FROM moderation_actions
         WHERE tenant = $1 AND report = $2 ORDER BY given_at, id"
    ))
    .bind(tenant.as_str())
    .bind(case)
    .fetch_all(&mut **tx)
    .await?;
    Ok(Evidence {
        format: EVIDENCE_FORMAT,
        made,
        instance,
        case,
        room,
        game,
        account: AccountEvidence { when_held, now },
        reports,
        actions,
    })
}

/// Whom a case was reported to, the latest first.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub(super) async fn referrals(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    case: Uuid,
) -> Result<Vec<Referral>, sqlx::Error> {
    let rows: Vec<(String, Option<String>, i64)> = sqlx::query_as(
        "SELECT authority, reference, extract(epoch FROM referred_at)::bigint FROM referrals
         WHERE tenant = $1 AND report = $2 ORDER BY referred_at DESC, id",
    )
    .bind(tenant.as_str())
    .bind(case)
    .fetch_all(&mut **tx)
    .await?;
    rows.into_iter()
        .map(|(to, reference, at)| {
            Ok(Referral {
                to: Authority::parse(&to).map_err(decode)?,
                reference,
                at,
            })
        })
        .collect()
}

/// Records whom a case was reported to, and writes that in the audit log.
async fn record(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    case: Uuid,
    me: Moderator,
    referral: &Referral,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO referrals (tenant, id, report, authority, reference, referred_at, recorded_by)
         VALUES ($1, $2, $3, $4, $5, to_timestamp($6), $7)",
    )
    .bind(tenant.as_str())
    .bind(Uuid::new_v4())
    .bind(case)
    .bind(referral.to.as_str())
    .bind(&referral.reference)
    .bind(referral.at)
    .bind(me.account)
    .execute(&mut **tx)
    .await?;
    let after = serde_json::json!({
        "to": referral.to,
        "reference": referral.reference,
        "at": referral.at,
    });
    let entry = cases::about(case, me, Audited::CaseReferred, Some(after), None);
    audit::log(tx, tenant, &entry).await
}

fn operator(me: Moderator) -> Result<(), ModerationError> {
    match me.role {
        Role::Operator => Ok(()),
        _ => Err(no(ModerationRefused::NotAllowed)),
    }
}

/// `POST /api/moderation/cases/{case}/evidence`: everything in a case, to hand over. The reason is
/// logged.
///
/// # Errors
///
/// Refuses anyone but an operator, and a case they may not handle.
pub async fn evidence(
    State(state): State<AppState>,
    me: Moderator,
    Path(id): Path<Uuid>,
    Json(given): Json<Because>,
) -> Result<Response, ModerationError> {
    operator(me)?;
    let reason = said(&given.reason, Because::MOST)?;
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    found(&mut tx, tenant, me.into(), id).await?;
    let instance = state.accounts.origin.clone().unwrap_or_default();
    let file = gather(&mut tx, tenant, id, instance)
        .await
        .map_err(unavailable)?;
    let entry = cases::about(id, me, Audited::EvidenceExported, None, Some(reason));
    audit::log(&mut tx, tenant, &entry)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    Ok(([(CACHE_CONTROL, "no-store")], Json(file)).into_response())
}

/// `POST /api/moderation/cases/{case}/referrals`: records whom a case was reported to, and holds it
/// if it isn't already.
///
/// # Errors
///
/// Refuses anyone but an operator, a case they may not handle, and a time that hasn't come.
pub async fn refer(
    State(state): State<AppState>,
    me: Moderator,
    Path(id): Path<Uuid>,
    Json(given): Json<Referring>,
) -> Result<Json<CaseView>, ModerationError> {
    operator(me)?;
    let reference = given.reference.as_deref().map(str::trim);
    let reference = reference.filter(|r| !r.is_empty());
    if reference.is_some_and(|r| r.chars().count() > MOST_IN_A_REFERENCE) {
        return Err(no(ModerationRefused::TooLong));
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    let at = given.at.unwrap_or(now);
    if at > now.saturating_add(CLOCKS_DIFFER) {
        return Err(no(ModerationRefused::NotYet));
    }
    let referral = Referral {
        to: given.to,
        reference: reference.map(str::to_owned),
        at: at.max(0),
    };
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let (_, case) = found(&mut tx, tenant, me.into(), id).await?;
    if !case.hold {
        cases::hold(&mut tx, tenant, id, me, true, REFERRED)
            .await
            .map_err(unavailable)?;
    }
    record(&mut tx, tenant, id, me, &referral)
        .await
        .map_err(unavailable)?;
    let view = view(&mut tx, tenant, me.into(), id).await?;
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(view))
}
