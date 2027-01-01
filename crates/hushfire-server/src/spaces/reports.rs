//! Reporting a space or a group, for its name and the others people see in it.
//!
//! A space's report goes to the instance's team, since whoever runs it may be why. A group's goes to its
//! space's moderators first.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use serde_json::json;
use uuid::Uuid;

use super::routes::SignedIn;
use super::store::{is_member, space_of};
use super::{GroupId, Place, SpaceId};
use crate::moderation::form::{Refused, ReportMade, ThingReport, may_report, refuse, unavailable};
use crate::moderation::store::{NewReport, Tx, announce, file_report};
use crate::moderation::{About, Someone};
use crate::room::protocol::ReportRefused;
use crate::tenant::TenantId;
use crate::{AppState, db};

/// The routes for reporting a place.
pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/spaces/{space}/report", post(of_space))
        .route("/api/groups/{group}/report", post(of_group))
}

/// `POST /api/spaces/{space}/report`: keeps a member's report about a space, for the instance's team.
async fn of_space(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(given): Json<ThingReport>,
) -> Result<(StatusCode, Json<ReportMade>), Refused> {
    of(&state, me, Place::Space(SpaceId(space)), given).await
}

/// `POST /api/groups/{group}/report`: keeps a member's report about a group, for its space's moderators.
async fn of_group(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(group): Path<Uuid>,
    Json(given): Json<ThingReport>,
) -> Result<(StatusCode, Json<ReportMade>), Refused> {
    of(&state, me, Place::Group(GroupId(group)), given).await
}

async fn of(
    state: &AppState,
    me: Uuid,
    place: Place,
    given: ThingReport,
) -> Result<(StatusCode, Json<ReportMade>), Refused> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let words = may_report(&mut tx, tenant, me, &given.words).await?;
    let gone = || refuse(ReportRefused::NotHere);
    let here = is_member(&mut tx, tenant, me, place).await;
    if !here.map_err(unavailable)? {
        return Err(gone());
    }
    let space = space_of(&mut tx, tenant, place).await;
    let space = space.map_err(unavailable)?.ok_or_else(gone)?;
    let (about, to) = match place {
        Place::Space(SpaceId(id)) => (About::Space(id.to_string()), None),
        Place::Group(GroupId(id)) => (About::Group(id.to_string()), Some(Place::Space(space))),
    };
    let named = named(&mut tx, tenant, place, space).await;
    let report = NewReport {
        place: to,
        room: None,
        reporter: Some(Someone::Account(me)),
        about,
        // Several people can run one, so moderators look at who did what.
        subject: None,
        photo: None,
        category: given.category,
        words,
        evidence: json!({ "version": 1, "place": named.map_err(unavailable)? }),
    };
    let id = file_report(&mut tx, tenant, &report).await;
    let id = id.map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    announce(id, report.category);
    Ok((StatusCode::CREATED, Json(ReportMade { report: id })))
}

/// What the place is called now, and what every member of a space sees named in it.
async fn named(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    place: Place,
    space: SpaceId,
) -> Result<serde_json::Value, sqlx::Error> {
    let name = async |tx: &mut Tx<'_>, id: Uuid| {
        sqlx::query_scalar::<_, String>("SELECT name FROM scopes WHERE tenant = $1 AND id = $2")
            .bind(tenant.as_str())
            .bind(id)
            .fetch_one(&mut **tx)
            .await
    };
    let called = name(tx, place.id()).await?;
    if matches!(place, Place::Group(_)) {
        return Ok(json!({ "name": called, "space": name(tx, space.0).await? }));
    }
    let roles: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM custom_roles WHERE tenant = $1 AND scope = $2 ORDER BY name",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .fetch_all(&mut **tx)
    .await?;
    let leagues: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM leagues WHERE tenant = $1 AND scope = $2 ORDER BY name",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .fetch_all(&mut **tx)
    .await?;
    Ok(json!({ "name": called, "roles": roles, "leagues": leagues }))
}
