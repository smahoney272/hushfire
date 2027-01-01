//! What someone can't keep in spaces and groups once they've said they're younger
//! ([ADR 0174](../../../../docs/adr/0174-correcting-an-age.md)).

use uuid::Uuid;

use super::custom::{Can, CustomRole};
use super::routes::audience_of;
use super::settings::SettingsError;
use super::store::entry;
use super::{GroupId, Place, SpaceId, SpaceRole};
use crate::account::profile;
use crate::db::TenantTx;
use crate::moderation::audit::{NewEntry, log};
use crate::moderation::store::decode;
use crate::moderation::{Actor, Audited, Role};
use crate::safety::{AgeBand, Person, Rules};
use crate::tenant::TenantId;

/// Why someone's places couldn't be gone through.
#[derive(Debug, thiserror::Error)]
pub enum YoungerError {
    /// The database failed.
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    /// A place's safety settings couldn't be read.
    #[error(transparent)]
    Settings(#[from] SettingsError),
}

/// Takes someone out of the places that aren't for people their age, and takes back the roles that take an adult if they
/// aren't one. A space whose last owner goes is one without an owner, which the instance's operators see to.
///
/// # Errors
///
/// Returns an error if the database fails, or a place's settings can't be read.
pub async fn leave_what_isnt_theirs(
    tx: &mut TenantTx,
    tenant: &TenantId,
    rules: &Rules,
    (account, who): (Uuid, Person),
) -> Result<(), YoungerError> {
    // Its groups go with a space, so those come after it.
    let places: Vec<(Uuid, Option<Uuid>)> = sqlx::query_as(
        "SELECT scope, parent FROM scope_members WHERE tenant = $1 AND account = $2
         ORDER BY parent NULLS FIRST, scope",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await?;
    for (id, parent) in places {
        let place = match parent {
            None => Place::Space(SpaceId(id)),
            Some(_) => Place::Group(GroupId(id)),
        };
        let policy = rules.read_in(place).await?;
        let welcome =
            audience_of(&policy).is_none_or(|audience| policy.enter_place(who, audience).is_ok());
        if !welcome {
            leave(tx, tenant, place, account).await?;
        } else if who.age.band != AgeBand::Adult {
            step_down(tx, tenant, place, account).await?;
        }
    }
    Ok(())
}

async fn leave(
    tx: &mut TenantTx,
    tenant: &TenantId,
    place: Place,
    account: Uuid,
) -> Result<(), sqlx::Error> {
    profile::keep_name_in(tx, tenant, place.id(), account, None).await?;
    let gone =
        sqlx::query("DELETE FROM scope_members WHERE tenant = $1 AND scope = $2 AND account = $3")
            .bind(tenant.as_str())
            .bind(place.id())
            .bind(account)
            .execute(&mut **tx)
            .await?
            .rows_affected();
    // They may have gone from it with its space.
    if gone == 0 {
        return Ok(());
    }
    log(
        tx,
        tenant,
        &by_itself(place, Audited::MemberRemoved, account),
    )
    .await
}

/// An entry for something nobody did: it followed from an age.
fn by_itself(place: Place, action: Audited, account: Uuid) -> NewEntry {
    NewEntry {
        by: Actor::System,
        ..entry(place, account, Role::Admin, action, Some(account))
    }
}

async fn step_down(
    tx: &mut TenantTx,
    tenant: &TenantId,
    place: Place,
    account: Uuid,
) -> Result<(), sqlx::Error> {
    let adults: Vec<&str> = SpaceRole::ALL
        .into_iter()
        .filter(|role| role.for_adults())
        .map(SpaceRole::as_str)
        .collect();
    let taken: Vec<String> = sqlx::query_scalar(
        "DELETE FROM scope_roles
         WHERE tenant = $1 AND scope = $2 AND account = $3 AND role = ANY($4) RETURNING role",
    )
    .bind(tenant.as_str())
    .bind(place.id())
    .bind(account)
    .bind(adults)
    .fetch_all(&mut **tx)
    .await?;
    let own: Vec<(Uuid, String, Vec<String>)> = sqlx::query_as(
        "SELECT c.id, c.name, c.can FROM custom_role_holders AS h
         JOIN custom_roles AS c ON c.tenant = $1 AND c.id = h.role
         WHERE h.tenant = $1 AND h.scope = $2 AND h.account = $3",
    )
    .bind(tenant.as_str())
    .bind(place.id())
    .bind(account)
    .fetch_all(&mut **tx)
    .await?;
    let mut lost = taken;
    for (id, name, can) in own {
        let can = can
            .iter()
            .map(|can| Can::parse(can))
            .collect::<Result<_, _>>();
        let role = CustomRole {
            id,
            can: can.map_err(decode)?,
        };
        if !role.for_adults() {
            continue;
        }
        sqlx::query(
            "DELETE FROM custom_role_holders WHERE tenant = $1 AND scope = $2 AND account = $3 AND role = $4",
        )
        .bind(tenant.as_str())
        .bind(place.id())
        .bind(account)
        .bind(id)
        .execute(&mut **tx)
        .await?;
        lost.push(name);
    }
    if lost.is_empty() {
        return Ok(());
    }
    let change = NewEntry {
        before: Some(serde_json::json!({ "roles": lost })),
        ..by_itself(place, Audited::RoleChanged, account)
    };
    log(tx, tenant, &change).await
}
