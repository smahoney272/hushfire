//! Finding spaces that have lost their owner, and giving them another
//! ([ADR 0058](../../../../docs/adr/0058-overseeing-spaces.md)).

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use super::protocol::{CandidateView, ConsoleRefused, GivingOwner, OwnerlessSpace};
use super::{Operator, Refused, no, unavailable};
use crate::spaces::store::{Refused as NotDone, RoleChange, SpaceError, change_role};
use crate::spaces::{Place, SpaceId, SpaceRole, ownerless};
use crate::{AppState, db};

/// `GET /api/console/spaces`: the spaces with no owner, and who could be one. An operator sees who's in a
/// space only while nobody runs it.
///
/// # Errors
///
/// Refuses anyone but an operator.
pub(super) async fn list(
    State(state): State<AppState>,
    _: Operator,
) -> Result<Json<Vec<OwnerlessSpace>>, Refused> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let found = ownerless::list(&mut tx, tenant)
        .await
        .map_err(unavailable)?;
    let mut spaces = Vec::with_capacity(found.len());
    for space in found {
        let candidates = ownerless::candidates(&mut tx, tenant, SpaceId(space.id))
            .await
            .map_err(unavailable)?;
        let view = |one: ownerless::Candidate| CandidateView {
            member: one.member,
            name: one.name,
            role: one.role,
        };
        spaces.push(OwnerlessSpace {
            id: space.id,
            name: space.name,
            members: space.members,
            owner_banned: space.owner_banned,
            owner_not_vetted: space.owner_not_vetted,
            candidates: candidates.into_iter().map(view).collect(),
        });
    }
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(spaces))
}

/// `POST /api/console/spaces/{space}/owner`: makes a member the owner of a space that has none.
///
/// # Errors
///
/// Refuses anyone but an operator, a space that has an owner, and anyone who can't be one.
pub(super) async fn give_owner(
    State(state): State<AppState>,
    Operator(by): Operator,
    Path(space): Path<Uuid>,
    Json(asked): Json<GivingOwner>,
) -> Result<StatusCode, Refused> {
    let tenant = &state.tenant.id;
    let space = SpaceId(space);
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let candidates = ownerless::candidates(&mut tx, tenant, space)
        .await
        .map_err(unavailable)?;
    let whom = candidates
        .into_iter()
        .find(|one| one.member == asked.member)
        .ok_or(no(ConsoleRefused::CantOwn))?;
    let give = RoleChange::Give(SpaceRole::Owner);
    change_role(&mut tx, tenant, by, Place::Space(space), whom.account, give)
        .await
        .map_err(|error| match error {
            // An operator may only while it has none.
            SpaceError::Refused(NotDone::NotAllowed) => no(ConsoleRefused::HasOwner),
            SpaceError::Refused(_) => no(ConsoleRefused::CantOwn),
            SpaceError::Sqlx(error) => unavailable(error),
        })?;
    tx.commit().await.map_err(unavailable)?;
    Ok(StatusCode::NO_CONTENT)
}
