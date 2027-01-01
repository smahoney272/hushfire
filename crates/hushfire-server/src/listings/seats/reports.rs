//! Reporting what someone wrote when they took or asked for a seat.
//!
//! A report keeps what they wrote, because that goes when they leave, are refused or the listing does. Only whoever runs the
//! game was shown it, so nobody else can report it.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use super::{settle, shown};
use crate::listings::protocol::SeatState;
use crate::moderation::form::{Refused, ReportMade, ThingReport, may_report, refuse, unavailable};
use crate::moderation::store::{NewReport, announce, file_report};
use crate::moderation::{About, Someone};
use crate::room::protocol::ReportRefused;
use crate::spaces::routes::{No, SignedIn};
use crate::{AppState, db};

/// `POST /api/listings/{listing}/seats/{seat}/report`: keeps a report about someone, with what they wrote to whoever runs
/// the game, in the queue of the place it's in. They aren't told, and their seat stays as it was.
///
/// Refuses one that says too much, someone who was only invited and so wrote nothing, a game `me` doesn't run, and an account
/// that has made too many reports today.
pub(super) async fn report(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((id, seat)): Path<(Uuid, Uuid)>,
    Json(given): Json<ThingReport>,
) -> Result<(StatusCode, Json<ReportMade>), Refused> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let words = may_report(&mut tx, tenant, me, &given.words).await?;
    let gone = || refuse(ReportRefused::NotHere);
    // It has logged why by the time it's one of these.
    let failed = |No(_)| refuse(ReportRefused::Unavailable);
    let found = shown(&state, &mut tx, me, id).await.map_err(failed)?;
    let (view, place, made_by) = found.ok_or_else(gone)?;
    if made_by != me {
        return Err(gone());
    }
    let rows = settle(&state, &mut tx, id).await.map_err(failed)?;
    let row = rows
        .into_iter()
        .find(|row| row.id == seat && row.state != SeatState::Invited)
        .ok_or_else(gone)?;
    let report = NewReport {
        place: Some(place),
        room: None,
        reporter: Some(Someone::Account(me)),
        about: About::Person,
        subject: Some(Someone::Account(row.account)),
        photo: None,
        category: given.category,
        words,
        evidence: serde_json::json!({ "version": 1, "asked": {
            "title": view.says.title,
            "called": row.called,
            "note": row.note,
            "answers": row.answers.0,
        }}),
    };
    let id = file_report(&mut tx, tenant, &report)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    announce(id, report.category);
    Ok((StatusCode::CREATED, Json(ReportMade { report: id })))
}
