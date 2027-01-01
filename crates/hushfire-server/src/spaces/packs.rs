//! A space's own game packs, for its rooms and its groups' alone
//! ([ADR 0100](../../../../docs/adr/0100-installing-packs.md)).

use std::collections::BTreeSet;

use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use hushfire_board::catalog::Entry;
use hushfire_board::check::{Checked, Compiled, Provenance};
use uuid::Uuid;

use super::protocol::SpaceRefused;
use super::routes::{No, SignedIn, allowed, audience_of, begin, unavailable};
use super::store::entry;
use super::{Access, Permission, Place, SpaceId};
use crate::AppState;
use crate::client::ClientAddress;
use crate::db::TenantTx;
use crate::limits::{self, Limited};
use crate::moderation::audit::{NewEntry, log};
use crate::moderation::{Audited, Scope};
use crate::names::Verdict;
use crate::names::store::is_allowed;
use crate::packs::protocol::{
    AskingForPack, PackAsked, PackRefused, PackReport, PackRequest, RemovingPack, SpacePack,
};
use crate::packs::report::{agreed, packs_in, report, version};
use crate::packs::requests::{self, Request};
use crate::packs::{self, MOST_UPLOADED, asking, publishers};
use crate::safety::{Audience, NameRules};
use crate::tenant::TenantId;

/// The most packs a space can have of its own.
const MOST_PACKS: usize = 10;
/// How much of a text with a word that isn't allowed is shown, in characters: enough to find it by.
const SHOWN: usize = 120;
/// How many such texts are listed.
const MOST_LISTED: usize = 20;

pub(super) fn routes() -> Router<AppState> {
    let whole = || DefaultBodyLimit::max(MOST_UPLOADED);
    Router::new()
        .route("/api/spaces/{space}/packs", get(added))
        .route(
            "/api/spaces/{space}/packs/check",
            post(check).layer(whole()),
        )
        .route("/api/spaces/{space}/packs/remove", post(remove))
        .route("/api/spaces/{space}/packs/ask", post(ask))
        .route(
            "/api/spaces/{space}/packs/requests",
            get(requested).post(withdraw),
        )
        .route(
            "/api/spaces/{space}/packs/{fingerprint}",
            put(add).layer(whole()),
        )
}

/// Makes sure someone may change a space's packs, and that spaces have them here. It locks the space.
async fn may_add(
    state: &AppState,
    tx: &mut TenantTx,
    me: Uuid,
    space: SpaceId,
) -> Result<Access, No> {
    let access = allowed(state, tx, me, Place::Space(space), Permission::AddPacks).await?;
    if state.packs.are_in_spaces() {
        Ok(access)
    } else {
        Err(No(SpaceRefused::NotAllowed))
    }
}

/// `GET /api/spaces/{space}/packs`: the packs it has added.
async fn added(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
) -> Result<Json<Vec<SpacePack>>, No> {
    let space = SpaceId(space);
    let mut tx = begin(&state).await?;
    may_add(&state, &mut tx, me, space).await?;
    let mut asked = asking::asked(&mut tx, &state.tenant.id, space).await?;
    let trusted = publishers::is_trusted(&mut tx, &state.tenant.id, me).await?;
    tx.commit().await?;
    let own = state.packs.own(space).await.map_err(unavailable)?;
    let packs = packs_in(&own).into_iter().map(|about| SpacePack {
        trusted,
        asked: asked.remove(&about.id),
        about,
    });
    Ok(Json(packs.collect()))
}

/// `POST /api/spaces/{space}/packs/check`: checks the zip in the body, and keeps nothing of it.
async fn check(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    client: ClientAddress,
    Path(space): Path<Uuid>,
    zip: Result<Bytes, BytesRejection>,
) -> Result<Json<PackReport>, No> {
    let looked = look(&state, me, client, SpaceId(space), zip).await?;
    Ok(Json(looked.report))
}

/// `PUT /api/spaces/{space}/packs/{fingerprint}`: adds the pack in the zip in the body, if it's the one that was
/// checked. New games there are played with it at once, and those being played carry on as they are. One with
/// scripts waits for an operator instead, unless whoever adds it is trusted, which is answered with `202`.
async fn add(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    client: ClientAddress,
    Path((space, fingerprint)): Path<(Uuid, String)>,
    zip: Result<Bytes, BytesRejection>,
) -> Result<StatusCode, No> {
    let space = SpaceId(space);
    let looked = look(&state, me, client, space, zip).await?;
    let changed = || No(SpaceRefused::PackChanged);
    if looked.report.refused.is_some() {
        return Err(changed());
    }
    let checked = looked.checked.ok_or_else(changed)?;
    let game = agreed(&checked, &fingerprint).ok_or_else(changed)?;
    let mut tx = begin(&state).await?;
    let access = may_add(&state, &mut tx, me, space).await?;
    let tenant = &state.tenant.id;
    if is_full(&all_of(&state, &mut tx, space).await?, &checked) {
        return Err(changed());
    }
    let new = game.compiled();
    let scripts = has_scripts(&checked);
    // Someone may have stopped being trusted since it was checked.
    if scripts && !publishers::is_trusted(&mut tx, tenant, me).await? {
        requests::ask(&mut tx, tenant, (space, me), game).await?;
        let what = (Audited::PackWanted, new.pack.id.as_str());
        write(
            &mut tx,
            tenant,
            (me, &access),
            space,
            what,
            (None, Some(new)),
        )
        .await?;
        tx.commit().await?;
        return Ok(StatusCode::ACCEPTED);
    }
    packs::install_in(&mut tx, tenant, (space, Some(me)), game).await?;
    if scripts {
        requests::forget(&mut tx, tenant, space, new.pack.id.as_str()).await?;
    }
    let what = (Audited::PackInstalled, new.pack.id.as_str());
    let change = (checked.installed.as_deref(), Some(new));
    write(&mut tx, tenant, (me, &access), space, what, change).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/spaces/{space}/packs/remove`: stops offering a pack's games there. Games being played carry on.
async fn remove(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(RemovingPack { pack }): Json<RemovingPack>,
) -> Result<StatusCode, No> {
    let space = SpaceId(space);
    let mut tx = begin(&state).await?;
    let access = may_add(&state, &mut tx, me, space).await?;
    let own = state.packs.own(space).await.map_err(unavailable)?;
    let mut games = own.games().map(Entry::compiled);
    let before = games.find(|compiled| compiled.pack.id.as_str() == pack);
    let tenant = &state.tenant.id;
    if packs::uninstall_in(&mut tx, tenant, space, &pack).await? {
        let what = (Audited::PackRemoved, pack.as_str());
        write(&mut tx, tenant, (me, &access), space, what, (before, None)).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/spaces/{space}/packs/ask`: asks for a pack to be offered to everyone, or stops asking. If whoever asks
/// is trusted, it's offered at once, unless there's something an operator should look at.
async fn ask(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(AskingForPack { pack, ask }): Json<AskingForPack>,
) -> Result<StatusCode, No> {
    let space = SpaceId(space);
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    let access = may_add(&state, &mut tx, me, space).await?;
    if asking::ask(&mut tx, tenant, space, &pack, ask).await? && ask {
        let what = (Audited::PackAsked, pack.as_str());
        write(&mut tx, tenant, (me, &access), space, what, (None, None)).await?;
    }
    let offered = ask
        && publishers::is_trusted(&mut tx, tenant, me).await?
        && offer(&state, &mut tx, (me, &access), space, &pack).await?;
    tx.commit().await?;
    if offered {
        // So this server tells the next app that asks.
        state.packs.catalog().await.map_err(unavailable)?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Offers a space's pack to everyone for someone who's trusted, and says whether it did. It's checked again, as
/// it would be for an operator. One that can't be installed, or that would take the place of one the instance has,
/// is left for an operator, and so is one with words that aren't allowed where the rules are strictest.
async fn offer(
    state: &AppState,
    tx: &mut TenantTx,
    (me, access): (Uuid, &Access),
    space: SpaceId,
    pack: &str,
) -> Result<bool, No> {
    let tenant = &state.tenant.id;
    let Some((fingerprint, document)) = asking::version_in(tx, tenant, space, pack).await? else {
        return Ok(false);
    };
    let checked = state.packs.check_stored(&fingerprint, &document, None);
    let checked = checked.await.map_err(unavailable)?;
    let strictest = state
        .rules
        .read()
        .await
        .map_err(unavailable)?
        .name_rules(Audience::TeensOnly);
    let Some(game) = agreed(&checked, &fingerprint) else {
        return Ok(false);
    };
    if checked.installed.is_some() || not_allowed(state, &checked, strictest).await?.is_some() {
        return Ok(false);
    }
    packs::install(tx, tenant, game).await?;
    packs::uninstall_in(tx, tenant, space, pack).await?;
    let role = access.acted_as(Permission::AddPacks);
    let entry = NewEntry {
        scope: Scope::Instance,
        thing: Some(pack.to_owned()),
        after: Some(version(game.compiled())),
        ..entry(Place::Space(space), me, role, Audited::PackInstalled, None)
    };
    log(tx, tenant, &entry).await?;
    Ok(true)
}

/// `GET /api/spaces/{space}/packs/requests`: the packs with scripts it has asked an operator for.
async fn requested(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
) -> Result<Json<Vec<PackRequest>>, No> {
    let space = SpaceId(space);
    let mut tx = begin(&state).await?;
    may_add(&state, &mut tx, me, space).await?;
    let asked = requests::of(&mut tx, &state.tenant.id, space).await?;
    tx.commit().await?;
    let mut all = Vec::new();
    for request in asked {
        let (fingerprint, document) = (&request.fingerprint, &request.document);
        let checked = state.packs.check_stored(fingerprint, document, Some(space));
        match checked.await {
            Ok(checked) => all.push(PackRequest {
                report: report(&Ok(checked)).map_err(unavailable)?,
                asked: match request.refused_because {
                    Some(because) => PackAsked::Refused { because },
                    None => PackAsked::Waiting,
                },
            }),
            // One that can't be read doesn't hide the rest.
            Err(error) => {
                tracing::error!(%error, %fingerprint, "a pack that's asked for can't be read");
            }
        }
    }
    Ok(Json(all))
}

/// `POST /api/spaces/{space}/packs/requests`: stops asking for a pack, or puts away an operator's no.
async fn withdraw(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(RemovingPack { pack }): Json<RemovingPack>,
) -> Result<StatusCode, No> {
    let space = SpaceId(space);
    let mut tx = begin(&state).await?;
    may_add(&state, &mut tx, me, space).await?;
    requests::forget(&mut tx, &state.tenant.id, space, &pack).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Writes a change to a space's packs in its audit log.
async fn write(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (by, access): (Uuid, &Access),
    space: SpaceId,
    (action, pack): (Audited, &str),
    (before, after): (Option<&Compiled>, Option<&Compiled>),
) -> Result<(), No> {
    let role = access.acted_as(Permission::AddPacks);
    let entry = NewEntry {
        thing: Some(pack.to_owned()),
        before: before.map(version),
        after: after.map(version),
        ..entry(Place::Space(space), by, role, action, None)
    };
    Ok(log(tx, tenant, &entry).await?)
}

/// What checking a file for a space found.
struct Looked {
    /// The pack, if the file is one.
    checked: Option<Checked>,
    report: PackReport,
}

/// Checks a file for someone who may add packs to a space, by its rules.
async fn look(
    state: &AppState,
    me: Uuid,
    client: ClientAddress,
    space: SpaceId,
    zip: Result<Bytes, BytesRejection>,
) -> Result<Looked, No> {
    let mut tx = begin(state).await?;
    may_add(state, &mut tx, me, space).await?;
    // Checking takes a while, and nothing else about the space should wait for it.
    tx.commit().await?;
    let zip = zip.map_err(|rejected| match rejected.status() {
        StatusCode::PAYLOAD_TOO_LARGE => No(SpaceRefused::PackTooLarge),
        _ => No(SpaceRefused::Unavailable),
    })?;
    if !limits::spend(state, client, Limited::Pack)
        .await
        .map_err(unavailable)?
    {
        return Err(No(SpaceRefused::TooMany));
    }
    let policy = state.rules.read_in(Place::Space(space)).await?;
    let rules = policy.name_rules(audience_of(&policy).unwrap_or(Audience::Mixed));
    let checked = state.packs.check(zip, Some(space)).await;
    let checked = checked.map_err(unavailable)?;
    let mut report = report(&checked).map_err(unavailable)?;
    let checked = checked.ok();
    if report.refused.is_none()
        && let Some(checked) = &checked
    {
        let mut tx = begin(state).await?;
        let has = all_of(state, &mut tx, space).await?;
        let trusted = publishers::is_trusted(&mut tx, &state.tenant.id, me).await?;
        tx.commit().await?;
        report.refused = if is_full(&has, checked) {
            Some(PackRefused::TooMany)
        } else {
            not_allowed(state, checked, rules).await?
        };
        // Scripts are read by an operator before anyone plays with them, unless their publisher is trusted.
        let scripts = report.refused.is_none() && has_scripts(checked);
        report.waits = scripts && !trusted;
        report.trusted = scripts && trusted;
    }
    Ok(Looked { checked, report })
}

/// Whether a pack that was checked has scripts.
fn has_scripts(checked: &Checked) -> bool {
    let pack = checked.pack.as_deref();
    pack.is_some_and(|new| !new.pack.rules.scripts.is_empty())
}

/// The ids of the packs a space has, and of those it has asked for.
async fn all_of(
    state: &AppState,
    tx: &mut TenantTx,
    space: SpaceId,
) -> Result<BTreeSet<String>, No> {
    let own = state.packs.own(space).await.map_err(unavailable)?;
    let asked = requests::of(tx, &state.tenant.id, space).await?;
    let own = own.games().map(|game| game.pack().id.to_string());
    Ok(own
        .chain(asked.into_iter().map(|r: Request| r.pack))
        .collect())
}

/// Whether the space has as many packs as it can, and this would be another.
fn is_full(has: &BTreeSet<String>, checked: &Checked) -> bool {
    let new = checked.pack.as_deref().map(|pack| pack.pack.id.as_str());
    has.len() >= MOST_PACKS && new.is_some_and(|new| !has.contains(new))
}

/// The refusal for a pack with words that aren't allowed here, if it has any. They go through the same lists as
/// names. A word that only has a moderator look at a name doesn't stop a pack.
async fn not_allowed(
    state: &AppState,
    checked: &Checked,
    rules: NameRules,
) -> Result<Option<PackRefused>, No> {
    let Some(pack) = checked.pack.as_deref() else {
        return Ok(None);
    };
    let mut tx = begin(state).await?;
    let mut texts = Vec::new();
    for text in texts_of(pack) {
        if state.names.text(text, rules) == Verdict::Block
            && !is_allowed(&mut tx, &state.tenant.id, text).await?
        {
            texts.push(text.chars().take(SHOWN).collect());
        }
        if texts.len() == MOST_LISTED {
            break;
        }
    }
    tx.commit().await?;
    Ok((!texts.is_empty()).then_some(PackRefused::Words { texts }))
}

/// Everything in a pack that people read.
fn texts_of(pack: &Compiled) -> impl Iterator<Item = &str> {
    let messages = pack
        .pack
        .text
        .values()
        .flat_map(|messages| messages.values());
    let from = match &pack.pack.provenance {
        Provenance::Original => None,
        Provenance::Adapted(from) => Some([from.title.as_str(), from.author.as_str()]),
    };
    std::iter::once(pack.pack.id.as_str())
        .chain(messages.map(String::as_str))
        .chain(from.into_iter().flatten())
}
