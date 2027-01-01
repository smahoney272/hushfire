//! What an account is called unless it chooses otherwise somewhere, its pronouns and its picture
//! ([ADR 0059](../../../../docs/adr/0059-profiles.md)).
//!
//! A room copies the picture when someone comes in, and nothing changes it there until they leave. Names
//! someone no longer goes by are kept for [`KEEP_PAST_NAMES_DAYS`], and only a moderator reads them, from a
//! case.

use axum::Json;
use axum::extract::State;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::protocol::{AccountRefused, AccountView, Picture, ProfileView, PronounsFor};
use super::session::CurrentSession;
use super::{AccountError, no, unavailable, view};
use crate::moderation::protocol::{KnownNames, PastName};
use crate::names::store::{self as names, Asking};
use crate::room::identity;
use crate::room::protocol::{Introduction, JoinError};
use crate::safety::{NameRules, UnknownValue};
use crate::tenant::TenantId;
use crate::{AppState, db};

type Tx<'a> = Transaction<'a, Postgres>;

/// How long a name is kept after they stopped going by it, in days.
pub const KEEP_PAST_NAMES_DAYS: i32 = 365;

fn decode(error: UnknownValue) -> sqlx::Error {
    sqlx::Error::Decode(Box::new(error))
}

/// `PUT /api/account/profile`: replaces the signed-in account's profile. Unlike a name in a room, a doubtful
/// one waits until a moderator allows it, because it lasts. The check is always the strict one: spaces with
/// people under 18 in them show pronouns too.
///
/// # Errors
///
/// Refuses a request that isn't signed in, and a name or pronouns that can't be used.
pub async fn change(
    State(state): State<AppState>,
    current: CurrentSession,
    Json(given): Json<ProfileView>,
) -> Result<Json<AccountView>, AccountError> {
    let tenant = &state.tenant.id;
    let account = current.account;
    let named = given.name.as_deref().map(identity::tidy);
    let named = named.filter(|name| !name.is_empty());
    let intro = Introduction {
        // Without a name of their own, only the pronouns are looked at, beside one that's always fine.
        name: named.clone().unwrap_or_else(|| "A".to_owned()),
        pronouns: given.pronouns.clone(),
    };
    let intro = identity::check(&intro).map_err(|_| no(AccountRefused::BadProfile))?;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let asking = Asking {
        intro: &intro,
        rules: NameRules::Strict,
        narrator: false,
        account: Some(account),
        not: None,
    };
    let checked = names::check(&state.names, &mut tx, tenant, asking)
        .await
        .map_err(unavailable)?;
    let refused = match checked {
        Ok(flagged) => flagged.first().map(|flagged| match flagged.part {
            crate::names::Part::Name => AccountRefused::NameBlocked,
            crate::names::Part::Pronouns => AccountRefused::PronounsBlocked,
        }),
        Err(JoinError::PronounsBlocked) => Some(AccountRefused::PronounsBlocked),
        Err(JoinError::Impersonates) => Some(AccountRefused::Impersonates),
        Err(JoinError::NameChanged) => Some(AccountRefused::NameChanged),
        Err(_) => Some(AccountRefused::NameBlocked),
    };
    if let Some(refused) = refused {
        return Err(no(refused));
    }
    let profile = ProfileView {
        name: named.map(|_| intro.name),
        pronouns: intro.pronouns,
        ..given
    };
    save(&mut tx, tenant, account, &profile)
        .await
        .map_err(unavailable)?;
    let view = view(&mut tx, tenant, account).await?;
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(view))
}

/// An account's profile. One that has never been changed is empty.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a value it doesn't know.
pub async fn of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<ProfileView, sqlx::Error> {
    type Row = (Option<String>, Option<String>, String, Option<String>);
    let row: Option<Row> = sqlx::query_as(
        "SELECT name, pronouns, pronouns_for, picture FROM profiles
         WHERE tenant = $1 AND account = $2",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((name, pronouns, pronouns_for, picture)) = row else {
        return Ok(ProfileView::default());
    };
    Ok(ProfileView {
        name,
        pronouns,
        pronouns_for: PronounsFor::parse(&pronouns_for).map_err(decode)?,
        picture: picture
            .as_deref()
            .map(Picture::parse)
            .transpose()
            .map_err(decode)?,
    })
}

async fn save(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    profile: &ProfileView,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO past_names (tenant, account, name)
         SELECT tenant, account, name FROM profiles
         WHERE tenant = $1 AND account = $2 AND name IS NOT NULL AND name IS DISTINCT FROM $3",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(&profile.name)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "INSERT INTO profiles (tenant, account, name, pronouns, pronouns_for, picture)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (tenant, account) DO UPDATE SET name = excluded.name,
             pronouns = excluded.pronouns, pronouns_for = excluded.pronouns_for,
             picture = excluded.picture
         WHERE profiles.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(&profile.name)
    .bind(&profile.pronouns)
    .bind(profile.pronouns_for.as_str())
    .bind(profile.picture.map(Picture::as_str))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Takes the name a forced rename is about from the profile of whoever it's done to.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn take_name(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "WITH taken AS (
             UPDATE profiles AS p SET name = NULL FROM moderation_actions AS a
             WHERE p.tenant = $1 AND a.tenant = $1 AND a.id = $2 AND a.kind = 'force-rename'
               AND p.account = a.subject AND lower(p.name) = lower(a.called)
             RETURNING p.account, a.called)
         INSERT INTO past_names (tenant, account, name) SELECT $1, account, called FROM taken",
    )
    .bind(tenant.as_str())
    .bind(action)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Keeps what someone was called in a space, just before they're called something else or leave.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn keep_name_in(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    scope: Uuid,
    account: Uuid,
    new: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO past_names (tenant, account, scope, name)
         SELECT tenant, account, scope, name FROM scope_members
         WHERE tenant = $1 AND scope = $2 AND account = $3
           AND name IS NOT NULL AND name IS DISTINCT FROM $4",
    )
    .bind(tenant.as_str())
    .bind(scope)
    .bind(account)
    .bind(new)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// The names an account goes by, and those it did, the latest first.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn known_names(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<KnownNames, sqlx::Error> {
    let now: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT name, place FROM (
             SELECT p.name, NULL AS place, NULL::timestamptz AS joined FROM profiles AS p
             WHERE p.tenant = $1 AND p.account = $2 AND p.name IS NOT NULL
             UNION ALL
             SELECT m.name, s.name, m.joined_at FROM scope_members AS m
             JOIN scopes AS s ON s.tenant = $1 AND s.id = m.scope
             WHERE m.tenant = $1 AND m.account = $2 AND m.name IS NOT NULL
         ) AS names ORDER BY joined NULLS FIRST, name",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await?;
    let before: Vec<(String, Option<String>, i64)> = sqlx::query_as(
        "SELECT n.name, s.name, extract(epoch FROM n.until)::bigint FROM past_names AS n
         LEFT JOIN scopes AS s ON s.tenant = $1 AND s.id = n.scope
         WHERE n.tenant = $1 AND n.account = $2 ORDER BY n.until DESC, n.id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await?;
    let now = now.into_iter().map(|(name, place)| PastName {
        name,
        place,
        until: None,
    });
    let before = before.into_iter().map(|(name, place, until)| PastName {
        name,
        place,
        until: Some(until),
    });
    Ok(KnownNames {
        names: now.chain(before).collect(),
    })
}

/// Deletes names nobody has gone by for [`KEEP_PAST_NAMES_DAYS`].
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn sweep(tx: &mut Tx<'_>, tenant: &TenantId) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM past_names WHERE tenant = $1 AND until < now() - make_interval(days => $2)",
    )
    .bind(tenant.as_str())
    .bind(KEEP_PAST_NAMES_DAYS)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
