//! What the app asks about spaces. All of it takes an account, and what someone can do in a space is
//! always [`Access`](super::Access)'s to say.

use axum::extract::{FromRequestParts, Path, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router, middleware};
use uuid::Uuid;

use super::protocol::{
    CustomRoleView, FollowingInvite, GivingRole, InviteView, InvitedGroup, Inviting, MakingSpace,
    MySpaces, Naming, PlaceRoles, RemovingMember, RoomInPlace, SpaceEntered, SpaceRefusal,
    SpaceRefused, SpaceView,
};
use super::store::{self, Refused, RoleChange, SpaceError};
use super::{
    Access, At, GroupId, Joining, KeptOut, Permission, Place, SpaceId, SpaceRole, custom,
    custom_routes, discord_roles, group_routes, groups, keeping, leagues, members, noted, packs,
    reports,
};
use crate::AppState;
use crate::account::protocol::AccountRefused;
use crate::account::secret::Token;
use crate::account::session::{self, CurrentSession};
use crate::account::{self, AccountError, photo};
use crate::client::ClientAddress;
use crate::db::{self, TenantTx};
use crate::kept;
use crate::limits::{self, Limited};
use crate::listings;
use crate::moderation::{bans, queues};
use crate::names::Verdict;
use crate::names::store::{self as names, Asking};
use crate::played;
use crate::room::identity::{self, tidy};
use crate::room::protocol::{Introduction, JoinError};
use crate::room::store::{delete_in, rooms_in};
use crate::safety::{AgeBand, Audience, Level, Policy, Refusal, Rule, safeguarding};

/// The most characters in a space's name.
pub const MAX_SPACE_NAME: usize = 60;

/// The routes, if the instance has accounts. Every request that changes something must come from the
/// instance's own page.
pub fn routes(state: &AppState) -> Router<AppState> {
    if !state.tenant.settings.accounts.on() {
        return Router::new();
    }
    Router::new()
        .route("/api/spaces", get(mine).post(make))
        .route("/api/spaces/{space}", get(space))
        .route("/api/spaces/{space}/name", post(rename))
        .route("/api/spaces/{space}/me", post(rename_me))
        .route("/api/spaces/{space}/invite", post(invite))
        .route("/api/spaces/{space}/keeping", post(keeping::choose))
        .route("/api/spaces/{space}/roles", post(give_role))
        .route("/api/spaces/{space}/remove", post(remove))
        .route("/api/spaces/{space}/leave", post(leave))
        .route("/api/spaces/{space}/delete", post(delete))
        .route("/api/invites/{invite}", get(invited).post(join))
        .merge(group_routes::routes())
        .merge(custom_routes::routes())
        .merge(discord_roles::routes(state))
        .merge(packs::routes())
        .merge(reports::routes())
        .merge(leagues::routes())
        .merge(noted::routes())
        .merge(kept::space_routes())
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            session::same_origin,
        ))
}

/// A refusal, as the app is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct No(pub(crate) SpaceRefused);

pub(crate) fn unavailable(error: impl std::fmt::Display) -> No {
    tracing::error!(%error, "a request about a space failed");
    No(SpaceRefused::Unavailable)
}

impl From<sqlx::Error> for No {
    fn from(error: sqlx::Error) -> Self {
        unavailable(error)
    }
}

impl From<Refused> for No {
    fn from(why: Refused) -> Self {
        Self(match why {
            Refused::NoSuchPlace => SpaceRefused::NotFound,
            Refused::NotAllowed => SpaceRefused::NotAllowed,
            Refused::NotAMember => SpaceRefused::NotAMember,
            Refused::LastOwner => SpaceRefused::LastOwner,
            Refused::Under18 => SpaceRefused::Under18,
            Refused::TooManySpaces => SpaceRefused::TooManySpaces,
            Refused::OperatorsOnly => SpaceRefused::OperatorsOnly,
            Refused::NameTaken => SpaceRefused::NameTaken,
            Refused::Full => SpaceRefused::Full,
            Refused::TooManyGroups => SpaceRefused::TooManyGroups,
            Refused::NoSuchRole => SpaceRefused::NoSuchRole,
            Refused::TooManyRoles => SpaceRefused::TooManyRoles,
            Refused::RoleNameTaken => SpaceRefused::RoleNameTaken,
            Refused::HeldByMinor => SpaceRefused::HeldByMinor,
            Refused::FollowsDiscord => SpaceRefused::FollowsDiscord,
            Refused::NotVetted => SpaceRefused::NotVetted,
        })
    }
}

impl From<SpaceError> for No {
    fn from(error: SpaceError) -> Self {
        match error {
            SpaceError::Refused(why) => why.into(),
            SpaceError::Sqlx(error) => error.into(),
        }
    }
}

impl From<super::settings::SettingsError> for No {
    fn from(error: super::settings::SettingsError) -> Self {
        match error {
            super::settings::SettingsError::Space(error) => error.into(),
            super::settings::SettingsError::Change(error) => unavailable(error),
        }
    }
}

impl IntoResponse for No {
    fn into_response(self) -> Response {
        let status = match self.0 {
            SpaceRefused::SignedOut => StatusCode::UNAUTHORIZED,
            SpaceRefused::NotFound | SpaceRefused::NotAMember | SpaceRefused::NoSuchRole => {
                StatusCode::NOT_FOUND
            }
            SpaceRefused::WrongOrigin
            | SpaceRefused::NotAllowed
            | SpaceRefused::NotInSpace
            | SpaceRefused::KeptOut
            | SpaceRefused::NotVetted
            | SpaceRefused::NeedsRole
            | SpaceRefused::Banned
            | SpaceRefused::BannedHere
            | SpaceRefused::ListsNoGames
            | SpaceRefused::InPersonForAdults
            | SpaceRefused::NoPaidGames
            | SpaceRefused::NoStreams
            | SpaceRefused::NotForSale
            | SpaceRefused::NewAccount
            | SpaceRefused::OperatorsOnly => StatusCode::FORBIDDEN,
            SpaceRefused::BadName
            | SpaceRefused::NameBlocked
            | SpaceRefused::Impersonates
            | SpaceRefused::NameChanged
            | SpaceRefused::BadSetup
            | SpaceRefused::BadListing
            | SpaceRefused::BadHostWords
            | SpaceRefused::BadGameNote
            | SpaceRefused::BadHours
            | SpaceRefused::BadDays
            | SpaceRefused::BadSearch
            | SpaceRefused::BadArea
            | SpaceRefused::BadCost
            | SpaceRefused::BadStream
            | SpaceRefused::BadAddress
            | SpaceRefused::BadNote
            | SpaceRefused::BadMemberNote
            | SpaceRefused::NoteBlocked
            | SpaceRefused::BadAudience => StatusCode::BAD_REQUEST,
            SpaceRefused::NameTaken
            | SpaceRefused::Under18
            | SpaceRefused::StreamSet
            | SpaceRefused::TooManyFeatured
            | SpaceRefused::TooManyNotes
            | SpaceRefused::TooManySpaces
            | SpaceRefused::LastOwner
            | SpaceRefused::PriceSet
            | SpaceRefused::Full
            | SpaceRefused::TooManyGroups
            | SpaceRefused::TooManyRoles
            | SpaceRefused::RoleNameTaken
            | SpaceRefused::PackChanged
            | SpaceRefused::SetupNameTaken
            | SpaceRefused::TooManySetups
            | SpaceRefused::TooManyListings
            | SpaceRefused::NewToListing
            | SpaceRefused::TooManySearches
            | SpaceRefused::TooManyFollows
            | SpaceRefused::TooManyFriends
            | SpaceRefused::AskedTooMany
            | SpaceRefused::CantBefriend
            | SpaceRefused::HasSeat
            | SpaceRefused::NoFreeSeat
            | SpaceRefused::OfferOver
            | SpaceRefused::NoStandby
            | SpaceRefused::AlreadyAsked
            | SpaceRefused::TooManySeats
            | SpaceRefused::TooManyRegulars
            | SpaceRefused::TooManyTemplates
            | SpaceRefused::TooManyLeagues
            | SpaceRefused::NewToSeats
            | SpaceRefused::SeatsTaken
            | SpaceRefused::DiscordRefused
            | SpaceRefused::DiscordClosed
            | SpaceRefused::FollowsDiscord
            | SpaceRefused::HeldByMinor => StatusCode::CONFLICT,
            SpaceRefused::PackTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            SpaceRefused::TooMany => StatusCode::TOO_MANY_REQUESTS,
            SpaceRefused::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        };
        (status, Json(SpaceRefusal { reason: self.0 })).into_response()
    }
}

/// The account someone is signed in to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignedIn(pub(crate) Uuid);

impl FromRequestParts<AppState> for SignedIn {
    type Rejection = No;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, No> {
        match CurrentSession::from_request_parts(parts, state).await {
            Ok(current) => Ok(Self(current.account)),
            Err(AccountError::Refused(AccountRefused::SignedOut)) => {
                Err(No(SpaceRefused::SignedOut))
            }
            Err(_) => Err(No(SpaceRefused::Unavailable)),
        }
    }
}

pub(crate) async fn begin(state: &AppState) -> Result<TenantTx, No> {
    db::begin(&state.db, &state.tenant.id)
        .await
        .map_err(unavailable)
}

/// Refuses someone the rules don't let play with this audience, or an adult who may not help run this teens-only
/// place. A space that's being made has no id yet.
async fn let_in(
    state: &AppState,
    tx: &mut TenantTx,
    policy: &Policy,
    who: Uuid,
    (audience, place): (Audience, Option<Place>),
) -> Result<(), No> {
    let tenant = &state.tenant.id;
    let row = account::store::account(tx, tenant, who)
        .await?
        .ok_or(No(SpaceRefused::SignedOut))?;
    let person = account::person(tx, tenant, &row).await?;
    if audience == Audience::TeensOnly
        && person.age.band == AgeBand::Adult
        && !safeguarding::may_run(tx, tenant, who, place.map(Place::id)).await?
    {
        return Err(No(SpaceRefused::NotVetted));
    }
    policy
        .enter_place(person, audience)
        .map_err(|refusal| match refusal {
            // It's their own account, and it says so there too.
            Refusal::Rule {
                rule: Rule::Banned, ..
            } => No(SpaceRefused::Banned),
            _ => No(SpaceRefused::KeptOut),
        })
}

/// Checks what someone wants to be called. A room lets a doubtful name in and shows a moderator. A space
/// is for longer, so there it waits until a moderator allows it.
pub(crate) async fn check_name(
    state: &AppState,
    tx: &mut TenantTx,
    policy: &Policy,
    audience: Audience,
    who: Uuid,
    called: &str,
) -> Result<String, No> {
    let given = Introduction {
        name: called.to_owned(),
        pronouns: None,
    };
    let intro = identity::check(&given).map_err(|_| No(SpaceRefused::BadName))?;
    let asking = Asking {
        intro: &intro,
        rules: policy.name_rules(audience),
        narrator: false,
        account: Some(who),
        not: None,
    };
    let checked = names::check(&state.names, tx, &state.tenant.id, asking).await?;
    match checked {
        Ok(flagged) if flagged.is_empty() => Ok(intro.name),
        Err(JoinError::Impersonates) => Err(No(SpaceRefused::Impersonates)),
        Err(JoinError::NameChanged) => Err(No(SpaceRefused::NameChanged)),
        Ok(_) | Err(_) => Err(No(SpaceRefused::NameBlocked)),
    }
}

/// Checks the name of a space or a group. It can mention Narrators, but not pass for the instance's team.
pub(crate) async fn check_place_name(
    state: &AppState,
    tx: &mut TenantTx,
    policy: &Policy,
    audience: Audience,
    given: &str,
) -> Result<String, No> {
    let name = tidy(given);
    if !name.chars().any(char::is_alphanumeric)
        || name.chars().count() > MAX_SPACE_NAME
        || !identity::showable(&name)
    {
        return Err(No(SpaceRefused::BadName));
    }
    let verdict = state.names.name(&name, policy.name_rules(audience), true);
    if verdict == Verdict::Allow || names::is_allowed(tx, &state.tenant.id, &name).await? {
        return Ok(name);
    }
    Err(No(if verdict == Verdict::Impersonates {
        SpaceRefused::Impersonates
    } else {
        SpaceRefused::NameBlocked
    }))
}

/// `GET /api/spaces`.
async fn mine(State(state): State<AppState>, SignedIn(me): SignedIn) -> Result<Json<MySpaces>, No> {
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    let spaces = members::spaces_of(&mut tx, tenant, me).await?;
    let most = state.limits.spaces_an_account;
    let cant_make = match members::may_make(&mut tx, tenant, me, most).await {
        Ok(()) => None,
        Err(SpaceError::Refused(why)) => Some(No::from(why).0),
        Err(SpaceError::Sqlx(error)) => return Err(error.into()),
    };
    tx.commit().await?;
    Ok(Json(MySpaces { spaces, cant_make }))
}

/// `POST /api/spaces`.
async fn make(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Json(asked): Json<MakingSpace>,
) -> Result<(StatusCode, Json<SpaceEntered>), No> {
    let tenant = &state.tenant.id;
    let policy = state.rules.read().await.map_err(unavailable)?;
    if !policy.settings().audiences.offers(asked.audience) {
        return Err(No(SpaceRefused::BadAudience));
    }
    let mut tx = begin(&state).await?;
    let_in(&state, &mut tx, &policy, me, (asked.audience, None)).await?;
    members::may_make(&mut tx, tenant, me, state.limits.spaces_an_account).await?;
    let name = check_place_name(&state, &mut tx, &policy, asked.audience, &asked.name).await?;
    let called = check_name(&state, &mut tx, &policy, asked.audience, me, &asked.called).await?;
    let new = members::NewSpace {
        name: &name,
        audience: asked.audience,
        owner: me,
        called: &called,
    };
    let made = members::make_space(&mut tx, tenant, new).await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(SpaceEntered {
            space: made.0,
            group: None,
        }),
    ))
}

/// The rooms in a place that have someone in them now, for someone who may take part there. An empty one
/// is left for the people whose room it was, who have its link.
pub(super) async fn open_rooms(
    state: &AppState,
    tx: &mut TenantTx,
    me: Uuid,
    place: Place,
) -> Result<Vec<RoomInPlace>, No> {
    let found = rooms_in(tx, &state.tenant.id, place, me).await?;
    let ids: Vec<_> = found.iter().map(|room| room.id.clone()).collect();
    let used = state.rooms.with_people(&ids).await;
    let open = found.into_iter().filter(|room| used.contains(&room.id));
    Ok(open.map(RoomInPlace::from).collect())
}

/// Who a space and its groups are for. It asks for one audience, which the instance may have stopped offering since.
pub(crate) fn audience_of(policy: &Policy) -> Option<Audience> {
    let offered = Vec::from(policy.settings().audiences);
    offered.first().copied()
}

/// Someone's access to a place, if they can see it. Whoever is banned from it is told so, as they were when it
/// was done.
pub(super) fn seen(access: Option<Access>) -> Result<Access, No> {
    let access = access.ok_or(No(SpaceRefused::NotFound))?;
    if access.may(Permission::TakePart) {
        return Ok(access);
    }
    Err(No(kept_out(&access).unwrap_or(SpaceRefused::NotFound)))
}

/// Why someone in a place, or banned from it, can't come in.
fn kept_out(access: &Access) -> Option<SpaceRefused> {
    let (At::Space(space) | At::Group { space, .. }) = &access.at else {
        return None;
    };
    banned_here(access).or_else(|| {
        let why = access.kept_out.filter(|_| space.member)?;
        Some(match why {
            KeptOut::NotVetted => SpaceRefused::NotVetted,
            KeptOut::NoRole => SpaceRefused::NeedsRole,
        })
    })
}

/// Why someone banned from a place can't come in, if they are.
fn banned_here(access: &Access) -> Option<SpaceRefused> {
    matches!(access.banned, Some(Level::Space | Level::Group)).then_some(SpaceRefused::BannedHere)
}

/// `GET /api/spaces/{space}`: only for its members.
async fn space(
    State(state): State<AppState>,
    SignedIn(account): SignedIn,
    Path(space): Path<Uuid>,
) -> Result<Json<SpaceView>, No> {
    let tenant = &state.tenant.id;
    let (id, place) = (SpaceId(space), Place::Space(SpaceId(space)));
    let policy = state.rules.read_in(place).await?;
    let mut tx = begin(&state).await?;
    let access = seen(store::access(&mut tx, tenant, account, place).await?)?;
    let (name, link) = members::about(&mut tx, tenant, id)
        .await?
        .ok_or(No(SpaceRefused::NotFound))?;
    let me = members::member_of(&mut tx, tenant, id, account)
        .await?
        .ok_or(No(SpaceRefused::NotFound))?;
    let audience = audience_of(&policy).unwrap_or(Audience::Mixed);
    let sees = |band| policy.shows_photos(band, audience);
    let photos = photo::may_see(&mut tx, tenant, account, sees).await?;
    let manages_members = access.may(Permission::ManageMembers);
    let everyone = members::members(&mut tx, tenant, place, photos, manages_members).await?;
    let rooms = open_rooms(&state, &mut tx, account, place).await?;
    let reports = queues::waiting(&mut tx, tenant, &access, account, place).await?;
    let bans = bans::now_in(&mut tx, tenant, &access, place).await?;
    let lists_games = listings::lists_games(&mut tx, tenant, place).await?;
    let in_feed = listings::in_feed_now(&state, &mut tx, place).await?;
    let whom = audience_of(&policy);
    let on_discord = listings::on_discord_now(&state, &mut tx, place, whom).await?;
    let discord_roles = discord_roles::on_now(&state, &mut tx, id).await?;
    let late_hours = listings::late_hours(&mut tx, tenant, SpaceId(space)).await?;
    let recaps = played::of_space(&mut tx, tenant, id).await?;
    let keeps = keeping::of(&mut tx, tenant, id).await?;
    let roles = custom::roles_of(&mut tx, tenant, id).await?;
    let groups = groups::seen_by(&mut tx, tenant, id, account, access.reaches_groups()).await?;
    tx.commit().await?;
    let (games, packs) = state.games.own(id).await.map_err(unavailable)?;
    let gives = SpaceRole::ALL.into_iter().filter(|r| access.may_give(*r));
    Ok(Json(SpaceView {
        id: space,
        name,
        audience: audience_of(&policy),
        me,
        manages_members,
        changes_settings: access.may(Permission::ChangeSettings),
        deletes: access.may(Permission::Delete),
        gives: gives.collect(),
        gives_custom: gives_custom(&access, &roles),
        changes_roles: access.may(Permission::ChangeRoles),
        roles,
        invite: link.filter(|_| manages_members),
        members: everyone,
        reports,
        bans,
        reads_log: access.own_role(Permission::ReadLog).is_some(),
        writes_as_team: access.own_role(Permission::Moderate).is_some(),
        runs_games: access.may(Permission::RunGames),
        opens_rooms: access.may(Permission::RunBeside),
        lists_games,
        in_feed,
        on_discord,
        discord_roles,
        late_hours,
        recaps,
        keeps,
        games,
        packs,
        adds_packs: state.packs.are_in_spaces() && access.may(Permission::AddPacks),
        rooms,
        adds_groups: access.may(Permission::AddGroups),
        groups,
    }))
}

/// The roles the space made that someone can give and take away in a place.
pub(super) fn gives_custom(access: &Access, roles: &PlaceRoles) -> Vec<Uuid> {
    let role = |view: &CustomRoleView| custom::CustomRole {
        id: view.id,
        can: view.can.clone(),
    };
    let gives = roles.custom.iter().map(role);
    let gives = gives.filter(|role| access.may_give_custom(role));
    gives.map(|role| role.id).collect()
}

/// Locks a place for a change that takes `permission`. Someone who isn't in it isn't told it's there.
pub(crate) async fn allowed(
    state: &AppState,
    tx: &mut TenantTx,
    who: Uuid,
    place: Place,
    permission: Permission,
) -> Result<Access, No> {
    let access = store::locked_access(tx, &state.tenant.id, who, place).await?;
    if access.may(permission) {
        Ok(access)
    } else if access.may(Permission::TakePart) {
        Err(No(SpaceRefused::NotAllowed))
    } else {
        Err(No(SpaceRefused::NotFound))
    }
}

/// Renames a place, for someone who may.
pub(super) async fn rename_place(
    state: &AppState,
    me: Uuid,
    place: Place,
    name: &str,
) -> Result<StatusCode, No> {
    let policy = state.rules.read_in(place).await?;
    let audience = audience_of(&policy).unwrap_or(Audience::Mixed);
    let mut tx = begin(state).await?;
    let access = allowed(state, &mut tx, me, place, Permission::ChangeSettings).await?;
    let name = check_place_name(state, &mut tx, &policy, audience, name).await?;
    store::rename(&mut tx, &state.tenant.id, me, &access, place, &name).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/spaces/{space}/name`.
async fn rename(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(asked): Json<Naming>,
) -> Result<StatusCode, No> {
    rename_place(&state, me, Place::Space(SpaceId(space)), &asked.name).await
}

/// `POST /api/spaces/{space}/me`: changes what they're called there.
async fn rename_me(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(asked): Json<Naming>,
) -> Result<StatusCode, No> {
    let space = SpaceId(space);
    let policy = state.rules.read_in(Place::Space(space)).await?;
    let audience = audience_of(&policy).unwrap_or(Audience::Mixed);
    let mut tx = begin(&state).await?;
    allowed(
        &state,
        &mut tx,
        me,
        Place::Space(space),
        Permission::TakePart,
    )
    .await?;
    let called = check_name(&state, &mut tx, &policy, audience, me, &asked.name).await?;
    members::rename_member(&mut tx, &state.tenant.id, space, me, &called).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Makes a new link into a place, or stops there being one, for someone who may.
pub(super) async fn invite_to(
    state: &AppState,
    me: Uuid,
    place: Place,
    asked: Inviting,
) -> Result<StatusCode, No> {
    let link = asked.open.then(Token::random).transpose();
    let link = link.map_err(unavailable)?;
    let mut tx = begin(state).await?;
    allowed(state, &mut tx, me, place, Permission::ManageMembers).await?;
    if let Place::Group(group) = place {
        let about = groups::about(&mut tx, &state.tenant.id, group).await?;
        // Anyone in the space can join an open one, so there's no link to have.
        if link.is_some() && about.is_none_or(|about| about.joining == Joining::Open) {
            return Err(No(SpaceRefused::NotAllowed));
        }
    }
    members::set_invite(&mut tx, &state.tenant.id, place, link.as_ref()).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/spaces/{space}/invite`.
async fn invite(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(asked): Json<Inviting>,
) -> Result<StatusCode, No> {
    invite_to(&state, me, Place::Space(SpaceId(space)), asked).await
}

/// The account behind one of the space's members, for someone who can see who's in the place.
pub(super) async fn whom(
    state: &AppState,
    tx: &mut TenantTx,
    me: Uuid,
    place: Place,
    member: Uuid,
) -> Result<Uuid, No> {
    allowed(state, tx, me, place, Permission::TakePart).await?;
    let tenant = &state.tenant.id;
    let space = store::space_of(tx, tenant, place)
        .await?
        .ok_or(No(SpaceRefused::NotFound))?;
    members::account_of(tx, tenant, space, member)
        .await?
        .ok_or(No(SpaceRefused::NotAMember))
}

/// Gives someone a role in a place, or takes it away.
pub(super) async fn give_role_in(
    state: &AppState,
    me: Uuid,
    place: Place,
    asked: GivingRole,
) -> Result<StatusCode, No> {
    let mut tx = begin(state).await?;
    let whom = whom(state, &mut tx, me, place, asked.member).await?;
    let change = if asked.has {
        RoleChange::Give(asked.role)
    } else {
        RoleChange::Take(asked.role)
    };
    store::change_role(&mut tx, &state.tenant.id, me, place, whom, change).await?;
    tx.commit().await?;
    state.rooms.check_teens_only(Some(whom)).await;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/spaces/{space}/roles`.
async fn give_role(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(asked): Json<GivingRole>,
) -> Result<StatusCode, No> {
    give_role_in(&state, me, Place::Space(SpaceId(space)), asked).await
}

/// Takes someone out of a place.
pub(super) async fn remove_from(
    state: &AppState,
    me: Uuid,
    place: Place,
    asked: RemovingMember,
) -> Result<StatusCode, No> {
    let mut tx = begin(state).await?;
    let whom = whom(state, &mut tx, me, place, asked.member).await?;
    store::remove_member(&mut tx, &state.tenant.id, me, place, whom).await?;
    tx.commit().await?;
    state.rooms.check_teens_only(Some(whom)).await;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/spaces/{space}/remove`.
async fn remove(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(asked): Json<RemovingMember>,
) -> Result<StatusCode, No> {
    remove_from(&state, me, Place::Space(SpaceId(space)), asked).await
}

/// Leaves a place.
pub(super) async fn leave_from(state: &AppState, me: Uuid, place: Place) -> Result<StatusCode, No> {
    let mut tx = begin(state).await?;
    let left = store::remove_member(&mut tx, &state.tenant.id, me, place, me).await;
    left.map_err(|error| match error {
        SpaceError::Refused(Refused::NotAMember) => No(SpaceRefused::NotFound),
        error => error.into(),
    })?;
    tx.commit().await?;
    state.rooms.check_teens_only(Some(me)).await;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/spaces/{space}/leave`.
async fn leave(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
) -> Result<StatusCode, No> {
    leave_from(&state, me, Place::Space(SpaceId(space))).await
}

/// Deletes a place, for someone who may.
pub(super) async fn delete_place(
    state: &AppState,
    me: Uuid,
    place: Place,
) -> Result<StatusCode, No> {
    let mut tx = begin(state).await?;
    let access = allowed(state, &mut tx, me, place, Permission::Delete).await?;
    let rooms = delete_in(&mut tx, &state.tenant.id, place).await?;
    store::delete(&mut tx, &state.tenant.id, me, &access, place).await?;
    queues::sweep(&mut tx, &state.tenant.id).await?;
    tx.commit().await?;
    state.rooms.end(&rooms).await;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/spaces/{space}/delete`: for good, with its groups.
async fn delete(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
) -> Result<StatusCode, No> {
    delete_place(&state, me, Place::Space(SpaceId(space))).await
}

/// Where a link leads.
async fn follow(state: &AppState, tx: &mut TenantTx, invite: &str) -> Result<Place, No> {
    let invite = Token::parse(invite).ok_or(No(SpaceRefused::NotFound))?;
    members::invited(tx, &state.tenant.id, &invite)
        .await?
        .ok_or(No(SpaceRefused::NotFound))
}

/// `GET /api/invites/{invite}`. Someone who isn't in a group's space is told only that they aren't.
async fn invited(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(invite): Path<String>,
) -> Result<Json<InviteView>, No> {
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    let place = follow(&state, &mut tx, &invite).await?;
    let gone = No(SpaceRefused::NotFound);
    let access = store::access(&mut tx, tenant, me, place)
        .await?
        .ok_or(gone)?;
    let view = match (place, &access.at) {
        (Place::Group(id), At::Group { space, group }) => {
            if !space.member {
                return Err(No(SpaceRefused::NotInSpace));
            }
            let about = groups::about(&mut tx, tenant, id).await?.ok_or(gone)?;
            InviteView {
                space: about.space.0,
                name: about.space_name,
                group: Some(InvitedGroup {
                    id: id.0,
                    name: about.name,
                }),
                joined: group.member,
            }
        }
        (Place::Space(id), At::Space(space)) => InviteView {
            space: id.0,
            name: members::about(&mut tx, tenant, id).await?.ok_or(gone)?.0,
            group: None,
            joined: space.member,
        },
        _ => return Err(gone),
    };
    tx.commit().await?;
    Ok(Json(view))
}

/// Puts someone who's in the space in one of its groups, if the rules let them. The space is locked.
pub(super) async fn enter_group(
    state: &AppState,
    tx: &mut TenantTx,
    policy: &Policy,
    me: Uuid,
    access: &Access,
    group: GroupId,
) -> Result<(), No> {
    let audience = audience_of(policy).ok_or(No(SpaceRefused::KeptOut))?;
    let_in(state, tx, policy, me, (audience, Some(Place::Group(group)))).await?;
    if let Some(why) = kept_out(access) {
        return Err(No(why));
    }
    if !store::join_group(tx, &state.tenant.id, group, me).await? {
        return Err(No(SpaceRefused::KeptOut));
    }
    Ok(())
}

/// `POST /api/invites/{invite}`: joins the space or the group it leads to.
async fn join(
    State(state): State<AppState>,
    client: ClientAddress,
    SignedIn(me): SignedIn,
    Path(invite): Path<String>,
    Json(asked): Json<FollowingInvite>,
) -> Result<Json<SpaceEntered>, No> {
    let tenant = &state.tenant.id;
    // Counted before the link is looked for, so trying links is limited too.
    if !limits::spend(&state, client, Limited::Join)
        .await
        .map_err(unavailable)?
    {
        return Err(No(SpaceRefused::TooMany));
    }
    let mut tx = begin(&state).await?;
    let place = follow(&state, &mut tx, &invite).await?;
    tx.commit().await?;
    let policy = state.rules.read_in(place).await?;

    let mut tx = begin(&state).await?;
    let access = store::locked_access(&mut tx, tenant, me, place).await?;
    // The link may have been changed while the rules were read.
    if follow(&state, &mut tx, &invite).await? != place {
        return Err(No(SpaceRefused::KeptOut));
    }
    let entered = match (place, &access.at) {
        (Place::Group(group), At::Group { space, .. }) => {
            if !space.member {
                return Err(No(SpaceRefused::NotInSpace));
            }
            enter_group(&state, &mut tx, &policy, me, &access, group).await?;
            Some(group.0)
        }
        (Place::Space(space), _) => {
            let audience = audience_of(&policy).ok_or(No(SpaceRefused::KeptOut))?;
            if let Some(why) = banned_here(&access) {
                return Err(No(why));
            }
            let_in(&state, &mut tx, &policy, me, (audience, Some(place))).await?;
            let name = asked.name.as_deref().unwrap_or_default();
            let called = check_name(&state, &mut tx, &policy, audience, me, name).await?;
            members::join_space(&mut tx, tenant, space, me, &called).await?;
            None
        }
        _ => return Err(No(SpaceRefused::NotFound)),
    };
    let space = store::space_of(&mut tx, tenant, place)
        .await?
        .ok_or(No(SpaceRefused::NotFound))?;
    tx.commit().await?;
    Ok(Json(SpaceEntered {
        space: space.0,
        group: entered,
    }))
}
