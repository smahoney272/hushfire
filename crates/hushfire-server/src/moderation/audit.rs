//! The audit log in Postgres: what moderators and operators did
//! ([safety.md section 8](../../../../docs/design/safety.md#8-the-audit-log)). Every function of a
//! transaction runs in a tenant's ([`crate::db::begin`]) and names the tenant in its SQL.
//!
//! Entries are chained, so tampering shows, and cleared once they're old
//! ([ADR 0044](../../../../docs/adr/0044-a-chained-audit-log.md)). Postgres adds the chain
//! (migration 0016), and [`check`] works it out again here, from what the entries say. It never
//! asks the database's own functions, because whoever changed an entry could have changed those.
//!
//! Someone with the owner's login could still replace the whole chain, or drop its end. Only a
//! fingerprint kept somewhere else shows that, so [`tend_forever`] logs one every day.

use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use serde_json::Value;
use sha2::{Digest as _, Sha256};
use sqlx::PgPool;
use sqlx::types::Json;
use uuid::Uuid;

use super::store::{Tx, columns, decode, kind, someone};
use super::{Actor, Audited, Role, Scope, Someone, actions};
use crate::account::secret::hex;
use crate::db;
use crate::spaces::Place;
use crate::tenant::TenantId;

/// The fewest days an instance can keep the log for. The database refuses fewer too.
pub const LEAST_DAYS: u16 = 365;

/// How many days an instance keeps the log for unless its file says otherwise.
pub const USUAL_DAYS: u16 = 730;

/// How often the log is cleared and checked.
const TEND_EVERY: Duration = Duration::from_hours(24);

/// How many entries are checked at a time.
const BATCH: i64 = 1000;

/// An entry being added to the audit log. It names people by id, never by name, because it can't
/// be changed when an account is deleted.
#[expect(
    missing_debug_implementations,
    reason = "a moderator's reason must not reach the server's logs"
)]
#[derive(Clone)]
pub struct NewEntry {
    /// Where it was done.
    pub scope: Scope,
    /// Who did it, and in which role.
    pub by: Actor,
    /// What was done.
    pub action: Audited,
    /// To whom.
    pub target: Option<Someone>,
    /// To what: the id of a message, listing, pack or setting.
    pub thing: Option<String>,
    /// How it was before.
    pub before: Option<Value>,
    /// How it is now.
    pub after: Option<Value>,
    /// Why.
    pub reason: Option<String>,
    /// The case it was part of.
    pub report: Option<Uuid>,
}

/// An entry in the audit log.
#[expect(
    missing_debug_implementations,
    reason = "a moderator's reason must not reach the server's logs"
)]
#[derive(Clone)]
pub struct Entry {
    /// Its number, which counts up within a tenant.
    pub number: i64,
    /// When, in seconds since 1970.
    pub at: i64,
    /// What it says.
    pub entry: NewEntry,
}

/// Adds an entry to the audit log.
///
/// # Errors
///
/// Returns an error if the database fails, or the entry names a guest anywhere but in a room.
pub async fn log(tx: &mut Tx<'_>, tenant: &TenantId, entry: &NewEntry) -> Result<(), sqlx::Error> {
    let (by, role) = match entry.by {
        Actor::Person(someone, role) => (Some(someone), Some(role)),
        Actor::System => (None, None),
    };
    let (actor, actor_person) = columns(by);
    let (target, target_person) = columns(entry.target);
    sqlx::query(
        "INSERT INTO audit_log (tenant, level, scope, actor_kind, actor, actor_person, actor_role,
                                action, target, target_person, target_thing, before, after,
                                reason, report)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)",
    )
    .bind(tenant.as_str())
    .bind(entry.scope.level())
    .bind(entry.scope.id())
    .bind(kind(by, "system"))
    .bind(actor)
    .bind(actor_person)
    .bind(role.map(Role::as_str))
    .bind(entry.action.as_str())
    .bind(target)
    .bind(target_person)
    .bind(&entry.thing)
    .bind(entry.before.as_ref().map(Json))
    .bind(entry.after.as_ref().map(Json))
    .bind(&entry.reason)
    .bind(entry.report)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct EntryColumns {
    entry: i64,
    at: i64,
    level: String,
    scope: Option<String>,
    actor: Option<Uuid>,
    actor_person: Option<i32>,
    actor_role: Option<String>,
    action: String,
    target: Option<Uuid>,
    target_person: Option<i32>,
    target_thing: Option<String>,
    before: Option<Json<Value>>,
    after: Option<Json<Value>>,
    reason: Option<String>,
    report: Option<Uuid>,
}

/// The audit log's entries for exactly this scope, latest first: at most `limit`, from before
/// entry number `before` if it's given.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn entries(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    scope: &Scope,
    before: Option<i64>,
    limit: u16,
) -> Result<Vec<Entry>, sqlx::Error> {
    page(tx, tenant, Some(scope), before, limit).await
}

/// Who reads the whole log. Admins read only their own group's or space's, through [`of_place`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reader {
    /// The instance's operator.
    Operator(Uuid),
    /// Someone the operator made an auditor.
    Auditor(Uuid),
}

/// Reads the log as the operator or an auditor, and writes in it that they did. Whether they are
/// one is for whoever calls this to check. With no `scope`, it's every scope's entries.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn read(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    by: Reader,
    scope: Option<&Scope>,
    before: Option<i64>,
    limit: u16,
) -> Result<Vec<Entry>, sqlx::Error> {
    let found = page(tx, tenant, scope, before, limit).await?;
    let (account, role) = match by {
        Reader::Operator(account) => (account, Role::Operator),
        Reader::Auditor(account) => (account, Role::Auditor),
    };
    let entry = NewEntry {
        scope: Scope::Instance,
        by: Actor::Person(Someone::Account(account), role),
        action: Audited::LogRead,
        target: None,
        thing: None,
        before: None,
        after: Some(serde_json::json!({
            "level": scope.map(Scope::level),
            "scope": scope.and_then(Scope::id),
            "latest": found.first().map(|e| e.number),
            "earliest": found.last().map(|e| e.number),
        })),
        reason: None,
        report: None,
    };
    log(tx, tenant, &entry).await?;
    Ok(found)
}

/// Reads entries `e`, narrowed by `$narrow`, which can use what `$with` names.
macro_rules! select {
    ($with:literal, $narrow:literal) => {
        concat!(
            $with,
            " SELECT entry, extract(epoch FROM at)::bigint AS at, level, scope, actor, actor_person,
                     actor_role, action, target, target_person, target_thing, before, after, reason,
                     report
              FROM audit_log AS e WHERE tenant = $1 AND ($2::bigint IS NULL OR entry < $2) AND ",
            $narrow,
            " ORDER BY entry DESC LIMIT $3"
        )
    };
}

/// The entries of a space or a group, latest first: at most `limit`, from before entry number `before` if
/// it's given. They're what was done there and in a space's groups, including those since deleted; and in
/// their rooms, by whoever acted for one of them, or by a Narrator while the room lasts.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn of_place(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    place: Place,
    before: Option<i64>,
    limit: u16,
) -> Result<Vec<Entry>, sqlx::Error> {
    let rows: Vec<EntryColumns> = sqlx::query_as(select!(
        "WITH places AS (
             SELECT s.id::text AS id FROM scopes AS s
             WHERE s.tenant = $1 AND (s.id = $4 OR s.parent = $4)
             UNION
             SELECT d.scope FROM audit_log AS d
             WHERE d.tenant = $1 AND d.level = 'group' AND d.action = 'place-deleted'
               AND d.before ->> 'space' = $4::text)",
        "((level IN ('space', 'group') AND scope IN (SELECT id FROM places))
          OR (level = 'room' AND (
              EXISTS (SELECT 1 FROM moderation_actions AS a
                      WHERE a.tenant = $1 AND a.acting_for::text IN (SELECT id FROM places)
                        AND a.id::text IN (e.after ->> 'action', e.before ->> 'action'))
              OR (actor_role = 'narrator' AND EXISTS (
                  SELECT 1 FROM rooms AS h WHERE h.tenant = $1 AND h.id = e.scope
                      AND h.scope::text IN (SELECT id FROM places))))))"
    ))
    .bind(tenant.as_str())
    .bind(before)
    .bind(i64::from(limit))
    .bind(place.id())
    .fetch_all(&mut **tx)
    .await?;
    rows.into_iter().map(EntryColumns::read).collect()
}

async fn page(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    scope: Option<&Scope>,
    before: Option<i64>,
    limit: u16,
) -> Result<Vec<Entry>, sqlx::Error> {
    let rows: Vec<EntryColumns> = sqlx::query_as(select!(
        "",
        "($4::text IS NULL OR (level = $4 AND scope IS NOT DISTINCT FROM $5))"
    ))
    .bind(tenant.as_str())
    .bind(before)
    .bind(i64::from(limit))
    .bind(scope.map(Scope::level))
    .bind(scope.and_then(Scope::id))
    .fetch_all(&mut **tx)
    .await?;
    rows.into_iter().map(EntryColumns::read).collect()
}

impl EntryColumns {
    fn read(self) -> Result<Entry, sqlx::Error> {
        let role = self.actor_role.as_deref().map(Role::parse).transpose();
        let by = match (
            someone(self.actor, self.actor_person)?,
            role.map_err(decode)?,
        ) {
            (Some(someone), Some(role)) => Actor::Person(someone, role),
            _ => Actor::System,
        };
        Ok(Entry {
            number: self.entry,
            at: self.at,
            entry: NewEntry {
                scope: Scope::parse(&self.level, self.scope).map_err(decode)?,
                by,
                action: Audited::parse(&self.action).map_err(decode)?,
                target: someone(self.target, self.target_person)?,
                thing: self.target_thing,
                before: self.before.map(|json| json.0),
                after: self.after.map(|json| json.0),
                reason: self.reason,
                report: self.report,
            },
        })
    }
}

/// An entry's number and fingerprint, written `184:9f86d0…`. Kept somewhere the server can't
/// reach, it shows later whether everything up to that entry is still as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    /// The entry's number.
    pub entry: i64,
    /// Its fingerprint.
    pub fingerprint: [u8; 32],
}

impl fmt::Display for Mark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.entry, hex(&self.fingerprint))
    }
}

/// The text isn't a [`Mark`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not an audit log fingerprint: expected an entry's number, a colon and 64 hex digits")]
pub struct NotAMark;

impl FromStr for Mark {
    type Err = NotAMark;

    fn from_str(text: &str) -> Result<Self, NotAMark> {
        let (entry, digits) = text.trim().split_once(':').ok_or(NotAMark)?;
        let entry = entry.parse().map_err(|_| NotAMark)?;
        if digits.len() != 64 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(NotAMark);
        }
        let mut fingerprint = [0; 32];
        for (byte, at) in fingerprint.iter_mut().zip((0..64).step_by(2)) {
            let pair = digits.get(at..at + 2).ok_or(NotAMark)?;
            *byte = u8::from_str_radix(pair, 16).map_err(|_| NotAMark)?;
        }
        Ok(Self { entry, fingerprint })
    }
}

/// What's wrong with the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Fault {
    /// An entry doesn't say what it said.
    #[error("entry {0} has been changed")]
    Changed(i64),
    /// An entry doesn't follow the one before it.
    #[error("entry {0} doesn't follow the one before it: something there was changed or removed")]
    Broken(i64),
    /// An entry was cleared before the log's shortest time was up, which the server never does.
    #[error("entry {0} was cleared too early")]
    ClearedEarly(i64),
    /// The log isn't the one a kept fingerprint was taken from.
    #[error("entry {0} doesn't have the fingerprint that was kept")]
    NotAsKept(i64),
}

/// A log that has been checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checked {
    /// How many entries it has.
    pub entries: u64,
    /// How many of them have been cleared.
    pub cleared: u64,
    /// Its last entry's fingerprint, to keep somewhere else. `None` for an empty log.
    pub last: Option<Mark>,
}

/// An entry as the check needs it.
#[derive(sqlx::FromRow)]
struct Link {
    entry: i64,
    /// Microseconds since 1970.
    at: i64,
    digest: Vec<u8>,
    fingerprint: Vec<u8>,
    /// Neither is there once it's cleared.
    salt: Option<Vec<u8>>,
    says: Option<String>,
    /// Whether it's old enough to clear.
    old: bool,
}

/// Works out the whole chain again and compares it. With `kept`, an earlier [`Mark`], the log must
/// also still have that entry as it was.
///
/// # Errors
///
/// Returns an error if the database fails. A log with something wrong is an `Ok(Err(_))`, naming
/// the first entry that is.
pub async fn check(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    kept: Option<Mark>,
) -> Result<Result<Checked, Fault>, sqlx::Error> {
    let mut checked = Checked {
        entries: 0,
        cleared: 0,
        last: None,
    };
    let mut kept = kept;
    loop {
        // Every field of `says`, in this order, as migration 0016 digests them.
        let links: Vec<Link> = sqlx::query_as(
            "SELECT entry, (extract(epoch FROM at) * 1000000)::bigint AS at, digest, fingerprint,
                    salt, says, at < now() - make_interval(days => $3) AS old
             FROM (
                 SELECT entry, at, digest, fingerprint, salt, jsonb_build_array(
                            tenant, level, scope, actor_kind, actor, actor_person, actor_role,
                            action, target, target_person, target_thing, before, after, reason,
                            report)::text AS says
                 FROM audit_log WHERE tenant = $1 AND entry > $2
                 UNION ALL
                 SELECT entry, at, digest, fingerprint, NULL, NULL
                 FROM audit_log_cleared WHERE tenant = $1 AND entry > $2
             ) AS entries ORDER BY entry LIMIT $4",
        )
        .bind(tenant.as_str())
        .bind(checked.last.map_or(i64::MIN, |mark| mark.entry))
        .bind(i32::from(LEAST_DAYS))
        .bind(BATCH)
        .fetch_all(&mut **tx)
        .await?;
        if links.is_empty() {
            break;
        }
        for link in links {
            let mark = match follow(checked.last, &link) {
                Ok(mark) => mark,
                Err(fault) => return Ok(Err(fault)),
            };
            if kept.is_some_and(|kept| kept.entry == mark.entry) {
                if kept != Some(mark) {
                    return Ok(Err(Fault::NotAsKept(mark.entry)));
                }
                kept = None;
            }
            checked.entries += 1;
            checked.cleared += u64::from(link.says.is_none());
            checked.last = Some(mark);
        }
    }
    // The entry it was taken from has gone.
    Ok(kept.map_or(Ok(checked), |kept| Err(Fault::NotAsKept(kept.entry))))
}

/// The mark of an entry that rightly follows `previous`.
fn follow(previous: Option<Mark>, link: &Link) -> Result<Mark, Fault> {
    match (&link.salt, &link.says) {
        (Some(salt), Some(says)) => {
            let digest = Sha256::new().chain_update(salt).chain_update(says);
            if digest.finalize().as_slice() != link.digest {
                return Err(Fault::Changed(link.entry));
            }
        }
        _ if !link.old => return Err(Fault::ClearedEarly(link.entry)),
        _ => {}
    }
    let mut chain = Sha256::new();
    if let Some(previous) = previous {
        chain.update(previous.fingerprint);
    }
    chain.update(&link.digest);
    chain.update(format!("{}:{}", link.entry, link.at));
    let fingerprint: [u8; 32] = chain.finalize().into();
    if fingerprint.as_slice() != link.fingerprint {
        return Err(Fault::Broken(link.entry));
    }
    Ok(Mark {
        entry: link.entry,
        fingerprint,
    })
}

/// Clears entries older than `keep_days`, but for those of a case under a legal hold. What they
/// said goes and their fingerprints stay. Returns how many there were.
///
/// # Errors
///
/// Returns an error if the database fails, or for fewer than [`LEAST_DAYS`].
pub async fn clear(tx: &mut Tx<'_>, keep_days: u16) -> Result<i64, sqlx::Error> {
    // The function clears only the transaction's tenant.
    sqlx::query_scalar("SELECT clear_audit_log($1)")
        .bind(i32::from(keep_days))
        .fetch_one(&mut **tx)
        .await
}

/// Clears what's old, moderators' actions included, and checks the rest, now and then once a day, until the server stops. Each
/// time, the server's log gets the last entry's fingerprint, or an error if the chain is broken.
pub async fn tend_forever(db: PgPool, tenant: TenantId, keep_days: u16) {
    let mut every = tokio::time::interval(TEND_EVERY);
    loop {
        every.tick().await;
        match tend(&db, &tenant, keep_days).await {
            Ok(Ok(checked)) => {
                if let Some(last) = checked.last {
                    tracing::info!(
                        %tenant,
                        entries = checked.entries,
                        cleared = checked.cleared,
                        fingerprint = %last,
                        "the audit log is intact"
                    );
                }
            }
            Ok(Err(fault)) => {
                tracing::error!(%tenant, %fault, "the audit log is not intact");
            }
            Err(error) => tracing::warn!(%tenant, %error, "could not check the audit log"),
        }
    }
}

async fn tend(
    db: &PgPool,
    tenant: &TenantId,
    keep_days: u16,
) -> Result<Result<Checked, Fault>, sqlx::Error> {
    let mut tx = db::begin(db, tenant).await?;
    clear(&mut tx, keep_days).await?;
    actions::clear(&mut tx, keep_days).await?;
    tx.commit().await?;
    let mut tx = db::begin(db, tenant).await?;
    let checked = check(&mut tx, tenant, None).await?;
    tx.commit().await?;
    Ok(checked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_reads_back() {
        let mark = Mark {
            entry: 184,
            fingerprint: [0x9f; 32],
        };
        let text = mark.to_string();
        assert!(text.starts_with("184:9f9f"), "{text}");
        assert_eq!(text.parse(), Ok(mark));
        assert_eq!(format!(" {text}\n").parse(), Ok(mark), "as a file has it");
        let short = &text[..text.len() - 1];
        for bad in [
            "",
            "184",
            "184:",
            "x:9f",
            short,
            &format!("184:é{}", "9".repeat(62)),
        ] {
            assert_eq!(bad.parse::<Mark>(), Err(NotAMark), "{bad}");
        }
    }
}
