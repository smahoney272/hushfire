//! A space's own page of the games it has coming up, with those it features first
//! ([ADR 0180](../../../../docs/adr/0180-before-a-listed-game.md)).
//!
//! Visibility: someone in the space is shown the games there that the directory would show them. Featuring one shows it
//! to nobody else, and moves nothing in the directory.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use super::protocol::{Features, ListingView};
use super::store::{self, Among, Asked};
use super::{Looking, PAGE};
use crate::AppState;
use crate::db::TenantTx;
use crate::spaces::protocol::{ComingGame, SpaceRefused};
use crate::spaces::routes::{No, SignedIn, allowed, begin};
use crate::spaces::{Permission, Place, SpaceId};
use crate::tenant::TenantId;

/// The most games a space or a group can feature at once.
const MOST: i64 = 3;
/// How many of a space's games its page shows.
const SHOWN: usize = 10;

/// `POST /api/listings/{listing}/featured`, for whoever changes the settings of where it is.
pub(super) async fn feature(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
    Json(Features { on }): Json<Features>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let gone = No(SpaceRefused::NotFound);
    let mut tx = begin(&state).await?;
    let (place, ..) = store::whose(&mut tx, tenant, id).await?.ok_or(gone)?;
    // Someone who isn't shown it isn't told that it's there.
    let row = store::one(&mut tx, tenant, me, id).await?.ok_or(gone)?;
    let mut looking = Looking::new(&state, &mut tx, me).await?;
    looking.shown(&mut tx, row).await?.ok_or(gone)?;
    allowed(&state, &mut tx, me, place, Permission::ChangeSettings).await?;
    if !set(&mut tx, tenant, (place, id), on).await? {
        return Err(No(SpaceRefused::TooManyFeatured));
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Whether there was room for it.
async fn set(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (place, id): (Place, Uuid),
    on: bool,
) -> Result<bool, sqlx::Error> {
    // Two at once would each miss the other.
    sqlx::query("SELECT 1 FROM scopes WHERE tenant = $1 AND id = $2 FOR UPDATE")
        .bind(tenant.as_str())
        .bind(place.id())
        .execute(&mut **tx)
        .await?;
    let others: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM listings
         WHERE tenant = $1 AND scope = $2 AND id <> $3 AND featured_at IS NOT NULL AND starts_at > now()",
    )
    .bind(tenant.as_str())
    .bind(place.id())
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;
    if on && others >= MOST {
        return Ok(false);
    }
    sqlx::query(
        "UPDATE listings SET featured_at = CASE WHEN $3 THEN coalesce(featured_at, now()) END
         WHERE tenant = $1 AND id = $2",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(on)
    .execute(&mut **tx)
    .await?;
    Ok(true)
}

/// `GET /api/spaces/{space}/coming`: the games listed there that someone in it can be shown, the featured ones first.
pub(super) async fn coming(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
) -> Result<Json<Vec<ComingGame>>, No> {
    let mut tx = begin(&state).await?;
    let place = Place::Space(SpaceId(space));
    allowed(&state, &mut tx, me, place, Permission::TakePart).await?;
    let asked = Asked {
        among: Among::OneSpace(space),
        ..Asked::default()
    };
    let most = i64::try_from(PAGE).unwrap_or(i64::MAX);
    let rows = store::next(&mut tx, &state.tenant.id, me, &asked, None, most).await?;
    let mut looking = Looking::new(&state, &mut tx, me).await?;
    let mut games = Vec::new();
    for row in rows {
        games.extend(looking.shown(&mut tx, row).await?.map(coming_game));
    }
    // Those that are alike stay in the order they start.
    games.sort_by_key(|game| !game.featured);
    games.truncate(SHOWN);
    Ok(Json(games))
}

fn coming_game(view: ListingView) -> ComingGame {
    ComingGame {
        id: view.id,
        title: view.says.title,
        language: view.says.language,
        starts_at: view.starts_at,
        by: view.by,
        group: view.group,
        free: view.free,
        live: view.live,
        featured: view.featured,
    }
}
