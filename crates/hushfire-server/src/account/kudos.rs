//! What people were thanked for after games ([ADR 0128](../../../../docs/adr/0128-kudos.md)).
//!
//! Visibility: someone sees how many people thanked them for each thing, and never who. Others see it only for whoever runs
//! a game they're shown, rounded down, so that it can't be used to recognise someone who goes by another name elsewhere.

use std::collections::{BTreeMap, BTreeSet};

use axum::Json;
use axum::extract::State;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::protocol::{Kudo, KudosCount};
use super::session::CurrentSession;
use super::{AccountError, unavailable};
use crate::tenant::TenantId;
use crate::{AppState, db};

type Tx<'a> = Transaction<'a, Postgres>;

/// The counts that others are shown. Fewer than the first aren't shown at all.
const SHOWN: [u32; 8] = [3, 5, 10, 20, 50, 100, 200, 500];

/// `GET /api/account/kudos`: what the signed-in account was thanked for.
///
/// # Errors
///
/// Refuses a request that isn't signed in.
pub async fn own(
    State(state): State<AppState>,
    current: CurrentSession,
) -> Result<Json<Vec<KudosCount>>, AccountError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let all = of(&mut tx, tenant, current.account).await;
    Ok(Json(all.map_err(unavailable)?))
}

/// What an account was thanked for, and by how many people.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<KudosCount>, sqlx::Error> {
    let rows = sqlx::query_as(
        "SELECT kind, count(*) FROM kudos WHERE tenant = $1 AND given_to = $2
         GROUP BY kind ORDER BY count(*) DESC, kind",
    );
    let rows = rows.bind(tenant.as_str()).bind(account);
    Ok(counted(rows.fetch_all(&mut **tx).await?))
}

/// What an account thanked others for, and how many of them. It's only for its own download.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn given(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<KudosCount>, sqlx::Error> {
    let rows = sqlx::query_as(
        "SELECT kind, count(*) FROM kudos WHERE tenant = $1 AND given_by = $2
         GROUP BY kind ORDER BY count(*) DESC, kind",
    );
    let rows = rows.bind(tenant.as_str()).bind(account);
    Ok(counted(rows.fetch_all(&mut **tx).await?))
}

fn counted(rows: Vec<(Kudo, i64)>) -> Vec<KudosCount> {
    let count = |(kind, count)| KudosCount {
        kind,
        count: u32::try_from(count).unwrap_or(u32::MAX),
    };
    rows.into_iter().map(count).collect()
}

/// What others are shown of these counts.
pub(crate) fn shown(counts: &BTreeMap<Kudo, u32>) -> Vec<KudosCount> {
    let shown = |(kind, count): (&Kudo, &u32)| {
        let count = SHOWN.into_iter().rfind(|least| least <= count)?;
        Some(KudosCount { kind: *kind, count })
    };
    counts.iter().filter_map(shown).collect()
}

/// Notes what one account thanks another for. Nothing's kept if there's a block between them, and whoever asked isn't
/// told so.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn give(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    (by, to): (Uuid, Uuid),
    kudos: &BTreeSet<Kudo>,
) -> Result<(), sqlx::Error> {
    let kinds: Vec<Kudo> = kudos.iter().copied().collect();
    sqlx::query(
        "INSERT INTO kudos (tenant, given_to, given_by, kind)
         SELECT $1, $2, $3, k.kind FROM unnest($4::text[]) AS k (kind)
         WHERE NOT EXISTS (SELECT 1 FROM blocks WHERE tenant = $1
                           AND ((blocker = $2 AND blocked = $3) OR (blocker = $3 AND blocked = $2)))
         ON CONFLICT (tenant, given_to, given_by, kind) DO NOTHING",
    )
    .bind(tenant.as_str())
    .bind(to)
    .bind(by)
    .bind(kinds)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Takes away what two people thanked each other for, now that one has blocked the other.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn part(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    (one, other): (Uuid, Uuid),
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM kudos WHERE tenant = $1
         AND ((given_to = $2 AND given_by = $3) OR (given_to = $3 AND given_by = $2))",
    )
    .bind(tenant.as_str())
    .bind(one)
    .bind(other)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn others_see_rounded_counts_and_none_of_the_smallest() {
        let seen = |count| {
            let counts = BTreeMap::from([(Kudo::Welcoming, count)]);
            shown(&counts).first().map(|shown| shown.count)
        };
        let expected = [None, None, Some(3), Some(3), Some(10), Some(500)];
        assert_eq!([0, 2, 3, 4, 19, 9000].map(seen), expected);
    }
}
