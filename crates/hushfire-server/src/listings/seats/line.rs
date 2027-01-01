//! The waitlist: who's next for a seat that came free, and how long they have to take it.
//!
//! Everyone who's shown the listing sees how many are waiting. Someone waiting also sees how many are ahead of them, and
//! never who. How many of them stand by is told in the same way.

use std::time::Duration;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use tokio::time::interval;
use uuid::Uuid;

use super::{shown, store};
use crate::AppState;
use crate::db::TenantTx;
use crate::listings::protocol::{SeatState, StandingBy, Taken};
use crate::listings::{follows, series};
use crate::news::{self, protocol::NewsKind};
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, begin};

/// How often to look for seats that have come free, and offers that have run out.
const EVERY: Duration = Duration::from_secs(30);

/// Takes back the offers that have run out and the seats of those who had to say they're still coming and didn't, and offers each free seat to whoever's next of those who could still have
/// one. Nobody's offered a seat once the game has started. Returns whether there's a seat that nobody's in line for. The
/// listing is locked until the transaction ends.
pub(crate) async fn move_up(state: &AppState, tx: &mut TenantTx, id: Uuid) -> Result<bool, No> {
    let tenant = &state.tenant.id;
    // Locked first, so two at once can't both offer the same seat.
    store::free(tx, tenant, id).await?;
    let missed = store::miss(tx, tenant, id).await?;
    news::tell(tx, tenant, &missed, (id, NewsKind::Missed)).await?;
    while store::free(tx, tenant, id).await? > 0 {
        let Some((seat, account)) = store::next_in_line(tx, tenant, id).await? else {
            return Ok(true);
        };
        if shown(state, tx, account, id).await?.is_some() {
            store::offer(tx, tenant, seat).await?;
            news::tell(tx, tenant, &[account], (id, NewsKind::Offered)).await?;
        } else {
            store::let_go(tx, tenant, &[seat]).await?;
        }
    }
    Ok(false)
}

/// `POST /api/listings/{listing}/take-offer`: takes the seat someone's offered, if it's still kept for them.
pub(super) async fn take_offer(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<Json<Taken>, No> {
    let mut tx = begin(&state).await?;
    let found = shown(&state, &mut tx, me, id).await?;
    if found.is_none() {
        return Err(No(SpaceRefused::NotFound));
    }
    move_up(&state, &mut tx, id).await?;
    let taken = store::take_offer(&mut tx, &state.tenant.id, (id, me)).await?;
    // The next person is offered it if this one was too late.
    tx.commit().await?;
    if !taken {
        return Err(No(SpaceRefused::OfferOver));
    }
    let seat = SeatState::Playing;
    Ok(Json(Taken { seat }))
}

/// `POST /api/listings/{listing}/standby`: has someone who's in line stand by, if the game wants anyone else to, or not any
/// more. They keep their place in the line either way.
pub(super) async fn stand_by(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
    Json(StandingBy { on }): Json<StandingBy>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    // Locked first, so two at once can't both be the last who can.
    store::free(&mut tx, tenant, id).await?;
    let found = shown(&state, &mut tx, me, id).await?;
    let (view, ..) = found.ok_or(No(SpaceRefused::NotFound))?;
    let wanted = view.stands_by || view.standby < u32::from(view.says.standby);
    if (on && !wanted) || !store::stand_by(&mut tx, tenant, (id, me), on).await? {
        return Err(No(SpaceRefused::NoStandby));
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/listings/{listing}/coming`: someone who has a seat says they're still coming, once they're asked.
pub(super) async fn still_coming(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, No> {
    let mut tx = begin(&state).await?;
    // Their seat may have gone since they were asked.
    move_up(&state, &mut tx, id).await?;
    let found = shown(&state, &mut tx, me, id).await?;
    let (view, ..) = found.ok_or(No(SpaceRefused::NotFound))?;
    let asked = view.still_coming.is_some();
    if asked {
        store::still_coming(&mut tx, &state.tenant.id, (id, me)).await?;
    }
    tx.commit().await?;
    asked
        .then_some(StatusCode::NO_CONTENT)
        .ok_or(No(SpaceRefused::OfferOver))
}

/// Keeps every waitlist moving until the server stops. Most seats are offered as soon as they come free, and this sees
/// to offers that run out, to seats nobody says they're coming for and to those let go by a block, a ban or an account being deleted.
pub(crate) async fn keep_moving(state: AppState) {
    let mut every = interval(EVERY);
    loop {
        every.tick().await;
        if state.rooms.leads()
            && let Err(No(why)) = move_all(&state).await
        {
            tracing::warn!(?why, "could not move the waitlists up");
        }
    }
}

/// Moves up each waitlist that has a seat to offer or an offer that has run out, and reminds people of games that are near.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn move_all(state: &AppState) -> Result<(), No> {
    let mut tx = begin(state).await?;
    let due = store::due(&mut tx, &state.tenant.id).await?;
    drop(tx);
    for id in due {
        // Each by itself, so that one listing isn't locked while another's looked at.
        let mut tx = begin(state).await?;
        move_up(state, &mut tx, id).await?;
        tx.commit().await?;
    }
    let mut tx = begin(state).await?;
    news::remind(&mut tx, &state.tenant.id).await?;
    tx.commit().await?;
    series::list_next(state).await?;
    follows::announce(state).await?;
    Ok(())
}
