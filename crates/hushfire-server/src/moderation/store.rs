//! Blocks, reports and moderation actions in Postgres. Every function runs in a
//! tenant's transaction ([`crate::db::begin`]) and names the tenant in its SQL.
//!
//! An action and its audit entry are written by the same function, so one can't be kept without
//! the other. The server's login can only add to these records and move them on, never rewrite or
//! delete them: migration 0013 grants it no more.

use serde_json::Value;
use sqlx::types::Json;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::audit::{NewEntry, log};
use super::{
    About, Actor, Audited, Author, Category, Measure, MeasureKind, Scope, Someone, Status, photos,
    protect, queues,
};
use crate::room::protocol::PersonId;
use crate::safety::UnknownValue;
use crate::spaces::Place;
use crate::spaces::store::space_of;
use crate::tenant::TenantId;

pub(crate) type Tx<'a> = Transaction<'a, Postgres>;

pub(crate) fn decode(error: UnknownValue) -> sqlx::Error {
    sqlx::Error::Decode(Box::new(error))
}

/// Someone's account and their number in the room: the two columns that name them.
pub(crate) fn columns(someone: Option<Someone>) -> (Option<Uuid>, Option<i32>) {
    match someone {
        Some(Someone::Account(id)) => (Some(id), None),
        Some(Someone::Guest(person)) => (None, Some(i32::from(person.0))),
        None => (None, None),
    }
}

/// Whoever two columns name, if anyone.
pub(super) fn someone(
    account: Option<Uuid>,
    person: Option<i32>,
) -> Result<Option<Someone>, sqlx::Error> {
    match (account, person) {
        (Some(id), _) => Ok(Some(Someone::Account(id))),
        (None, Some(person)) => u16::try_from(person)
            .map(|person| Some(Someone::Guest(PersonId(person))))
            .map_err(|e| sqlx::Error::Decode(Box::new(e))),
        (None, None) => Ok(None),
    }
}

/// Whoever wrote a record, from their kind and the two columns. An `account` with no id is one
/// that has been deleted.
fn author(kind: &str, account: Option<Uuid>, person: Option<i32>) -> Result<Author, sqlx::Error> {
    Ok(match someone(account, person)? {
        Some(someone) => Author::Known(someone),
        None if kind == "account" => Author::FormerAccount,
        None => Author::Nobody,
    })
}

/// `account` or `guest`, or `nobody` for someone who is neither.
pub(super) const fn kind(someone: Option<Someone>, nobody: &'static str) -> &'static str {
    match someone {
        Some(Someone::Account(_)) => "account",
        Some(Someone::Guest(_)) => "guest",
        None => nobody,
    }
}

/// A report being made.
#[expect(
    missing_debug_implementations,
    reason = "what someone reported must not reach the server's logs"
)]
#[derive(Clone)]
pub struct NewReport {
    /// The space or group it happened in, if any. Its moderators get it first, unless it's urgent.
    pub place: Option<Place>,
    /// The room it happened in, if any, and which of its games.
    pub room: Option<(String, Option<i32>)>,
    /// Who is reporting, or `None` for a visitor to the web form, or the name check.
    pub reporter: Option<Someone>,
    /// What's reported.
    pub about: About,
    /// The person it's about, or who said or made it, if that's known.
    pub subject: Option<Someone>,
    /// Their photo, if they have one the reporter could see. The report keeps a copy.
    pub photo: Option<Uuid>,
    /// What's wrong.
    pub category: Category,
    /// What the reporter wrote.
    pub words: String,
    /// What the reporter could see, and nothing they couldn't. It can't be changed afterwards.
    pub evidence: Value,
}

/// A report as a moderator handling it needs it.
///
/// It says who reported it, which must never reach the person it's about.
#[expect(
    missing_debug_implementations,
    reason = "what someone reported must not reach the server's logs"
)]
#[derive(Clone, PartialEq)]
pub struct Report {
    /// Its id.
    pub id: Uuid,
    /// When it was made, in seconds since 1970.
    pub created: i64,
    /// Whose queue it's in.
    pub scope: Scope,
    /// The room it happened in, if any, and which of its games.
    pub room: Option<(String, Option<i32>)>,
    /// Who reported it.
    pub reporter: Author,
    /// What was reported.
    pub about: About,
    /// The person it's about, if they're known and their account still exists.
    pub subject: Option<Someone>,
    /// What's wrong.
    pub category: Category,
    /// What the reporter wrote.
    pub words: String,
    /// What the reporter could see.
    pub evidence: Value,
    /// How far it has got.
    pub status: Status,
}

/// The open case a report belongs to: one about the same person in the same game, the same pack or
/// listing, or asking for the same name, with whose queue it's in. It can't close before the transaction ends.
async fn open_case(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    report: &NewReport,
) -> Result<Option<(Uuid, Scope)>, sqlx::Error> {
    let found: Option<(Uuid, String, Option<String>)> = case_for(tx, tenant, report).await?;
    found
        .map(|(id, level, scope)| Ok((id, Scope::parse(&level, scope).map_err(decode)?)))
        .transpose()
}

async fn case_for(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    report: &NewReport,
) -> Result<Option<(Uuid, String, Option<String>)>, sqlx::Error> {
    if let About::Name(thing) | About::Pack(thing) | About::Listing(thing) = &report.about {
        return sqlx::query_as(
            "SELECT id, level, scope FROM reports
             WHERE tenant = $1 AND part_of IS NULL AND status <> 'closed'
               AND about = $3 AND about_id = $2
             ORDER BY created_at, id LIMIT 1 FOR UPDATE",
        )
        .bind(tenant.as_str())
        .bind(thing)
        .bind(report.about.kind())
        .fetch_optional(&mut **tx)
        .await;
    }
    let (Some((room, game)), Some(subject)) = (&report.room, report.subject) else {
        return Ok(None);
    };
    let (account, person) = columns(Some(subject));
    sqlx::query_as(
        "SELECT id, level, scope FROM reports
         WHERE tenant = $1 AND part_of IS NULL AND status <> 'closed'
           AND room = $2 AND game IS NOT DISTINCT FROM $3
           AND (subject = $4 OR subject_person = $5)
         ORDER BY created_at, id LIMIT 1 FOR UPDATE",
    )
    .bind(tenant.as_str())
    .bind(room)
    .bind(game)
    .bind(account)
    .bind(person)
    .fetch_optional(&mut **tx)
    .await
}

/// An account has turned out to be someone in a room, so its owner can't handle that room's
/// reports, even once they've left.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn was_here(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    room: &str,
    account: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO report_present (tenant, report, account)
         SELECT $1, id, $3 FROM reports WHERE tenant = $1 AND room = $2
         ON CONFLICT DO NOTHING",
    )
    .bind(tenant.as_str())
    .bind(room)
    .bind(account)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Keeps a report, as part of an open case about the same person if there is one, and returns its
/// id. It notes the accounts in its room, none of which may handle it. An urgent child-safety
/// report can [hold](protect) whoever it's about. The case goes to the [nearest](queues::nearest) queue, or
/// if it's urgent to the instance's, even if someone nearer has it.
///
/// # Errors
///
/// Returns an error if the database fails, or the report names a guest and no room.
pub async fn file_report(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    report: &NewReport,
) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::new_v4();
    let open = open_case(tx, tenant, report).await?;
    let (case, scope) = match open {
        Some((case, scope)) => (Some(case), scope),
        None => (None, Scope::Instance),
    };
    let space = match report.place {
        Some(place) => space_of(tx, tenant, place).await?,
        None => None,
    };
    let group = report
        .place
        .filter(|place| matches!(place, Place::Group(_)));
    let (reporter, reporter_person) = columns(report.reporter);
    let (subject, subject_person) = columns(report.subject);
    let (room, game) = match &report.room {
        Some((room, game)) => (Some(room.as_str()), *game),
        None => (None, None),
    };
    sqlx::query(
        "INSERT INTO reports (tenant, id, level, scope, room, game, reporter_kind, reporter,
                              reporter_person, about, about_id, subject, subject_person, category,
                              words, evidence, part_of, in_space, in_group,
                              teens_only)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18,
                 $19, coalesce((SELECT s.teens_only FROM scopes AS s
                                WHERE s.tenant = $1 AND s.id = $18), false))",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(scope.level())
    .bind(scope.id())
    .bind(room)
    .bind(game)
    .bind(kind(report.reporter, "visitor"))
    .bind(reporter)
    .bind(reporter_person)
    .bind(report.about.kind())
    .bind(report.about.id())
    .bind(subject)
    .bind(subject_person)
    .bind(report.category.as_str())
    .bind(&report.words)
    .bind(Json(&report.evidence))
    .bind(case)
    .bind(space.map(|space| space.0))
    .bind(space.and(group).map(Place::id))
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "INSERT INTO report_present (tenant, report, account)
         SELECT $1, $2, account FROM room_people
         WHERE tenant = $1 AND room = $3 AND account IS NOT NULL",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(room)
    .execute(&mut **tx)
    .await?;
    photos::keep(tx, tenant, id, report.photo).await?;
    let urgent = report.category.is_urgent();
    match (case, report.place, space) {
        (Some(case), ..) if urgent && scope != Scope::Instance => {
            let queues = (&scope, &Scope::Instance);
            queues::move_up(tx, tenant, case, queues, Actor::System, None).await?;
        }
        (None, Some(place), Some(space)) if !urgent => {
            let near = queues::chain(place, space);
            let nearest = queues::nearest(tx, tenant, id, &near).await?;
            queues::put(tx, tenant, id, &nearest).await?;
        }
        _ => {}
    }
    protect::hold(tx, tenant, case.unwrap_or(id), report).await?;
    Ok(id)
}

/// Tells the server's own log a report was made, and nothing of what it says. An urgent one is a
/// warning, so an operator who watches for those hears of it at once.
pub(crate) fn announce(report: Uuid, category: Category) {
    let about = category.as_str();
    if category.is_urgent() {
        tracing::warn!(%report, category = about, "an URGENT report was made");
    } else {
        tracing::info!(%report, category = about, "a report was made");
    }
}

/// How many reports someone has made in a room in the past hour.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn made_lately(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    room: &str,
    by: Someone,
) -> Result<i64, sqlx::Error> {
    let (account, person) = columns(Some(by));
    sqlx::query_scalar(
        "SELECT count(*) FROM reports
         WHERE tenant = $1 AND room = $2 AND created_at > now() - interval '1 hour'
           AND reporter IS NOT DISTINCT FROM $3 AND reporter_person IS NOT DISTINCT FROM $4",
    )
    .bind(tenant.as_str())
    .bind(room)
    .bind(account)
    .bind(person)
    .fetch_one(&mut **tx)
    .await
}

/// How many reports an account has made in the past day, in any room.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn made_today(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM reports
         WHERE tenant = $1 AND reporter = $2 AND created_at > now() - interval '1 day'",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_one(&mut **tx)
    .await
}

/// A report in a list of them. It leaves out what the reporter wrote and the evidence, which are
/// read one report at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// Its id.
    pub id: Uuid,
    /// When it was made, in seconds since 1970.
    pub created: i64,
    /// What's wrong.
    pub category: Category,
    /// The room it happened in, if any.
    pub room: Option<String>,
}

/// Every report in an instance case that isn't closed: urgent ones first, then the oldest.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn waiting(tx: &mut Tx<'_>, tenant: &TenantId) -> Result<Vec<Listed>, sqlx::Error> {
    let urgent: Vec<&str> = Category::ALL
        .iter()
        .filter(|c| c.is_urgent())
        .map(|c| c.as_str())
        .collect();
    let rows: Vec<(Uuid, i64, String, Option<String>)> = sqlx::query_as(
        "SELECT m.id, extract(epoch FROM m.created_at)::bigint, m.category, m.room
         FROM reports AS m
         JOIN reports AS r ON r.tenant = $1 AND r.id = coalesce(m.part_of, m.id)
         WHERE m.tenant = $1 AND r.level = 'instance' AND r.status <> 'closed'
         ORDER BY m.category = ANY($2) DESC, m.created_at, m.id",
    )
    .bind(tenant.as_str())
    .bind(urgent)
    .fetch_all(&mut **tx)
    .await?;
    rows.into_iter()
        .map(|(id, created, category, room)| {
            Ok(Listed {
                id,
                created,
                category: Category::parse(&category).map_err(decode)?,
                room,
            })
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct ReportColumns {
    created: i64,
    level: String,
    scope: Option<String>,
    room: Option<String>,
    game: Option<i32>,
    reporter_kind: String,
    reporter: Option<Uuid>,
    reporter_person: Option<i32>,
    about: String,
    about_id: Option<String>,
    subject: Option<Uuid>,
    subject_person: Option<i32>,
    category: String,
    words: String,
    evidence: Json<Value>,
    status: String,
}

/// A report, if there is one by that id.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn report(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    id: Uuid,
) -> Result<Option<Report>, sqlx::Error> {
    let row: Option<ReportColumns> = sqlx::query_as(
        "SELECT extract(epoch FROM created_at)::bigint AS created, level, scope, room, game,
                reporter_kind, reporter, reporter_person, about, about_id, subject,
                subject_person, category, words, evidence, status
         FROM reports WHERE tenant = $1 AND id = $2",
    )
    .bind(tenant.as_str())
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    row.map(|row| {
        Ok(Report {
            id,
            created: row.created,
            scope: Scope::parse(&row.level, row.scope).map_err(decode)?,
            room: row.room.map(|room| (room, row.game)),
            reporter: author(&row.reporter_kind, row.reporter, row.reporter_person)?,
            about: About::parse(&row.about, row.about_id).map_err(decode)?,
            subject: someone(row.subject, row.subject_person)?,
            category: Category::parse(&row.category).map_err(decode)?,
            words: row.words,
            evidence: row.evidence.0,
            status: Status::parse(&row.status).map_err(decode)?,
        })
    })
    .transpose()
}

/// A moderation action being taken.
#[expect(
    missing_debug_implementations,
    reason = "a moderator's reason must not reach the server's logs"
)]
#[derive(Clone)]
pub struct NewAction {
    /// The report it answers, if any.
    pub report: Option<Uuid>,
    /// Where it applies.
    pub scope: Scope,
    /// The space or group whoever is doing it acts for, or `None` for the instance.
    pub acting_for: Option<Place>,
    /// What's done.
    pub measure: Measure,
    /// Whom it's done to, or who made what it's done to. Nobody, when a room is locked.
    pub subject: Option<Someone>,
    /// Which rule it's under, for whoever it's done to.
    pub rule: Option<Category>,
    /// Who is doing it.
    pub by: Actor,
    /// Why.
    pub reason: String,
}

/// A moderation action that was taken.
#[expect(
    missing_debug_implementations,
    reason = "a moderator's reason must not reach the server's logs"
)]
#[derive(Clone, PartialEq, Eq)]
pub struct Action {
    /// Its id.
    pub id: Uuid,
    /// The report it answers, if any.
    pub report: Option<Uuid>,
    /// Where it applies.
    pub scope: Scope,
    /// What kind it is.
    pub kind: MeasureKind,
    /// Who did it.
    pub by: Author,
    /// Why.
    pub reason: String,
    /// When it was taken, in seconds since 1970.
    pub given: i64,
    /// When it ends by itself, in seconds since 1970, if it does.
    pub ends: Option<i64>,
    /// When it was ended early, in seconds since 1970, if it was.
    pub lifted: Option<i64>,
}

/// Takes a moderation action and writes it in the audit log. Returns its id.
///
/// # Errors
///
/// Returns an error if the database fails, or the action names a guest anywhere but in a room, or
/// has no reason.
pub async fn act(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: &NewAction,
) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::new_v4();
    let by = match action.by {
        Actor::Person(someone, _) => Some(someone),
        Actor::System => None,
    };
    let (given_by, given_person) = columns(by);
    let (subject, subject_person) = columns(action.subject);
    let measure = action.measure.kind();
    let ends: Option<i64> = sqlx::query_scalar(
        "INSERT INTO moderation_actions (tenant, id, report, level, scope, kind, subject,
                                         subject_person, content, given_by_kind, given_by,
                                         given_person, reason, rule, ends_at, called,
                                         called_pronouns, acting_for)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14,
                 now() + make_interval(secs => $15), $16, $17, $18)
         RETURNING extract(epoch FROM ends_at)::bigint",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(action.report)
    .bind(action.scope.level())
    .bind(action.scope.id())
    .bind(measure.as_str())
    .bind(subject)
    .bind(subject_person)
    .bind(action.measure.content())
    .bind(kind(by, "system"))
    .bind(given_by)
    .bind(given_person)
    .bind(&action.reason)
    .bind(action.rule.map(Category::as_str))
    .bind(action.measure.lasts().map(|lasts| f64::from(lasts.0)))
    .bind(action.measure.called().map(|called| &called.name))
    .bind(
        action
            .measure
            .called()
            .and_then(|called| called.pronouns.as_ref()),
    )
    .bind(action.acting_for.map(Place::id))
    .fetch_one(&mut **tx)
    .await?;
    let entry = NewEntry {
        scope: action.scope.clone(),
        by: action.by,
        action: Audited::ActionTaken,
        target: action.subject,
        thing: action.measure.content().map(str::to_owned),
        before: None,
        after: Some(serde_json::json!({
            "action": id,
            "kind": measure.as_str(),
            "ends": ends,
        })),
        reason: Some(action.reason.clone()),
        report: action.report,
    };
    log(tx, tenant, &entry).await?;
    Ok(id)
}

/// Ends an action early and writes that in the audit log. Returns whether there was one to end:
/// not if it had already ended or been lifted.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn lift(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
    by: Actor,
    reason: &str,
) -> Result<bool, sqlx::Error> {
    let row: Option<LiftedColumns> = sqlx::query_as(
        "UPDATE moderation_actions SET lifted_at = now()
         WHERE tenant = $1 AND id = $2 AND lifted_at IS NULL
           AND (ends_at IS NULL OR ends_at > now())
         RETURNING report, level, scope, kind, subject, subject_person, content",
    )
    .bind(tenant.as_str())
    .bind(action)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(row) = row else {
        return Ok(false);
    };
    let entry = NewEntry {
        scope: Scope::parse(&row.level, row.scope).map_err(decode)?,
        by,
        action: Audited::ActionLifted,
        target: someone(row.subject, row.subject_person)?,
        thing: row.content,
        before: Some(serde_json::json!({ "action": action, "kind": row.kind })),
        after: None,
        reason: Some(reason.to_owned()),
        report: row.report,
    };
    log(tx, tenant, &entry).await?;
    Ok(true)
}

#[derive(sqlx::FromRow)]
struct LiftedColumns {
    report: Option<Uuid>,
    level: String,
    scope: Option<String>,
    kind: String,
    subject: Option<Uuid>,
    subject_person: Option<i32>,
    content: Option<String>,
}

#[derive(sqlx::FromRow)]
struct ActionColumns {
    id: Uuid,
    report: Option<Uuid>,
    level: String,
    scope: Option<String>,
    kind: String,
    given_by_kind: String,
    given_by: Option<Uuid>,
    given_person: Option<i32>,
    reason: String,
    given: i64,
    ends: Option<i64>,
    lifted: Option<i64>,
}

/// Every action ever taken against an account, latest first, at every level. It includes private
/// notes, and whoever shows it to someone leaves out what they may not see.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn actions_against(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<Action>, sqlx::Error> {
    let rows: Vec<ActionColumns> = sqlx::query_as(
        "SELECT id, report, level, scope, kind, given_by_kind, given_by, given_person, reason,
                extract(epoch FROM given_at)::bigint AS given,
                extract(epoch FROM ends_at)::bigint AS ends,
                extract(epoch FROM lifted_at)::bigint AS lifted
         FROM moderation_actions WHERE tenant = $1 AND subject = $2
         ORDER BY given_at DESC, id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok(Action {
                id: row.id,
                report: row.report,
                scope: Scope::parse(&row.level, row.scope).map_err(decode)?,
                kind: MeasureKind::parse(&row.kind).map_err(decode)?,
                by: author(&row.given_by_kind, row.given_by, row.given_person)?,
                reason: row.reason,
                given: row.given,
                ends: row.ends,
                lifted: row.lifted,
            })
        })
        .collect()
}
