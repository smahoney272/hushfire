//! What was done to whom, as they're told it, and appeals against it
//! ([safety.md section 5](../../../../docs/design/safety.md#5-moderation)). Taking an action is
//! [`act`](super::store::act).
//!
//! Visibility: a statement says what was done and why, and never who reported it or which
//! moderator did it. A private note has no statement, so nothing here ever finds one.

use uuid::Uuid;

use super::protocol::{AppealDecision, AppealView, Statement, StatementPlace};
use super::store::{self, Tx, decode};
use super::{Actor, Category, MeasureKind, photos};
use crate::kept::published;
use crate::listings::reports as listings;
use crate::listings::{hosts, templates};
use crate::packs::taking;
use crate::played::notes;
use crate::room::protocol::{PersonId, Words};
use crate::room::store::{chat, give_name_back};
use crate::tenant::TenantId;

/// How many days someone has to appeal: six months, the least the EU's DSA allows.
pub const APPEAL_DAYS: i64 = 184;
pub(super) const DAY: i64 = 24 * 60 * 60;

/// Reads statements, for actions `a` in tenant `$1`. What follows narrows them.
macro_rules! statements {
    ($more:literal) => {
        statements!("", "", $more)
    };
    ($columns:literal, $joins:literal, $more:literal) => {
        concat!(
            "SELECT a.id, a.kind, a.level = 'room' AS in_room, a.level IN ('space', 'group') AS in_place,
                    a.level = 'group' AS in_group, o.name AS place, a.rule, a.reason, a.called,
                    EXISTS (SELECT 1 FROM reports AS f
                            WHERE f.tenant = $1 AND (f.id = a.report OR f.part_of = a.report)
                              AND f.evidence -> 'check' ->> 'outcome' = 'flagged') AS flagged,
                    a.given_by_kind = 'system' AS automatic,
                    extract(epoch FROM a.given_at)::bigint AS given,
                    extract(epoch FROM a.ends_at)::bigint AS ends,
                    extract(epoch FROM a.lifted_at)::bigint AS lifted,
                    extract(epoch FROM p.made_at)::bigint AS appealed,
                    p.outcome, p.reason AS decision,
                    extract(epoch FROM p.decided_at)::bigint AS decided,
                    coalesce(p.decided_by = a.given_by, false) AS same_person,
                    coalesce(p.level <> 'instance', false) AS heard_in_place,
                    extract(epoch FROM s.made_at)::bigint AS again, s.outcome AS again_outcome,
                    s.reason AS again_decision,
                    extract(epoch FROM s.decided_at)::bigint AS again_decided,
                    coalesce(s.decided_by IN (a.given_by, p.decided_by), false) AS again_same_person,
                    extract(epoch FROM now())::bigint AS now",
            $columns,
            " FROM moderation_actions AS a
              LEFT JOIN appeals AS p ON p.tenant = $1 AND p.action = a.id AND p.round = 1
              LEFT JOIN appeals AS s ON s.tenant = $1 AND s.action = a.id AND s.round = 2
              LEFT JOIN scopes AS o ON o.tenant = $1 AND o.id::text = a.scope ",
            $joins,
            " WHERE a.tenant = $1 AND a.kind <> 'note' AND ",
            $more
        )
    };
}
pub(super) use statements;

#[expect(
    clippy::struct_excessive_bools,
    reason = "each is its own column, and they're independent"
)]
#[derive(sqlx::FromRow)]
pub(super) struct StatementRow {
    id: Uuid,
    kind: String,
    in_room: bool,
    in_place: bool,
    in_group: bool,
    place: Option<String>,
    rule: Option<String>,
    reason: String,
    called: Option<String>,
    flagged: bool,
    automatic: bool,
    given: i64,
    ends: Option<i64>,
    lifted: Option<i64>,
    appealed: Option<i64>,
    outcome: Option<String>,
    decision: Option<String>,
    decided: Option<i64>,
    same_person: bool,
    heard_in_place: bool,
    again: Option<i64>,
    again_outcome: Option<String>,
    again_decision: Option<String>,
    again_decided: Option<i64>,
    again_same_person: bool,
    now: i64,
}

/// What was decided about an appeal, if it has been.
fn decision(
    outcome: Option<&str>,
    reason: Option<String>,
    at: Option<i64>,
    same_person: bool,
) -> Option<AppealDecision> {
    Some(AppealDecision {
        overturned: outcome? == "overturned",
        reason: Words(reason?),
        at: at?,
        same_person,
    })
}

impl StatementRow {
    pub(super) fn read(self) -> Result<Statement, sqlx::Error> {
        let first = self.appealed.map(|made| AppealView {
            made,
            in_place: self.heard_in_place,
            decision: decision(
                self.outcome.as_deref(),
                self.decision,
                self.decided,
                self.same_person,
            ),
        });
        let second = self.again.map(|made| AppealView {
            made,
            in_place: false,
            decision: decision(
                self.again_outcome.as_deref(),
                self.again_decision,
                self.again_decided,
                self.again_same_person,
            ),
        });
        let rule = self.rule.as_deref().map(Category::parse).transpose();
        let mut told = Statement {
            action: self.id,
            kind: MeasureKind::parse(&self.kind).map_err(decode)?,
            in_room: self.in_room,
            place: self.in_place.then_some(StatementPlace {
                name: self.place,
                group: self.in_group,
            }),
            rule: rule.map_err(decode)?,
            reason: Words(self.reason),
            called: self.called,
            flagged: self.flagged,
            automatic: self.automatic,
            given: self.given,
            ends: self.ends,
            lifted: self.lifted,
            appeal_by: self.given + APPEAL_DAYS * DAY,
            can_appeal: false,
            appeals: first.into_iter().chain(second).collect(),
        };
        let next = told.next_appeal();
        if let (Some(2), Some(decided)) = (next, self.decided) {
            told.appeal_by = decided + APPEAL_DAYS * DAY;
        }
        told.can_appeal = next.is_some() && told.lifted.is_none() && self.now <= told.appeal_by;
        Ok(told)
    }
}

/// The ban that keeps an account out of the instance now, if one does.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn ban(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT id FROM moderation_actions
         WHERE tenant = $1 AND subject = $2 AND kind = 'ban' AND level = 'instance'
           AND lifted_at IS NULL AND (ends_at IS NULL OR ends_at > now())
         ORDER BY ends_at DESC NULLS FIRST LIMIT 1",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_optional(&mut **tx)
    .await
}

/// The statement of one action, if there is one. Whoever has the action's id may see it.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn statement(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
) -> Result<Option<Statement>, sqlx::Error> {
    let row: Option<StatementRow> = sqlx::query_as(statements!("a.id = $2"))
        .bind(tenant.as_str())
        .bind(action)
        .fetch_optional(&mut **tx)
        .await?;
    row.map(StatementRow::read).transpose()
}

/// Everything an account has been told was done to it, the latest first.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn statements_of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<Statement>, sqlx::Error> {
    let rows: Vec<StatementRow> =
        sqlx::query_as(statements!("a.subject = $2 ORDER BY a.given_at DESC, a.id"))
            .bind(tenant.as_str())
            .bind(account)
            .fetch_all(&mut **tx)
            .await?;
    rows.into_iter().map(StatementRow::read).collect()
}

/// How many things were done to an account that its owner hasn't seen.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn unseen(tx: &mut Tx<'_>, tenant: &TenantId, account: Uuid) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM moderation_actions
         WHERE tenant = $1 AND subject = $2 AND kind <> 'note' AND seen_at IS NULL",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_one(&mut **tx)
    .await
}

/// Notes that whoever something was done to has seen it: an account, or someone in a room.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn see(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
    account: Option<Uuid>,
    in_room: Option<(&str, PersonId)>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE moderation_actions SET seen_at = now()
         WHERE tenant = $1 AND id = $2 AND seen_at IS NULL
           AND (subject = $3 OR (level = 'room' AND scope = $4 AND subject_person = $5))",
    )
    .bind(tenant.as_str())
    .bind(action)
    .bind(account)
    .bind(in_room.map(|(room, _)| room))
    .bind(in_room.map(|(_, person)| i32::from(person.0)))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct InRoomRow {
    person: i32,
    seen: bool,
    #[sqlx(flatten)]
    statement: StatementRow,
}

/// What something a moderator did means for someone in a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bearing {
    /// They're out of it.
    Out,
    /// They can't write in its chat.
    Silenced {
        /// Whether they've seen that they can't.
        seen: bool,
    },
    /// Nobody hears them in its voice.
    Unheard {
        /// Whether they've seen that.
        seen: bool,
    },
    /// They can't come into its voice.
    Voiceless {
        /// Whether they've seen that.
        seen: bool,
    },
    /// They have a warning to see, or that a message of theirs was taken down, or a name to choose.
    Told,
}

/// Someone a room has something to tell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InRoom {
    /// Who.
    pub person: PersonId,
    /// What it means for them here.
    pub bearing: Bearing,
    /// What they're told.
    pub statement: Statement,
}

/// Who is out of a room now, who in it can't write in its chat, and who has something to see or a name to choose. Someone
/// banned from the instance is out of every room, someone banned from a space or a group is out of its rooms, and someone
/// removed from a game is out of its room for good. Being stopped from writing counts in the same rooms as a ban.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn in_room(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    room: &str,
) -> Result<Vec<InRoom>, sqlx::Error> {
    let rows: Vec<InRoomRow> = sqlx::query_as(statements!(
        ", q.person, a.seen_at IS NOT NULL AS seen",
        "JOIN room_people AS q ON q.tenant = $1 AND q.room = $2
             AND (a.subject = q.account
                  OR (a.level = 'room' AND a.scope = $2 AND a.subject_person = q.person))",
        "a.lifted_at IS NULL AND (a.ends_at IS NULL OR a.ends_at > now())
           AND ((a.kind IN ('warning', 'remove-message') AND a.seen_at IS NULL)
                OR (a.kind = 'force-rename' AND q.renamed_by = a.id)
                OR (a.kind IN ('mute-chat', 'mute-voice') AND a.level = 'room' AND a.scope = $2)
                OR (a.kind IN ('ban', 'mute-chat', 'mute-voice') AND (a.level = 'instance' OR EXISTS (
                    SELECT 1 FROM rooms AS h JOIN scopes AS w ON w.tenant = $1 AND w.id = h.scope
                    WHERE h.tenant = $1 AND h.id = $2 AND a.scope IN (w.id::text, w.parent::text))))
                OR (a.kind IN ('remove-from-game', 'remove-voice') AND a.scope = $2))
         ORDER BY a.given_at, a.id"
    ))
    .bind(tenant.as_str())
    .bind(room)
    .fetch_all(&mut **tx)
    .await?;
    rows.into_iter()
        .map(|row| {
            let person = u16::try_from(row.person);
            let statement = row.statement.read()?;
            Ok(InRoom {
                person: PersonId(person.map_err(|e| sqlx::Error::Decode(Box::new(e)))?),
                bearing: match statement.kind {
                    MeasureKind::Ban | MeasureKind::RemoveFromGame => Bearing::Out,
                    MeasureKind::MuteChat => Bearing::Silenced { seen: row.seen },
                    MeasureKind::MuteVoice => Bearing::Unheard { seen: row.seen },
                    MeasureKind::RemoveVoice => Bearing::Voiceless { seen: row.seen },
                    _ => Bearing::Told,
                },
                statement,
            })
        })
        .collect()
}

/// The rooms an action changes something in, which have to be told: the one it's in, every one its
/// account is in, or the one whose message it took down.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn rooms_touched(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT r.id FROM rooms AS r
         JOIN moderation_actions AS a ON a.tenant = $1 AND a.id = $2
         WHERE r.tenant = $1 AND a.kind <> 'note'
           AND ((a.level = 'room' AND a.scope = r.id)
                OR (a.kind = 'remove-message' AND EXISTS (
                    SELECT 1 FROM room_messages AS m
                    WHERE m.tenant = $1 AND m.room = r.id AND m.id::text = a.content))
                OR EXISTS (SELECT 1 FROM room_people AS q
                           WHERE q.tenant = $1 AND q.room = r.id AND q.account = a.subject))",
    )
    .bind(tenant.as_str())
    .bind(action)
    .fetch_all(&mut **tx)
    .await
}

/// Deletes actions given more than `keep_days` ago that hold nothing any more. Returns how many there were.
///
/// # Errors
///
/// Returns an error if the database fails, or for fewer than [`LEAST_DAYS`](super::audit::LEAST_DAYS).
pub async fn clear(tx: &mut Tx<'_>, keep_days: u16) -> Result<i64, sqlx::Error> {
    // The function clears only the transaction's tenant.
    sqlx::query_scalar("SELECT clear_actions($1)")
        .bind(i32::from(keep_days))
        .fetch_one(&mut **tx)
        .await
}

/// Ends an action early and writes that in the audit log. It unlocks the room if it locked one, and gives back a name,
/// a message or a listing it took.
/// Returns the rooms to tell, or `None` if it had already ended.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn undo(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
    by: Actor,
    reason: &str,
) -> Result<Option<Vec<String>>, sqlx::Error> {
    if !store::lift(tx, tenant, action, by, reason).await? {
        return Ok(None);
    }
    sqlx::query(
        "UPDATE rooms AS r SET locked = NULL FROM moderation_actions AS a
         WHERE r.tenant = $1 AND a.tenant = $1 AND a.id = $2 AND a.kind = 'lock-room'
           AND r.id = a.scope AND r.locked = 'moderator'",
    )
    .bind(tenant.as_str())
    .bind(action)
    .execute(&mut **tx)
    .await?;
    // The account of someone too young was to be deleted.
    sqlx::query(
        "UPDATE accounts AS a SET deletion_due = NULL FROM moderation_actions AS b
         WHERE a.tenant = $1 AND b.tenant = $1 AND b.id = $2 AND a.id = b.subject AND b.kind = 'ban'
           AND b.rule = 'underage' AND b.given_by_kind = 'system'",
    )
    .bind(tenant.as_str())
    .bind(action)
    .execute(&mut **tx)
    .await?;
    give_name_back(tx, tenant, action).await?;
    photos::allow_again(tx, tenant, action).await?;
    taking::allow_again(tx, tenant, action).await?;
    chat::put_back(tx, tenant, action).await?;
    listings::show_again(tx, tenant, action).await?;
    hosts::show_again(tx, tenant, action).await?;
    published::show_again(tx, tenant, action).await?;
    templates::show_again(tx, tenant, action).await?;
    notes::show_again(tx, tenant, action).await?;
    rooms_touched(tx, tenant, action).await.map(Some)
}

/// Who took an action, to whom, and in which case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::FromRow)]
pub struct Parties {
    /// The moderator who took it.
    pub given_by: Option<Uuid>,
    /// The account it was done to.
    pub subject: Option<Uuid>,
    /// The case.
    pub case: Option<Uuid>,
    /// The space or group whoever took it was acting for, if it wasn't the instance.
    pub acting_for: Option<Uuid>,
}

/// An action's [`Parties`], unless it's a private note.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn parties(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
) -> Result<Option<Parties>, sqlx::Error> {
    sqlx::query_as(
        r#"SELECT given_by, subject, report AS "case", acting_for
           FROM moderation_actions WHERE tenant = $1 AND id = $2 AND kind <> 'note'"#,
    )
    .bind(tenant.as_str())
    .bind(action)
    .fetch_optional(&mut **tx)
    .await
}
