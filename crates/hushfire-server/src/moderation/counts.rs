//! Counts of what was reported and decided, for an operator's transparency report
//! ([ADR 0176](../../../../docs/adr/0176-statement-words-and-transparency-counts.md)).
//!
//! Each month is counted once it has ended, before its cases are old enough to be deleted, and then kept.
//! Everything is counted in the month it was decided in: a report still open isn't in here, which could tell an
//! operator that there's one about them.

use serde::Serialize;

use super::store::{Tx, decode};
use super::{Authority, Category, MeasureKind};
use crate::db::TenantTx;
use crate::tenant::TenantId;

/// How many of something there were in a month.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MonthCount {
    /// The month, such as `2026-12`.
    pub month: String,
    /// How many.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub amount: i64,
    /// Of what.
    #[serde(flatten)]
    pub of: Counted,
}

/// What a [`MonthCount`] counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "counted", rename_all = "kebab-case")]
pub enum Counted {
    /// Reports people made that were closed.
    Report {
        /// What they were about.
        category: Category,
        /// Whether something was done.
        acted: bool,
    },
    /// Names and photos that the instance's own check found, and a moderator closed.
    Flag {
        /// Whether something was done.
        acted: bool,
    },
    /// The hours it took to close half of the reports. The amount is the hours.
    Hours,
    /// Actions that someone was sent a statement of reasons for.
    Action {
        /// What was done.
        kind: MeasureKind,
        /// The rule it was done under.
        rule: Category,
        /// Whether an automatic check did it.
        automatic: bool,
    },
    /// Appeals decided.
    Appeal {
        /// Whether the decision was undone.
        overturned: bool,
        /// Whether it was the second, to the instance's team about what a space decided.
        second: bool,
    },
    /// Cases an operator recorded as reported to the authorities.
    Referral {
        /// To whom.
        authority: Authority,
    },
}

/// Counts the months that have ended and haven't been counted. Returns how many counts that made.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn keep(tx: &mut Tx<'_>, tenant: &TenantId) -> Result<u64, sqlx::Error> {
    let made = sqlx::query(
        "INSERT INTO transparency_counts (tenant, month, counted, name, result, amount)
         SELECT $1, e.month, e.counted, e.name, e.result, e.amount FROM (
             SELECT date_trunc('month', r.closed_at AT TIME ZONE 'UTC')::date AS month,
                    CASE WHEN m.about = 'name' THEN 'flag' ELSE 'report' END AS counted,
                    CASE WHEN m.about = 'name' THEN '' ELSE m.category END AS name,
                    r.outcome AS result, count(*) AS amount
             FROM reports AS m
             JOIN reports AS r ON r.tenant = $1 AND r.id = coalesce(m.part_of, m.id)
             WHERE m.tenant = $1 AND r.closed_at IS NOT NULL
             GROUP BY 1, 2, 3, 4
             UNION ALL
             SELECT date_trunc('month', h.closed_at AT TIME ZONE 'UTC')::date, 'hours', '', '',
                    ceil(percentile_disc(0.5) WITHIN GROUP (
                        ORDER BY extract(epoch FROM h.closed_at - h.created_at)) / 3600)::bigint
             FROM reports AS h
             WHERE h.tenant = $1 AND h.closed_at IS NOT NULL AND h.about <> 'name' AND h.part_of IS NULL
             GROUP BY 1
             UNION ALL
             SELECT date_trunc('month', a.given_at AT TIME ZONE 'UTC')::date,
                    CASE WHEN a.given_by_kind = 'system' THEN 'automatic' ELSE 'action' END,
                    a.kind, a.rule, count(*)
             FROM moderation_actions AS a
             WHERE a.tenant = $1 AND a.rule IS NOT NULL AND a.kind <> 'note'
             GROUP BY 1, 2, 3, 4
             UNION ALL
             SELECT date_trunc('month', p.decided_at AT TIME ZONE 'UTC')::date, 'appeal', p.outcome,
                    p.round::text, count(*)
             FROM appeals AS p WHERE p.tenant = $1 AND p.outcome IS NOT NULL
             GROUP BY 1, 3, 4
             UNION ALL
             SELECT date_trunc('month', f.recorded_at AT TIME ZONE 'UTC')::date, 'referral', f.authority,
                    '', count(*)
             FROM referrals AS f WHERE f.tenant = $1
             GROUP BY 1, 3
         ) AS e
         WHERE e.month < date_trunc('month', now() AT TIME ZONE 'UTC')::date
           AND NOT EXISTS (
               SELECT 1 FROM transparency_counts AS c WHERE c.tenant = $1 AND c.month = e.month)
         ON CONFLICT DO NOTHING",
    )
    .bind(tenant.as_str())
    .execute(&mut **tx)
    .await?;
    Ok(made.rows_affected())
}

/// Every count, the latest month first.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn all(tx: &mut TenantTx, tenant: &TenantId) -> Result<Vec<MonthCount>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT to_char(month, 'YYYY-MM') AS month, counted, name, result, amount
         FROM transparency_counts WHERE tenant = $1
         ORDER BY transparency_counts.month DESC, counted, name, result",
    )
    .bind(tenant.as_str())
    .fetch_all(&mut **tx)
    .await?;
    rows.into_iter().map(Row::read).collect()
}

#[derive(sqlx::FromRow)]
struct Row {
    month: String,
    counted: String,
    name: String,
    result: String,
    amount: i64,
}

impl Row {
    fn read(self) -> Result<MonthCount, sqlx::Error> {
        let (name, result) = (self.name.as_str(), self.result.as_str());
        let of = match self.counted.as_str() {
            "report" => Counted::Report {
                category: Category::parse(name).map_err(decode)?,
                acted: result == "action",
            },
            "flag" => Counted::Flag {
                acted: result == "action",
            },
            "hours" => Counted::Hours,
            "appeal" => Counted::Appeal {
                overturned: name == "overturned",
                second: result == "2",
            },
            "referral" => Counted::Referral {
                authority: Authority::parse(name).map_err(decode)?,
            },
            how => Counted::Action {
                kind: MeasureKind::parse(name).map_err(decode)?,
                rule: Category::parse(result).map_err(decode)?,
                automatic: how == "automatic",
            },
        };
        Ok(MonthCount {
            month: self.month,
            amount: self.amount,
            of,
        })
    }
}
