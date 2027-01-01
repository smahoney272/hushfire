//! Photos people uploaded, in moderation: reporting one, showing a moderator what was reported, and taking it
//! down ([ADR 0060](../../../../docs/adr/0060-uploaded-photos.md)).
//!
//! A report keeps its own copy, so changing or deleting a photo loses no evidence. Only whoever may handle the
//! case can see it, and it goes when the report does.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use uuid::Uuid;

use super::desk::{ModerationError, found, no, unavailable};
use super::form::{Refused, ReportMade, ThingReport, may_report, refuse, unavailable as cant_keep};
use super::protocol::ModerationRefused;
use super::store::{self, NewReport, Tx};
use super::who::Handler;
use super::{About, Audited, Someone, audit, cases};
use crate::account::photo::answer;
use crate::account::session::CurrentSession;
use crate::room::protocol::ReportRefused;
use crate::tenant::TenantId;
use crate::{AppState, db};

/// `POST /api/photos/{photo}/report`: keeps a report about a photo, in the instance team's queue wherever it
/// was seen, because a photo is the same everywhere.
///
/// # Errors
///
/// Refuses one that says too much, a photo that isn't there or is their own, and an account that has made too
/// many reports today.
pub async fn report(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(photo): Path<Uuid>,
    Json(given): Json<ThingReport>,
) -> Result<(StatusCode, Json<ReportMade>), Refused> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(cant_keep)?;
    let words = may_report(&mut tx, tenant, current.account, &given.words).await?;
    let whose: Option<Uuid> =
        sqlx::query_scalar("SELECT account FROM photos WHERE tenant = $1 AND id = $2")
            .bind(tenant.as_str())
            .bind(photo)
            .fetch_optional(&mut *tx)
            .await
            .map_err(cant_keep)?;
    let Some(whose) = whose.filter(|whose| *whose != current.account) else {
        return Err(refuse(ReportRefused::NotHere));
    };
    let report = NewReport {
        place: None,
        room: None,
        reporter: Some(Someone::Account(current.account)),
        about: About::Person,
        subject: Some(Someone::Account(whose)),
        photo: Some(photo),
        category: given.category,
        words,
        // The photo is all the evidence there is.
        evidence: serde_json::json!({ "version": 1 }),
    };
    let id = store::file_report(&mut tx, tenant, &report)
        .await
        .map_err(cant_keep)?;
    tx.commit().await.map_err(cant_keep)?;
    store::announce(id, report.category);
    Ok((StatusCode::CREATED, Json(ReportMade { report: id })))
}

/// `GET /api/moderation/cases/{case}/photos/{report}`: the photo reported in one of a case's reports, even if
/// it's gone since. That it was looked at is logged.
///
/// # Errors
///
/// Refuses a case that isn't there or that they may not handle, and a report without a photo.
pub async fn show(
    State(state): State<AppState>,
    who: Handler,
    Path((case, report)): Path<(Uuid, Uuid)>,
) -> Result<Response, ModerationError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let (me, _) = found(&mut tx, tenant, who, case).await?;
    let jpeg: Option<Vec<u8>> = sqlx::query_scalar(
        "SELECT p.jpeg FROM report_photos AS p
         JOIN reports AS r ON r.tenant = $1 AND r.id = p.report AND $2 IN (r.id, r.part_of)
         WHERE p.tenant = $1 AND p.report = $3",
    )
    .bind(tenant.as_str())
    .bind(case)
    .bind(report)
    .fetch_optional(&mut *tx)
    .await
    .map_err(unavailable)?;
    let jpeg = jpeg.ok_or(no(ModerationRefused::NotFound))?;
    let entry = cases::about(case, me, Audited::EvidenceRead, None, None);
    audit::log(&mut tx, tenant, &entry)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    Ok(answer(jpeg, "no-store"))
}

/// Copies the photo a report is about into it.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(super) async fn keep(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    report: Uuid,
    photo: Option<Uuid>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO report_photos (tenant, report, jpeg, digest)
         SELECT $1, $2, jpeg, digest FROM photos WHERE tenant = $1 AND id = $3",
    )
    .bind(tenant.as_str())
    .bind(report)
    .bind(photo)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Whether a case has a photo that hasn't been taken down. A moderator takes down only what was reported, which
/// is what they can see.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(super) async fn to_take(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    case: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM report_photos AS p
             JOIN reports AS r ON r.tenant = $1 AND r.id = p.report AND $2 IN (r.id, r.part_of)
             WHERE p.tenant = $1 AND NOT EXISTS (
                 SELECT 1 FROM taken_photos AS t WHERE t.tenant = $1 AND t.digest = p.digest))",
    )
    .bind(tenant.as_str())
    .bind(case)
    .fetch_one(&mut **tx)
    .await
}

/// Takes down the photos in an action's case, wherever they're shown, and stops anyone uploading them again.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(super) async fn take_down(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO taken_photos (tenant, digest, action)
         SELECT DISTINCT $1, p.digest, a.id FROM moderation_actions AS a
         JOIN reports AS r ON r.tenant = $1 AND a.report IN (r.id, r.part_of)
         JOIN report_photos AS p ON p.tenant = $1 AND p.report = r.id
         WHERE a.tenant = $1 AND a.id = $2",
    )
    .bind(tenant.as_str())
    .bind(action)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "DELETE FROM photos AS p USING taken_photos AS t
         WHERE p.tenant = $1 AND t.tenant = $1 AND t.action = $2 AND p.digest = t.digest",
    )
    .bind(tenant.as_str())
    .bind(action)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Lets the photos an action took down be uploaded again, now that it's been undone. It doesn't put them back:
/// their owner chooses whether to.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(super) async fn allow_again(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM taken_photos WHERE tenant = $1 AND action = $2")
        .bind(tenant.as_str())
        .bind(action)
        .execute(&mut **tx)
        .await?;
    Ok(())
}
