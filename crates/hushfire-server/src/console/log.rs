//! The audit log, for operators and the auditors they choose, and a space's part of it for its admins
//! ([safety.md section 8](../../../../docs/design/safety.md#8-the-audit-log)).

use std::collections::{BTreeMap, BTreeSet};

use axum::Json;
use axum::extract::{FromRequestParts, Path, Query, State};
use axum::http::request::Parts;
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use super::protocol::{ConsoleRefused, LogEntry, LogPage, LogPerson, LogSays, PlaceLog};
use super::{Refused, no, signed_in, unavailable};
use crate::db::{self, TenantTx};
use crate::moderation::audit::{self, Entry, NewEntry, Reader};
use crate::moderation::{Actor, Audited, Role, Someone, cases, team};
use crate::spaces::store::{access, space_of};
use crate::spaces::{GroupId, Permission, Place, SpaceId, groups, members};
use crate::{AppState, tenant::TenantId};

/// How many entries come at a time.
const PAGE: u16 = 50;

/// Someone who can read the whole log. Extracting it refuses everyone else.
#[derive(Debug, Clone, Copy)]
pub(super) struct LogReader {
    account: Uuid,
    reader: Reader,
}

impl FromRequestParts<AppState> for LogReader {
    type Rejection = Refused;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Refused> {
        let account = signed_in(parts, state).await?;
        let role = team::role(&state.db, &state.tenant.id, account).await;
        let reader = match role.map_err(unavailable)? {
            Some(Role::Operator) => Reader::Operator(account),
            Some(Role::Auditor) => Reader::Auditor(account),
            _ => return Err(no(ConsoleRefused::NotAllowed)),
        };
        Ok(Self { account, reader })
    }
}

/// Whoever is signed in.
#[derive(Debug, Clone, Copy)]
pub(super) struct Account(Uuid);

impl FromRequestParts<AppState> for Account {
    type Rejection = Refused;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Refused> {
        signed_in(parts, state).await.map(Self)
    }
}

/// Where to read from.
#[derive(Debug, Clone, Copy, Deserialize)]
pub(super) struct From {
    /// Only entries before this one.
    before: Option<i64>,
}

/// `GET /api/console/log`: a page of the log, latest first. That they read it goes in it.
///
/// # Errors
///
/// Refuses anyone but an operator or an auditor.
pub(super) async fn log(
    State(state): State<AppState>,
    me: LogReader,
    Query(from): Query<From>,
) -> Result<Json<LogPage>, Refused> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let found = audit::read(&mut tx, tenant, me.reader, None, from.before, PAGE)
        .await
        .map_err(unavailable)?;
    let kept = kept_from(&mut tx, tenant, me.account, &found).await?;
    let team = team::members(&mut tx, tenant).await.map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    let addresses: BTreeMap<Uuid, String> = team
        .into_iter()
        .filter_map(|(account, _, address)| Some((account, address?)))
        .collect();

    Ok(Json(shown(found, |entry| {
        let hidden = entry.report.is_some_and(|case| kept.contains(&case));
        (!hidden).then(|| says(entry, &addresses))
    })))
}

/// `GET /api/spaces/{space}/log`: a page of a space's part of the log, with its groups', latest first.
///
/// # Errors
///
/// Refuses anyone who has no role there that reads it.
pub(super) async fn of_space(
    State(state): State<AppState>,
    Account(me): Account,
    Path(space): Path<Uuid>,
    Query(from): Query<From>,
) -> Result<Json<PlaceLog>, Refused> {
    of_place(&state, me, Place::Space(SpaceId(space)), from).await
}

/// `GET /api/groups/{group}/log`: a page of a group's part of the log, latest first.
///
/// # Errors
///
/// Refuses anyone who has no role there that reads it.
pub(super) async fn of_group(
    State(state): State<AppState>,
    Account(me): Account,
    Path(group): Path<Uuid>,
    Query(from): Query<From>,
) -> Result<Json<PlaceLog>, Refused> {
    of_place(&state, me, Place::Group(GroupId(group)), from).await
}

/// The instance's team reads the whole log instead, which is logged. This isn't.
async fn of_place(
    state: &AppState,
    me: Uuid,
    place: Place,
    from: From,
) -> Result<Json<PlaceLog>, Refused> {
    let tenant = &state.tenant.id;
    let gone = no(ConsoleRefused::NotAllowed);
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let access = access(&mut tx, tenant, me, place).await;
    let role = access
        .map_err(unavailable)?
        .and_then(|access| access.own_role(Permission::ReadLog));
    if role.is_none() {
        return Err(gone);
    }
    let space = space_of(&mut tx, tenant, place)
        .await
        .map_err(unavailable)?
        .ok_or(gone.clone())?;
    let about = cases::named(&mut tx, tenant, place)
        .await
        .map_err(unavailable)?
        .ok_or(gone)?;
    let found = audit::of_place(&mut tx, tenant, place, from.before, PAGE)
        .await
        .map_err(unavailable)?;
    let kept = kept_from(&mut tx, tenant, me, &found).await?;
    let people = found.iter().flat_map(|e| accounts_in(&e.entry)).collect();
    let names = members::names(&mut tx, tenant, space, &people)
        .await
        .map_err(unavailable)?;
    // A group's own log needn't say which group it is.
    let groups = match place {
        Place::Space(space) => groups::names(&mut tx, tenant, space)
            .await
            .map_err(unavailable)?,
        Place::Group(_) => BTreeMap::new(),
    };
    tx.commit().await.map_err(unavailable)?;
    let page = shown(found, |entry| {
        // Nobody's told which moderator did something to them, or that there's a note about them, even once they can read this.
        let about_me = entry.target == Some(Someone::Account(me))
            && !matches!(entry.by, Actor::Person(Someone::Account(by), _) if by == me)
            && matches!(
                entry.action,
                Audited::ActionTaken
                    | Audited::ActionLifted
                    | Audited::AppealDecided
                    | Audited::AppealMoved
                    | Audited::MemberNoted
                    | Audited::MemberNoteRemoved
            );
        let hidden = about_me || entry.report.is_some_and(|case| kept.contains(&case));
        (!hidden).then(|| says_in_place(entry, &names, &groups))
    });
    Ok(Json(PlaceLog {
        name: about.name,
        group: about.group,
        page,
    }))
}

/// The accounts an entry names.
fn accounts_in(entry: &NewEntry) -> impl Iterator<Item = Uuid> {
    let by = match entry.by {
        Actor::Person(someone, _) => Some(someone),
        Actor::System => None,
    };
    [by, entry.target]
        .into_iter()
        .flatten()
        .filter_map(|who| match who {
            Someone::Account(account) => Some(account),
            Someone::Guest(_) => None,
        })
}

/// What an entry says to whoever runs a space. People are who they are there, and never an account's id.
fn says_in_place(
    entry: NewEntry,
    names: &BTreeMap<Uuid, String>,
    groups: &BTreeMap<Uuid, String>,
) -> LogSays {
    let group = Place::of(&entry.scope).and_then(|place| groups.get(&place.id()).cloned());
    let mut told = says(entry, &BTreeMap::new());
    told.group = group;
    for person in [&mut told.by, &mut told.target].into_iter().flatten() {
        let account = person.account.take();
        person.name = account.and_then(|account| names.get(&account).cloned());
    }
    // Which space a deleted group was in is how this found it.
    if let Some(Value::Object(before)) = &mut told.before {
        before.remove("space");
    }
    told
}

/// Which of these entries' cases someone may not see, because they're part of them.
async fn kept_from(
    tx: &mut TenantTx,
    tenant: &TenantId,
    me: Uuid,
    found: &[Entry],
) -> Result<BTreeSet<Uuid>, Refused> {
    let of: BTreeSet<Uuid> = found.iter().filter_map(|e| e.entry.report).collect();
    cases::kept_from(tx, tenant, me, &of)
        .await
        .map_err(unavailable)
}

/// A page of entries, with what `says` makes of each.
fn shown(found: Vec<Entry>, says: impl Fn(NewEntry) -> Option<LogSays>) -> LogPage {
    let full = found.len() == usize::from(PAGE);
    let earlier = found.last().map(|e| e.number).filter(|&n| full && n > 1);
    let entries = found.into_iter().map(|entry| LogEntry {
        number: entry.number,
        at: entry.at,
        says: says(entry.entry),
    });
    LogPage {
        entries: entries.collect(),
        earlier,
    }
}

/// What an entry says. Not which room it's from, because a room's id lets people into it.
fn says(entry: NewEntry, addresses: &BTreeMap<Uuid, String>) -> LogSays {
    let person = |someone, role| match someone {
        Someone::Account(account) => LogPerson {
            account: Some(account),
            address: addresses.get(&account).cloned(),
            name: None,
            guest: None,
            role,
        },
        Someone::Guest(person) => LogPerson {
            account: None,
            address: None,
            name: None,
            guest: Some(person),
            role,
        },
    };
    LogSays {
        action: entry.action,
        group: None,
        by: match entry.by {
            Actor::Person(someone, role) => Some(person(someone, Some(role))),
            Actor::System => None,
        },
        target: entry.target.map(|someone| person(someone, None)),
        thing: entry.thing,
        before: entry.before,
        after: entry.after,
        reason: entry.reason,
        report: entry.report,
    }
}
