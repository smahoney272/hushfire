//! Cases: reports as the instance's team handles them
//! ([safety.md section 5](../../../../docs/design/safety.md#5-moderation)).
//!
//! A case is its first report, and later ones about the same person in the same game are part of
//! it. Everything here takes the moderator asking, and finds only cases they [may
//! handle](may_handle): never one they reported, one about them, or one from a game in a room they
//! were in.

use std::collections::BTreeSet;

use std::time::Duration;

use serde_json::Value;
use sqlx::PgPool;
use sqlx::types::Json;
use uuid::Uuid;

use super::audit::{NewEntry, log};
use super::protocol::{CasePlace, CaseRow, PastAction, ReportDecision, ReportProgress, ReportView};
use super::store::{Tx, columns, decode, someone};
use super::who::Moderator;
use super::{Audited, Category, MeasureKind, Scope, Someone, Status, counts, protect, queues};
use crate::db;
use crate::room::protocol::Words;
use crate::spaces::Place;
use crate::tenant::TenantId;

const HOUR: i64 = 60 * 60;

/// How many days a closed case is kept for.
pub const KEEP_DAYS: i32 = 365;

/// How often old cases are cleared, and those nobody claims are moved up.
const TEND_EVERY: Duration = Duration::from_hours(1);

/// How soon a report should be looked at, in seconds.
const fn target(category: Category) -> i64 {
    match category {
        Category::ChildSafety | Category::Threats => 24 * HOUR,
        Category::IntimateImages => 48 * HOUR,
        _ => 72 * HOUR,
    }
}

/// Narrows cases `r` in tenant `$1` to those `$2`, or whoever `$who` says, isn't part of.
macro_rules! handled {
    ($before:expr, $after:expr) => {
        $crate::moderation::cases::handled!($before, "$2", $after)
    };
    ($before:expr, $who:literal, $after:expr) => {
        concat!(
            $before,
            " AND r.part_of IS NULL
              AND NOT EXISTS (
                  SELECT 1 FROM reports AS c
                  LEFT JOIN report_present AS q
                      ON q.tenant = $1 AND q.report = c.id AND q.account = ",
            $who,
            "
                  WHERE c.tenant = $1 AND (c.id = r.id OR c.part_of = r.id)
                    AND (c.reporter = ",
            $who,
            " OR c.subject = ",
            $who,
            " OR q.account IS NOT NULL))
              AND NOT EXISTS (
                  SELECT 1 FROM room_people AS q
                  WHERE q.tenant = $1 AND q.room = r.room AND q.account = ",
            $who,
            ") ",
            $after
        )
    };
}
pub(super) use handled;

/// The same, without cases from teens-only spaces that they aren't cleared to handle.
macro_rules! cleared {
    ($before:expr, $after:expr) => {
        handled!(
            $before,
            concat!(
                "AND (NOT r.teens_only OR handles_teens_cases($1, $2, r.in_space)) ",
                $after
            )
        )
    };
}

/// Which of these cases are kept from `me`, because they're part of them.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn kept_from(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    me: Uuid,
    of: &BTreeSet<Uuid>,
) -> Result<BTreeSet<Uuid>, sqlx::Error> {
    let kept: Vec<Uuid> = sqlx::query_scalar(handled!(
        "SELECT x.id FROM reports AS x WHERE x.tenant = $1 AND x.id = ANY($3)
         AND NOT EXISTS (SELECT 1 FROM reports AS r
                         WHERE r.tenant = $1 AND r.id = coalesce(x.part_of, x.id)",
        ")"
    ))
    .bind(tenant.as_str())
    .bind(me)
    .bind(of.iter().copied().collect::<Vec<_>>())
    .fetch_all(&mut **tx)
    .await?;
    Ok(kept.into_iter().collect())
}

/// Whether an account isn't part of a case, and is cleared to handle it if it's from a teens-only space. Whose queue it's in is for [`Handler`](super::who::Handler) to
/// say. `false` if there's no such case.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn may_handle(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    me: Uuid,
    case: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(cleared!(
        "SELECT EXISTS (SELECT 1 FROM reports AS r WHERE r.tenant = $1",
        "AND r.id = $3)"
    ))
    .bind(tenant.as_str())
    .bind(me)
    .bind(case)
    .fetch_one(&mut **tx)
    .await
}

#[derive(sqlx::FromRow)]
struct QueueColumns {
    id: Uuid,
    status: String,
    mine: bool,
    categories: Vec<String>,
    made: Vec<i64>,
    #[sqlx(flatten)]
    place: PlaceColumns,
}

/// The space or group whose queue a case is in, if it's in one's.
#[derive(sqlx::FromRow)]
struct PlaceColumns {
    place: Option<Uuid>,
    place_name: Option<String>,
    is_group: Option<bool>,
}

impl PlaceColumns {
    fn read(&self) -> Option<CasePlace> {
        Some(CasePlace {
            id: self.place?,
            name: self.place_name.clone()?,
            group: self.is_group?,
        })
    }
}

/// What a place is called, for its queue.
pub(crate) async fn named(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    place: Place,
) -> Result<Option<CasePlace>, sqlx::Error> {
    let found: Option<PlaceColumns> = sqlx::query_as(
        "SELECT id AS place, name AS place_name, kind = 'group' AS is_group FROM scopes
         WHERE tenant = $1 AND id = $2",
    )
    .bind(tenant.as_str())
    .bind(place.id())
    .fetch_optional(&mut **tx)
    .await?;
    Ok(found.and_then(|found| found.read()))
}

fn row(row: &QueueColumns) -> Result<CaseRow, sqlx::Error> {
    let categories = row
        .categories
        .iter()
        .map(|c| Category::parse(c).map_err(decode))
        .collect::<Result<Vec<_>, _>>()?;
    let urgent = categories.iter().find(|c| c.is_urgent()).copied();
    let due = categories.iter().zip(&row.made);
    let due = due.map(|(category, made)| made + target(*category)).min();
    Ok(CaseRow {
        id: row.id,
        category: urgent
            .or_else(|| categories.first().copied())
            .unwrap_or(Category::Other),
        urgent: urgent.is_some(),
        reports: u32::try_from(categories.len()).unwrap_or(u32::MAX),
        opened: row.made.first().copied().unwrap_or(0),
        due: due.unwrap_or(0),
        status: Status::parse(&row.status).map_err(decode)?,
        mine: row.mine,
        place: row.place.read(),
    })
}

/// Reads rows of the queue `r`, each with the reports `w` in it, that `$2` may handle.
macro_rules! listed {
    ($which:literal) => {
        cleared!(
            "SELECT r.id, r.status, coalesce(r.claimed_by = $2, false) AS mine,
                    array_agg(w.category ORDER BY w.created_at, w.id) AS categories,
                    array_agg(extract(epoch FROM w.created_at)::bigint ORDER BY w.created_at, w.id)
                        AS made,
                    o.id AS place, o.name AS place_name, o.kind = 'group' AS is_group
             FROM reports AS r
             LEFT JOIN scopes AS o ON o.tenant = $1 AND o.id::text = r.scope
             JOIN reports AS w ON w.tenant = $1 AND (w.id = r.id OR w.part_of = r.id)
             WHERE r.tenant = $1",
            $which
        )
    };
}

/// Which cases a queue has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    /// The instance's own.
    Instance,
    /// Every space's and group's.
    Places,
    /// One group's, or a space's with its groups'.
    In(Place),
}

/// The cases in a queue that aren't closed: urgent ones first, then by when they're due.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn queue(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    me: Uuid,
    which: Which,
) -> Result<Vec<CaseRow>, sqlx::Error> {
    let place = match which {
        Which::In(place) => Some(place.id()),
        Which::Instance | Which::Places => None,
    };
    let rows: Vec<QueueColumns> = sqlx::query_as(listed!(
        "AND r.status <> 'closed' AND (r.level = 'instance') = $3
         AND ($4::uuid IS NULL OR r.scope = $4::text OR r.in_space = $4)
         GROUP BY r.tenant, r.id, o.tenant, o.id ORDER BY r.created_at, r.id"
    ))
    .bind(tenant.as_str())
    .bind(me)
    .bind(which == Which::Instance)
    .bind(place)
    .fetch_all(&mut **tx)
    .await?;
    let mut cases = rows.iter().map(row).collect::<Result<Vec<_>, _>>()?;
    // It keeps those due at the same time in the order they came.
    cases.sort_by_key(|c| (!c.urgent, c.due));
    Ok(cases)
}

/// The instance's closed cases that are kept whatever their age, the last closed first.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn held(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    me: Uuid,
) -> Result<Vec<CaseRow>, sqlx::Error> {
    let rows: Vec<QueueColumns> = sqlx::query_as(listed!(
        "AND r.level = 'instance' AND r.status = 'closed' AND r.legal_hold
         GROUP BY r.tenant, r.id, o.tenant, o.id ORDER BY r.closed_at DESC, r.id"
    ))
    .bind(tenant.as_str())
    .bind(me)
    .fetch_all(&mut **tx)
    .await?;
    rows.iter().map(row).collect()
}

/// A case as the team needs it to decide.
#[expect(
    missing_debug_implementations,
    reason = "what someone reported must not reach the server's logs"
)]
pub struct Case {
    /// As in the queue.
    pub row: CaseRow,
    /// Whose queue it's in.
    pub scope: Scope,
    /// Its reports, the first first.
    pub reports: Vec<ReportView>,
    /// The room it happened in, if any, and which of its games.
    pub room: Option<(String, Option<i32>)>,
    /// Whom it's about, if they're known and their account still exists.
    pub subject: Option<Someone>,
    /// Whether the room still exists, and whether a moderator has locked it.
    pub live: Option<bool>,
    /// Whether it's kept whatever its age.
    pub hold: bool,
    /// What reporters were told, once it's closed.
    pub decision: Option<ReportDecision>,
}

#[derive(sqlx::FromRow)]
struct CaseColumns {
    level: String,
    scope: Option<String>,
    #[sqlx(flatten)]
    place: PlaceColumns,
    status: String,
    mine: bool,
    room: Option<String>,
    game: Option<i32>,
    subject: Option<Uuid>,
    subject_person: Option<i32>,
    legal_hold: bool,
    outcome: Option<String>,
    told: Option<String>,
    closed: Option<i64>,
    live: Option<bool>,
}

fn decision(
    outcome: Option<&str>,
    told: Option<String>,
    closed: Option<i64>,
) -> Option<ReportDecision> {
    Some(ReportDecision {
        acted: outcome? == "action",
        reason: Words(told.unwrap_or_default()),
        at: closed?,
    })
}

/// When a report was made, its category, words and evidence, and its id if it has a photo.
type ReportRow = (i64, String, String, Json<Value>, Option<Uuid>);

/// A case, unless `me` is part of it. It's locked until the transaction ends, so two people can't
/// decide it at once.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn case(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    me: Uuid,
    id: Uuid,
) -> Result<Option<Case>, sqlx::Error> {
    let found: Option<CaseColumns> = sqlx::query_as(cleared!(
        "SELECT r.level, r.scope, o.id AS place, o.name AS place_name, o.kind = 'group' AS is_group,
                r.status, coalesce(r.claimed_by = $2, false) AS mine, r.room, r.game, r.subject,
                r.subject_person, r.legal_hold, r.outcome, r.told,
                extract(epoch FROM r.closed_at)::bigint AS closed,
                (SELECT coalesce(m.locked = 'moderator', false) FROM rooms AS m
                 WHERE m.tenant = $1 AND m.id = r.room) AS live
         FROM reports AS r
         LEFT JOIN scopes AS o ON o.tenant = $1 AND o.id::text = r.scope
         WHERE r.tenant = $1",
        "AND r.id = $3 FOR UPDATE OF r"
    ))
    .bind(tenant.as_str())
    .bind(me)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(found) = found else { return Ok(None) };
    let rows: Vec<ReportRow> = sqlx::query_as(
        "SELECT extract(epoch FROM r.created_at)::bigint, r.category, r.words, r.evidence, p.report
         FROM reports AS r LEFT JOIN report_photos AS p ON p.tenant = $1 AND p.report = r.id
         WHERE r.tenant = $1 AND (r.id = $2 OR r.part_of = $2) ORDER BY r.created_at, r.id",
    )
    .bind(tenant.as_str())
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    let listed = QueueColumns {
        id,
        status: found.status,
        mine: found.mine,
        made: rows.iter().map(|r| r.0).collect(),
        categories: rows.iter().map(|r| r.1.clone()).collect(),
        place: found.place,
    };
    let reports = rows
        .into_iter()
        .map(|(made, category, words, evidence, photo)| {
            Ok(ReportView {
                made,
                category: Category::parse(&category).map_err(decode)?,
                words: Words(words),
                evidence: evidence.0,
                photo,
            })
        })
        .collect::<Result<_, sqlx::Error>>()?;
    Ok(Some(Case {
        scope: Scope::parse(&found.level, found.scope).map_err(decode)?,
        row: row(&listed)?,
        reports,
        room: found.room.map(|room| (room, found.game)),
        subject: someone(found.subject, found.subject_person)?,
        live: found.live,
        hold: found.legal_hold,
        decision: decision(found.outcome.as_deref(), found.told, found.closed),
    }))
}

/// The part of someone's history whoever acts for a place sees: what came of cases in the place whose queue
/// this one is in, but not of any the instance has. The instance's team sees it all.
fn within(me: Moderator, case: &Case) -> Option<Uuid> {
    me.place.and(Place::of(&case.scope)).map(Place::id)
}

/// What was done before to whoever a case is about, and in the case itself, the latest first.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn history(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    case: &Case,
    me: Moderator,
) -> Result<Vec<PastAction>, sqlx::Error> {
    let (account, person) = columns(case.subject);
    let room = case.room.as_ref().map(|(room, _)| room.as_str());
    let rows: Vec<HistoryColumns> = sqlx::query_as(
        "SELECT id, kind, reason, extract(epoch FROM given_at)::bigint AS given,
                extract(epoch FROM ends_at)::bigint AS ends,
                extract(epoch FROM lifted_at)::bigint AS lifted,
                coalesce(report = $2, false) AS here,
                (SELECT o.name FROM scopes AS o
                 WHERE o.tenant = $1 AND o.id::text = moderation_actions.scope) AS place,
                kind NOT IN ('note', 'warning') AND lifted_at IS NULL
                    AND ($6::uuid IS NULL OR level <> 'instance') AND (ends_at IS NULL OR ends_at > now()) AS active
         FROM moderation_actions
         WHERE tenant = $1 AND (report = $2 OR subject = $3
             OR (level = 'room' AND scope = $4 AND subject_person = $5))
           AND ($6 IS NULL OR report = $2 OR (level <> 'instance' AND (EXISTS (
               SELECT 1 FROM reports AS f
               WHERE f.tenant = $1 AND f.id = moderation_actions.report AND f.level <> 'instance'
                 AND (f.scope = $6::text OR f.in_space = $6))
               OR (report IS NULL AND EXISTS (
                   SELECT 1 FROM scopes AS o WHERE o.tenant = $1 AND (o.id = $6 OR o.parent = $6)
                     AND o.id = moderation_actions.acting_for)))))
         ORDER BY given_at DESC, id",
    )
    .bind(tenant.as_str())
    .bind(case.row.id)
    .bind(account)
    .bind(room)
    .bind(person)
    .bind(within(me, case))
    .fetch_all(&mut **tx)
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok(PastAction {
                id: row.id,
                kind: MeasureKind::parse(&row.kind).map_err(decode)?,
                reason: Words(row.reason),
                given: row.given,
                ends: row.ends,
                lifted: row.lifted,
                here: row.here,
                place: row.place,
                active: row.active,
            })
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct HistoryColumns {
    id: Uuid,
    kind: String,
    reason: String,
    given: i64,
    ends: Option<i64>,
    lifted: Option<i64>,
    here: bool,
    place: Option<String>,
    active: bool,
}

/// How many other cases there have been about the same person, and how many needed no action.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn others(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    case: &Case,
    me: Moderator,
) -> Result<(u32, u32), sqlx::Error> {
    let (account, person) = columns(case.subject);
    let room = case.room.as_ref().map(|(room, _)| room.as_str());
    let (all, dismissed): (i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE outcome = 'no-action') FROM reports
         WHERE tenant = $1 AND id <> $2 AND part_of IS NULL
           AND (subject = $3 OR (room = $4 AND subject_person = $5))
           AND ($6::uuid IS NULL OR (level <> 'instance'
               AND (scope = $6::text OR in_space = $6)))",
    )
    .bind(tenant.as_str())
    .bind(case.row.id)
    .bind(account)
    .bind(room)
    .bind(person)
    .bind(within(me, case))
    .fetch_one(&mut **tx)
    .await?;
    let count = |n| u32::try_from(n).unwrap_or(u32::MAX);
    Ok((count(all), count(dismissed)))
}

/// Gives a case that isn't closed to a moderator, or to nobody with `None`.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn give(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    case: Uuid,
    to: Option<Uuid>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE reports SET claimed_by = $3,
             claimed_at = CASE WHEN $3::uuid IS NULL THEN NULL ELSE now() END,
             status = CASE WHEN $3::uuid IS NULL THEN 'open' ELSE 'claimed' END
         WHERE tenant = $1 AND id = $2 AND status <> 'closed'",
    )
    .bind(tenant.as_str())
    .bind(case)
    .bind(to)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Closes a case, telling its reporters `told`, lifts any protective hold it placed, and writes that in the audit log. Whether anything
/// was done is read from the actions taken in it, or from whether the name it asks for is allowed, so
/// nobody can say otherwise.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn close(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    case: Uuid,
    by: Moderator,
    told: &str,
) -> Result<(), sqlx::Error> {
    // Before the outcome is read: a hold isn't something decided about them.
    protect::release(tx, tenant, case, by.actor()).await?;
    let outcome: String = sqlx::query_scalar(
        "UPDATE reports SET status = 'closed', closed_at = now(), told = $3,
             outcome = CASE WHEN EXISTS (
                 SELECT 1 FROM moderation_actions AS a
                 WHERE a.tenant = $1 AND a.report = $2 AND a.kind <> 'note'
                   AND a.lifted_at IS NULL)
               OR (about = 'name' AND EXISTS (
                 SELECT 1 FROM allowed_names AS n WHERE n.tenant = $1 AND n.key = about_id))
             THEN 'action' ELSE 'no-action' END
         WHERE tenant = $1 AND id = $2 RETURNING outcome",
    )
    .bind(tenant.as_str())
    .bind(case)
    .bind(told)
    .fetch_one(&mut **tx)
    .await?;
    let after = serde_json::json!({ "outcome": outcome });
    let entry = about(case, by, Audited::CaseClosed, Some(after), Some(told));
    log(tx, tenant, &entry).await
}

/// Keeps a case whatever its age, or stops, and writes that in the audit log. While it's kept, so are
/// the details of the account it's about, even if that's deleted (migration 0021).
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn hold(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    case: Uuid,
    by: Moderator,
    hold: bool,
    reason: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE reports SET legal_hold = $3 WHERE tenant = $1 AND id = $2")
        .bind(tenant.as_str())
        .bind(case)
        .bind(hold)
        .execute(&mut **tx)
        .await?;
    let after = serde_json::json!({ "hold": hold });
    let entry = about(case, by, Audited::HoldChanged, Some(after), Some(reason));
    log(tx, tenant, &entry).await
}

/// An audit entry about a case as a whole, where whoever did it acts.
#[must_use]
pub fn about(
    case: Uuid,
    by: Moderator,
    action: Audited,
    after: Option<Value>,
    reason: Option<&str>,
) -> NewEntry {
    NewEntry {
        scope: by.scope(),
        by: by.actor(),
        action,
        target: None,
        thing: None,
        before: None,
        after,
        reason: reason.map(str::to_owned),
        report: Some(case),
    }
}

/// Reads how reports stand, from `m` in tenant `$1`, each with the case it's part of.
macro_rules! progress {
    ($more:literal) => {
        concat!(
            "SELECT m.id, m.category, extract(epoch FROM m.created_at)::bigint AS made,
                    r.outcome, r.told, extract(epoch FROM r.closed_at)::bigint AS closed
             FROM reports AS m
             JOIN reports AS r ON r.tenant = $1 AND r.id = coalesce(m.part_of, m.id)
             WHERE m.tenant = $1 AND ",
            $more
        )
    };
}

#[derive(sqlx::FromRow)]
struct ProgressColumns {
    id: Uuid,
    category: String,
    made: i64,
    outcome: Option<String>,
    told: Option<String>,
    closed: Option<i64>,
}

impl ProgressColumns {
    fn read(self) -> Result<ReportProgress, sqlx::Error> {
        Ok(ReportProgress {
            id: self.id,
            category: Category::parse(&self.category).map_err(decode)?,
            made: self.made,
            decision: decision(self.outcome.as_deref(), self.told, self.closed),
        })
    }
}

/// How a report stands. Whoever has its id may know, and only its reporter is given it.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn progress(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    report: Uuid,
) -> Result<Option<ReportProgress>, sqlx::Error> {
    let found: Option<ProgressColumns> = sqlx::query_as(progress!("m.id = $2"))
        .bind(tenant.as_str())
        .bind(report)
        .fetch_optional(&mut **tx)
        .await?;
    found.map(ProgressColumns::read).transpose()
}

/// How an account's own reports stand, the latest first.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn progress_of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    reporter: Uuid,
) -> Result<Vec<ReportProgress>, sqlx::Error> {
    let found: Vec<ProgressColumns> = sqlx::query_as(progress!(
        "m.reporter = $2 ORDER BY m.created_at DESC, m.id"
    ))
    .bind(tenant.as_str())
    .bind(reporter)
    .fetch_all(&mut **tx)
    .await?;
    found.into_iter().map(ProgressColumns::read).collect()
}

/// Deletes cases closed more than [`KEEP_DAYS`] days ago, but for those under a legal hold or with
/// an appeal undecided. Returns how many.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn clear(tx: &mut Tx<'_>) -> Result<i64, sqlx::Error> {
    // The function clears only the transaction's tenant.
    sqlx::query_scalar("SELECT clear_reports($1)")
        .bind(KEEP_DAYS)
        .fetch_one(&mut **tx)
        .await
}

/// Clears old cases and moves up those nobody claims, now and then every hour, until the server stops.
pub async fn tend_forever(db: PgPool, tenant: TenantId) {
    let mut every = tokio::time::interval(TEND_EVERY);
    loop {
        every.tick().await;
        match tend(&db, &tenant).await {
            Ok((0, 0)) => {}
            Ok((cleared, moved)) => {
                tracing::info!(%tenant, cleared, moved, "deleted old cases, and moved up waiting ones");
            }
            Err(error) => tracing::warn!(%tenant, %error, "could not look over the cases"),
        }
    }
}

async fn tend(db: &PgPool, tenant: &TenantId) -> Result<(i64, usize), sqlx::Error> {
    let mut tx = db::begin(db, tenant).await?;
    // Before any of them are deleted.
    counts::keep(&mut tx, tenant).await?;
    let cleared = clear(&mut tx).await?;
    let moved = queues::sweep(&mut tx, tenant).await?;
    tx.commit().await?;
    Ok((cleared, moved))
}
