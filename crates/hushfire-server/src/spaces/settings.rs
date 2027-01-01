//! How a space or a group tightens the safety settings above it
//! ([safety.md section 1](../../../../docs/design/safety.md#1-who-owns-the-rules)).
//!
//! What's stored is what the place asked for. What's in force is worked out each time from every level
//! above, so an instance that gets stricter is stricter everywhere at once, and nothing a place asked for
//! can loosen what's above it.

use sqlx::types::Json;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::store::{Refused, SpaceError, is_teens_only, locked_access, space_of};
use super::{Permission, Place, SpaceId};
use crate::db;
use crate::moderation::audit::{NewEntry, log};
use crate::moderation::{Actor, Audited, Scope, Someone};
use crate::safety::{
    Audience, ChangeError, Effective, InvalidSettings, Level, Rules, RulesError, Tightening,
};
use crate::tenant::TenantId;

/// Why a place's settings can't be read or changed.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    /// There's no such place, or they may not.
    #[error(transparent)]
    Space(#[from] SpaceError),
    /// The change can't be made as it is.
    #[error(transparent)]
    Change(#[from] ChangeError),
}

impl From<sqlx::Error> for SettingsError {
    fn from(error: sqlx::Error) -> Self {
        Self::Space(error.into())
    }
}

impl From<RulesError> for SettingsError {
    fn from(error: RulesError) -> Self {
        Self::Change(error.into())
    }
}

/// What a place asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Asked {
    /// Counts up with each change. Zero if it has never asked for anything.
    pub version: i64,
    /// What it asks for.
    pub settings: Tightening,
}

/// The settings a new space starts with: who it's for, and nothing else.
pub(super) async fn start(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
    space: SpaceId,
    audience: Audience,
) -> Result<(), sqlx::Error> {
    let settings = Tightening {
        audiences: Some([audience].into_iter().collect()),
        ..Tightening::default()
    };
    sqlx::query(
        "INSERT INTO scope_settings (tenant, scope, version, safety) VALUES ($1, $2, 1, $3)",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(Json(settings))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// What a place itself asks for, whatever's above it.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a setting this build doesn't know. A rule that can't
/// be read isn't skipped.
pub async fn asked(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
    place: Place,
) -> Result<Asked, sqlx::Error> {
    let row: Option<(i64, Json<Tightening>)> = sqlx::query_as(
        "SELECT version, safety FROM scope_settings
         WHERE tenant = $1 AND scope = $2 ORDER BY version DESC LIMIT 1",
    )
    .bind(tenant.as_str())
    .bind(place.id())
    .fetch_optional(&mut **tx)
    .await?;
    Ok(
        row.map_or_else(Asked::default, |(version, Json(settings))| Asked {
            version,
            settings,
        }),
    )
}

/// The settings above a place: the instance's, and for a group its space's too.
async fn above(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
    instance: Effective,
    place: Place,
) -> Result<Effective, SpaceError> {
    let space = space_of(tx, tenant, place)
        .await?
        .ok_or(Refused::NoSuchPlace)?;
    Ok(match place {
        Place::Space(_) => instance,
        Place::Group(_) => {
            let asked = asked(tx, tenant, Place::Space(space)).await?;
            instance.tightened(&asked.settings, Level::Space)
        }
    })
}

/// The settings in force in a place, given the instance's.
///
/// # Errors
///
/// Returns an error if there's no such place or they can't be read. Whatever was being decided is then
/// refused.
pub async fn in_force(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
    instance: Effective,
    place: Place,
) -> Result<Effective, SpaceError> {
    let above = above(tx, tenant, instance, place).await?;
    let asked = asked(tx, tenant, place).await?;
    Ok(above.tightened(&asked.settings, place.level()))
}

/// Changes what a place asks for, for `by`, who has to be allowed to. `version` is of the settings they
/// were looking at, and `confirmed` is whether they've been told what this loosens and agreed. It can
/// loosen only what the place itself had tightened.
///
/// # Errors
///
/// Returns a [`SettingsError`], having changed nothing.
pub async fn change(
    rules: &Rules,
    by: Uuid,
    place: Place,
    version: i64,
    settings: Tightening,
    confirmed: bool,
) -> Result<(), SettingsError> {
    let instance = Effective::instance(rules.stored().await?.settings);
    let tenant = rules.tenant();
    let mut tx = db::begin(rules.db(), tenant).await?;
    let access = locked_access(&mut tx, tenant, by, place).await?;
    if !access.may(Permission::ChangeSettings) {
        return Err(SpaceError::from(Refused::NotAllowed).into());
    }
    let now = asked(&mut tx, tenant, place).await?;
    if now.version != version {
        return Err(ChangeError::Stale.into());
    }
    let above = above(&mut tx, tenant, instance, place).await?;
    let next = above.tightened(&settings, place.level());
    next.values().check().map_err(ChangeError::Invalid)?;
    // A space is for teens only from the start or never, so nobody finds adults let in around them.
    let wants = |asked: &Tightening| {
        let asked = asked.audiences.map_or_else(Vec::new, Vec::from);
        asked == [Audience::TeensOnly]
    };
    let teens_only = is_teens_only(&mut tx, tenant, place).await?;
    if matches!(place, Place::Space(_)) && wants(&settings) != teens_only {
        return Err(ChangeError::Invalid(InvalidSettings::TeensOnly).into());
    }
    let changes = now
        .settings
        .changes_to(&settings, &above)
        .map_err(RulesError::from)?;
    if changes.is_empty() {
        return Ok(());
    }
    let loosened: Vec<_> = changes
        .iter()
        .filter(|change| change.loosened)
        .map(|change| change.setting)
        .collect();
    if !confirmed && !loosened.is_empty() {
        return Err(ChangeError::Loosens(loosened).into());
    }
    // The space is locked, so nobody else is adding this version.
    sqlx::query(
        "INSERT INTO scope_settings (tenant, scope, version, safety) VALUES ($1, $2, $3, $4)",
    )
    .bind(tenant.as_str())
    .bind(place.id())
    .bind(version + 1)
    .bind(Json(settings))
    .execute(&mut *tx)
    .await?;
    let role = access.acted_as(Permission::ChangeSettings);
    for change in changes {
        let entry = NewEntry {
            scope: Scope::from(place),
            by: Actor::Person(Someone::Account(by), role),
            action: Audited::SafetyChanged,
            target: None,
            thing: Some(change.setting.to_owned()),
            before: Some(serde_json::json!({ "value": change.before })),
            after: Some(serde_json::json!({
                "value": change.after,
                "loosened": change.loosened,
            })),
            reason: None,
            report: None,
        };
        log(&mut tx, tenant, &entry).await?;
    }
    tx.commit().await?;
    Ok(())
}
