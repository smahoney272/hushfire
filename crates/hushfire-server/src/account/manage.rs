//! Seeing and changing the signed-in account: its ways in, its data, and deleting it.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::header::CACHE_CONTROL;
use axum::response::{IntoResponse, Response};
use uuid::Uuid;

use crate::account::protocol::{AccountRefused, AccountView, DeletionStarted, MethodView};
use crate::account::session::CurrentSession;
use crate::account::store::MethodKind;
use crate::db::TenantTx;
use crate::mail::{Letter, Why};
use crate::moderation::audit::{self, NewEntry};
use crate::moderation::{Actor, Audited, Scope, Someone, actions, team};
use crate::tenant::TenantId;
use crate::{AppState, db};

use super::{AccountError, age, country, no, photo, profile, session, store, unavailable};

/// `GET /api/account`: the signed-in account.
///
/// # Errors
///
/// Refuses a request that isn't signed in.
pub async fn account(
    State(state): State<AppState>,
    current: CurrentSession,
) -> Result<Json<AccountView>, AccountError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let view = view(&mut tx, tenant, current.account).await?;
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(view))
}

/// `GET /api/account/data`: everything kept about the signed-in account, for its owner to keep.
///
/// # Errors
///
/// Refuses a request that isn't signed in.
pub async fn data(
    State(state): State<AppState>,
    current: CurrentSession,
) -> Result<Response, AccountError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let data = store::data::account_data(&mut tx, tenant, current.account)
        .await
        .map_err(unavailable)?
        .ok_or(no(AccountRefused::SignedOut))?;
    tx.commit().await.map_err(unavailable)?;
    // It's the only answer with the month and year of birth, so no cache may keep it.
    Ok(([(CACHE_CONTROL, "no-store")], Json(data)).into_response())
}

/// `DELETE /api/account/methods/{method}`: removes a way in, unless it's the account's last, and
/// tells the account's addresses.
///
/// # Errors
///
/// Refuses a request that isn't signed in, a method the account doesn't have, and its last one.
pub async fn remove_method(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(method): Path<Uuid>,
) -> Result<Json<AccountView>, AccountError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let removed = store::remove_method(&mut tx, tenant, current.account, method)
        .await
        .map_err(unavailable)?
        .map_err(|store::LastMethod| no(AccountRefused::LastMethod))?
        .ok_or(no(AccountRefused::NotFound))?;
    let mut told = email_addresses(&mut tx, tenant, current.account).await?;
    let view = view(&mut tx, tenant, current.account).await?;
    tx.commit().await.map_err(unavailable)?;
    if removed.kind == MethodKind::Email.as_str() {
        told.push(removed.subject.clone());
    }
    let name = &state.tenant.settings.identity.name;
    let what = label(&removed.kind, &removed.subject, removed.name.as_deref());
    let letter = Letter::new(
        format!("A way into your {name} account was removed"),
        Why::Account,
    )
    .says(format!(
        "{what} can no longer sign in to your {name} account.\n\n\
             If this wasn't you, sign in with another way in and end the sessions you don't know."
    ));
    notify(&state, &told, &letter).await;
    Ok(Json(view))
}

/// `POST /api/account/deletion`: starts deleting the account. It's signed out everywhere and
/// hidden at once, and deleted after seven days unless someone signs in first.
///
/// # Errors
///
/// Refuses a request that isn't signed in.
pub async fn delete_account(
    State(state): State<AppState>,
    current: CurrentSession,
) -> Result<Response, AccountError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let due = store::start_deletion(&mut tx, tenant, current.account)
        .await
        .map_err(unavailable)?;
    let told = email_addresses(&mut tx, tenant, current.account).await?;
    let asked = NewEntry {
        scope: Scope::Instance,
        by: Actor::System,
        action: Audited::DeletionAsked,
        target: Some(Someone::Account(current.account)),
        thing: None,
        before: None,
        after: None,
        reason: None,
        report: None,
    };
    audit::log(&mut tx, tenant, &asked)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    let name = &state.tenant.settings.identity.name;
    let letter =
        Letter::new(format!("Your {name} account will be deleted"), Why::Account).says(format!(
            "Your {name} account has been signed out everywhere, and will be deleted in {} \
             days.\n\nTo keep it, sign in before then. That cancels the deletion.",
            store::DELETION_WAIT_DAYS
        ));
    notify(&state, &told, &letter).await;
    let response = Json(DeletionStarted { due }).into_response();
    Ok(session::with_cookie(response, session::clear_cookie()))
}

/// The account as its owner sees it.
pub(super) async fn view(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
) -> Result<AccountView, AccountError> {
    let row = store::account(tx, tenant, account)
        .await
        .map_err(unavailable)?
        .ok_or(no(AccountRefused::SignedOut))?;
    let methods = store::methods(tx, tenant, account)
        .await
        .map_err(unavailable)?;
    let left = store::recovery_codes_left(tx, tenant, account)
        .await
        .map_err(unavailable)?;
    let unseen = actions::unseen(tx, tenant, account)
        .await
        .map_err(unavailable)?;
    let ban = actions::ban(tx, tenant, account)
        .await
        .map_err(unavailable)?;
    let team = team::role_of(tx, tenant, account)
        .await
        .map_err(unavailable)?;
    let profile = profile::of(tx, tenant, account)
        .await
        .map_err(unavailable)?;
    let photo = photo::of(tx, tenant, account).await.map_err(unavailable)?;
    let age_asked = age::asked(tx, tenant, account).await.map_err(unavailable)?;
    let country = country::kept(tx, tenant, &row).await.map_err(unavailable)?;
    Ok(AccountView {
        id: row.id,
        age_band: row.age.band.as_str().to_owned(),
        age_asked,
        country,
        methods: methods
            .into_iter()
            .map(|m| MethodView {
                label: m
                    .name
                    .clone()
                    .unwrap_or_else(|| label(&m.kind, &m.subject, None)),
                id: m.id,
                kind: m.kind,
                added: m.added,
                last_used: m.last_used,
            })
            .collect(),
        recovery_codes_left: u32::try_from(left).unwrap_or(0),
        team,
        banned: ban.is_some(),
        unseen: u32::try_from(unseen).unwrap_or(0),
        profile,
        photo,
    })
}

/// How a method is shown to its owner, and in notices about it.
pub(super) fn label(kind: &str, subject: &str, name: Option<&str>) -> String {
    match (kind, name) {
        ("email", _) => subject.to_owned(),
        ("passkey", Some(name)) => format!("The passkey \u{201c}{name}\u{201d}"),
        ("passkey", None) => "A passkey".to_owned(),
        ("discord", Some(name)) => format!("The Discord account {name}"),
        ("discord", None) => "A Discord account".to_owned(),
        (other, _) => other.to_owned(),
    }
}

/// The account's email addresses, to tell it things.
pub(crate) async fn email_addresses(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<String>, AccountError> {
    let methods = store::methods(tx, tenant, account)
        .await
        .map_err(unavailable)?;
    Ok(methods
        .into_iter()
        .filter(|m| m.kind == MethodKind::Email.as_str())
        .map(|m| m.subject)
        .collect())
}

/// Tells an account's addresses something. A message that can't be sent is logged, and doesn't
/// undo what it was about.
pub(crate) async fn notify(state: &AppState, addresses: &[String], letter: &Letter) {
    let (Some(mailer), Some(site)) = (&state.accounts.mailer, &state.accounts.site) else {
        return;
    };
    for address in addresses {
        let Ok(to) = address.parse() else { continue };
        let mail = letter.to(to, &state.tenant.settings, site);
        mailer.send_later(mail).await;
    }
}
