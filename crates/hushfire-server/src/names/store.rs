//! What moderators have said about names, and the check that puts it together with the word lists.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use super::fold::{key, same};
use super::{Names, Part, Verdict};
use crate::db::TenantTx;
use crate::moderation::audit::{NewEntry, log};
use crate::moderation::store::{self as reports, NewReport};
use crate::moderation::{About, Actor, Audited, Category, Scope, Someone};
use crate::room::protocol::{Introduction, JoinError};
use crate::safety::NameRules;
use crate::tenant::TenantId;

/// Who is introducing themself, and where.
#[derive(Debug, Clone, Copy)]
pub struct Asking<'a> {
    /// What they want to be called.
    pub intro: &'a Introduction,
    /// The rules where they are.
    pub rules: NameRules,
    /// Whether they run the game.
    pub narrator: bool,
    /// Their account, if they have one.
    pub account: Option<Uuid>,
    /// A name they've been told to change, if that's why they're asked.
    pub not: Option<&'a str>,
}

/// Something that can be used, and that a moderator should look at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flagged {
    /// What it is.
    pub part: Part,
    /// It.
    pub text: String,
}

/// What the check found, as it's kept with a report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    /// It's in use, and has a word moderators look at.
    Flagged,
    /// It was refused, and someone asks for it to be allowed.
    Refused,
}

/// The part of a report's evidence the check wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Checked {
    /// What the check found.
    pub outcome: Outcome,
    /// What it is.
    pub part: Part,
    /// It.
    pub text: String,
}

#[derive(Serialize, Deserialize)]
struct Evidence {
    version: u8,
    check: Checked,
}

impl Checked {
    /// Reads it from a report's evidence, if the check wrote any.
    #[must_use]
    pub fn read(evidence: &Value) -> Option<Self> {
        let evidence: Evidence = serde_json::from_value(evidence.clone()).ok()?;
        Some(evidence.check)
    }
}

/// Checks what someone wants to be called. It can be used unless this says why not, and whatever's
/// returned is for a moderator to look at.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn check(
    names: &Names,
    tx: &mut TenantTx,
    tenant: &TenantId,
    asking: Asking<'_>,
) -> Result<Result<Vec<Flagged>, JoinError>, sqlx::Error> {
    let Asking {
        intro,
        rules,
        narrator,
        account,
        not,
    } = asking;
    // A moderator's decision about this person comes before one about the name.
    if not.is_some_and(|not| same(not, &intro.name))
        || taken_away(tx, tenant, account, &intro.name).await?
    {
        return Ok(Err(JoinError::NameChanged));
    }
    let name = names.name(&intro.name, rules, narrator);
    let mut given = vec![(Part::Name, &intro.name, name)];
    if let Some(pronouns) = &intro.pronouns {
        given.push((Part::Pronouns, pronouns, names.text(pronouns, rules)));
    }
    let mut flagged = Vec::new();
    for (part, text, verdict) in given {
        if verdict == Verdict::Allow || is_allowed(tx, tenant, text).await? {
            continue;
        }
        match (verdict, part) {
            (Verdict::Impersonates, _) => return Ok(Err(JoinError::Impersonates)),
            (Verdict::Block, Part::Name) => return Ok(Err(JoinError::NameBlocked)),
            (Verdict::Block, Part::Pronouns) => return Ok(Err(JoinError::PronounsBlocked)),
            (Verdict::Flag | Verdict::Allow, _) => flagged.push(Flagged {
                part,
                text: text.clone(),
            }),
        }
    }
    Ok(Ok(flagged))
}

/// Whether a moderator had this account change this name, and that stands.
async fn taken_away(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Option<Uuid>,
    name: &str,
) -> Result<bool, sqlx::Error> {
    let Some(account) = account else {
        return Ok(false);
    };
    let called: Vec<String> = sqlx::query_scalar(
        "SELECT called FROM moderation_actions
         WHERE tenant = $1 AND subject = $2 AND kind = 'force-rename' AND lifted_at IS NULL",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await?;
    Ok(called.iter().any(|called| same(called, name)))
}

/// Whether a moderator said this text is fine here.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn is_allowed(
    tx: &mut TenantTx,
    tenant: &TenantId,
    text: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM allowed_names WHERE tenant = $1 AND key = $2)")
        .bind(tenant.as_str())
        .bind(key(text))
        .fetch_one(&mut **tx)
        .await
}

/// What a moderator decided about a text the check found.
#[expect(
    missing_debug_implementations,
    reason = "a moderator's reason must not reach the server's logs"
)]
#[derive(Clone, Copy)]
pub struct Decision<'a> {
    /// Whether it's fine here.
    pub allow: bool,
    /// Who decided.
    pub by: Actor,
    /// The case they decided it in.
    pub case: Uuid,
    /// Why.
    pub reason: &'a str,
}

/// A moderator says a text is fine here, or no longer is, which goes in the audit log. Returns
/// whether that changed anything.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn allow(
    tx: &mut TenantTx,
    tenant: &TenantId,
    text: &str,
    decision: Decision<'_>,
) -> Result<bool, sqlx::Error> {
    let Decision {
        allow,
        by,
        case,
        reason,
    } = decision;
    let key = key(text);
    let change = if allow {
        "INSERT INTO allowed_names (tenant, key) VALUES ($1, $2) ON CONFLICT DO NOTHING"
    } else {
        "DELETE FROM allowed_names WHERE tenant = $1 AND key = $2"
    };
    let changed = sqlx::query(change)
        .bind(tenant.as_str())
        .bind(&key)
        .execute(&mut **tx)
        .await?
        .rows_affected();
    if changed == 0 {
        return Ok(false);
    }
    let entry = NewEntry {
        scope: Scope::Instance,
        by,
        action: Audited::NameAllowed,
        target: None,
        thing: Some(key),
        before: Some(serde_json::json!({ "allowed": !allow })),
        after: Some(serde_json::json!({ "allowed": allow })),
        reason: Some(reason.to_owned()),
        report: Some(case),
    };
    log(tx, tenant, &entry).await?;
    Ok(true)
}

/// Shows a moderator what the check flagged about someone in a room. An account that's already in
/// the queue for the same thing isn't put there again.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn flag(
    tx: &mut TenantTx,
    tenant: &TenantId,
    room: (&str, Option<i32>),
    who: Someone,
    flagged: Vec<Flagged>,
) -> Result<Vec<Uuid>, sqlx::Error> {
    let mut filed = Vec::new();
    for Flagged { part, text } in flagged {
        if let Someone::Account(account) = who
            && is_queued(tx, tenant, account, &text).await?
        {
            continue;
        }
        let report = NewReport {
            // Whether a name is allowed is the instance's to say.
            place: None,
            room: Some((room.0.to_owned(), room.1)),
            reporter: None,
            about: About::Person,
            subject: Some(who),
            photo: None,
            category: Category::Other,
            words: String::new(),
            evidence: evidence(Outcome::Flagged, part, text)?,
        };
        filed.push(reports::file_report(tx, tenant, &report).await?);
    }
    Ok(filed)
}

async fn is_queued(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
    text: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM reports AS m
             JOIN reports AS r ON r.tenant = $1 AND r.id = coalesce(m.part_of, m.id)
             WHERE m.tenant = $1 AND m.subject = $2 AND r.status <> 'closed'
               AND m.evidence -> 'check' ->> 'text' = $3)",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(text)
    .fetch_one(&mut **tx)
    .await
}

/// Asks a moderator to allow what the check refused. Asking again for the same thing joins the
/// first, while it waits.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn ask(
    tx: &mut TenantTx,
    tenant: &TenantId,
    part: Part,
    text: &str,
    words: &str,
) -> Result<Uuid, sqlx::Error> {
    let report = NewReport {
        place: None,
        room: None,
        reporter: None,
        about: About::Name(key(text)),
        subject: None,
        photo: None,
        category: Category::Other,
        words: words.to_owned(),
        evidence: evidence(Outcome::Refused, part, text.to_owned())?,
    };
    reports::file_report(tx, tenant, &report).await
}

fn evidence(outcome: Outcome, part: Part, text: String) -> Result<Value, sqlx::Error> {
    let check = Checked {
        outcome,
        part,
        text,
    };
    serde_json::to_value(Evidence { version: 1, check })
        .map_err(|e| sqlx::Error::Encode(Box::new(e)))
}
