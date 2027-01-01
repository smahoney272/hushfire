//! Accounts in Postgres. Every function runs in a tenant's transaction ([`crate::db::begin`]) and
//! names the tenant in its SQL, so the types and row-level security both keep tenants apart.

use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::account::{photo, profile};
use crate::db::{self, TenantTx};
use crate::listings;
use crate::safety::{Age, AgeBand, AgeGiven, Born, Country, Month};
use crate::tenant::TenantId;

mod challenges;
pub mod data;
mod methods;
mod sessions;

pub use challenges::{
    challenge, create_challenge, delete_challenge, recovery_codes_left, replace_recovery_codes,
    use_recovery_code, wrong_try,
};
pub use methods::{
    add_method, add_passkey, methods, passkey, passkey_used, remove_method, set_display,
    use_method, use_method_showing,
};
pub use sessions::{
    check_session, end_session, end_session_by_token, end_sessions, sessions, start_session,
};

/// How long a session lasts unused.
pub const SESSION_IDLE_DAYS: i32 = 30;
/// The longest a session lasts, however much it's used.
pub const SESSION_MAX_DAYS: i32 = 365;
/// How long an account waits to be deleted, during which signing in cancels it.
pub const DELETION_WAIT_DAYS: i32 = 7;
/// How long an email code works.
pub const EMAIL_CODE_MINUTES: i32 = 15;
/// How many tries an email code allows.
pub const EMAIL_CODE_TRIES: i16 = 5;
/// How many recovery codes an account is given at a time.
pub const RECOVERY_CODES: usize = 10;

type Tx<'a> = Transaction<'a, Postgres>;

/// A way into an account, as the database stores its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MethodKind {
    /// An email address.
    Email,
    /// A passkey, by its credential id in hex.
    Passkey,
    /// A Discord account, by its user id.
    Discord,
}

impl MethodKind {
    /// As it's stored.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Email => "email",
            Self::Passkey => "passkey",
            Self::Discord => "discord",
        }
    }
}

/// One of an account's sign-in methods.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Method {
    /// Its id.
    pub id: Uuid,
    /// `email`, `passkey` or `discord`.
    pub kind: String,
    /// The address, credential or user id.
    pub subject: String,
    /// When it was added, in seconds since 1970.
    pub added: i64,
    /// When it was last used to sign in, in seconds since 1970.
    pub last_used: Option<i64>,
    /// The name a passkey was given, or a Discord account's name.
    pub name: Option<String>,
}

/// What's kept about an account, besides its methods.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountRow {
    /// Its id.
    pub id: Uuid,
    /// Its age band and how it was given.
    pub age: Age,
    /// Its rough country, if it's known.
    pub country: Option<Country>,
    /// How many whole hours ago it was made.
    pub hours: u32,
    /// When it's due to be deleted, in seconds since 1970, if it is.
    pub deletion_due: Option<i64>,
}

/// One of an account's sessions, as its settings list them.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct SessionRow {
    /// Its id, which isn't a secret.
    pub id: Uuid,
    /// `phone`, `tablet`, `computer` or `unknown`.
    pub device: String,
    /// Roughly where it was last used from, if the instance can tell.
    pub place: Option<String>,
    /// When it began, in seconds since 1970.
    pub created: i64,
    /// When it was last used, in seconds since 1970.
    pub last_used: i64,
}

/// A stored email code, as checking one needs it.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Challenge {
    /// SHA-256 of its id and the code.
    pub secret_hash: Vec<u8>,
    /// Where it was sent.
    pub address: String,
    /// The account it adds the address to, if it isn't for signing in.
    pub account: Option<Uuid>,
    /// Whether it still works.
    pub live: bool,
    /// Tries left.
    pub tries_left: i16,
}

/// Makes an account with this id.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn create_account(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    id: Uuid,
    born: Born,
    age: Age,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query(
        "INSERT INTO accounts (tenant, id, born_year, born_month, age_band, age_given)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(i16::try_from(born.year).unwrap_or(i16::MAX))
    .bind(i16::from(born.month))
    .bind(age.band.as_str())
    .bind(age.given.as_str())
    .execute(&mut **tx)
    .await?;
    Ok(id)
}

/// An account's row, as it's read: its band, how that was given, its country, the hours since it was
/// made, and when it's due to be deleted.
type Kept = (String, String, Option<String>, i64, Option<i64>);

/// An account, if it exists.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a band it doesn't know.
pub async fn account(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    id: Uuid,
) -> Result<Option<AccountRow>, sqlx::Error> {
    let row: Option<Kept> = sqlx::query_as(
        "SELECT age_band, age_given, country,
                floor(extract(epoch FROM now() - created_at) / 3600)::bigint,
                extract(epoch FROM deletion_due)::bigint
         FROM accounts WHERE tenant = $1 AND id = $2",
    )
    .bind(tenant.as_str())
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    row.map(|(band, given, country, hours, deletion_due)| {
        let decode = |e: crate::safety::UnknownValue| sqlx::Error::Decode(Box::new(e));
        Ok(AccountRow {
            id,
            age: Age {
                band: AgeBand::parse(&band).map_err(decode)?,
                given: AgeGiven::parse(&given).map_err(decode)?,
            },
            country: country
                .map(|code| Country::parse(&code).map_err(decode))
                .transpose()?,
            hours: u32::try_from(hours.max(0)).unwrap_or(u32::MAX),
            deletion_due,
        })
    })
    .transpose()
}

/// Sets an account's rough country, or leaves it to the instance's default.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn set_country(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    country: Option<Country>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE accounts SET country = $3 WHERE tenant = $1 AND id = $2")
        .bind(tenant.as_str())
        .bind(account)
        .bind(country.as_ref().map(Country::as_str))
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Moves a tenant's accounts up to the band their month and year of birth now put them in. It
/// never moves one down, so an account whose band was set older than that keeps it. Returns how
/// many moved.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn roll_bands_over(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    today: Month,
) -> Result<u64, sqlx::Error> {
    let mut moved = 0;
    // Oldest first, so nobody is moved twice.
    for band in AgeBand::ALL.into_iter().rev() {
        let younger: Vec<&str> = AgeBand::ALL
            .into_iter()
            .filter(|b| *b < band)
            .map(AgeBand::as_str)
            .collect();
        let born = band.latest_birth(today);
        moved += sqlx::query(
            "UPDATE accounts SET age_band = $2
             WHERE tenant = $1 AND age_band = ANY($3) AND (born_year, born_month) <= ($4, $5)",
        )
        .bind(tenant.as_str())
        .bind(band.as_str())
        .bind(younger)
        .bind(i16::try_from(born.year).unwrap_or(i16::MAX))
        .bind(i16::from(born.month))
        .execute(&mut **tx)
        .await?
        .rows_affected();
    }
    Ok(moved)
}

/// A passkey found by its credential id.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredPasskey {
    /// The method it is.
    pub method: Uuid,
    /// The account it belongs to.
    pub account: Uuid,
    /// The credential as `webauthn-rs` stores it.
    pub credential: serde_json::Value,
}

/// The method is an account's last, which can't be removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LastMethod;

/// Starts deleting an account: it's due in [`DELETION_WAIT_DAYS`], and every session ends. Returns
/// when it's due, in seconds since 1970.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn start_deletion(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<i64, sqlx::Error> {
    let due: i64 = sqlx::query_scalar(
        "UPDATE accounts
         SET deletion_due = coalesce(deletion_due, now() + make_interval(days => $3))
         WHERE tenant = $1 AND id = $2
         RETURNING extract(epoch FROM deletion_due)::bigint",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(DELETION_WAIT_DAYS)
    .fetch_one(&mut **tx)
    .await?;
    end_sessions(tx, tenant, account, None).await?;
    Ok(due)
}

/// What one sweep deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Swept {
    /// Accounts whose wait was over.
    pub accounts: u64,
    /// Sessions that had run out.
    pub sessions: u64,
    /// Email codes that had run out.
    pub challenges: u64,
    /// Accounts moved up an age band by a birthday.
    pub moved_up: u64,
}

/// Deletes a tenant's accounts whose wait is over, with everything that refers to them and the
/// notes they wrote as Narrators. Deletes the sessions and email codes that have run out too, and
/// moves everyone whose birthday has passed up to their next age band.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn sweep(pool: &PgPool, tenant: &TenantId) -> Result<Swept, sqlx::Error> {
    let mut tx: TenantTx = db::begin(pool, tenant).await?;
    // The notes they wrote running games, while the room still says which account that was.
    sqlx::query(
        "DELETE FROM room_texts AS t USING room_people AS p, accounts AS a
         WHERE t.tenant = $1 AND a.tenant = $1 AND a.deletion_due <= now()
           AND p.tenant = $1 AND p.account = a.id AND p.room = t.room AND p.person = t.written_by
           AND NOT EXISTS (
               SELECT 1 FROM appeals AS w
               JOIN moderation_actions AS b ON b.tenant = $1 AND b.id = w.action AND b.rule = 'underage'
                    AND b.given_by_kind = 'system'
               WHERE w.tenant = $1 AND w.outcome IS NULL AND b.subject = a.id)",
    )
    .bind(tenant.as_str())
    .execute(&mut *tx)
    .await?;
    // An account closed for its owner's age waits for their appeal, if they made one.
    let accounts = sqlx::query(
        "DELETE FROM accounts AS a WHERE a.tenant = $1 AND a.deletion_due <= now() AND NOT EXISTS (
             SELECT 1 FROM appeals AS w
             JOIN moderation_actions AS b ON b.tenant = $1 AND b.id = w.action AND b.rule = 'underage'
                  AND b.given_by_kind = 'system'
             WHERE w.tenant = $1 AND w.outcome IS NULL AND b.subject = a.id)",
    )
    .bind(tenant.as_str())
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let sessions = sqlx::query(
        "DELETE FROM sessions
         WHERE tenant = $1
           AND (expires_at <= now() OR last_used_at <= now() - make_interval(days => $2))",
    )
    .bind(tenant.as_str())
    .bind(SESSION_IDLE_DAYS)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let challenges =
        sqlx::query("DELETE FROM email_challenges WHERE tenant = $1 AND expires_at <= now()")
            .bind(tenant.as_str())
            .execute(&mut *tx)
            .await?
            .rows_affected();
    profile::sweep(&mut tx, tenant).await?;
    photo::sweep(&mut tx, tenant).await?;
    listings::sweep(&mut tx, tenant).await?;
    crate::friends::sweep(&mut tx, tenant).await?;
    crate::news::sweep(&mut tx, tenant).await?;
    crate::played::sweep(&mut tx, tenant).await?;
    crate::room::quick::store::sweep(&mut tx, tenant).await?;
    let moved_up = roll_bands_over(&mut tx, tenant, Month::now()).await?;
    tx.commit().await?;
    Ok(Swept {
        accounts,
        sessions,
        challenges,
        moved_up,
    })
}
