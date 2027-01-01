//! What an instance has to have in place before it offers teens-only spaces, and which adults may help run
//! them ([ADR 0062](../../../../docs/adr/0062-teens-only-spaces.md)).

use serde::Serialize;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::ages::Audience;
use super::settings::{InvalidSettings, SafetySettings, TeensOnlyStaff};
use crate::moderation::audit::{NewEntry, log};
use crate::moderation::{Actor, Audited, Role, Scope, Someone};
use crate::tenant::TenantId;

type Tx<'a> = Transaction<'a, Postgres>;

/// The most characters in the safeguarding lead's name and how to reach them.
pub const MOST_IN_LEAD: usize = 160;
/// The longest an instance can say it takes to look at an urgent report, in hours.
pub const MOST_HOURS: u16 = 72;

/// What the operator has filled in. Anyone can read it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Checklist {
    /// Who answers for young people's safety here.
    pub lead: Option<String>,
    /// Within how many hours someone looks at an urgent report.
    pub response_hours: Option<u16>,
    /// Whether the operator chose to go without the rest.
    pub waived: bool,
}

/// An adult an operator has recorded as checked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct VettedRow {
    /// Their account.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub account: Uuid,
    /// An email address to know them by, if they have one.
    pub address: Option<String>,
    /// When the check was done, such as `2026-12-24`.
    pub checked_on: String,
    /// Whether they're an operator or a moderator of the instance.
    pub in_team: bool,
}

/// Locks the checklist, who's vetted and what depends on them until the transaction ends.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn lock(tx: &mut Tx<'_>, tenant: &TenantId) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('hushfire.teens-only:' || $1, 0))")
        .bind(tenant.as_str())
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// What's filled in.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn checklist(tx: &mut Tx<'_>, tenant: &TenantId) -> Result<Checklist, sqlx::Error> {
    let row: Option<(Option<String>, Option<i32>, bool)> =
        sqlx::query_as("SELECT lead, response_hours, waived FROM safeguarding WHERE tenant = $1")
            .bind(tenant.as_str())
            .fetch_optional(&mut **tx)
            .await?;
    Ok(
        row.map_or_else(Checklist::default, |(lead, hours, waived)| Checklist {
            lead,
            response_hours: hours.and_then(|hours| u16::try_from(hours).ok()),
            waived,
        }),
    )
}

/// Whether someone who deals with the instance's reports is vetted.
async fn team_is_vetted(tx: &mut Tx<'_>, tenant: &TenantId) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM instance_team AS t
             JOIN vetted AS v ON v.tenant = $1 AND v.account = t.account
             WHERE t.tenant = $1 AND t.role IN ('operator', 'moderator'))",
    )
    .bind(tenant.as_str())
    .fetch_one(&mut **tx)
    .await
}

/// Whether everything's in place to offer teens-only spaces.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn is_ready(tx: &mut Tx<'_>, tenant: &TenantId) -> Result<bool, sqlx::Error> {
    let list = checklist(tx, tenant).await?;
    Ok(list.waived
        || (list.lead.is_some()
            && list.response_hours.is_some()
            && team_is_vetted(tx, tenant).await?))
}

/// Whether the checklist allows these settings of the instance's.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn allows(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    settings: &SafetySettings,
) -> Result<Result<(), InvalidSettings>, sqlx::Error> {
    if settings.teens_only_staff == TeensOnlyStaff::AnyAdult && !checklist(tx, tenant).await?.waived
    {
        return Ok(Err(InvalidSettings::UnvettedStaff));
    }
    if settings.audiences.offers(Audience::TeensOnly) && !is_ready(tx, tenant).await? {
        return Ok(Err(InvalidSettings::TeensOnly));
    }
    Ok(Ok(()))
}

/// Whether an account is an adult's who may help run a teens-only space: this one, or any the instance's
/// rules allow.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn may_run(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    place: Option<Uuid>,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT runs_teens_spaces($1, $2, $3)")
        .bind(tenant.as_str())
        .bind(account)
        .bind(place)
        .fetch_one(&mut **tx)
        .await
}

/// Whether an account in the instance's team may handle a teens-only space's reports.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn may_moderate(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    place: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT handles_teens_cases($1, $2, $3)")
        .bind(tenant.as_str())
        .bind(account)
        .bind(place)
        .fetch_one(&mut **tx)
        .await
}

/// Everyone recorded as checked, the first recorded first.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn everyone(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
) -> Result<Vec<VettedRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT v.account, (
             SELECT min(m.subject) FROM account_methods AS m
             WHERE m.tenant = $1 AND m.account = v.account AND m.kind = 'email') AS address,
             to_char(v.checked_on, 'YYYY-MM-DD') AS checked_on, EXISTS (
             SELECT 1 FROM instance_team AS t
             WHERE t.tenant = $1 AND t.account = v.account
               AND t.role IN ('operator', 'moderator')) AS in_team
         FROM vetted AS v WHERE v.tenant = $1 ORDER BY v.recorded_at, v.account",
    )
    .bind(tenant.as_str())
    .fetch_all(&mut **tx)
    .await
}

/// Changes the checklist for the operator `by`, and logs it.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn fill_in(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    by: Uuid,
    to: &Checklist,
) -> Result<(), sqlx::Error> {
    let was = checklist(tx, tenant).await?;
    if was == *to {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO safeguarding (tenant, lead, response_hours, waived) VALUES ($1, $2, $3, $4)
         ON CONFLICT (tenant) DO UPDATE SET lead = $2, response_hours = $3, waived = $4,
             changed_at = now() WHERE safeguarding.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(&to.lead)
    .bind(to.response_hours.map(i32::from))
    .bind(to.waived)
    .execute(&mut **tx)
    .await?;
    let said = |list: &Checklist| {
        serde_json::json!({
            "lead": list.lead, "response_hours": list.response_hours, "waived": list.waived,
        })
    };
    let change = (Some(said(&was)), Some(said(to)));
    record(tx, tenant, by, None, Audited::SafeguardingChanged, change).await
}

/// Records when an account's owner was checked, or with `None` that they no longer count as checked, for
/// the operator `by`, and logs it.
///
/// # Errors
///
/// Returns an error if the database fails, or `checked_on` isn't a [date](is_past_date).
pub(crate) async fn vet(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    by: Uuid,
    whom: Uuid,
    checked_on: Option<&str>,
) -> Result<(), sqlx::Error> {
    let was: Option<String> = sqlx::query_scalar(
        "SELECT to_char(checked_on, 'YYYY-MM-DD') FROM vetted WHERE tenant = $1 AND account = $2",
    )
    .bind(tenant.as_str())
    .bind(whom)
    .fetch_optional(&mut **tx)
    .await?;
    if was.as_deref() == checked_on {
        return Ok(());
    }
    if let Some(date) = checked_on {
        sqlx::query(
            "INSERT INTO vetted (tenant, account, checked_on) VALUES ($1, $2, $3::date)
             ON CONFLICT (tenant, account) DO UPDATE SET checked_on = $3::date
                 WHERE vetted.tenant = $1",
        )
        .bind(tenant.as_str())
        .bind(whom)
        .bind(date)
        .execute(&mut **tx)
        .await?;
    } else {
        sqlx::query("DELETE FROM vetted WHERE tenant = $1 AND account = $2")
            .bind(tenant.as_str())
            .bind(whom)
            .execute(&mut **tx)
            .await?;
    }
    let said = |date: &str| serde_json::json!({ "checked_on": date });
    let change = (was.as_deref().map(said), checked_on.map(said));
    record(tx, tenant, by, Some(whom), Audited::VettingChanged, change).await
}

async fn record(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    by: Uuid,
    whom: Option<Uuid>,
    action: Audited,
    (before, after): (Option<serde_json::Value>, Option<serde_json::Value>),
) -> Result<(), sqlx::Error> {
    let entry = NewEntry {
        scope: Scope::Instance,
        by: Actor::Person(Someone::Account(by), Role::Operator),
        action,
        target: whom.map(Someone::Account),
        thing: None,
        before,
        after,
        reason: None,
        report: None,
    };
    log(tx, tenant, &entry).await
}

/// Whether this is a real date, as `2026-12-24`, from 1990 to today.
///
/// # Errors
///
/// Returns an error if the database, whose clock this goes by, fails.
pub(crate) async fn is_past_date(tx: &mut Tx<'_>, given: &str) -> Result<bool, sqlx::Error> {
    if !is_date(given) {
        return Ok(false);
    }
    // A day ahead, for whoever is further east than the server's clock.
    sqlx::query_scalar("SELECT $1::date BETWEEN '1990-01-01' AND current_date + 1")
        .bind(given)
        .fetch_one(&mut **tx)
        .await
}

fn is_date(given: &str) -> bool {
    let shaped = given.len() == 10
        && given.bytes().enumerate().all(|(at, byte)| match at {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    if !shaped {
        return false;
    }
    let number = |from: usize, to: usize| given[from..to].parse::<u32>().unwrap_or(0);
    let (year, month, day) = (number(0, 4), number(5, 7), number(8, 10));
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    (1..=days).contains(&day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_dates_are_dates() {
        for date in ["2026-12-24", "2024-02-29", "2000-02-29", "1999-01-31"] {
            assert!(is_date(date), "{date}");
        }
        for not in [
            "",
            "2026-02-29",
            "1900-02-29",
            "2026-13-01",
            "2026-00-10",
            "2026-04-31",
            "2026-1-1",
            "24-12-2026",
            "2026-12-2é",
            "2026-12-24 ",
        ] {
            assert!(!is_date(not), "{not}");
        }
    }
}
