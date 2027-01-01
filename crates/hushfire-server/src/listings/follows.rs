//! Following a space's games, or those one person runs there, and telling people of new ones
//! ([ADR 0133](../../../../docs/adr/0133-follows.md)).
//!
//! Visibility: whom someone follows is theirs alone, and nobody's told that they're followed. Someone is followed in one
//! space, by the name they have there, so it says nothing of who they are in another.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::Serialize;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::protocol::{Follow, FollowWhat, Following};
use super::seats::shown;
use super::{Looking, saved, store};
use crate::AppState;
use crate::db::TenantTx;
use crate::news::{self, protocol::NewsKind};
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, begin};
use crate::spaces::store::space_of;
use crate::spaces::{Place, SpaceId};
use crate::tenant::TenantId;

/// The most someone can follow.
const MOST: i64 = 50;

/// `POST /api/listings/{listing}/follow`: follows whoever runs a listed game, in its space, or all that space's games, or
/// stops.
pub(super) async fn follow(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
    Json(Following { what, on }): Json<Following>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let gone = No(SpaceRefused::NotFound);
    let mut tx = begin(&state).await?;
    let found = shown(&state, &mut tx, me, id).await?;
    let (_, place, by) = found.filter(|(_, _, by)| *by != me).ok_or(gone)?;
    let space = space_of(&mut tx, tenant, place).await?.ok_or(gone)?;
    let person = (what == FollowWhat::Person).then_some(by);
    if on {
        if !add(&mut tx, tenant, me, (space, person)).await? {
            return Err(No(SpaceRefused::TooManyFollows));
        }
    } else {
        sqlx::query(
            "DELETE FROM follows
             WHERE tenant = $1 AND account = $2 AND space = $3 AND person IS NOT DISTINCT FROM $4",
        )
        .bind(tenant.as_str())
        .bind(me)
        .bind(space.0)
        .bind(person)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Follows a space's games or one person's there, unless they follow that already. Returns whether there was room for it.
async fn add(
    tx: &mut TenantTx,
    tenant: &TenantId,
    me: Uuid,
    (space, person): (SpaceId, Option<Uuid>),
) -> Result<bool, sqlx::Error> {
    // Locked, so two at once can't go past the most there can be.
    sqlx::query("SELECT 1 FROM accounts WHERE tenant = $1 AND id = $2 FOR UPDATE")
        .bind(tenant.as_str())
        .bind(me)
        .execute(&mut **tx)
        .await?;
    sqlx::query(
        "INSERT INTO follows (tenant, account, space, person) VALUES ($1, $2, $3, $4)
         ON CONFLICT (tenant, account, space, person) DO NOTHING",
    )
    .bind(tenant.as_str())
    .bind(me)
    .bind(space.0)
    .bind(person)
    .execute(&mut **tx)
    .await?;
    let all: i64 =
        sqlx::query_scalar("SELECT count(*) FROM follows WHERE tenant = $1 AND account = $2")
            .bind(tenant.as_str())
            .bind(me)
            .fetch_one(&mut **tx)
            .await?;
    Ok(all <= MOST)
}

/// Something someone follows, for their own download.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow)]
pub struct Followed {
    /// The space.
    pub space: String,
    /// Whether it's only one person's games there.
    pub one_person: bool,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    space: Uuid,
    space_name: String,
    person: Option<String>,
}

/// `GET /api/follows`: whom someone follows, by space. One they could be told nothing of now isn't among them, such as
/// someone who's left the space.
pub(super) async fn follows(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
) -> Result<Json<Vec<Follow>>, No> {
    let mut tx = begin(&state).await?;
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT f.id, s.id AS space, s.name AS space_name, m.name AS person
         FROM follows AS f JOIN scopes AS s ON s.tenant = $1 AND s.id = f.space
         LEFT JOIN scope_members AS m ON m.tenant = $1 AND m.scope = f.space AND m.account = f.person
         WHERE f.tenant = $1 AND f.account = $2 AND s.lists_games AND (f.person IS NULL OR m.account IS NOT NULL)
           AND NOT EXISTS (SELECT 1 FROM blocks AS b WHERE b.tenant = $1
                           AND ((b.blocker = $2 AND b.blocked = f.person) OR (b.blocker = f.person AND b.blocked = $2)))
         ORDER BY lower(s.name), s.id, lower(m.name) NULLS FIRST, f.id",
    )
    .bind(state.tenant.id.as_str())
    .bind(me)
    .fetch_all(&mut *tx)
    .await?;
    let mut looking = Looking::new(&state, &mut tx, me).await?;
    let mut all = Vec::new();
    for row in rows {
        let place = Place::Space(SpaceId(row.space));
        if looking.place(&mut tx, place).await?.is_some() {
            all.push(Follow {
                id: row.id,
                space: row.space_name,
                person: row.person,
            });
        }
    }
    Ok(Json(all))
}

/// `POST /api/follows/{follow}/remove`: stops following.
pub(super) async fn remove(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, No> {
    let mut tx = begin(&state).await?;
    let gone = sqlx::query("DELETE FROM follows WHERE tenant = $1 AND account = $2 AND id = $3")
        .bind(state.tenant.id.as_str())
        .bind(me)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if gone.rows_affected() == 0 {
        return Err(No(SpaceRefused::NotFound));
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Tells those who'd want to know of each game listed over two minutes ago, which leaves time to take down a mistake.
/// Whether they may be shown it is asked when they read it.
pub(super) async fn announce(state: &AppState) -> Result<(), No> {
    let tenant = &state.tenant.id;
    let mut tx = begin(state).await?;
    let new = store::unannounced(&mut tx, tenant).await?;
    drop(tx);
    for listing in new {
        // Each by itself, so nobody's told twice if a later one fails.
        let mut tx = begin(state).await?;
        if !store::announce(&mut tx, tenant, listing).await? {
            continue;
        }
        let followers = followers(&mut tx, tenant, listing).await?;
        news::tell(&mut tx, tenant, &followers, (listing, NewsKind::Listed)).await?;
        let mut found = saved::who_wants(state, &mut tx, listing).await?;
        found.retain(|account| !followers.contains(account));
        news::tell(&mut tx, tenant, &found, (listing, NewsKind::Found)).await?;
        tx.commit().await?;
    }
    Ok(())
}

/// Who already followed a game's space, or whoever runs it there, when it was listed.
async fn followers(
    tx: &mut TenantTx,
    tenant: &TenantId,
    listing: Uuid,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT DISTINCT f.account FROM listings AS l
         JOIN scopes AS p ON p.tenant = $1 AND p.id = l.scope
         JOIN follows AS f ON f.tenant = $1 AND f.space = coalesce(p.parent, p.id)
             AND (f.person IS NULL OR f.person = l.made_by)
         WHERE l.tenant = $1 AND l.id = $2 AND f.account <> l.made_by AND f.since < l.made_at
           -- A regular is kept a seat in it, and knows.
           AND NOT EXISTS (SELECT 1 FROM listing_seats AS t
                           WHERE t.tenant = $1 AND t.listing = l.id AND t.account = f.account)",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .fetch_all(&mut **tx)
    .await
}

/// Stops each of two people following the other, now that one has blocked the other.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn part(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
    (one, other): (Uuid, Uuid),
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM follows WHERE tenant = $1
         AND ((account = $2 AND person = $3) OR (account = $3 AND person = $2))",
    )
    .bind(tenant.as_str())
    .bind(one)
    .bind(other)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// The spaces where someone follows games, and whether it's only one person's. It's for their own download, which
/// doesn't say whose.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn follows_of(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<Followed>, sqlx::Error> {
    sqlx::query_as(
        "SELECT s.name AS space, f.person IS NOT NULL AS one_person FROM follows AS f
         JOIN scopes AS s ON s.tenant = $1 AND s.id = f.space
         WHERE f.tenant = $1 AND f.account = $2 ORDER BY f.since, f.id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}
