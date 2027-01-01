//! What the app asks about groups. Someone who can't see a group is told the same as if it weren't there.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use uuid::Uuid;

use super::protocol::{
    ChangingJoining, GivingRole, GroupView, Inviting, MakingGroup, Naming, RemovingMember,
    SpaceEntered, SpaceRefused,
};
use super::routes::{
    self, No, SignedIn, allowed, audience_of, begin, check_place_name, gives_custom, open_rooms,
    seen, unavailable,
};
use super::{
    At, GroupId, Joining, Permission, Place, SpaceId, SpaceRole, custom, groups, members, store,
};
use crate::AppState;
use crate::account::photo;
use crate::listings;
use crate::moderation::{bans, queues};
use crate::safety::Audience;

/// The routes, for [`routes::routes`] to guard with its own.
pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/spaces/{space}/groups", post(make))
        .route("/api/groups/{group}", get(group))
        .route("/api/groups/{group}/name", post(rename))
        .route("/api/groups/{group}/joining", post(change_joining))
        .route("/api/groups/{group}/invite", post(invite))
        .route("/api/groups/{group}/roles", post(give_role))
        .route("/api/groups/{group}/remove", post(remove))
        .route("/api/groups/{group}/join", post(join))
        .route("/api/groups/{group}/leave", post(leave))
        .route("/api/groups/{group}/delete", post(delete))
}

/// `POST /api/spaces/{space}/groups`.
async fn make(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(asked): Json<MakingGroup>,
) -> Result<(StatusCode, Json<SpaceEntered>), No> {
    let place = Place::Space(SpaceId(space));
    let policy = state.rules.read_in(place).await?;
    let audience = audience_of(&policy).unwrap_or(Audience::Mixed);
    let mut tx = begin(&state).await?;
    allowed(&state, &mut tx, me, place, Permission::AddGroups).await?;
    let name = check_place_name(&state, &mut tx, &policy, audience, &asked.name).await?;
    let tenant = &state.tenant.id;
    let made = store::make_group(&mut tx, tenant, me, SpaceId(space), &name, asked.joining).await?;
    tx.commit().await?;
    let entered = SpaceEntered {
        space,
        group: Some(made.0),
    };
    Ok((StatusCode::CREATED, Json(entered)))
}

/// `GET /api/groups/{group}`.
async fn group(
    State(state): State<AppState>,
    SignedIn(account): SignedIn,
    Path(group): Path<Uuid>,
) -> Result<Json<GroupView>, No> {
    let tenant = &state.tenant.id;
    let (id, place) = (GroupId(group), Place::Group(GroupId(group)));
    let policy = state.rules.read_in(place).await?;
    let gone = No(SpaceRefused::NotFound);
    let mut tx = begin(&state).await?;
    let access = seen(store::access(&mut tx, tenant, account, place).await?)?;
    let about = groups::about(&mut tx, tenant, id).await?.ok_or(gone)?;
    let me = members::member_of(&mut tx, tenant, about.space, account)
        .await?
        .ok_or(gone)?;
    let audience = audience_of(&policy).unwrap_or(Audience::Mixed);
    let sees = |band| policy.shows_photos(band, audience);
    let photos = photo::may_see(&mut tx, tenant, account, sees).await?;
    let manages_members = access.may(Permission::ManageMembers);
    let everyone = members::members(&mut tx, tenant, place, photos, manages_members).await?;
    let rooms = open_rooms(&state, &mut tx, account, place).await?;
    let reports = queues::waiting(&mut tx, tenant, &access, account, place).await?;
    let bans = bans::now_in(&mut tx, tenant, &access, place).await?;
    let roles = custom::roles_of(&mut tx, tenant, about.space).await?;
    let lists_games = listings::lists_games(&mut tx, tenant, place).await?;
    let in_feed = listings::in_feed_now(&state, &mut tx, place).await?;
    let whom = audience_of(&policy);
    let on_discord = listings::on_discord_now(&state, &mut tx, place, whom).await?;
    tx.commit().await?;
    let gives = SpaceRole::ALL.into_iter().filter(|r| access.may_give(*r));
    let own = state.games.own(about.space).await;
    let (games, packs) = own.map_err(unavailable)?;
    Ok(Json(GroupView {
        id: group,
        name: about.name,
        space: about.space.0,
        space_name: about.space_name,
        audience: audience_of(&policy),
        joining: about.joining,
        me,
        manages_members,
        changes_settings: access.may(Permission::ChangeSettings),
        deletes: access.may(Permission::Delete),
        gives: gives.collect(),
        gives_custom: gives_custom(&access, &roles),
        roles,
        invite: about.invite.filter(|_| manages_members),
        members: everyone,
        reports,
        bans,
        reads_log: access.own_role(Permission::ReadLog).is_some(),
        runs_games: access.may(Permission::RunGames),
        opens_rooms: access.may(Permission::RunBeside),
        lists_games,
        in_feed,
        on_discord,
        games,
        packs,
        rooms,
    }))
}

/// `POST /api/groups/{group}/name`.
async fn rename(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(group): Path<Uuid>,
    Json(asked): Json<Naming>,
) -> Result<StatusCode, No> {
    routes::rename_place(&state, me, Place::Group(GroupId(group)), &asked.name).await
}

/// `POST /api/groups/{group}/joining`.
async fn change_joining(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(group): Path<Uuid>,
    Json(asked): Json<ChangingJoining>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let id = GroupId(group);
    let mut tx = begin(&state).await?;
    let access = allowed(
        &state,
        &mut tx,
        me,
        Place::Group(id),
        Permission::ChangeSettings,
    )
    .await?;
    let about = groups::about(&mut tx, tenant, id)
        .await?
        .ok_or(No(SpaceRefused::NotFound))?;
    let change = (about.joining, asked.joining);
    groups::set_joining(&mut tx, tenant, me, &access, id, change).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/groups/{group}/invite`.
async fn invite(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(group): Path<Uuid>,
    Json(asked): Json<Inviting>,
) -> Result<StatusCode, No> {
    routes::invite_to(&state, me, Place::Group(GroupId(group)), asked).await
}

/// `POST /api/groups/{group}/roles`.
async fn give_role(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(group): Path<Uuid>,
    Json(asked): Json<GivingRole>,
) -> Result<StatusCode, No> {
    routes::give_role_in(&state, me, Place::Group(GroupId(group)), asked).await
}

/// `POST /api/groups/{group}/remove`.
async fn remove(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(group): Path<Uuid>,
    Json(asked): Json<RemovingMember>,
) -> Result<StatusCode, No> {
    routes::remove_from(&state, me, Place::Group(GroupId(group)), asked).await
}

/// `POST /api/groups/{group}/join`: without a link, for an open group or someone whose role in the space
/// reaches it.
async fn join(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(group): Path<Uuid>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let (id, place) = (GroupId(group), Place::Group(GroupId(group)));
    let policy = state.rules.read_in(place).await?;
    let mut tx = begin(&state).await?;
    let access = store::locked_access(&mut tx, tenant, me, place).await?;
    let in_space = matches!(&access.at, At::Group { space, .. } if space.member);
    let open = groups::about(&mut tx, tenant, id)
        .await?
        .is_some_and(|about| about.joining == Joining::Open);
    if !in_space || !(open || access.may(Permission::TakePart)) {
        return Err(No(SpaceRefused::NotFound));
    }
    routes::enter_group(&state, &mut tx, &policy, me, &access, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/groups/{group}/leave`.
async fn leave(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(group): Path<Uuid>,
) -> Result<StatusCode, No> {
    routes::leave_from(&state, me, Place::Group(GroupId(group))).await
}

/// `POST /api/groups/{group}/delete`: for good.
async fn delete(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(group): Path<Uuid>,
) -> Result<StatusCode, No> {
    routes::delete_place(&state, me, Place::Group(GroupId(group))).await
}
