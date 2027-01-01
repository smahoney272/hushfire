//! Whose queue a case is in: a group's, a space's or the instance's
//! ([ADR 0056](../../../../docs/adr/0056-queues-for-spaces-and-groups.md)).
//!
//! A case starts in the nearest place where someone could handle it. It only ever moves up.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use super::appeals;
use super::audit::{NewEntry, log};
use super::cases::{self, Which};
use super::desk::{Answer, ModerationError, claimed, no, said, unavailable};
use super::protocol::{Because, ModerationRefused, PlaceDesk};
use super::store::{self, NewAction, Tx, decode};
use super::who::Handler;
use super::{Actor, Audited, Measure, Scope, Someone};
use crate::spaces::custom::Can;
use crate::spaces::store::{access, space_of};
use crate::spaces::{Access, GroupId, Permission, Place, SpaceId, SpaceRole};
use crate::tenant::TenantId;
use crate::{AppState, db};

/// How many hours a case waits in a space or a group for someone to claim it, before it's the instance's.
const WAIT_HOURS: i32 = 72;

/// A place and the space above it, the nearest first.
pub(super) fn chain(place: Place, space: SpaceId) -> Vec<Place> {
    match place {
        Place::Space(_) => vec![place],
        Place::Group(_) => vec![place, Place::Space(space)],
    }
}

/// The first of `places` where someone could handle a case, or the instance. Whoever moderates a place, or
/// the instance, isn't judged by the people they moderate it with.
pub(super) async fn nearest(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    case: Uuid,
    places: &[Place],
) -> Result<Scope, sqlx::Error> {
    let subject: Option<Uuid> =
        sqlx::query_scalar("SELECT subject FROM reports WHERE tenant = $1 AND id = $2")
            .bind(tenant.as_str())
            .bind(case)
            .fetch_one(&mut **tx)
            .await?;
    for &place in places {
        let Some(space) = space_of(tx, tenant, place).await? else {
            continue;
        };
        if let Some(subject) = subject
            && moderates(tx, tenant, subject, place).await?
        {
            continue;
        }
        if someone_could(tx, tenant, case, &chain(place, space)).await? {
            return Ok(place.into());
        }
    }
    Ok(Scope::Instance)
}

/// Whether an account deals with reports in a place, for the place or for the instance.
pub(super) async fn moderates(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    place: Place,
) -> Result<bool, sqlx::Error> {
    let access = access(tx, tenant, account, place).await?;
    Ok(access.is_some_and(|access| access.may(Permission::Moderate)))
}

/// The accounts that moderate any of these places, aren't banned from it, and are cleared to if it's for
/// teens only.
pub(super) async fn moderators(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    places: &[Place],
) -> Result<Vec<Uuid>, sqlx::Error> {
    let moderate = SpaceRole::ALL.into_iter().filter(|role| role.for_adults());
    sqlx::query_scalar(
        "SELECT DISTINCT s.account FROM (
             SELECT r.account FROM scope_roles AS r
             WHERE r.tenant = $1 AND r.scope = ANY($2) AND r.role = ANY($3)
             UNION ALL
             SELECT h.account FROM custom_role_holders AS h
             JOIN custom_roles AS c ON c.tenant = $1 AND c.id = h.role AND $4 = ANY(c.can)
             WHERE h.tenant = $1 AND h.scope = ANY($2)) AS s
         WHERE NOT EXISTS (
               SELECT 1 FROM scopes AS p
               WHERE p.tenant = $1 AND p.id = ANY($2) AND p.teens_only
                 AND NOT runs_teens_spaces($1, s.account, p.id))
           AND NOT EXISTS (
               SELECT 1 FROM moderation_actions AS b
               WHERE b.tenant = $1 AND b.subject = s.account AND b.kind = 'ban'
                 AND (b.level = 'instance' OR b.scope = ANY($2::text[]))
                 AND b.lifted_at IS NULL AND (b.ends_at IS NULL OR b.ends_at > now()))",
    )
    .bind(tenant.as_str())
    .bind(places.iter().map(|place| place.id()).collect::<Vec<_>>())
    .bind(moderate.map(SpaceRole::as_str).collect::<Vec<_>>())
    .bind(Can::Moderate.as_str())
    .fetch_all(&mut **tx)
    .await
}

/// Whether any of these places has a moderator who isn't banned from it, or part of the case.
async fn someone_could(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    case: Uuid,
    places: &[Place],
) -> Result<bool, sqlx::Error> {
    for whoever in moderators(tx, tenant, places).await? {
        if cases::may_handle(tx, tenant, whoever, case).await? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Puts a case in a queue, with all its reports. Nobody has it there yet.
pub(super) async fn put(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    case: Uuid,
    to: &Scope,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE reports SET level = $3, scope = $4, status = 'open', claimed_by = NULL,
             claimed_at = NULL
         WHERE tenant = $1 AND (id = $2 OR part_of = $2) AND status <> 'closed'",
    )
    .bind(tenant.as_str())
    .bind(case)
    .bind(to.level())
    .bind(to.id())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Moves a case up to another queue, and writes that in the audit log.
pub(super) async fn move_up(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    case: Uuid,
    (from, to): (&Scope, &Scope),
    by: Actor,
    reason: Option<&str>,
) -> Result<(), sqlx::Error> {
    put(tx, tenant, case, to).await?;
    let queue = |scope: &Scope| serde_json::json!({ "level": scope.level(), "scope": scope.id() });
    let entry = NewEntry {
        scope: from.clone(),
        by,
        action: Audited::CaseMoved,
        target: None,
        thing: None,
        before: Some(queue(from)),
        after: Some(queue(to)),
        reason: reason.map(str::to_owned),
        report: Some(case),
    };
    log(tx, tenant, &entry).await
}

#[derive(sqlx::FromRow)]
struct Stuck {
    id: Uuid,
    level: String,
    scope: Option<String>,
    in_space: Option<Uuid>,
    claimed: bool,
    claimed_by: Option<Uuid>,
    late: bool,
}

/// Moves up the cases and [appeals](appeals::sweep) in spaces and groups that nobody there will deal with:
/// those waiting too long, and those whose place is gone. One claimed by someone who no longer moderates
/// there is anyone's to claim. Returns how many moved.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn sweep(tx: &mut Tx<'_>, tenant: &TenantId) -> Result<usize, sqlx::Error> {
    let cases: Vec<Stuck> = sqlx::query_as(
        "SELECT id, level, scope, in_space, status = 'claimed' AS claimed, claimed_by,
                created_at < now() - make_interval(hours => $2) AS late
         FROM reports
         WHERE tenant = $1 AND part_of IS NULL AND status <> 'closed' AND level <> 'instance'
         ORDER BY created_at, id FOR UPDATE",
    )
    .bind(tenant.as_str())
    .bind(WAIT_HOURS)
    .fetch_all(&mut **tx)
    .await?;
    let mut moved = 0;
    for case in cases {
        let from = Scope::parse(&case.level, case.scope).map_err(decode)?;
        let there = match Place::of(&from) {
            Some(place) => space_of(tx, tenant, place).await?.is_some(),
            None => false,
        };
        let held = match case.claimed_by {
            Some(account) => {
                let whoever = Handler {
                    account,
                    team: None,
                };
                whoever.over(tx, tenant, &from).await?.is_some()
            }
            None => false,
        };
        if there && held {
            continue;
        }
        if there && !case.late {
            if case.claimed {
                cases::give(tx, tenant, case.id, None).await?;
            }
            continue;
        }
        // A group that's gone leaves its cases to its space.
        let above = case.in_space.map(|space| Place::Space(SpaceId(space)));
        let to = if case.late {
            Scope::Instance
        } else {
            nearest(tx, tenant, case.id, above.as_slice()).await?
        };
        move_up(tx, tenant, case.id, (&from, &to), Actor::System, None).await?;
        moved += 1;
    }
    Ok(moved + appeals::sweep(tx, tenant).await?)
}

/// How many cases and appeals are waiting in a place for someone who deals with its reports. Nothing for
/// anyone else.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn waiting(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    access: &Access,
    account: Uuid,
    place: Place,
) -> Result<Option<u32>, sqlx::Error> {
    if access.own_role(Permission::Moderate).is_none() {
        return Ok(None);
    }
    let cases = cases::queue(tx, tenant, account, Which::In(place)).await?;
    let appeals = appeals::queue(tx, tenant, account, Which::In(place)).await?;
    let waiting = cases.len() + appeals.len();
    Ok(Some(u32::try_from(waiting).unwrap_or(u32::MAX)))
}

/// What's waiting in a place, for whoever moderates it. Anyone else isn't told there's such a place.
async fn desk(state: &AppState, who: Handler, place: Place) -> Answer<PlaceDesk> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let me = who.over(&mut tx, tenant, &place.into()).await;
    me.map_err(unavailable)?
        .filter(|me| me.place.is_some())
        .ok_or(no(ModerationRefused::NotFound))?;
    let named = cases::named(&mut tx, tenant, place).await;
    let cases = cases::queue(&mut tx, tenant, who.account, Which::In(place)).await;
    let appeals = appeals::queue(&mut tx, tenant, who.account, Which::In(place)).await;
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(PlaceDesk {
        place: named
            .map_err(unavailable)?
            .ok_or(no(ModerationRefused::NotFound))?,
        cases: cases.map_err(unavailable)?,
        appeals: appeals.map_err(unavailable)?,
    }))
}

/// `GET /api/spaces/{space}/moderation`: a space's cases and appeals, and its groups'.
///
/// # Errors
///
/// Refuses anyone who doesn't moderate it.
pub async fn of_space(
    State(state): State<AppState>,
    who: Handler,
    Path(space): Path<Uuid>,
) -> Answer<PlaceDesk> {
    desk(&state, who, Place::Space(SpaceId(space))).await
}

/// `GET /api/groups/{group}/moderation`: a group's cases and appeals.
///
/// # Errors
///
/// Refuses anyone who doesn't moderate it.
pub async fn of_group(
    State(state): State<AppState>,
    who: Handler,
    Path(group): Path<Uuid>,
) -> Answer<PlaceDesk> {
    desk(&state, who, Place::Group(GroupId(group))).await
}

/// `POST /api/moderation/cases/{case}/up`: passes a case they've claimed in a space or a group to the
/// level above, with a note for whoever takes it. A group's case goes to its space, unless they moderate
/// that too.
///
/// # Errors
///
/// Refuses a case that isn't theirs, or is with the instance's team already.
pub async fn pass_up(
    State(state): State<AppState>,
    who: Handler,
    Path(id): Path<Uuid>,
    Json(given): Json<Because>,
) -> Result<StatusCode, ModerationError> {
    let reason = said(&given.reason, Because::MOST)?;
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let (me, case) = claimed(&mut tx, tenant, who, id).await?;
    let place = me.place.ok_or(no(ModerationRefused::NotOffered))?;
    let above = match place {
        Place::Space(_) => None,
        Place::Group(_) => space_of(&mut tx, tenant, place)
            .await
            .map_err(unavailable)?
            .map(Place::Space),
    };
    let above = match above {
        Some(space)
            if !moderates(&mut tx, tenant, me.account, space)
                .await
                .map_err(unavailable)? =>
        {
            vec![space]
        }
        _ => Vec::new(),
    };
    let to = nearest(&mut tx, tenant, id, &above)
        .await
        .map_err(unavailable)?;
    let note = NewAction {
        report: Some(id),
        scope: me.scope(),
        acting_for: me.place,
        measure: Measure::Note,
        subject: case.subject.filter(|s| matches!(s, Someone::Account(_))),
        rule: None,
        by: me.actor(),
        reason: reason.to_owned(),
    };
    store::act(&mut tx, tenant, &note)
        .await
        .map_err(unavailable)?;
    let queues = (&case.scope, &to);
    move_up(&mut tx, tenant, id, queues, me.actor(), Some(reason))
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    Ok(StatusCode::NO_CONTENT)
}
