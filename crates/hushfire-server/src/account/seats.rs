//! The account's places in rooms: a guest who makes an account, or signs in to one, keeps theirs
//! ([ADR 0026](../../../../docs/adr/0026-accounts-and-sign-in.md)).

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use uuid::Uuid;

use crate::account::protocol::{AccountRefused, AccountRoom, KeepSeat};
use crate::account::session::{self, CurrentSession};
use crate::db::TenantTx;
use crate::moderation::{actions, protect};
use crate::room::identity::{KeyHash, RoomId};
use crate::room::{self, SeatRefused};
use crate::safety::{Decision, Person, Question};
use crate::tenant::TenantId;
use crate::{AppState, db};

use super::{AccountError, no, store, unavailable};

/// An account as the safety rules see it. Everything that asks them about an account starts here, so
/// a ban or a hold is never left out.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn person(
    tx: &mut TenantTx,
    tenant: &TenantId,
    row: &store::AccountRow,
) -> Result<Person, sqlx::Error> {
    Ok(Person {
        account_hours: Some(row.hours),
        banned: actions::ban(tx, tenant, row.id).await?.is_some(),
        held: protect::is_held(tx, tenant, row.id).await?,
        country: row.country,
        ..Person::guest(row.age)
    })
}

/// The account, if the instance's rules let it play.
pub(super) async fn may_play(
    state: &AppState,
    account: Uuid,
) -> Result<store::AccountRow, AccountError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let row = store::account(&mut tx, tenant, account)
        .await
        .map_err(unavailable)?
        .ok_or(no(AccountRefused::SignedOut))?;
    let who = person(&mut tx, tenant, &row).await.map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    let policy = state.rules.read().await.map_err(unavailable)?;
    match policy.decide(who, Question::Play) {
        Decision::Allow => Ok(row),
        Decision::Safer(_) | Decision::Refuse(_) => Err(no(AccountRefused::Banned)),
    }
}

/// Someone on their way into a room as an account.
#[derive(Debug, Clone, Copy)]
pub struct Arriving {
    /// The account.
    pub account: Uuid,
    /// What the rules go by, for whatever they ask to do.
    pub who: Person,
}

/// The account a request for a room comes from, if the browser is signed in.
///
/// # Errors
///
/// Fails if the database can't be reached.
pub async fn arriving(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<Option<Arriving>, AccountError> {
    if !state.tenant.settings.accounts.on() {
        return Ok(None);
    }
    let Some(current) = session::current(state, headers).await? else {
        return Ok(None);
    };
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let row = store::account(&mut tx, tenant, current.account)
        .await
        .map_err(unavailable)?;
    let arriving = match row {
        Some(row) => Some(Arriving {
            account: row.id,
            who: person(&mut tx, tenant, &row).await.map_err(unavailable)?,
        }),
        None => None,
    };
    tx.commit().await.map_err(unavailable)?;
    Ok(arriving)
}

/// `GET /api/account/rooms`: the rooms the account is in, the last used first.
///
/// # Errors
///
/// Refuses a request that isn't signed in.
pub async fn rooms(
    State(state): State<AppState>,
    current: CurrentSession,
) -> Result<Json<Vec<AccountRoom>>, AccountError> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let rooms = room::store::rooms_of(&mut tx, tenant, current.account)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    let rooms = rooms.into_iter();
    Ok(Json(
        rooms
            .map(|(room, name)| AccountRoom { room, name })
            .collect(),
    ))
}

/// `POST /api/account/rooms/{room}`: makes whoever has a device's key in a room the signed-in
/// account's, so any device signed in to it can take the same seat. The key goes on working.
///
/// # Errors
///
/// Refuses a request that isn't signed in, a room or key that isn't one, a place that's another
/// account's, and an account that's already someone else in the room.
pub async fn keep_seat(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(room): Path<String>,
    Json(given): Json<KeepSeat>,
) -> Result<StatusCode, AccountError> {
    let id: RoomId = room.parse().map_err(|_| no(AccountRefused::NotFound))?;
    let account = may_play(&state, current.account).await?;
    let key = KeyHash::of(&given.key);
    state
        .rooms
        .give_account(&id, &key, account.id, account.age)
        .await
        .map_err(unavailable)?
        .map_err(|refused| {
            no(match refused {
                SeatRefused::NotFound => AccountRefused::NotFound,
                SeatRefused::SeatTaken => AccountRefused::SeatTaken,
                SeatRefused::AlreadySeated => AccountRefused::AlreadySeated,
                SeatRefused::Private => AccountRefused::NotThisRoom,
            })
        })?;
    Ok(StatusCode::NO_CONTENT)
}
