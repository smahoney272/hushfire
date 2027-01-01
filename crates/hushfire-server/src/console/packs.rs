//! Installing game packs for the whole instance ([ADR 0100](../../../../docs/adr/0100-installing-packs.md)).

use axum::Json;
use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use hushfire_board::catalog::Entry;
use hushfire_board::check::Compiled;
use uuid::Uuid;

use super::protocol::ConsoleRefused;
use super::{Operator, Refused, no, unavailable};
use crate::db::{self, TenantTx};
use crate::moderation::audit::{NewEntry, log};
use crate::moderation::{Actor, Audited, Role, Scope, Someone};
use crate::packs::protocol::{AnsweringPack, PackAbout, PackReport, PackWaiting, RemovingPack};
use crate::packs::report::{agreed, packs_in, report, version};
use crate::packs::{self, art, asking, requests};
use crate::spaces::store::entry;
use crate::spaces::{Place, SpaceId};
use crate::{AppState, tenant::TenantId};

/// The most characters in why a space can't have what it asked for.
const MOST_REASON: usize = 500;

/// `GET /api/console/packs`: the packs installed, besides those that come with the app.
///
/// # Errors
///
/// Refuses anyone but an operator.
pub(super) async fn installed(
    State(state): State<AppState>,
    _: Operator,
) -> Result<Json<Vec<PackAbout>>, Refused> {
    let catalog = state.packs.catalog().await.map_err(unavailable)?;
    Ok(Json(packs_in(&catalog)))
}

/// `POST /api/console/packs/check`: checks the zip in the body, and keeps nothing of it.
///
/// # Errors
///
/// Refuses anyone but an operator, and a file that's too large. What's wrong with a pack is in the answer.
pub(super) async fn check(
    State(state): State<AppState>,
    _: Operator,
    zip: Result<Bytes, BytesRejection>,
) -> Result<Json<PackReport>, Refused> {
    let checked = state.packs.check_whole(sent(zip)?, None).await;
    let (checked, pictures) = match checked.map_err(unavailable)? {
        Ok((checked, pictures)) => (Ok(checked), art::to_look_at(&pictures)),
        Err(error) => (Err(error), Vec::new()),
    };
    let report = report(&checked).map_err(unavailable)?;
    Ok(Json(PackReport { pictures, ..report }))
}

/// `PUT /api/console/packs/{fingerprint}`: installs the pack in the zip in the body, if it's the one that was
/// checked. New games are played with it at once, and those being played carry on as they are.
///
/// # Errors
///
/// Refuses anyone but an operator, another pack than the one checked, and one that can't be installed.
pub(super) async fn install(
    State(state): State<AppState>,
    Operator(by): Operator,
    Path(fingerprint): Path<String>,
    zip: Result<Bytes, BytesRejection>,
) -> Result<StatusCode, Refused> {
    let checked = state.packs.check_whole(sent(zip)?, None).await;
    let changed = || no(ConsoleRefused::PackChanged);
    let (checked, pictures) = checked.map_err(unavailable)?.map_err(|_| changed())?;
    let game = agreed(&checked, &fingerprint).ok_or_else(changed)?;
    let new = game.compiled();
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    packs::install(&mut tx, tenant, game)
        .await
        .map_err(unavailable)?;
    art::keep(&mut tx, tenant, new, &pictures)
        .await
        .map_err(unavailable)?;
    let change = Change {
        action: Audited::PackInstalled,
        pack: new.pack.id.as_str(),
        before: checked.installed.as_deref(),
        after: Some(new),
    };
    write(&mut tx, tenant, by, &change)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    // So this server tells the next app that asks.
    state.packs.catalog().await.map_err(unavailable)?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/console/packs/remove`: stops offering a pack's games. Games being played carry on.
///
/// # Errors
///
/// Refuses anyone but an operator.
pub(super) async fn remove(
    State(state): State<AppState>,
    Operator(by): Operator,
    Json(RemovingPack { pack }): Json<RemovingPack>,
) -> Result<StatusCode, Refused> {
    let catalog = state.packs.catalog().await.map_err(unavailable)?;
    let mut games = catalog.games().map(Entry::compiled);
    let before = games.find(|compiled| compiled.pack.id.as_str() == pack);
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let gone = packs::uninstall(&mut tx, tenant, &pack).await;
    if gone.map_err(unavailable)? {
        let change = Change {
            action: Audited::PackRemoved,
            pack: &pack,
            before,
            after: None,
        };
        write(&mut tx, tenant, by, &change)
            .await
            .map_err(unavailable)?;
    }
    tx.commit().await.map_err(unavailable)?;
    state.packs.catalog().await.map_err(unavailable)?;
    Ok(StatusCode::NO_CONTENT)
}

/// `GET /api/console/packs/asked`: the packs spaces ask for, and those they ask to have offered to everyone, the
/// longest waiting first.
///
/// # Errors
///
/// Refuses anyone but an operator.
pub(super) async fn asked(
    State(state): State<AppState>,
    _: Operator,
) -> Result<Json<Vec<PackWaiting>>, Refused> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let for_all = asking::waiting(&mut tx, tenant).await;
    let for_one = requests::waiting(&mut tx, tenant).await;
    tx.commit().await.map_err(unavailable)?;
    let for_all = for_all.map_err(unavailable)?.into_iter();
    let for_one = for_one.map_err(unavailable)?.into_iter();
    let waiting = for_all.map(|asked| (asked, true));
    let mut packs = Vec::new();
    for (asked, everyone) in waiting.chain(for_one.map(|asked| (asked, false))) {
        let (fingerprint, document) = (&asked.fingerprint, &asked.document);
        let space = (!everyone).then_some(SpaceId(asked.space));
        let checked = match state.packs.check_stored(fingerprint, document, space).await {
            Ok(checked) => checked,
            // One that can't be read doesn't hide the rest.
            Err(error) => {
                tracing::error!(%error, %fingerprint, "a pack that's waiting can't be read");
                continue;
            }
        };
        packs.push(PackWaiting {
            space: asked.space,
            space_name: asked.space_name,
            everyone,
            asked: asked.asked,
            report: report(&Ok(checked)).map_err(unavailable)?,
        });
    }
    packs.sort_by_key(|waiting| waiting.asked);
    Ok(Json(packs))
}

/// `POST /api/console/packs/asked`: installs a pack a space asked about, for it or for everyone, or says why not.
///
/// # Errors
///
/// Refuses anyone but an operator, and one that isn't waiting any more, has changed or can't be installed.
pub(super) async fn answer(
    State(state): State<AppState>,
    Operator(by): Operator,
    Json(answer): Json<AnsweringPack>,
) -> Result<StatusCode, Refused> {
    let (space, tenant) = (SpaceId(answer.space), &state.tenant.id);
    let fingerprint = answer.fingerprint.as_str();
    let changed = || no(ConsoleRefused::PackChanged);
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let waiting = if answer.everyone {
        let document = asking::still_waiting(&mut tx, tenant, space, fingerprint).await;
        document.map(|found| found.map(|document| (document, None)))
    } else {
        requests::still_waiting(&mut tx, tenant, space, fingerprint).await
    };
    let (document, asked_by) = waiting.map_err(unavailable)?.ok_or_else(changed)?;
    let within = (!answer.everyone).then_some(space);
    let checked = state.packs.check_stored(fingerprint, &document, within);
    let checked = checked.await.map_err(unavailable)?;
    let done = if let Some(because) = answer.refuse.as_deref().map(str::trim) {
        if because.is_empty() || because.chars().count() > MOST_REASON {
            return Err(no(ConsoleRefused::NoReason));
        }
        let new = checked.pack.as_deref().ok_or_else(changed)?;
        refuse(&mut tx, tenant, by, &answer, (new, because)).await
    } else {
        let game = agreed(&checked, fingerprint).ok_or_else(changed)?;
        let before = checked.installed.as_deref();
        if answer.everyone {
            offer(&mut tx, tenant, by, space, (before, game)).await
        } else {
            give(&mut tx, tenant, by, (space, asked_by), (before, game)).await
        }
    };
    done.map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    // So this server tells the next app that asks.
    state.packs.catalog().await.map_err(unavailable)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Says no to a pack a space asked about. It's in the space's log, for those who asked.
async fn refuse(
    tx: &mut TenantTx,
    tenant: &TenantId,
    by: Uuid,
    answer: &AnsweringPack,
    (new, because): (&Compiled, &str),
) -> Result<(), sqlx::Error> {
    let (space, fingerprint) = (SpaceId(answer.space), answer.fingerprint.as_str());
    if answer.everyone {
        asking::refuse(tx, tenant, space, fingerprint, because).await?;
    } else {
        requests::refuse(tx, tenant, space, fingerprint, because).await?;
    }
    let entry = NewEntry {
        thing: Some(new.pack.id.to_string()),
        after: Some(version(new)),
        reason: Some(because.to_owned()),
        ..entry(
            Place::Space(space),
            by,
            Role::Operator,
            Audited::PackRefused,
            None,
        )
    };
    log(tx, tenant, &entry).await
}

/// Installs a space's pack for everyone, the space among them.
async fn offer(
    tx: &mut TenantTx,
    tenant: &TenantId,
    by: Uuid,
    space: SpaceId,
    (before, game): (Option<&Compiled>, &Entry),
) -> Result<(), sqlx::Error> {
    let new = game.compiled();
    let pack = new.pack.id.as_str();
    packs::install(tx, tenant, game).await?;
    packs::uninstall_in(tx, tenant, space, pack).await?;
    let change = Change {
        action: Audited::PackInstalled,
        pack,
        before,
        after: Some(new),
    };
    write(tx, tenant, by, &change).await
}

/// Installs a pack with scripts for the space that asked for it, and nobody else.
async fn give(
    tx: &mut TenantTx,
    tenant: &TenantId,
    by: Uuid,
    (space, asked_by): (SpaceId, Option<Uuid>),
    (before, game): (Option<&Compiled>, &Entry),
) -> Result<(), sqlx::Error> {
    let new = game.compiled();
    packs::install_in(tx, tenant, (space, asked_by), game).await?;
    requests::forget(tx, tenant, space, new.pack.id.as_str()).await?;
    let entry = NewEntry {
        thing: Some(new.pack.id.to_string()),
        before: before.map(version),
        after: Some(version(new)),
        ..entry(
            Place::Space(space),
            by,
            Role::Operator,
            Audited::PackInstalled,
            None,
        )
    };
    log(tx, tenant, &entry).await
}

fn sent(zip: Result<Bytes, BytesRejection>) -> Result<Bytes, Refused> {
    zip.map_err(|rejected| match rejected.status() {
        StatusCode::PAYLOAD_TOO_LARGE => no(ConsoleRefused::PackTooLarge),
        _ => no(ConsoleRefused::Unavailable),
    })
}

/// A change to what's installed, for the audit log.
struct Change<'a> {
    action: Audited,
    pack: &'a str,
    before: Option<&'a Compiled>,
    after: Option<&'a Compiled>,
}

async fn write(
    tx: &mut TenantTx,
    tenant: &TenantId,
    by: Uuid,
    change: &Change<'_>,
) -> Result<(), sqlx::Error> {
    let entry = NewEntry {
        scope: Scope::Instance,
        by: Actor::Person(Someone::Account(by), Role::Operator),
        action: change.action,
        target: None,
        thing: Some(change.pack.to_owned()),
        before: change.before.map(version),
        after: change.after.map(version),
        reason: None,
        report: None,
    };
    log(tx, tenant, &entry).await
}
