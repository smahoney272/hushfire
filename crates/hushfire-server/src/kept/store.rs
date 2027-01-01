//! Kept setups in the database.

use hushfire_board::SetupChanges;
use hushfire_engine::id::Name;
use sqlx::types::Json;
use uuid::Uuid;

use super::protocol::KeptSetup;
use crate::db::TenantTx;
use crate::spaces::SpaceId;
use crate::tenant::TenantId;

#[derive(sqlx::FromRow)]
pub(super) struct Row {
    pub(super) name: String,
    pub(super) game: String,
    pub(super) modifiers: Vec<String>,
    pub(super) changes: Json<SetupChanges>,
}

impl From<Row> for KeptSetup {
    fn from(row: Row) -> Self {
        let named = row.modifiers.iter().map(Name::new);
        Self {
            name: row.name,
            game: row.game,
            modifiers: named.filter_map(Result::ok).collect(),
            changes: row.changes.0,
        }
    }
}

/// One shared in a space.
pub(super) struct SharedRow {
    pub(super) setup: KeptSetup,
    pub(super) shared_by: Option<Uuid>,
    /// What they're called there, if they're in it.
    pub(super) by: Option<String>,
}

pub(super) fn modifiers(setup: &KeptSetup) -> Vec<&str> {
    setup.modifiers.iter().map(Name::as_str).collect()
}

pub(super) async fn of_account(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<KeptSetup>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT name, game, modifiers, changes FROM account_setups
         WHERE tenant = $1 AND account = $2 ORDER BY lower(name), name",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows.into_iter().map(KeptSetup::from).collect())
}

/// Keeps one, unless the account has `most` others already. Returns whether it did.
pub(super) async fn keep(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
    setup: &KeptSetup,
    most: i64,
) -> Result<bool, sqlx::Error> {
    // Two at once would each count the others. The account's row is locked, so they take turns.
    sqlx::query("SELECT 1 FROM accounts WHERE tenant = $1 AND id = $2 FOR UPDATE")
        .bind(tenant.as_str())
        .bind(account)
        .execute(&mut **tx)
        .await?;
    let others: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM account_setups WHERE tenant = $1 AND account = $2 AND name <> $3",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(&setup.name)
    .fetch_one(&mut **tx)
    .await?;
    if others >= most {
        return Ok(false);
    }
    sqlx::query(
        "INSERT INTO account_setups (tenant, account, name, game, modifiers, changes)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (tenant, account, name) DO UPDATE
             SET game = excluded.game, modifiers = excluded.modifiers, changes = excluded.changes,
                 kept_at = now()
             WHERE account_setups.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(&setup.name)
    .bind(&setup.game)
    .bind(modifiers(setup))
    .bind(Json(&setup.changes))
    .execute(&mut **tx)
    .await?;
    Ok(true)
}

pub(super) async fn forget(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
    name: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM account_setups WHERE tenant = $1 AND account = $2 AND name = $3")
        .bind(tenant.as_str())
        .bind(account)
        .bind(name)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub(super) async fn of_space(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
) -> Result<Vec<SharedRow>, sqlx::Error> {
    #[derive(sqlx::FromRow)]
    struct Found {
        #[sqlx(flatten)]
        row: Row,
        shared_by: Option<Uuid>,
        called: Option<String>,
    }
    let found: Vec<Found> = sqlx::query_as(
        "SELECT s.name, s.game, s.modifiers, s.changes, s.shared_by, m.name AS called
         FROM space_setups AS s
         LEFT JOIN scope_members AS m
             ON m.tenant = $1 AND m.scope = s.scope AND m.account = s.shared_by
         WHERE s.tenant = $1 AND s.scope = $2 ORDER BY lower(s.name), s.name",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .fetch_all(&mut **tx)
    .await?;
    let shared = found.into_iter().map(|found| SharedRow {
        setup: found.row.into(),
        shared_by: found.shared_by,
        by: found.called,
    });
    Ok(shared.collect())
}

/// What came of sharing one.
pub(super) enum Shared {
    Done,
    /// The space has as many as it can.
    Full,
    /// Someone else's there has that name.
    NameTaken,
}

/// Shares one in a space the transaction has locked.
pub(super) async fn share(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
    by: Uuid,
    setup: &KeptSetup,
    most: i64,
) -> Result<Shared, sqlx::Error> {
    let others: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM space_setups WHERE tenant = $1 AND scope = $2 AND name <> $3",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(&setup.name)
    .fetch_one(&mut **tx)
    .await?;
    if others >= most {
        return Ok(Shared::Full);
    }
    let done = sqlx::query(
        "INSERT INTO space_setups (tenant, scope, name, game, modifiers, changes, shared_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (tenant, scope, name) DO UPDATE
             SET game = excluded.game, modifiers = excluded.modifiers, changes = excluded.changes
             WHERE space_setups.tenant = $1 AND space_setups.shared_by = $7",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(&setup.name)
    .bind(&setup.game)
    .bind(modifiers(setup))
    .bind(Json(&setup.changes))
    .bind(by)
    .execute(&mut **tx)
    .await?;
    Ok(if done.rows_affected() == 0 {
        Shared::NameTaken
    } else {
        Shared::Done
    })
}

/// Who shared the one with this name, if there is one. Their account may be gone.
pub(super) async fn shared_by(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
    name: &str,
) -> Result<Option<Option<Uuid>>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT shared_by FROM space_setups WHERE tenant = $1 AND scope = $2 AND name = $3",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(name)
    .fetch_optional(&mut **tx)
    .await
}

pub(super) async fn unshare(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
    name: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM space_setups WHERE tenant = $1 AND scope = $2 AND name = $3")
        .bind(tenant.as_str())
        .bind(space.0)
        .bind(name)
        .execute(&mut **tx)
        .await?;
    Ok(())
}
