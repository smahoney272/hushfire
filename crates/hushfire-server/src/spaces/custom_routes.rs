//! What the app asks about a space's own roles. Only its owners make, change and name them.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use uuid::Uuid;

use super::custom::{self, MAX_ROLE_NAME, Wanted};
use super::protocol::{DefiningRole, GivingCustomRole, NamingRole, SpaceRefused};
use super::routes::{No, SignedIn, allowed, audience_of, begin, check_place_name, whom};
use super::{GroupId, Permission, Place, SpaceId};
use crate::AppState;
use crate::db::TenantTx;
use crate::safety::{Audience, Policy};

/// The routes, for [`routes::routes`](super::routes::routes) to guard with its own.
pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/spaces/{space}/custom-roles", post(make))
        .route("/api/spaces/{space}/custom-roles/{role}", post(edit))
        .route(
            "/api/spaces/{space}/custom-roles/{role}/delete",
            post(delete),
        )
        .route("/api/spaces/{space}/role-names", post(name))
        .route("/api/spaces/{space}/give-custom", post(give_in_space))
        .route("/api/groups/{group}/give-custom", post(give_in_group))
}

/// Checks what someone wants to call a role, by the rules for the name of a space.
async fn check(
    state: &AppState,
    tx: &mut TenantTx,
    policy: &Policy,
    given: &str,
) -> Result<String, No> {
    let audience = audience_of(policy).unwrap_or(Audience::Mixed);
    let name = check_place_name(state, tx, policy, audience, given).await?;
    if name.chars().count() > MAX_ROLE_NAME {
        return Err(No(SpaceRefused::BadName));
    }
    Ok(name)
}

/// `POST /api/spaces/{space}/custom-roles`.
async fn make(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(asked): Json<DefiningRole>,
) -> Result<StatusCode, No> {
    let place = Place::Space(SpaceId(space));
    let policy = state.rules.read_in(place).await?;
    let mut tx = begin(&state).await?;
    allowed(&state, &mut tx, me, place, Permission::ChangeRoles).await?;
    let name = check(&state, &mut tx, &policy, &asked.name).await?;
    let wanted = Wanted {
        name: &name,
        can: asked.can,
    };
    custom::make(&mut tx, &state.tenant.id, me, SpaceId(space), &wanted).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/spaces/{space}/custom-roles/{role}`.
async fn edit(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((space, role)): Path<(Uuid, Uuid)>,
    Json(asked): Json<DefiningRole>,
) -> Result<StatusCode, No> {
    let place = Place::Space(SpaceId(space));
    let policy = state.rules.read_in(place).await?;
    let mut tx = begin(&state).await?;
    allowed(&state, &mut tx, me, place, Permission::ChangeRoles).await?;
    let name = check(&state, &mut tx, &policy, &asked.name).await?;
    let wanted = Wanted {
        name: &name,
        can: asked.can,
    };
    custom::edit(&mut tx, &state.tenant.id, me, SpaceId(space), role, &wanted).await?;
    tx.commit().await?;
    state.rooms.check_teens_only(None).await;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/spaces/{space}/custom-roles/{role}/delete`.
async fn delete(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((space, role)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, No> {
    let place = Place::Space(SpaceId(space));
    let mut tx = begin(&state).await?;
    allowed(&state, &mut tx, me, place, Permission::ChangeRoles).await?;
    custom::delete(&mut tx, &state.tenant.id, me, SpaceId(space), role).await?;
    tx.commit().await?;
    state.rooms.check_teens_only(None).await;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/spaces/{space}/role-names`.
async fn name(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(asked): Json<NamingRole>,
) -> Result<StatusCode, No> {
    let place = Place::Space(SpaceId(space));
    let policy = state.rules.read_in(place).await?;
    let mut tx = begin(&state).await?;
    allowed(&state, &mut tx, me, place, Permission::ChangeRoles).await?;
    let name = match &asked.name {
        Some(given) => Some(check(&state, &mut tx, &policy, given).await?),
        None => None,
    };
    let (tenant, space) = (&state.tenant.id, SpaceId(space));
    custom::name_built_in(&mut tx, tenant, me, space, asked.role, name.as_deref()).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn give(
    state: &AppState,
    me: Uuid,
    place: Place,
    asked: GivingCustomRole,
) -> Result<StatusCode, No> {
    let mut tx = begin(state).await?;
    let whom = whom(state, &mut tx, me, place, asked.member).await?;
    let change = (asked.role, asked.has);
    custom::give(&mut tx, &state.tenant.id, me, place, whom, change).await?;
    tx.commit().await?;
    state.rooms.check_teens_only(Some(whom)).await;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/spaces/{space}/give-custom`.
async fn give_in_space(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(asked): Json<GivingCustomRole>,
) -> Result<StatusCode, No> {
    give(&state, me, Place::Space(SpaceId(space)), asked).await
}

/// `POST /api/groups/{group}/give-custom`.
async fn give_in_group(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(group): Path<Uuid>,
    Json(asked): Json<GivingCustomRole>,
) -> Result<StatusCode, No> {
    give(&state, me, Place::Group(GroupId(group)), asked).await
}
