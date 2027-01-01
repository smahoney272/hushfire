//! The rules in force: the instance's [`SafetySettings`], kept in the database so they can change
//! while the server runs ([safety.md section 3](../../../../docs/design/safety.md#3-the-policy-engine)).
//!
//! - **The instance file starts them.** It's followed at every start until someone changes a
//!   setting in the app. From then on the file's `[safety]` has no say.
//! - **Every change is in the audit log,** an entry for each setting, saying whether it loosened
//!   anything. Both are written in one transaction.
//! - **They're read again for each decision that matters** ([`Rules::read`]), so a change applies
//!   at once on every server of the instance. If they can't be read, nobody is let in on a guess.

use std::sync::{Arc, PoisonError, RwLock};

use sqlx::types::Json;
use sqlx::{PgPool, Postgres, Transaction};
use tokio::sync::OnceCell;
use uuid::Uuid;

use super::ages::{Audience, Country};
use super::policy::{Countries, Policy};
use super::safeguarding;
use super::settings::{Change, Effective, InvalidSettings, SafetySettings, Tightening};
use crate::config::PublicConfig;
use crate::db::{self, TenantTx};
use crate::moderation::audit::{NewEntry, log};
use crate::moderation::{Actor, Audited, Role, Scope, Someone};
use crate::spaces::Place;
use crate::spaces::settings::{SettingsError, in_force};
use crate::tenant::TenantId;

/// Why the rules can't be read or written.
#[derive(Debug, thiserror::Error)]
pub enum RulesError {
    /// The database failed, or holds a value this build doesn't know.
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    /// A setting can't be written as JSON.
    #[error("a safety setting can't be written: {0}")]
    Json(#[from] serde_json::Error),
    /// The stored settings can't be in force together.
    #[error("the stored safety settings can't be used: {0}")]
    Invalid(#[from] InvalidSettings),
    /// There are none, though the server has written some.
    #[error("the safety settings are missing from the database")]
    Missing,
}

/// Why a change wasn't made.
#[derive(Debug, thiserror::Error)]
pub enum ChangeError {
    /// These settings would become looser, and nobody has confirmed that.
    #[error("needs confirming, because it loosens {}", .0.join(", "))]
    Loosens(Vec<&'static str>),
    /// Someone else has changed the settings since these were read.
    #[error("the safety settings have changed since they were read")]
    Stale,
    /// The settings can't be in force together.
    #[error(transparent)]
    Invalid(InvalidSettings),
    /// The rules can't be read or written.
    #[error(transparent)]
    Rules(#[from] RulesError),
}

impl From<sqlx::Error> for ChangeError {
    fn from(error: sqlx::Error) -> Self {
        Self::Rules(error.into())
    }
}

/// The settings as the database has them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stored {
    /// Counts up with each change.
    pub version: i64,
    /// Whether they came from the instance file.
    pub from_file: bool,
    /// What they are.
    pub settings: SafetySettings,
}

/// What's stricter for some countries, as the database has it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StoredCountries {
    /// Counts up with each change. Zero before the first.
    pub version: i64,
    /// What they are.
    pub countries: Arc<Countries>,
}

impl StoredCountries {
    /// What's really stricter for each country than these settings, for people to read.
    #[must_use]
    pub fn beyond(&self, settings: SafetySettings) -> Countries {
        let everyone = Effective::instance(settings);
        let stricter = |(country, asked): (&Country, &Tightening)| {
            let beyond = asked.beyond(&everyone);
            (beyond != Tightening::default()).then_some((*country, beyond))
        };
        self.countries.iter().filter_map(stricter).collect()
    }
}

/// The rules this server last read.
#[derive(Debug)]
struct Live {
    version: i64,
    countries: i64,
    policy: Arc<Policy>,
}

/// One tenant's rules. Clones share what they last read.
#[derive(Debug, Clone)]
pub struct Rules {
    db: PgPool,
    tenant: TenantId,
    file: SafetySettings,
    guest_rooms: Audience,
    live: Arc<RwLock<Live>>,
    /// Set once the database has heard what the file says.
    file_followed: Arc<OnceCell<()>>,
}

impl Rules {
    /// The rules of `tenant`, whose instance file is `config`. Nothing is read yet.
    #[must_use]
    pub fn new(db: PgPool, tenant: TenantId, config: &PublicConfig) -> Self {
        let live = Live {
            version: 0,
            countries: 0,
            policy: Arc::new(Policy::new(config)),
        };
        Self {
            db,
            tenant,
            file: config.safety.settings(),
            guest_rooms: config.rooms.audience,
            live: Arc::new(RwLock::new(live)),
            file_followed: Arc::default(),
        }
    }

    /// The rules in force now, read from the database.
    ///
    /// # Errors
    ///
    /// Returns a [`RulesError`] if they can't be read. Whatever was being decided is then refused.
    pub async fn read(&self) -> Result<Arc<Policy>, RulesError> {
        self.stored().await?;
        Ok(self.last_read())
    }

    /// The rules as this server last read them, or the file's if it hasn't yet. For what follows
    /// a [`read`](Self::read) closely, or decides nothing.
    #[must_use]
    pub fn last_read(&self) -> Arc<Policy> {
        let live = self.live.read().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(&live.policy)
    }

    /// The rules in force now in a space or a group, which are the instance's or stricter.
    ///
    /// # Errors
    ///
    /// Returns an error if there's no such place or they can't be read. Whatever was being decided is
    /// then refused.
    pub async fn read_in(&self, place: Place) -> Result<Policy, SettingsError> {
        let (stored, by_country) = self.all_stored().await?;
        let instance = Effective::instance(stored.settings);
        let mut tx = db::begin(&self.db, &self.tenant).await?;
        let settings = in_force(&mut tx, &self.tenant, instance, place).await?;
        tx.commit().await?;
        Ok(Policy::of(settings, self.guest_rooms).with_countries(by_country.countries))
    }

    /// Where they're kept.
    pub(crate) const fn db(&self) -> &PgPool {
        &self.db
    }

    /// Whose they are.
    pub(crate) const fn tenant(&self) -> &TenantId {
        &self.tenant
    }

    /// The settings in force now, and their version.
    ///
    /// # Errors
    ///
    /// Returns a [`RulesError`] if they can't be read.
    pub async fn stored(&self) -> Result<Stored, RulesError> {
        Ok(self.all_stored().await?.0)
    }

    /// The same, with what's stricter for some countries.
    ///
    /// # Errors
    ///
    /// Returns a [`RulesError`] if they can't be read.
    pub async fn all_stored(&self) -> Result<(Stored, StoredCountries), RulesError> {
        self.file_followed
            .get_or_try_init(|| self.follow_file())
            .await?;
        let mut tx = db::begin(&self.db, &self.tenant).await?;
        let stored = latest(&mut tx, &self.tenant).await?;
        let by_country = latest_countries(&mut tx, &self.tenant).await?;
        tx.commit().await?;
        let stored = stored.ok_or(RulesError::Missing)?;
        self.publish(stored);
        self.publish_countries(&by_country);
        Ok((stored, by_country))
    }

    /// Changes what's stricter for the people from one country, for the instance operator `by`, as
    /// [`change`](Self::change) does. Asking for nothing leaves them with the instance's settings.
    ///
    /// # Errors
    ///
    /// Returns a [`ChangeError`], having changed nothing.
    pub async fn change_country(
        &self,
        by: Uuid,
        version: i64,
        (country, wanted): (Country, Tightening),
        confirmed: bool,
    ) -> Result<(), ChangeError> {
        if !wanted.is_about_people() {
            return Err(ChangeError::Invalid(InvalidSettings::NotByCountry));
        }
        let above = Effective::instance(self.stored().await?.settings);
        let mut tx = db::begin(&self.db, &self.tenant).await?;
        let now = latest_countries(&mut tx, &self.tenant).await?;
        if now.version != version {
            return Err(ChangeError::Stale);
        }
        let had = now.countries.get(&country).copied().unwrap_or_default();
        let changes = had.changes_to(&wanted, &above).map_err(RulesError::from)?;
        if changes.is_empty() {
            return Ok(());
        }
        let loosened: Vec<_> = changes
            .iter()
            .filter(|c| c.loosened)
            .map(|c| c.setting)
            .collect();
        if !confirmed && !loosened.is_empty() {
            return Err(ChangeError::Loosens(loosened));
        }
        let mut countries = Countries::clone(&now.countries);
        if wanted == Tightening::default() {
            countries.remove(&country);
        } else {
            countries.insert(country, wanted);
        }
        let next = StoredCountries {
            version: version + 1,
            countries: Arc::new(countries),
        };
        let added = sqlx::query(
            "INSERT INTO country_settings (tenant, version, countries)
             VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
        )
        .bind(self.tenant.as_str())
        .bind(next.version)
        .bind(Json(next.countries.as_ref()))
        .execute(&mut *tx)
        .await?;
        if added.rows_affected() == 0 {
            return Err(ChangeError::Stale);
        }
        let by = Actor::Person(Someone::Account(by), Role::Operator);
        log_changes(&mut tx, &self.tenant, by, &changes, Some(country)).await?;
        tx.commit().await?;
        self.publish_countries(&next);
        Ok(())
    }

    /// Changes the settings, for the instance operator `by`. Whether they are one is for whoever
    /// calls this to check. `version` is of the settings they were looking at, and `confirmed` is
    /// whether they've been told what this loosens and agreed.
    ///
    /// # Errors
    ///
    /// Returns a [`ChangeError`], having changed nothing.
    pub async fn change(
        &self,
        by: Uuid,
        version: i64,
        settings: SafetySettings,
        confirmed: bool,
    ) -> Result<(), ChangeError> {
        settings.check().map_err(ChangeError::Invalid)?;
        let mut tx = db::begin(&self.db, &self.tenant).await?;
        let now = latest(&mut tx, &self.tenant)
            .await?
            .filter(|now| now.version == version)
            .ok_or(ChangeError::Stale)?;
        safeguarding::lock(&mut tx, &self.tenant).await?;
        // A private room can't be for teens only, so someone always has to have another kind.
        if Vec::from(settings.audiences) == [Audience::TeensOnly] {
            return Err(ChangeError::Invalid(InvalidSettings::NoAudience));
        }
        safeguarding::allows(&mut tx, &self.tenant, &settings)
            .await?
            .map_err(ChangeError::Invalid)?;
        let changes = now
            .settings
            .changes_to(&settings)
            .map_err(RulesError::from)?;
        if changes.is_empty() {
            return Ok(());
        }
        let loosened: Vec<_> = changes
            .iter()
            .filter(|c| c.loosened)
            .map(|c| c.setting)
            .collect();
        if !confirmed && !loosened.is_empty() {
            return Err(ChangeError::Loosens(loosened));
        }
        let next = Stored {
            version: version + 1,
            from_file: false,
            settings,
        };
        let by = Actor::Person(Someone::Account(by), Role::Operator);
        if !set(&mut tx, &self.tenant, next, by, &changes).await? {
            return Err(ChangeError::Stale);
        }
        tx.commit().await?;
        self.publish(next);
        Ok(())
    }

    /// Brings the database up to the file, unless someone has changed the settings in the app.
    async fn follow_file(&self) -> Result<(), RulesError> {
        loop {
            let mut tx = db::begin(&self.db, &self.tenant).await?;
            let now = latest(&mut tx, &self.tenant).await?;
            let (version, before) = match now {
                Some(now) if !now.from_file => {
                    tracing::info!("safety settings were changed in the app: [safety] is ignored");
                    return Ok(());
                }
                Some(now) if now.settings == self.file => return Ok(()),
                Some(now) => (now.version, now.settings),
                // A new instance's log says where it departs from Hushfire's defaults.
                None => (0, SafetySettings::default()),
            };
            let changes = before.changes_to(&self.file)?;
            let next = Stored {
                version: version + 1,
                from_file: true,
                settings: self.file,
            };
            if set(&mut tx, &self.tenant, next, Actor::System, &changes).await? {
                tx.commit().await?;
                let settings: Vec<_> = changes.iter().map(|c| c.setting).collect();
                tracing::info!(?settings, "safety settings taken from the instance file");
                return Ok(());
            }
            // Another server starting at the same time got there first: look at what it wrote.
        }
    }

    /// Makes settings the ones this server goes by, unless it has read newer ones.
    fn publish(&self, stored: Stored) {
        let mut live = self.live.write().unwrap_or_else(PoisonError::into_inner);
        if stored.version > live.version {
            let settings = Effective::instance(stored.settings);
            live.version = stored.version;
            let countries = live.policy.countries();
            let policy = Policy::of(settings, self.guest_rooms).with_countries(countries);
            live.policy = Arc::new(policy);
        }
    }

    /// The same for what's stricter for some countries.
    fn publish_countries(&self, stored: &StoredCountries) {
        let mut live = self.live.write().unwrap_or_else(PoisonError::into_inner);
        if stored.version > live.countries {
            live.countries = stored.version;
            let policy = Policy::clone(&live.policy);
            live.policy = Arc::new(policy.with_countries(Arc::clone(&stored.countries)));
        }
    }
}

/// The settings in force, read in a transaction that's deciding something else too. `None` before
/// the server has written any.
///
/// # Errors
///
/// Returns a [`RulesError`] if they can't be read.
pub(crate) async fn settings_now(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
) -> Result<Option<SafetySettings>, RulesError> {
    Ok(latest(tx, tenant).await?.map(|stored| stored.settings))
}

/// The settings with the highest version.
async fn latest(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
) -> Result<Option<Stored>, RulesError> {
    let row: Option<(i64, bool, Json<SafetySettings>)> = sqlx::query_as(
        "SELECT version, from_file, settings FROM safety_settings
         WHERE tenant = $1 ORDER BY version DESC LIMIT 1",
    )
    .bind(tenant.as_str())
    .fetch_optional(&mut **tx)
    .await?;
    row.map(|(version, from_file, Json(settings))| {
        settings.check()?;
        Ok(Stored {
            version,
            from_file,
            settings,
        })
    })
    .transpose()
}

/// Whether any country's people have stricter settings.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn stricter_somewhere(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT coalesce((SELECT countries <> '{}' FROM country_settings
                          WHERE tenant = $1 ORDER BY version DESC LIMIT 1), false)",
    )
    .bind(tenant.as_str())
    .fetch_one(&mut **tx)
    .await
}

/// What's stricter for some countries, with the highest version.
async fn latest_countries(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
) -> Result<StoredCountries, RulesError> {
    let row: Option<(i64, Json<Countries>)> = sqlx::query_as(
        "SELECT version, countries FROM country_settings
         WHERE tenant = $1 ORDER BY version DESC LIMIT 1",
    )
    .bind(tenant.as_str())
    .fetch_optional(&mut **tx)
    .await?;
    Ok(
        row.map_or_else(StoredCountries::default, |(version, Json(countries))| {
            StoredCountries {
                version,
                countries: Arc::new(countries),
            }
        }),
    )
}

/// Adds a version of the settings and writes its changes in the audit log. Returns whether it
/// could: not if there's one with that version already.
async fn set(
    tx: &mut TenantTx,
    tenant: &TenantId,
    next: Stored,
    by: Actor,
    changes: &[Change],
) -> Result<bool, RulesError> {
    let added = sqlx::query(
        "INSERT INTO safety_settings (tenant, version, settings, from_file)
         VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
    )
    .bind(tenant.as_str())
    .bind(next.version)
    .bind(Json(next.settings))
    .bind(next.from_file)
    .execute(&mut **tx)
    .await?;
    if added.rows_affected() == 0 {
        return Ok(false);
    }
    log_changes(tx, tenant, by, changes, None).await?;
    Ok(true)
}

/// Writes changes in the audit log, an entry for each, with the country they're for if it's one's.
async fn log_changes(
    tx: &mut TenantTx,
    tenant: &TenantId,
    by: Actor,
    changes: &[Change],
    country: Option<Country>,
) -> Result<(), RulesError> {
    for change in changes {
        let mut before = serde_json::json!({ "value": change.before });
        let mut after = serde_json::json!({ "value": change.after, "loosened": change.loosened });
        if let Some(country) = country {
            before["country"] = country.as_str().into();
            after["country"] = country.as_str().into();
        }
        let entry = NewEntry {
            scope: Scope::Instance,
            by,
            action: Audited::SafetyChanged,
            target: None,
            thing: Some(change.setting.to_owned()),
            before: Some(before),
            after: Some(after),
            reason: None,
            report: None,
        };
        log(tx, tenant, &entry).await?;
    }
    Ok(())
}
