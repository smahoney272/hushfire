//! Banning someone from a space or a group with no report of them, and who is banned from one
//! ([ADR 0057](../../../../docs/adr/0057-bans-and-appeals-in-spaces.md)). A ban in a case is
//! [`act`](super::desk::act)'s.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use super::Someone;
use super::desk::{ModerationError, ban, carry_out, may_touch, no, said, unavailable};
use super::protocol::{BanView, Banning, Because, ModerationRefused};
use super::store::{NewAction, Tx};
use super::who::Handler;
use crate::room::protocol::Words;
use crate::spaces::store::{is_member, space_of};
use crate::spaces::{Access, GroupId, Permission, Place, SpaceId, members};
use crate::tenant::TenantId;
use crate::{AppState, db};

#[derive(sqlx::FromRow)]
struct BanColumns {
    id: Uuid,
    name: Option<String>,
    reason: String,
    given: i64,
    ends: Option<i64>,
}

/// Who is banned from a place now, the latest first, for someone who moderates it. Nothing for anyone else.
/// Someone banned from a group's space is on the space's list alone.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn now_in(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    access: &Access,
    place: Place,
) -> Result<Option<Vec<BanView>>, sqlx::Error> {
    if access.own_role(Permission::Moderate).is_none() {
        return Ok(None);
    }
    let rows: Vec<BanColumns> = sqlx::query_as(
        "SELECT a.id, m.name, a.reason, extract(epoch FROM a.given_at)::bigint AS given,
                extract(epoch FROM a.ends_at)::bigint AS ends
         FROM moderation_actions AS a
         JOIN scopes AS o ON o.tenant = $1 AND o.id = $2
         LEFT JOIN scope_members AS m
             ON m.tenant = $1 AND m.scope = coalesce(o.parent, o.id) AND m.account = a.subject
         WHERE a.tenant = $1 AND a.scope = $2::text AND a.kind = 'ban' AND a.subject IS NOT NULL
           AND a.lifted_at IS NULL AND (a.ends_at IS NULL OR a.ends_at > now())
         ORDER BY a.given_at DESC, a.id",
    )
    .bind(tenant.as_str())
    .bind(place.id())
    .fetch_all(&mut **tx)
    .await?;
    let view = |row: BanColumns| BanView {
        action: row.id,
        name: row.name,
        reason: Words(row.reason),
        given: row.given,
        ends: row.ends,
    };
    Ok(Some(rows.into_iter().map(view).collect()))
}

/// `POST /api/spaces/{space}/bans`: bans one of a space's members from it.
///
/// # Errors
///
/// Refuses anyone who doesn't moderate it, and banning someone who does.
pub async fn from_space(
    State(state): State<AppState>,
    who: Handler,
    Path(space): Path<Uuid>,
    Json(given): Json<Banning>,
) -> Result<StatusCode, ModerationError> {
    from(&state, who, Place::Space(SpaceId(space)), given).await
}

/// `POST /api/groups/{group}/bans`: bans someone in a group from it.
///
/// # Errors
///
/// Refuses anyone who doesn't moderate it, and banning someone who does.
pub async fn from_group(
    State(state): State<AppState>,
    who: Handler,
    Path(group): Path<Uuid>,
    Json(given): Json<Banning>,
) -> Result<StatusCode, ModerationError> {
    from(&state, who, Place::Group(GroupId(group)), given).await
}

async fn from(
    state: &AppState,
    who: Handler,
    place: Place,
    given: Banning,
) -> Result<StatusCode, ModerationError> {
    let reason = said(&given.reason, Because::MOST)?.to_owned();
    let gone = no(ModerationRefused::NotFound);
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    // The instance's team bans from the instance, in a case.
    let me = who.over(&mut tx, tenant, &place.into()).await;
    let me = me.map_err(unavailable)?.filter(|me| me.place.is_some());
    let me = me.ok_or(gone)?;
    let space = space_of(&mut tx, tenant, place).await;
    let space = space.map_err(unavailable)?.ok_or(gone)?;
    let whom = members::account_of(&mut tx, tenant, space, given.member).await;
    let whom = whom.map_err(unavailable)?.ok_or(gone)?;
    let there = is_member(&mut tx, tenant, whom, place).await;
    if !there.map_err(unavailable)? {
        return Err(gone);
    }
    // That leaves out whoever is asking too.
    may_touch(&mut tx, tenant, me, whom).await?;
    let action = NewAction {
        report: None,
        scope: place.into(),
        acting_for: Some(place),
        measure: ban(given.days)?,
        subject: Some(Someone::Account(whom)),
        rule: Some(given.rule),
        by: me.actor(),
        reason,
    };
    let done = carry_out(&mut tx, tenant, &action).await?;
    tx.commit().await.map_err(unavailable)?;
    done.tell(state, &action.reason).await;
    Ok(StatusCode::NO_CONTENT)
}
