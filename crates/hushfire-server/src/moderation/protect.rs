//! Protective holds: an adult reported for child safety can't contact minors outside games while
//! the report is reviewed ([safety.md section 5](../../../../docs/design/safety.md#5-moderation),
//! [ADR 0049](../../../../docs/adr/0049-protections-for-minors.md)).
//!
//! A hold is placed in the transaction that keeps the report, so no way of reporting can miss it.
//! It ends when the case closes, or when a moderator or an appeal lifts it. What it stops is up to
//! the policy engine ([`Person::held`](crate::safety::Person::held)).

use uuid::Uuid;

use super::store::{NewAction, NewReport, Tx, act, lift};
use super::{About, Actor, Category, Measure, Scope, Someone};
use crate::safety::{AgeBand, ProtectiveHold, settings_now};
use crate::tenant::TenantId;

/// Why a hold was placed, as its account is told. It doesn't say they did anything.
const WHY: &str = "Someone made a report that we have to look into. Until we have, your account \
                   can't send direct messages or friend requests to people under 18. You can still \
                   play. This happens before anyone has read the report, so it isn't a decision \
                   about you.";
/// Why it was lifted when its case closed.
const REVIEWED: &str = "The report has been reviewed.";

/// Holds whoever a report in `case` is about, if it's an urgent child-safety report about an
/// adult's account and the instance has holds on. A case gets one hold, so lifting it lasts even
/// if more reports come in.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(super) async fn hold(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    case: Uuid,
    report: &NewReport,
) -> Result<(), sqlx::Error> {
    let (Category::ChildSafety, Some(Someone::Account(account))) =
        (report.category, report.subject)
    else {
        return Ok(());
    };
    // Adding a pack contacts nobody, and anyone can report one without saying who they are.
    if matches!(report.about, About::Pack(_)) {
        return Ok(());
    }
    // If the settings make no sense, the default protects people.
    let on = match settings_now(tx, tenant).await {
        Ok(settings) => settings.unwrap_or_default().protective_hold == ProtectiveHold::On,
        Err(crate::safety::RulesError::Sqlx(error)) => return Err(error),
        Err(error) => {
            tracing::error!(%error, "holding someone without knowing whether holds are on");
            true
        }
    };
    if !on {
        return Ok(());
    }
    // Locking the account makes two reports at once place one hold.
    let band: Option<String> = sqlx::query_scalar(
        "SELECT age_band FROM accounts WHERE tenant = $1 AND id = $2 FOR NO KEY UPDATE",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_optional(&mut **tx)
    .await?;
    if band.as_deref() != Some(AgeBand::Adult.as_str()) {
        return Ok(());
    }
    let had_one: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM moderation_actions
         WHERE tenant = $1 AND report = $2 AND kind = 'protective-hold')",
    )
    .bind(tenant.as_str())
    .bind(case)
    .fetch_one(&mut **tx)
    .await?;
    if had_one {
        return Ok(());
    }
    let action = NewAction {
        report: Some(case),
        scope: Scope::Instance,
        acting_for: None,
        measure: Measure::ProtectiveHold,
        subject: report.subject,
        rule: Some(report.category),
        by: Actor::System,
        reason: WHY.to_owned(),
    };
    act(tx, tenant, &action).await.map(drop)
}

/// Lifts a case's hold, because `by` is closing it.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(super) async fn release(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    case: Uuid,
    by: Actor,
) -> Result<(), sqlx::Error> {
    let holds: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM moderation_actions
         WHERE tenant = $1 AND report = $2 AND kind = 'protective-hold' AND lifted_at IS NULL",
    )
    .bind(tenant.as_str())
    .bind(case)
    .fetch_all(&mut **tx)
    .await?;
    for hold in holds {
        lift(tx, tenant, hold, by, REVIEWED).await?;
    }
    Ok(())
}

/// Whether an account is held now, in any case.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn is_held(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM moderation_actions
         WHERE tenant = $1 AND subject = $2 AND kind = 'protective-hold' AND lifted_at IS NULL)",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_one(&mut **tx)
    .await
}
