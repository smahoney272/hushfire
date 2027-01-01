//! The team's side of moderation over HTTP: the queue, cases, actions and appeals.
//!
//! Every request is from a [`Moderator`], or a [`Handler`] who is one to the case asked for. What they may
//! see and do is checked here and in [`cases`], and everything that decides something is in the audit log.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use uuid::Uuid;

use super::actions::{self, Parties};
use super::audit::NewEntry;
use super::cases::{self, Case, Which};
use super::protocol::{
    Acting, AllowingName, Because, CaseView, CheckedName, Deciding, Desk, FullRecord, Holding,
    KnownNames, ModerationRefusal, ModerationRefused, Statement,
};
use super::store::{self, NewAction};
use super::who::{Handler, Moderator, account_error};
use super::{Audited, Measure, MeasureKind, Role, Scope, Seconds, Someone};
use super::{Status, appeals, audit, handover, photos, queues, team};
use crate::account::{age, email_addresses, notify, profile};
use crate::db::{self, TenantTx};
use crate::kept::published;
use crate::listings::reports as listings;
use crate::listings::{hosts, templates};
use crate::mail::{Letter, Why};
use crate::names::store::{self as names, Checked, Decision};
use crate::packs::taking;
use crate::played::notes;
use crate::room::protocol::{Introduction, Words};
use crate::room::store::{chat, voice};
use crate::room::{self, Record};
use crate::spaces::store::find;
use crate::{AppState, tenant::TenantId};

/// Why a moderation request failed, as the app is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModerationError(pub ModerationRefused);

impl IntoResponse for ModerationError {
    fn into_response(self) -> Response {
        let status = match self.0 {
            ModerationRefused::SignedOut => StatusCode::UNAUTHORIZED,
            ModerationRefused::NotAllowed | ModerationRefused::WrongOrigin => StatusCode::FORBIDDEN,
            ModerationRefused::NotFound | ModerationRefused::Gone => StatusCode::NOT_FOUND,
            ModerationRefused::NotOffered
            | ModerationRefused::NoReason
            | ModerationRefused::NotYet
            | ModerationRefused::TooLong => StatusCode::BAD_REQUEST,
            ModerationRefused::NotYours
            | ModerationRefused::Settled
            | ModerationRefused::StillPlaying
            | ModerationRefused::SomeoneElse
            | ModerationRefused::TooLate
            | ModerationRefused::AlreadyAppealed => StatusCode::CONFLICT,
            ModerationRefused::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        };
        (status, Json(ModerationRefusal { reason: self.0 })).into_response()
    }
}

pub(crate) const fn no(reason: ModerationRefused) -> ModerationError {
    ModerationError(reason)
}

pub(crate) fn unavailable(error: impl std::fmt::Display) -> ModerationError {
    tracing::error!(%error, "a moderation request failed");
    no(ModerationRefused::Unavailable)
}

/// Words that say something and aren't too long.
pub(crate) fn said(words: &Words, most: usize) -> Result<&str, ModerationError> {
    let text = words.0.trim();
    if text.is_empty() {
        return Err(no(ModerationRefused::NoReason));
    }
    if text.chars().count() > most {
        return Err(no(ModerationRefused::TooLong));
    }
    Ok(text)
}

pub(super) type Answer<T> = Result<Json<T>, ModerationError>;

/// `GET /api/moderation`: what's waiting.
///
/// # Errors
///
/// Refuses anyone outside the team.
pub async fn desk(State(state): State<AppState>, me: Moderator) -> Answer<Desk> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let cases = cases::queue(&mut tx, tenant, me.account, Which::Instance).await;
    let elsewhere = cases::queue(&mut tx, tenant, me.account, Which::Places).await;
    let held = match me.role {
        Role::Operator => cases::held(&mut tx, tenant, me.account).await,
        _ => Ok(Vec::new()),
    };
    let appeals = appeals::queue(&mut tx, tenant, me.account, Which::Instance).await;
    let ages = age::waiting(&mut tx, tenant, me.account).await;
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(Desk {
        role: me.role,
        cases: cases.map_err(unavailable)?,
        elsewhere: elsewhere.map_err(unavailable)?,
        held: held.map_err(unavailable)?,
        appeals: appeals.map_err(unavailable)?,
        ages: ages.map_err(unavailable)?,
    }))
}

/// A case someone may handle, and who they are to it.
pub(super) async fn found(
    tx: &mut TenantTx,
    tenant: &TenantId,
    who: Handler,
    id: Uuid,
) -> Result<(Moderator, Case), ModerationError> {
    let gone = no(ModerationRefused::NotFound);
    let case = cases::case(tx, tenant, who.account, id)
        .await
        .map_err(unavailable)?
        .ok_or(gone)?;
    let me = who
        .over(tx, tenant, &case.scope)
        .await
        .map_err(unavailable)?
        .ok_or(gone)?;
    Ok((me, case))
}

/// A case someone has claimed and nobody has closed.
pub(super) async fn claimed(
    tx: &mut TenantTx,
    tenant: &TenantId,
    who: Handler,
    id: Uuid,
) -> Result<(Moderator, Case), ModerationError> {
    let (me, case) = found(tx, tenant, who, id).await?;
    match case.row.status {
        Status::Closed => Err(no(ModerationRefused::Settled)),
        Status::Claimed if case.row.mine => Ok((me, case)),
        Status::Claimed | Status::Open => Err(no(ModerationRefused::NotYours)),
    }
}

/// What a case has that something can be done about.
struct Found {
    /// What whoever it's about goes by now, if they're still in the room.
    called: Option<Introduction>,
    /// Whether there's a photo to take down.
    photo: bool,
    /// The reported messages that are still up.
    messages: Vec<Uuid>,
    /// The reported pack, by its fingerprint, unless it's been taken down.
    pack: Option<String>,
    /// The reported listing, unless it's been hidden or its game has started.
    listing: Option<Uuid>,
    /// What the reported listing's host wrote about themselves, unless it's been hidden.
    host: Option<Uuid>,
    /// The reported setup, template or note, unless it's been hidden.
    setup: Option<Uuid>,
    /// Whether whoever it's about has come into the room's voice.
    voice: bool,
}

/// The published setup, listing's template or Narrator's note a case is about, if it's still shown.
async fn published_in(
    tx: &mut TenantTx,
    tenant: &TenantId,
    case: Uuid,
) -> Result<Option<Uuid>, sqlx::Error> {
    match published::to_hide(tx, tenant, case).await? {
        Some(setup) => Ok(Some(setup)),
        None => match templates::to_hide(tx, tenant, case).await? {
            Some(template) => Ok(Some(template)),
            None => notes::to_hide(tx, tenant, case).await,
        },
    }
}

async fn found_in(
    tx: &mut TenantTx,
    tenant: &TenantId,
    case: &Case,
) -> Result<Found, ModerationError> {
    let id = case.row.id;
    Ok(Found {
        called: called(tx, tenant, case).await?,
        photo: photos::to_take(tx, tenant, id).await.map_err(unavailable)?,
        messages: chat::reported(tx, tenant, id).await.map_err(unavailable)?,
        pack: taking::to_take(tx, tenant, id).await.map_err(unavailable)?,
        listing: listings::to_hide(tx, tenant, id)
            .await
            .map_err(unavailable)?,
        host: hosts::to_hide(tx, tenant, id).await.map_err(unavailable)?,
        setup: published_in(tx, tenant, id).await.map_err(unavailable)?,
        voice: match (&case.room, case.subject) {
            (Some((room, _)), Some(who)) => voice::has_used(tx, tenant, room, who)
                .await
                .map_err(unavailable)?,
            _ => false,
        },
    })
}

/// What can be done in a case. Other content joins these with the work that brings them. Taking a name or
/// a pack counts across the instance, so it's its team's. A ban or a mute is for the place they act for.
fn measures(me: Moderator, case: &Case, found: &Found) -> Vec<MeasureKind> {
    let mut kinds = vec![MeasureKind::Note];
    let account = matches!(case.subject, Some(Someone::Account(_)));
    let here = case.live.is_some() && case.subject.is_some();
    if account || here {
        kinds.push(MeasureKind::Warning);
    }
    if !found.messages.is_empty() {
        kinds.push(MeasureKind::RemoveMessage);
    }
    if found.listing.is_some() {
        kinds.push(MeasureKind::HideListing);
    }
    if found.host.is_some() {
        kinds.push(MeasureKind::HideHost);
    }
    if me.place.is_none() && found.setup.is_some() {
        kinds.push(MeasureKind::HideSetup);
    }
    if account || here {
        kinds.push(MeasureKind::MuteChat);
        if found.voice {
            kinds.push(MeasureKind::MuteVoice);
        }
    }
    if me.place.is_none() && found.called.is_some() {
        kinds.push(MeasureKind::ForceRename);
    }
    if me.place.is_none() && account && found.photo {
        kinds.push(MeasureKind::RemovePhoto);
    }
    if me.place.is_none() && found.pack.is_some() {
        kinds.push(MeasureKind::UnpublishPack);
    }
    if here && found.voice {
        kinds.push(MeasureKind::RemoveVoice);
    }
    if here {
        kinds.push(MeasureKind::RemoveFromGame);
    }
    if case.live == Some(false) {
        kinds.push(MeasureKind::LockRoom);
    }
    if account {
        kinds.push(MeasureKind::Ban);
    }
    kinds
}

/// What whoever a case is about goes by in its room, if they're still in it.
async fn called(
    tx: &mut TenantTx,
    tenant: &TenantId,
    case: &Case,
) -> Result<Option<Introduction>, ModerationError> {
    match (&case.room, case.subject) {
        (Some((room, _)), Some(who)) => room::store::called_now(tx, tenant, room, who)
            .await
            .map_err(unavailable),
        _ => Ok(None),
    }
}

/// What the name check found, if that's what a case is about.
fn checked(case: &Case) -> Option<Checked> {
    let mut reports = case.reports.iter();
    reports.find_map(|report| Checked::read(&report.evidence))
}

pub(super) async fn view(
    tx: &mut TenantTx,
    tenant: &TenantId,
    who: Handler,
    id: Uuid,
) -> Result<CaseView, ModerationError> {
    let (me, case) = found(tx, tenant, who, id).await?;
    let history = cases::history(tx, tenant, &case, me)
        .await
        .map_err(unavailable)?;
    let (others, dismissed) = cases::others(tx, tenant, &case, me)
        .await
        .map_err(unavailable)?;
    let (measures, messages) = if case.row.mine && case.row.status == Status::Claimed {
        let found = found_in(tx, tenant, &case).await?;
        (measures(me, &case, &found), found.messages)
    } else {
        (Vec::new(), Vec::new())
    };
    let name = match checked(&case) {
        Some(checked) => Some(CheckedName {
            allowed: names::is_allowed(tx, tenant, &checked.text)
                .await
                .map_err(unavailable)?,
            checked,
        }),
        None => None,
    };
    let referrals = match who.team {
        Some(Role::Operator) => Some(
            handover::referrals(tx, tenant, id)
                .await
                .map_err(unavailable)?,
        ),
        _ => None,
    };
    Ok(CaseView {
        referrals,
        name,
        measures,
        messages,
        acting_for: me.place.and(case.row.place.clone()),
        row: case.row,
        reports: case.reports,
        room: case.room.map(|(room, _)| room),
        history,
        others,
        dismissed,
        // Whoever acts for a place isn't told that a case is kept, such as for the police.
        hold: case.hold && who.team.is_some(),
        decision: case.decision,
    })
}

async fn log_read(
    tx: &mut TenantTx,
    tenant: &TenantId,
    me: Moderator,
    id: Uuid,
) -> Result<(), ModerationError> {
    let entry = cases::about(id, me, Audited::EvidenceRead, None, None);
    audit::log(tx, tenant, &entry).await.map_err(unavailable)
}

/// `GET /api/moderation/cases/{case}`: a case with its evidence. That it was read is logged.
///
/// # Errors
///
/// Refuses a case that isn't there or that they may not handle, without saying which.
pub async fn case(
    State(state): State<AppState>,
    who: Handler,
    Path(id): Path<Uuid>,
) -> Answer<CaseView> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let (me, _) = found(&mut tx, tenant, who, id).await?;
    let view = view(&mut tx, tenant, who, id).await?;
    log_read(&mut tx, tenant, me, id).await?;
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(view))
}

/// `POST /api/moderation/cases/{case}/claim`: takes a case nobody has. An operator can take one
/// over from someone else, and so can an admin of the place it's in. One the instance's team takes from a
/// space or a group is the instance's from then on. The answer has the evidence, so that it was read is logged.
///
/// # Errors
///
/// Refuses a closed case, and a moderator taking someone else's.
pub async fn claim(
    State(state): State<AppState>,
    who: Handler,
    Path(id): Path<Uuid>,
) -> Answer<CaseView> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let (me, case) = found(&mut tx, tenant, who, id).await?;
    let row = case.row;
    match row.status {
        Status::Closed => return Err(no(ModerationRefused::Settled)),
        Status::Claimed if !row.mine && !matches!(me.role, Role::Operator | Role::Admin) => {
            return Err(no(ModerationRefused::NotYours));
        }
        Status::Claimed | Status::Open => {}
    }
    if me.place.is_none() && case.scope != Scope::Instance {
        let queues = (&case.scope, &Scope::Instance);
        queues::move_up(&mut tx, tenant, id, queues, me.actor(), None)
            .await
            .map_err(unavailable)?;
    }
    cases::give(&mut tx, tenant, id, Some(me.account))
        .await
        .map_err(unavailable)?;
    log_read(&mut tx, tenant, me, id).await?;
    let view = view(&mut tx, tenant, who, id).await?;
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(view))
}

/// `POST /api/moderation/cases/{case}/release`: gives back a case they claimed.
///
/// # Errors
///
/// Refuses a case that isn't theirs.
pub async fn release(
    State(state): State<AppState>,
    who: Handler,
    Path(id): Path<Uuid>,
) -> Answer<CaseView> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    claimed(&mut tx, tenant, who, id).await?;
    cases::give(&mut tx, tenant, id, None)
        .await
        .map_err(unavailable)?;
    let view = view(&mut tx, tenant, who, id).await?;
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(view))
}

/// `POST /api/moderation/cases/{case}/actions`: does something about a case they've claimed.
/// Whoever it's done to is told at once, but for a note.
///
/// # Errors
///
/// Refuses anything that isn't offered in the case, and a moderator acting on someone in the team.
pub async fn act(
    State(state): State<AppState>,
    who: Handler,
    Path(id): Path<Uuid>,
    Json(given): Json<Acting>,
) -> Answer<CaseView> {
    let reason = said(&given.reason, Because::MOST)?.to_owned();
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let (me, case) = claimed(&mut tx, tenant, who, id).await?;
    let found = found_in(&mut tx, tenant, &case).await?;
    if !measures(me, &case, &found).contains(&given.kind) {
        return Err(no(ModerationRefused::NotOffered));
    }
    if let Some(Someone::Account(whom)) = case.subject
        && given.kind != MeasureKind::Note
    {
        may_touch(&mut tx, tenant, me, whom).await?;
    }
    let action = new_action(me, &case, &given, found, reason)?;
    let done = carry_out(&mut tx, tenant, &action).await?;
    let view = view(&mut tx, tenant, who, id).await?;
    tx.commit().await.map_err(unavailable)?;
    done.tell(&state, &action.reason).await;
    Ok(Json(view))
}

/// An action that was taken, and who has to hear of it once it's kept.
pub(super) struct Done {
    action: Uuid,
    rooms: Vec<String>,
    addresses: Vec<String>,
}

impl Done {
    /// Tells the rooms it changes, and whoever it was done to.
    pub(super) async fn tell(self, state: &AppState, reason: &str) {
        // So this server's list of games is right for the next app that asks.
        if let Err(error) = state.packs.catalog().await {
            tracing::error!(%error, "the games couldn't be read again");
        }
        state.rooms.refresh_all(&self.rooms).await;
        let name = &state.tenant.settings.identity.name;
        let subject = format!("About your {name} account");
        tell(state, &self.addresses, &subject, reason, self.action).await;
    }
}

/// Takes an action, with what it changes in a room.
pub(super) async fn carry_out(
    tx: &mut TenantTx,
    tenant: &TenantId,
    action: &NewAction,
) -> Result<Done, ModerationError> {
    let kind = action.measure.kind();
    let taken = store::act(tx, tenant, action).await.map_err(unavailable)?;
    if let (MeasureKind::LockRoom, Scope::Room(room)) = (kind, &action.scope) {
        room::store::lock_down(tx, tenant, room)
            .await
            .map_err(unavailable)?;
    }
    if kind == MeasureKind::ForceRename {
        room::store::take_name(tx, tenant, taken)
            .await
            .map_err(unavailable)?;
        profile::take_name(tx, tenant, taken)
            .await
            .map_err(unavailable)?;
    }
    if kind == MeasureKind::RemovePhoto {
        photos::take_down(tx, tenant, taken)
            .await
            .map_err(unavailable)?;
    }
    if kind == MeasureKind::HideListing {
        listings::hide(tx, tenant, taken)
            .await
            .map_err(unavailable)?;
    }
    if kind == MeasureKind::HideHost {
        hosts::hide(tx, tenant, taken).await.map_err(unavailable)?;
    }
    if kind == MeasureKind::HideSetup {
        templates::hide(tx, tenant, taken)
            .await
            .map_err(unavailable)?;
        published::hide(tx, tenant, taken)
            .await
            .map_err(unavailable)?;
        notes::hide(tx, tenant, taken).await.map_err(unavailable)?;
    }
    if kind == MeasureKind::RemoveMessage {
        chat::take_down(tx, tenant, taken)
            .await
            .map_err(unavailable)?;
    }
    let mut rooms = actions::rooms_touched(tx, tenant, taken)
        .await
        .map_err(unavailable)?;
    if let Measure::UnpublishPack(pack) = &action.measure {
        let playing = taking::take_down(tx, tenant, (pack, taken), action.by, &action.reason).await;
        rooms.extend(playing.map_err(unavailable)?);
    }
    let addresses = match action.subject {
        Some(Someone::Account(whom)) if kind != MeasureKind::Note => {
            email_addresses(tx, tenant, whom)
                .await
                .map_err(account_error)?
        }
        _ => Vec::new(),
    };
    Ok(Done {
        action: taken,
        rooms,
        addresses,
    })
}

/// Only an operator can do anything to someone in the team. Whoever moderates a place can't to anyone who
/// deals with its reports too: that's for the level above.
pub(super) async fn may_touch(
    tx: &mut TenantTx,
    tenant: &TenantId,
    me: Moderator,
    whom: Uuid,
) -> Result<(), ModerationError> {
    let ours = match me.place {
        Some(place) => queues::moderates(tx, tenant, whom, place).await,
        None if me.role == Role::Operator => Ok(false),
        None => team::has(tx, tenant, whom).await,
    };
    if ours.map_err(unavailable)? {
        return Err(no(ModerationRefused::NotAllowed));
    }
    Ok(())
}

/// The longest something with an end can last, in days.
const MOST_DAYS: u16 = 3650;

fn lasting(days: u16) -> Result<Seconds, ModerationError> {
    match days {
        1..=MOST_DAYS => Ok(Seconds(u32::from(days) * 24 * 60 * 60)),
        _ => Err(no(ModerationRefused::NotOffered)),
    }
}

/// A ban for some days, or for good.
pub(super) fn ban(days: Option<u16>) -> Result<Measure, ModerationError> {
    days.map(lasting).transpose().map(Measure::Ban)
}

fn new_action(
    me: Moderator,
    case: &Case,
    given: &Acting,
    found: Found,
    reason: String,
) -> Result<NewAction, ModerationError> {
    let measure = match given.kind {
        MeasureKind::Note => Measure::Note,
        MeasureKind::Warning => Measure::Warning,
        MeasureKind::ForceRename => {
            Measure::ForceRename(found.called.ok_or(no(ModerationRefused::NotOffered))?)
        }
        MeasureKind::MuteChat => {
            let days = given.days.ok_or(no(ModerationRefused::NotOffered))?;
            Measure::MuteChat(lasting(days)?)
        }
        MeasureKind::MuteVoice => {
            let days = given.days.ok_or(no(ModerationRefused::NotOffered))?;
            Measure::MuteVoice(lasting(days)?)
        }
        MeasureKind::RemoveVoice => Measure::RemoveVoice,
        MeasureKind::RemoveMessage => {
            let message = given.message.filter(|m| found.messages.contains(m));
            let message = message.ok_or(no(ModerationRefused::NotOffered))?;
            Measure::RemoveMessage(message.to_string())
        }
        MeasureKind::HideListing => {
            let listing = found.listing.ok_or(no(ModerationRefused::NotOffered))?;
            Measure::HideListing(listing.to_string())
        }
        MeasureKind::HideHost => {
            let host = found.host.ok_or(no(ModerationRefused::NotOffered))?;
            Measure::HideHost(host.to_string())
        }
        MeasureKind::HideSetup => {
            let setup = found.setup.ok_or(no(ModerationRefused::NotOffered))?;
            Measure::HideSetup(setup.to_string())
        }
        MeasureKind::RemoveFromGame => Measure::RemoveFromGame,
        MeasureKind::LockRoom => Measure::LockRoom,
        MeasureKind::RemovePhoto => Measure::RemovePhoto,
        MeasureKind::UnpublishPack => {
            Measure::UnpublishPack(found.pack.ok_or(no(ModerationRefused::NotOffered))?)
        }
        MeasureKind::Ban => ban(given.days)?,
        MeasureKind::ProtectiveHold => return Err(no(ModerationRefused::NotOffered)),
    };
    let guest = matches!(case.subject, Some(Someone::Guest(_)));
    let in_room = guest
        || matches!(
            given.kind,
            MeasureKind::RemoveVoice | MeasureKind::RemoveFromGame | MeasureKind::LockRoom
        );
    let scope = match (in_room, &case.room) {
        (true, Some((room, _))) => Scope::Room(room.clone()),
        (true, None) => return Err(no(ModerationRefused::NotOffered)),
        (false, _) => me.scope(),
    };
    let rule = given.rule.unwrap_or(case.row.category);
    Ok(NewAction {
        report: Some(case.row.id),
        scope,
        acting_for: me.place,
        subject: case.subject.filter(|_| given.kind != MeasureKind::LockRoom),
        rule: (given.kind != MeasureKind::Note).then_some(rule),
        measure,
        by: me.actor(),
        reason,
    })
}

/// Emails someone what was done or decided, with the link to see it all and appeal.
pub(crate) async fn tell(
    state: &AppState,
    addresses: &[String],
    subject: &str,
    reason: &str,
    action: Uuid,
) {
    let Some(site) = &state.accounts.site else {
        return;
    };
    let Ok(link) = site.join(&format!("/decision/{action}")) else {
        return;
    };
    let letter = Letter::new(subject, Why::Account).says(reason).link(
        "What was decided, and how to appeal",
        "See the decision",
        link,
    );
    notify(state, addresses, &letter).await;
}

/// `POST /api/moderation/cases/{case}/name`: lets anyone use the name the check found, or no longer
/// does. Nobody is told: closing the case says what was decided.
///
/// # Errors
///
/// Refuses a case that isn't theirs, or isn't about what the check found.
pub async fn allow_name(
    State(state): State<AppState>,
    me: Moderator,
    Path(id): Path<Uuid>,
    Json(given): Json<AllowingName>,
) -> Answer<CaseView> {
    let reason = said(&given.reason, Because::MOST)?;
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let (_, case) = claimed(&mut tx, tenant, me.into(), id).await?;
    let found = checked(&case).ok_or(no(ModerationRefused::NotOffered))?;
    let decision = Decision {
        allow: given.allow,
        by: me.actor(),
        case: id,
        reason,
    };
    names::allow(&mut tx, tenant, &found.text, decision)
        .await
        .map_err(unavailable)?;
    let view = view(&mut tx, tenant, me.into(), id).await?;
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(view))
}

/// `POST /api/moderation/cases/{case}/close`: closes a case they've claimed, and says what its
/// reporters are told.
///
/// # Errors
///
/// Refuses a case that isn't theirs, and one closed without a word.
pub async fn close(
    State(state): State<AppState>,
    who: Handler,
    Path(id): Path<Uuid>,
    Json(given): Json<Because>,
) -> Answer<CaseView> {
    let told = said(&given.reason, Because::MOST)?;
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let (me, _) = claimed(&mut tx, tenant, who, id).await?;
    cases::close(&mut tx, tenant, id, me, told)
        .await
        .map_err(unavailable)?;
    let view = view(&mut tx, tenant, who, id).await?;
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(view))
}

/// `POST /api/moderation/cases/{case}/hold`: keeps a case whatever its age, such as for the police.
///
/// # Errors
///
/// Refuses anyone but an operator.
pub async fn hold(
    State(state): State<AppState>,
    me: Moderator,
    Path(id): Path<Uuid>,
    Json(given): Json<Holding>,
) -> Answer<CaseView> {
    let reason = said(&given.reason, Because::MOST)?;
    if me.role != Role::Operator {
        return Err(no(ModerationRefused::NotAllowed));
    }
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    found(&mut tx, tenant, me.into(), id).await?;
    cases::hold(&mut tx, tenant, id, me, given.hold, reason)
        .await
        .map_err(unavailable)?;
    let view = view(&mut tx, tenant, me.into(), id).await?;
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(view))
}

/// `POST /api/moderation/cases/{case}/record`: the whole game a case came from, as its Narrator
/// sees it, once it has ended, or at once in an urgent case. The reason is logged.
///
/// # Errors
///
/// Refuses a case that isn't theirs, a game still being played, and one whose room is gone.
pub async fn record(
    State(state): State<AppState>,
    who: Handler,
    Path(id): Path<Uuid>,
    Json(given): Json<Because>,
) -> Answer<FullRecord> {
    let reason = said(&given.reason, Because::MOST)?;
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let (me, case) = claimed(&mut tx, tenant, who, id).await?;
    let Some((room, Some(game))) = case.room else {
        return Err(no(ModerationRefused::Gone));
    };
    let room = room.parse().map_err(|_| no(ModerationRefused::Gone))?;
    let record = state.rooms.record(&room, game, case.row.urgent).await;
    let screen = match record.map_err(unavailable)? {
        Record::Open(screen) => screen,
        Record::Playing => return Err(no(ModerationRefused::StillPlaying)),
        Record::Gone => return Err(no(ModerationRefused::Gone)),
    };
    let entry = cases::about(id, me, Audited::RecordRead, None, Some(reason));
    audit::log(&mut tx, tenant, &entry)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(FullRecord { screen }))
}

/// `POST /api/moderation/cases/{case}/names`: the names whoever a case is about goes by, and those they did.
/// The reason is logged. Only the instance's team can, because a name in one space is nobody's business in
/// another.
///
/// # Errors
///
/// Refuses a case that isn't theirs, and one about nobody with an account.
pub async fn known_names(
    State(state): State<AppState>,
    who: Moderator,
    Path(id): Path<Uuid>,
    Json(given): Json<Because>,
) -> Answer<KnownNames> {
    let reason = said(&given.reason, Because::MOST)?;
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let (me, case) = claimed(&mut tx, tenant, who.into(), id).await?;
    let Some(Someone::Account(whom)) = case.subject else {
        return Err(no(ModerationRefused::NotOffered));
    };
    let names = profile::known_names(&mut tx, tenant, whom)
        .await
        .map_err(unavailable)?;
    let entry = NewEntry {
        target: case.subject,
        ..cases::about(id, me, Audited::NamesRead, None, Some(reason))
    };
    audit::log(&mut tx, tenant, &entry)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(names))
}

/// An action `me` may decide about: not one done to them, or in a case they may not handle.
async fn mine_to_judge(
    tx: &mut TenantTx,
    tenant: &TenantId,
    me: Moderator,
    action: Uuid,
) -> Result<Parties, ModerationError> {
    let parties = actions::parties(tx, tenant, action)
        .await
        .map_err(unavailable)?
        .filter(|p| p.subject != Some(me.account))
        .ok_or(no(ModerationRefused::NotFound))?;
    if let Some(whom) = parties.subject {
        may_touch(tx, tenant, me, whom).await?;
    }
    if let Some(case) = parties.case
        && !cases::may_handle(tx, tenant, me.account, case)
            .await
            .map_err(unavailable)?
    {
        return Err(no(ModerationRefused::NotFound));
    }
    Ok(parties)
}

/// Who someone is to an action they'd end early. Whoever moderates a place can end what was done for it, but
/// nothing the instance's team did.
async fn lifter(
    tx: &mut TenantTx,
    tenant: &TenantId,
    who: Handler,
    action: Uuid,
) -> Result<Moderator, ModerationError> {
    let gone = no(ModerationRefused::NotFound);
    let parties = actions::parties(tx, tenant, action)
        .await
        .map_err(unavailable)?
        .ok_or(gone)?;
    let place = match parties.acting_for {
        Some(place) => find(tx, tenant, place).await.map_err(unavailable)?,
        None => None,
    };
    let scope = place.map_or(Scope::Instance, Scope::from);
    let me = who.over(tx, tenant, &scope).await.map_err(unavailable)?;
    me.ok_or(gone)
}

/// `POST /api/moderation/actions/{action}/lift`: ends an action early.
///
/// # Errors
///
/// Refuses an action that has already ended, or that they may not handle.
pub async fn lift(
    State(state): State<AppState>,
    who: Handler,
    Path(action): Path<Uuid>,
    Json(given): Json<Because>,
) -> Result<StatusCode, ModerationError> {
    let reason = said(&given.reason, Because::MOST)?;
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let me = lifter(&mut tx, tenant, who, action).await?;
    mine_to_judge(&mut tx, tenant, me, action).await?;
    let rooms = actions::undo(&mut tx, tenant, action, me.actor(), reason)
        .await
        .map_err(unavailable)?
        .ok_or(no(ModerationRefused::Settled))?;
    tx.commit().await.map_err(unavailable)?;
    state.rooms.refresh_all(&rooms).await;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/moderation/appeals/{action}`: decides an appeal, for whoever hears it. Someone other than
/// whoever took the action or decided before does, unless the team has nobody else.
///
/// # Errors
///
/// Refuses whoever took the action if someone else could decide, and an appeal that isn't waiting.
pub async fn decide(
    State(state): State<AppState>,
    who: Handler,
    Path(action): Path<Uuid>,
    Json(given): Json<Deciding>,
) -> Result<StatusCode, ModerationError> {
    let reason = said(&given.reason, Because::MOST)?;
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let waiting = appeals::waiting(&mut tx, tenant, action)
        .await
        .map_err(unavailable)?;
    let heard = waiting
        .as_ref()
        .map_or(Scope::Instance, |w| w.heard.clone());
    let me = who
        .over(&mut tx, tenant, &heard)
        .await
        .map_err(unavailable)?
        .ok_or(no(ModerationRefused::NotAllowed))?;
    let parties = mine_to_judge(&mut tx, tenant, me, action).await?;
    let waiting = waiting.ok_or(no(ModerationRefused::Settled))?;
    let involved = [parties.given_by, waiting.decided_before];
    let subject = parties.subject;
    if appeals::someone_else(&mut tx, tenant, me.account, &heard, involved, subject)
        .await
        .map_err(unavailable)?
    {
        return Err(no(ModerationRefused::SomeoneElse));
    }
    let rooms = appeals::decide(&mut tx, tenant, action, me, given.overturn, reason)
        .await
        .map_err(unavailable)?
        .ok_or(no(ModerationRefused::Settled))?;
    let told = match parties.subject {
        Some(whom) => email_addresses(&mut tx, tenant, whom)
            .await
            .map_err(account_error)?,
        None => Vec::new(),
    };
    tx.commit().await.map_err(unavailable)?;
    state.rooms.refresh_all(&rooms).await;
    let name = &state.tenant.settings.identity.name;
    let subject = format!("Your appeal to {name} was decided");
    tell(&state, &told, &subject, reason, action).await;
    Ok(StatusCode::NO_CONTENT)
}

/// A statement, for whoever has its action's id.
pub(super) async fn statement(
    tx: &mut TenantTx,
    tenant: &TenantId,
    action: Uuid,
) -> Result<Statement, ModerationError> {
    actions::statement(tx, tenant, action)
        .await
        .map_err(unavailable)?
        .ok_or(no(ModerationRefused::NotFound))
}
