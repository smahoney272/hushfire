//! Idempotent development seed data for local runs.
//!
//! Running [`run`] applies pending database migrations first and then inserts or updates
//! development records safely so it can be run repeatedly without errors or duplicates. Each table
//! gets its own idempotent `seed_*` step here. CONTRIBUTING.md lists what they add: keep it in step.
//!
//! Never run it on a real instance: it adds an account anyone who reads this file can sign in to.

use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::account::secret::{Code, RECOVERY_CODE_LEN};
use crate::config::PublicConfig;
use crate::db::{self, DbError};
use crate::moderation::{Role, team};
use crate::safety::{AgeBand, AgeGiven};
use crate::setup;
use crate::tenant::TenantId;

/// The development admin's id.
pub const DEV_ADMIN_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0001);
/// The development admin's email address. Signing in with it prints the code in the server's log,
/// with the example's `[mail] provider = "log"`.
pub const DEV_ADMIN_EMAIL: &str = "admin@hushfire.localhost";
/// A recovery code that signs in to the development admin: its "password". Like any recovery code
/// it works once, and every run of the seeder makes it work again.
pub const DEV_ADMIN_RECOVERY_CODE: &str = "HUSH-FYRE-DEV2-ADMN";

/// Metadata key recording which version of the development seeder populated the database.
pub const DEV_SEED_VERSION_KEY: &str = "dev_seed_version";
/// Current version of the development seed dataset.
pub const DEV_SEED_VERSION: &str = "4";
/// Metadata key recording the seeded instance name.
pub const DEV_INSTANCE_NAME_KEY: &str = "dev_instance_name";
/// Metadata key recording the seeded enabled game identifiers.
pub const DEV_ENABLED_GAMES_KEY: &str = "dev_enabled_games";

/// Summary of a completed seed run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeedReport {
    /// How many seed steps ran.
    pub steps_applied: usize,
}

/// Applies pending migrations and seeds development data idempotently.
///
/// # Errors
///
/// Returns a [`DbError`] if migrations fail or any seed query cannot be applied.
pub async fn run(
    pool: &PgPool,
    tenant: &TenantId,
    public: &PublicConfig,
) -> Result<SeedReport, DbError> {
    db::migrate(pool).await?;

    // The tenant's rows are written as the tenant, as row-level security asks of everyone.
    let mut tx = db::begin(pool, tenant).await?;
    let mut steps_applied = 0;

    seed_instance_metadata(&mut tx, public).await?;
    steps_applied += 1;

    seed_dev_admin(&mut tx, tenant).await?;
    steps_applied += 1;

    tx.commit().await?;
    tracing::info!(
        email = DEV_ADMIN_EMAIL,
        recovery_code = DEV_ADMIN_RECOVERY_CODE,
        "development admin ready"
    );

    let report = SeedReport { steps_applied };
    tracing::info!(steps = report.steps_applied, "database seeded");
    Ok(report)
}

async fn seed_instance_metadata(
    tx: &mut Transaction<'_, Postgres>,
    public: &PublicConfig,
) -> Result<(), DbError> {
    let enabled_games = public.content.enabled_games.join(",");
    for (key, value) in [
        (DEV_SEED_VERSION_KEY, DEV_SEED_VERSION),
        (DEV_INSTANCE_NAME_KEY, public.identity.name.as_str()),
        (DEV_ENABLED_GAMES_KEY, enabled_games.as_str()),
    ] {
        sqlx::query(
            "INSERT INTO instance_metadata (key, value) VALUES ($1, $2)
             ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()",
        )
        .bind(key)
        .bind(value)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

/// The development instance's operator: an adult account, signed in to by [`DEV_ADMIN_EMAIL`] or
/// [`DEV_ADMIN_RECOVERY_CODE`].
async fn seed_dev_admin(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO accounts (tenant, id, born_year, born_month, age_band, age_given)
         VALUES ($1, $2, 1990, 1, $3, $4)
         ON CONFLICT (tenant, id) DO UPDATE SET deletion_due = NULL WHERE accounts.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(DEV_ADMIN_ID)
    .bind(AgeBand::Adult.as_str())
    .bind(AgeGiven::Declared.as_str())
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "INSERT INTO account_methods (tenant, id, account, kind, subject)
         VALUES ($1, $2, $3, 'email', $4)
         ON CONFLICT (tenant, kind, subject) DO UPDATE SET account = EXCLUDED.account
         WHERE account_methods.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(DEV_ADMIN_ID)
    .bind(DEV_ADMIN_ID)
    .bind(DEV_ADMIN_EMAIL)
    .execute(&mut **tx)
    .await?;
    let code = Code::parse(DEV_ADMIN_RECOVERY_CODE, RECOVERY_CODE_LEN).ok_or_else(|| {
        DbError::Sqlx(sqlx::Error::Protocol(
            "the development recovery code isn't a recovery code".to_owned(),
        ))
    })?;
    sqlx::query(
        "INSERT INTO recovery_codes (tenant, account, code_hash) VALUES ($1, $2, $3)
         ON CONFLICT (tenant, code_hash) DO UPDATE SET account = EXCLUDED.account, used_at = NULL
         WHERE recovery_codes.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(DEV_ADMIN_ID)
    .bind(code.hash())
    .execute(&mut **tx)
    .await?;
    team::set_role(tx, tenant, DEV_ADMIN_ID, Some(Role::Operator)).await?;
    // It has an operator, so there's nothing to set up.
    setup::finish_setup(tx, tenant).await?;
    Ok(())
}
