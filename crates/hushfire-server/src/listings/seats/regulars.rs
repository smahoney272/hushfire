//! Regulars in listed games that repeat, who are kept a seat in each session
//! ([ADR 0139](../../../../../docs/adr/0139-standing-rosters.md)).
//!
//! Visibility: whoever runs the games sees who the regulars are, by what they asked to be called. Each regular is told that
//! they're one, and nobody else is told anything.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use super::{seat_in, shown, store};
use crate::AppState;
use crate::db::TenantTx;
use crate::listings::protocol::SeatState;
use crate::moderation::store::Tx;
use crate::news::{self, protocol::NewsKind};
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, begin};
use crate::tenant::TenantId;

/// `POST /api/listings/{listing}/seats/{seat}/regular`: makes someone who has a seat in a game that repeats a regular. There
/// can be as many as the game has seats.
pub(super) async fn add(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(at): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    // It locks the listing, so two at once can't both be the last.
    let seat = seat_in(&state, &mut tx, me, at).await?;
    let repeats: Option<bool> = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM regulars AS r
                 WHERE r.tenant = $1 AND r.series = l.series AND r.account <> $3) < (l.says->>'seats')::int
         FROM listings AS l WHERE l.tenant = $1 AND l.id = $2 AND l.series IS NOT NULL",
    )
    .bind(tenant.as_str())
    .bind(at.0)
    .bind(seat.account)
    .fetch_optional(&mut *tx)
    .await?;
    let fits = repeats.filter(|_| seat.state == SeatState::Playing);
    if !fits.ok_or(No(SpaceRefused::NotFound))? {
        return Err(No(SpaceRefused::TooManyRegulars));
    }
    sqlx::query(
        "INSERT INTO regulars (tenant, series, account, called)
         SELECT $1, series, $3, $4 FROM listings WHERE tenant = $1 AND id = $2
         ON CONFLICT (tenant, series, account) DO NOTHING",
    )
    .bind(tenant.as_str())
    .bind(at.0)
    .bind(seat.account)
    .bind(&seat.called)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/series/{series}/regulars/{regular}/remove`: whoever runs the games keeps no more seats for someone. They keep
/// one they've taken.
pub(super) async fn remove(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((series, regular)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, No> {
    let mut tx = begin(&state).await?;
    let gone = sqlx::query(
        "DELETE FROM regulars AS r USING game_series AS q
         WHERE r.tenant = $1 AND r.series = $2 AND r.id = $3
           AND q.tenant = $1 AND q.id = r.series AND q.made_by = $4",
    )
    .bind(state.tenant.id.as_str())
    .bind(series)
    .bind(regular)
    .bind(me)
    .execute(&mut *tx)
    .await?;
    if gone.rows_affected() == 0 {
        return Err(No(SpaceRefused::NotFound));
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/listings/{listing}/stop-regular`: someone isn't a regular any more, and keeps any seat they've taken.
pub(super) async fn stop(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, No> {
    let mut tx = begin(&state).await?;
    let gone = sqlx::query(
        "DELETE FROM regulars WHERE tenant = $1 AND account = $3 AND series = (
             SELECT series FROM listings WHERE tenant = $1 AND id = $2)",
    )
    .bind(state.tenant.id.as_str())
    .bind(id)
    .bind(me)
    .execute(&mut *tx)
    .await?;
    if gone.rows_affected() == 0 {
        return Err(No(SpaceRefused::NotFound));
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Keeps a seat in a session that was just listed for each regular who could have one, until two days before it, or for half
/// of the time there is if that's sooner than four days away.
pub(in crate::listings) async fn keep_seats(
    state: &AppState,
    tx: &mut TenantTx,
    listing: Uuid,
) -> Result<(), No> {
    let tenant = &state.tenant.id;
    // It has only as many seats as it has, if that's fewer than it was.
    let free = store::free(tx, tenant, listing).await?;
    let kept: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "INSERT INTO listing_seats (tenant, listing, account, state, called, offered_until)
         SELECT $1, l.id, r.account, 'offered', r.called,
                l.starts_at - least(interval '2 days', (l.starts_at - now()) / 2)
         FROM listings AS l JOIN regulars AS r ON r.tenant = $1 AND r.series = l.series
         WHERE l.tenant = $1 AND l.id = $2 AND r.account <> l.made_by
         ORDER BY r.since, r.id LIMIT $3 RETURNING id, account",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .bind(free.max(0))
    .fetch_all(&mut **tx)
    .await?;
    for (seat, account) in kept {
        if shown(state, tx, account, listing).await?.is_some() {
            news::tell(tx, tenant, &[account], (listing, NewsKind::Offered)).await?;
        } else {
            store::let_go(tx, tenant, &[seat]).await?;
        }
    }
    Ok(())
}

/// Neither of two people is a regular in the other's games any more, now that one has blocked the other.
pub(super) async fn part(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    (one, other): (Uuid, Uuid),
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM regulars AS r USING game_series AS q
         WHERE r.tenant = $1 AND q.tenant = $1 AND q.id = r.series
           AND ((r.account = $2 AND q.made_by = $3) OR (r.account = $3 AND q.made_by = $2))",
    )
    .bind(tenant.as_str())
    .bind(one)
    .bind(other)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
