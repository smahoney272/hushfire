//! Reporting a listing, and what hiding one does.
//!
//! A report keeps what the listing said, because its maker can change or remove it, and it's deleted soon after
//! the game anyway.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use super::{Looking, SignedIn, hosts, series, store};
use crate::moderation::form::{Refused, ReportMade, ThingReport, may_report, refuse, unavailable};
use crate::moderation::store::{NewReport, Tx, announce, file_report};
use crate::moderation::{About, Someone};
use crate::news;
use crate::room::protocol::ReportRefused;
use crate::spaces::routes::No;
use crate::spaces::store::space_of;
use crate::tenant::TenantId;
use crate::{AppState, db};

/// `POST /api/listings/{listing}/report`: keeps a report about a listing, in the queue of the place it's in.
/// Whoever made it isn't told.
///
/// Refuses one that says too much, a listing that isn't there for them or is their own, and an account that has made
/// too many reports today.
pub(super) async fn report(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
    Json(given): Json<ThingReport>,
) -> Result<(StatusCode, Json<ReportMade>), Refused> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let words = may_report(&mut tx, tenant, me, &given.words).await?;
    let gone = || refuse(ReportRefused::NotHere);
    // It has logged why by the time it's one of these.
    let failed = |No(_)| refuse(ReportRefused::Unavailable);
    let row = store::one(&mut tx, tenant, me, id)
        .await
        .map_err(unavailable)?;
    let row = row.filter(|row| row.made_by != me).ok_or_else(gone)?;
    let (place, made_by) = (row.place(), row.made_by);
    let mut looking = Looking::new(&state, &mut tx, me).await.map_err(failed)?;
    let shown = looking.shown(&mut tx, row).await.map_err(failed)?;
    let mut shown = shown.ok_or_else(gone)?;
    // Nothing that's only for whoever's reporting it.
    shown.way = shown.says.taking;
    (shown.seat, shown.turn, shown.until) = (None, None, None);
    (shown.called, shown.room, shown.address) = (None, None, None);
    let mut evidence = serde_json::json!({ "version": 1, "listing": shown });
    let space = space_of(&mut tx, tenant, place)
        .await
        .map_err(unavailable)?;
    if let Some(space) = space {
        let wrote = hosts::evidence(&mut tx, tenant, (space, made_by)).await;
        if let Some(wrote) = wrote.map_err(unavailable)? {
            evidence["host"] = wrote;
        }
    }
    let report = NewReport {
        place: Some(place),
        room: None,
        reporter: Some(Someone::Account(me)),
        about: About::Listing(id.to_string()),
        subject: Some(Someone::Account(made_by)),
        photo: None,
        category: given.category,
        words,
        // What anyone it's for is shown, with its host's page.
        evidence,
    };
    let id = file_report(&mut tx, tenant, &report)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    announce(id, report.category);
    Ok((StatusCode::CREATED, Json(ReportMade { report: id })))
}

/// The listing a case is about, if it's still up and its game hasn't started.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn to_hide(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    case: Uuid,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT id FROM listings
         WHERE tenant = $1 AND hidden_by IS NULL AND starts_at > now() AND id::text IN (
             SELECT about_id FROM reports
             WHERE tenant = $1 AND about = 'listing' AND (id = $2 OR part_of = $2))
         LIMIT 1",
    )
    .bind(tenant.as_str())
    .bind(case)
    .fetch_optional(&mut **tx)
    .await
}

/// Hides the listing an action is about from everyone, whoever made it included.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn hide(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
) -> Result<(), sqlx::Error> {
    let found: Option<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT id, made_by FROM listings
         WHERE tenant = $1 AND hidden_by IS NULL AND id::text = (
             SELECT content FROM moderation_actions
             WHERE tenant = $1 AND id = $2 AND kind = 'hide-listing')",
    )
    .bind(tenant.as_str())
    .bind(action)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((listing, made_by)) = found else {
        return Ok(());
    };
    series::hide(tx, tenant, listing, action).await?;
    // Whoever made it is told by the action.
    news::taken_down(tx, tenant, listing, made_by).await?;
    sqlx::query("UPDATE listings SET hidden_by = $2 WHERE tenant = $1 AND id = $3")
        .bind(tenant.as_str())
        .bind(action)
        .bind(listing)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Shows the listing an action hid again, if it hid one that's still here, now that it's been undone.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn show_again(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE listings SET hidden_by = NULL WHERE tenant = $1 AND hidden_by = $2")
        .bind(tenant.as_str())
        .bind(action)
        .execute(&mut **tx)
        .await?;
    series::show_again(tx, tenant, action).await
}
