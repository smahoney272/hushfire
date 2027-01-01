//! Appeals: who hears each, and what they decide
//! ([ADR 0057](../../../../docs/adr/0057-bans-and-appeals-in-spaces.md)).
//!
//! What a space's moderators did is heard by another of them, and what the instance's team did by another of
//! the team. A ban from a space can be appealed once more, to the team. An appeal nobody in the place could
//! hear, or that they leave too long, is the team's.

use uuid::Uuid;

use super::actions::{DAY, Parties, StatementRow, parties, statement, statements, undo};
use super::audit::{NewEntry, log};
use super::cases::{Which, may_handle};
use super::protocol::{AppealRow, ModerationRefused, Statement};
use super::queues::{chain, moderates, moderators};
use super::store::{Tx, decode};
use super::who::Moderator;
use super::{Actor, Audited, Scope, Someone};
use crate::room::protocol::Words;
use crate::spaces::store::{find, space_of};
use crate::tenant::TenantId;

/// How many days an appeal should be decided in. One in a space or a group is the instance's after that.
const TARGET_DAYS: i64 = 14;

/// Who hears a first appeal: another moderator of the place whoever acted was acting for, if there's one who
/// has no part in it, or the instance's team.
async fn hearing(tx: &mut Tx<'_>, tenant: &TenantId, about: Parties) -> Result<Scope, sqlx::Error> {
    let place = match about.acting_for {
        Some(place) => find(tx, tenant, place).await?,
        None => None,
    };
    let Some(place) = place else {
        return Ok(Scope::Instance);
    };
    let Some(space) = space_of(tx, tenant, place).await? else {
        return Ok(Scope::Instance);
    };
    // Moderators don't judge each other.
    if let Some(subject) = about.subject
        && moderates(tx, tenant, subject, place).await?
    {
        return Ok(Scope::Instance);
    }
    for whoever in moderators(tx, tenant, &chain(place, space)).await? {
        if about.given_by == Some(whoever) {
            continue;
        }
        let apart = match about.case {
            Some(case) => may_handle(tx, tenant, whoever, case).await?,
            None => true,
        };
        if apart {
            return Ok(place.into());
        }
    }
    Ok(Scope::Instance)
}

/// Appeals against an action, for the first time or the second.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn appeal(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
    words: &str,
    contact: Option<&str>,
    now: i64,
) -> Result<Result<Statement, ModerationRefused>, sqlx::Error> {
    let (Some(told), Some(about)) = (
        statement(tx, tenant, action).await?,
        parties(tx, tenant, action).await?,
    ) else {
        return Ok(Err(ModerationRefused::NotFound));
    };
    let Some(round) = told.next_appeal() else {
        return Ok(Err(ModerationRefused::AlreadyAppealed));
    };
    if now > told.appeal_by {
        return Ok(Err(ModerationRefused::TooLate));
    }
    let heard = match round {
        1 => hearing(tx, tenant, about).await?,
        _ => Scope::Instance,
    };
    let made = sqlx::query(
        "INSERT INTO appeals (tenant, action, words, contact, round, level, scope)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (tenant, action, round) DO NOTHING",
    )
    .bind(tenant.as_str())
    .bind(action)
    .bind(words)
    .bind(contact)
    .bind(round)
    .bind(heard.level())
    .bind(heard.id())
    .execute(&mut **tx)
    .await?
    .rows_affected();
    if made == 0 {
        return Ok(Err(ModerationRefused::AlreadyAppealed));
    }
    let told = statement(tx, tenant, action).await?;
    Ok(told.ok_or(ModerationRefused::NotFound))
}

/// An appeal nobody has decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    /// Who hears it.
    pub heard: Scope,
    /// Who decided the one before, if it's the second.
    pub decided_before: Option<Uuid>,
}

/// The appeal waiting against an action, if one is. It can't be decided twice before the transaction ends.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn waiting(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
) -> Result<Option<Waiting>, sqlx::Error> {
    let found: Option<(String, Option<String>, Option<Uuid>)> = sqlx::query_as(
        "SELECT p.level, p.scope, (
             SELECT b.decided_by FROM appeals AS b
             WHERE b.tenant = $1 AND b.action = $2 AND b.round < p.round)
         FROM appeals AS p WHERE p.tenant = $1 AND p.action = $2 AND p.outcome IS NULL
         FOR UPDATE",
    )
    .bind(tenant.as_str())
    .bind(action)
    .fetch_optional(&mut **tx)
    .await?;
    found
        .map(|(level, scope, decided_before)| {
            Ok(Waiting {
                heard: Scope::parse(&level, scope).map_err(decode)?,
                decided_before,
            })
        })
        .transpose()
}

/// Whether the team has anyone who could decide an appeal by `subject`, other than those `involved`: whoever
/// took the action, and whoever decided about it before.
///
/// # Errors
///
/// Returns an error if the database fails.
async fn others_could(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    involved: &[Uuid],
    subject: Option<Uuid>,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM instance_team AS t
             WHERE t.tenant = $1 AND t.account <> ALL($2) AND t.account IS DISTINCT FROM $3
               AND t.role <> 'auditor'
               AND NOT EXISTS (
                   SELECT 1 FROM moderation_actions AS b
                   WHERE b.tenant = $1 AND b.subject = t.account AND b.kind = 'ban'
                     AND b.level = 'instance' AND b.lifted_at IS NULL
                     AND (b.ends_at IS NULL OR b.ends_at > now())))",
    )
    .bind(tenant.as_str())
    .bind(involved)
    .bind(subject)
    .fetch_one(&mut **tx)
    .await
}

/// Whether someone other than `me` has to decide. In a space or a group that's always so for whoever acted:
/// if nobody else there can, the appeal is the instance's.
pub(super) async fn someone_else(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    me: Uuid,
    heard: &Scope,
    involved: [Option<Uuid>; 2],
    subject: Option<Uuid>,
) -> Result<bool, sqlx::Error> {
    let involved: Vec<Uuid> = involved.into_iter().flatten().collect();
    if !involved.contains(&me) {
        return Ok(false);
    }
    Ok(*heard != Scope::Instance || others_could(tx, tenant, &involved, subject).await?)
}

#[derive(sqlx::FromRow)]
struct AppealColumns {
    words: String,
    contact: Option<String>,
    made: i64,
    level: String,
    heard_scope: Option<String>,
    given_by: Option<Uuid>,
    decided_before: Option<Uuid>,
    subject: Option<Uuid>,
    case: Option<Uuid>,
    #[sqlx(flatten)]
    statement: StatementRow,
}

/// The appeals nobody has decided that a queue has, the oldest first, but for those `me` may not handle.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn queue(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    me: Uuid,
    which: Which,
) -> Result<Vec<AppealRow>, sqlx::Error> {
    let place = match which {
        Which::In(place) => Some(place.id()),
        Which::Instance | Which::Places => None,
    };
    let rows: Vec<AppealColumns> = sqlx::query_as(statements!(
        r#", w.words, w.contact, extract(epoch FROM w.made_at)::bigint AS made, w.level,
             w.scope AS heard_scope, a.given_by, p.decided_by AS decided_before, a.subject,
             a.report AS "case""#,
        "JOIN appeals AS w ON w.tenant = $1 AND w.action = a.id AND w.outcome IS NULL",
        "a.subject IS DISTINCT FROM $2 AND (w.level = 'instance') = $3
         AND ($4::uuid IS NULL OR w.scope = $4::text OR EXISTS (
             SELECT 1 FROM scopes AS g
             WHERE g.tenant = $1 AND g.parent = $4 AND g.id::text = w.scope))
         ORDER BY w.made_at, a.id"
    ))
    .bind(tenant.as_str())
    .bind(me)
    .bind(which == Which::Instance)
    .bind(place)
    .fetch_all(&mut **tx)
    .await?;
    let mut appeals = Vec::with_capacity(rows.len());
    for row in rows {
        if let Some(case) = row.case
            && !may_handle(tx, tenant, me, case).await?
        {
            continue;
        }
        let heard = Scope::parse(&row.level, row.heard_scope).map_err(decode)?;
        let involved = [row.given_by, row.decided_before];
        appeals.push(AppealRow {
            someone_else: someone_else(tx, tenant, me, &heard, involved, row.subject).await?,
            statement: row.statement.read()?,
            words: Words(row.words),
            contact: row.contact.map(Words),
            due: row.made + TARGET_DAYS * DAY,
        });
    }
    Ok(appeals)
}

/// Decides an appeal and writes that in the audit log, undoing the action if it's overturned.
/// Returns the rooms to tell, or `None` if there's no appeal waiting.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn decide(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
    me: Moderator,
    overturn: bool,
    reason: &str,
) -> Result<Option<Vec<String>>, sqlx::Error> {
    let outcome = if overturn { "overturned" } else { "upheld" };
    let decided = sqlx::query(
        "UPDATE appeals SET outcome = $3, decided_at = now(), decided_by = $4, reason = $5
         WHERE tenant = $1 AND action = $2 AND outcome IS NULL",
    )
    .bind(tenant.as_str())
    .bind(action)
    .bind(outcome)
    .bind(me.account)
    .bind(reason)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    if decided == 0 {
        return Ok(None);
    }
    let found = parties(tx, tenant, action).await?;
    let entry = NewEntry {
        after: Some(serde_json::json!({ "outcome": outcome })),
        reason: Some(reason.to_owned()),
        ..about(
            action,
            found,
            me.scope(),
            me.actor(),
            Audited::AppealDecided,
        )
    };
    log(tx, tenant, &entry).await?;
    let rooms = if overturn {
        undo(tx, tenant, action, me.actor(), reason).await?
    } else {
        None
    };
    Ok(Some(rooms.unwrap_or_default()))
}

fn about(action: Uuid, found: Option<Parties>, scope: Scope, by: Actor, what: Audited) -> NewEntry {
    NewEntry {
        scope,
        by,
        action: what,
        target: found.and_then(|p| p.subject).map(Someone::Account),
        thing: Some(action.to_string()),
        before: None,
        after: None,
        reason: None,
        report: found.and_then(|p| p.case),
    }
}

/// Moves up the appeals in spaces and groups that nobody there has decided in time, or could any more.
/// Returns how many moved.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn sweep(tx: &mut Tx<'_>, tenant: &TenantId) -> Result<usize, sqlx::Error> {
    let waiting: Vec<(Uuid, String, Option<String>, bool)> = sqlx::query_as(
        "SELECT action, level, scope, made_at < now() - make_interval(days => $2)
         FROM appeals WHERE tenant = $1 AND outcome IS NULL AND level <> 'instance'
         ORDER BY made_at, action FOR UPDATE",
    )
    .bind(tenant.as_str())
    .bind(i32::try_from(TARGET_DAYS).unwrap_or(i32::MAX))
    .fetch_all(&mut **tx)
    .await?;
    let mut moved = 0;
    for (action, level, scope, late) in waiting {
        let found = parties(tx, tenant, action).await?;
        let stays = match found {
            Some(found) if !late => hearing(tx, tenant, found).await? != Scope::Instance,
            _ => false,
        };
        if stays {
            continue;
        }
        sqlx::query(
            "UPDATE appeals SET level = 'instance', scope = NULL
             WHERE tenant = $1 AND action = $2 AND outcome IS NULL",
        )
        .bind(tenant.as_str())
        .bind(action)
        .execute(&mut **tx)
        .await?;
        let from = Scope::parse(&level, scope).map_err(decode)?;
        let entry = about(action, found, from, Actor::System, Audited::AppealMoved);
        log(tx, tenant, &entry).await?;
        moved += 1;
    }
    Ok(moved)
}
