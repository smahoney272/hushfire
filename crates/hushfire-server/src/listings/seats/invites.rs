//! Inviting people to a listed game, by name or by a link. Someone invited can have a free seat at once, whoever else has
//! to ask.
//!
//! Visibility: only whoever runs the game sees its link, who can be invited and who was. Someone invited by name can't be
//! told apart from someone who couldn't have a seat, so an invitation says nothing about blocks or ages.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use super::{MOST_INVITED, run_by, shown, store};
use crate::AppState;
use crate::account::secret::Token;
use crate::listings::protocol::{Invitations, InvitingTo, LinkTo, SeatState};
use crate::listings::store as listings;
use crate::news::{self, protocol::NewsKind};
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, begin, unavailable};

/// `GET /api/listings/{listing}/invitations`: the game's link and who in its space could be invited, for whoever runs it.
pub(super) async fn invitations(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<Json<Invitations>, No> {
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    run_by(&state, &mut tx, me, id).await?;
    let people = store::to_invite(&mut tx, tenant, id).await?;
    let invite = listings::invite(&mut tx, tenant, id).await?;
    Ok(Json(Invitations { people, invite }))
}

/// `POST /api/listings/{listing}/invite`: invites one of the space's members, for whoever runs the game. It says the same
/// whether or not they could have a seat.
pub(super) async fn invite(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
    Json(InvitingTo { member }): Json<InvitingTo>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    run_by(&state, &mut tx, me, id).await?;
    // Locked, so two at once can't go past the most there can be.
    store::free(&mut tx, tenant, id).await?;
    if store::invited(&mut tx, tenant, id).await? >= MOST_INVITED {
        return Err(No(SpaceRefused::TooMany));
    }
    let invited = store::invite(&mut tx, tenant, id, member).await?;
    let invited = invited.ok_or(No(SpaceRefused::AlreadyAsked))?;
    news::tell(&mut tx, tenant, &[invited], (id, NewsKind::Invited)).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/listings/{listing}/link`: gives the game a new link in place of any it had, or stops it.
pub(super) async fn link(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
    Json(LinkTo { open }): Json<LinkTo>,
) -> Result<StatusCode, No> {
    let token = open.then(Token::random).transpose().map_err(unavailable)?;
    let mut tx = begin(&state).await?;
    run_by(&state, &mut tx, me, id).await?;
    let secret = token.as_ref().map(Token::expose);
    listings::set_invite(&mut tx, &state.tenant.id, id, secret).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/listings/{listing}/invited/{invite}`: invites whoever follows the game's link, if they'd be shown it. They
/// can look at it and take a seat from then on, whatever becomes of the link. A link that isn't one, or a game that isn't for
/// them, is no such listing.
pub(super) async fn follow(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((id, invite)): Path<(Uuid, String)>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let gone = No(SpaceRefused::NotFound);
    let token = Token::parse(&invite).ok_or(gone)?;
    let mut tx = begin(&state).await?;
    let secret = listings::invite(&mut tx, tenant, id).await?;
    if secret.as_deref() != Some(token.expose()) {
        return Err(gone);
    }
    // First, because only those invited are shown some games. It's undone if this one isn't for them all the same.
    store::follow(&mut tx, tenant, (id, me)).await?;
    let found = shown(&state, &mut tx, me, id).await?;
    let (view, _, made_by) = found.ok_or(gone)?;
    if made_by != me && view.seat != Some(SeatState::Refused) {
        tx.commit().await?;
    }
    Ok(StatusCode::NO_CONTENT)
}
