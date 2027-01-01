//! Seats in listed games: taking one, asking for one, waiting for one, and answering whoever asked
//! ([ADR 0116](../../../../../docs/adr/0116-joining-a-listed-game.md)).
//!
//! Visibility: whoever runs the game sees who has a seat, waits for one, stands by or asked for one, by what they're to be called, with what
//! they wrote and whether they come to games they have a seat in. Everyone else is told only how many seats are free, how many are waiting and how many stand by, and what became of their own.
//!
//! Every step asks [`Looking::shown`] whether they'd be shown the listing now, so their age, a ban and a block have one
//! answer. Someone who wouldn't be is told there's no such listing.

mod invites;
mod line;
pub(super) mod regulars;
mod reports;
mod store;

use std::time::Duration;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use uuid::Uuid;

use super::protocol::{
    Answered, ListingView, SeatState, SeatView, Taken, Taking, TakingSeat, TurnoutCounts,
};
use super::store::{self as listings, Among, Asked};
use super::{Looking, records};
use crate::AppState;
use crate::db::TenantTx;
use crate::names::Verdict;
use crate::news::{self, protocol::NewsKind};
use crate::room::identity::{showable, tidy};
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, begin, check_name, unavailable};
use crate::spaces::{Place, members};

pub(crate) use line::keep_moving;
pub use line::move_all as move_waitlists;
pub(super) use line::move_up;
pub(super) use store::taken;
pub(crate) use store::{Comes, comes_to, part};

/// The most games to come that someone can have a seat in, or wait for or have asked for one.
const MOST_GAMES: i64 = 10;
/// The same for someone new to listed games.
const MOST_GAMES_NEW: i64 = 3;
/// The most people that can be invited to a game by name.
const MOST_INVITED: i64 = 50;
/// How many seats someone can take or ask for in a day, those they gave up included.
const MOST_A_DAY: u64 = 20;
/// The longest note, in characters.
const MAX_NOTE: usize = 300;
/// The longest answer to a question, in characters.
const MAX_ANSWER: usize = 200;

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/seats", get(mine))
        .route("/api/listings/{listing}/seat", post(take))
        .route("/api/listings/{listing}/leave", post(leave))
        .route("/api/listings/{listing}/take-offer", post(line::take_offer))
        .route("/api/listings/{listing}/standby", post(line::stand_by))
        .route("/api/listings/{listing}/coming", post(line::still_coming))
        .route(
            "/api/listings/{listing}/invitations",
            get(invites::invitations),
        )
        .route("/api/listings/{listing}/invite", post(invites::invite))
        .route("/api/listings/{listing}/link", post(invites::link))
        .route(
            "/api/listings/{listing}/invited/{invite}",
            post(invites::follow),
        )
        .route("/api/listings/{listing}/stop-regular", post(regulars::stop))
        .route(
            "/api/listings/{listing}/seats/{seat}/regular",
            post(regulars::add),
        )
        .route(
            "/api/series/{series}/regulars/{regular}/remove",
            post(regulars::remove),
        )
        .route("/api/listings/{listing}/seats", get(seats))
        .route("/api/listings/{listing}/seats/{seat}/accept", post(accept))
        .route("/api/listings/{listing}/seats/{seat}/refuse", post(refuse))
        .route(
            "/api/listings/{listing}/seats/{seat}/turnout",
            post(turnout),
        )
        .route("/api/record", get(records::own))
        .route(
            "/api/listings/{listing}/seats/{seat}/report",
            post(reports::report),
        )
}

/// A listing as someone is shown it, with where it is and who made it.
pub(super) async fn shown(
    state: &AppState,
    tx: &mut TenantTx,
    who: Uuid,
    id: Uuid,
) -> Result<Option<(ListingView, Place, Uuid)>, No> {
    let Some(row) = listings::one(tx, &state.tenant.id, who, id).await? else {
        return Ok(None);
    };
    let (place, made_by) = (row.place(), row.made_by);
    let mut looking = Looking::new(state, tx, who).await?;
    let view = looking.shown(tx, row).await?;
    Ok(view.map(|view| (view, place, made_by)))
}

/// `GET /api/seats`: the games someone runs, has a seat in, waits for or asked for one, the soonest first. Those that
/// started in the last day are among them, unless they were still waiting.
async fn mine(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
) -> Result<Json<Vec<ListingView>>, No> {
    let mut tx = begin(&state).await?;
    let mut looking = Looking::new(&state, &mut tx, me).await?;
    let mut games = Vec::new();
    let seated = Asked {
        among: Among::Theirs,
        ..Asked::default()
    };
    let tenant = &state.tenant.id;
    for row in listings::next(&mut tx, tenant, me, &seated, None, 5 * MOST_GAMES).await? {
        games.extend(looking.shown(&mut tx, row).await?);
    }
    Ok(Json(games))
}

/// `POST /api/listings/{listing}/seat`: takes a free seat, or waits for one if there's none. If whoever runs the game decides, it
/// asks for one.
async fn take(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
    Json(given): Json<TakingSeat>,
) -> Result<(StatusCode, Json<Taken>), No> {
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    let found = shown(&state, &mut tx, me, id).await?;
    let found = found.filter(|(_, _, made_by)| *made_by != me);
    let (view, place, made_by) = found.ok_or(No(SpaceRefused::NotFound))?;
    let open = |seat| matches!(seat, SeatState::Missed | SeatState::Invited);
    if view.seat.is_some_and(|seat| !open(seat)) {
        return Err(No(SpaceRefused::HasSeat));
    }
    let policy = state.rules.read_in(place).await?;
    let called = check_name(&state, &mut tx, &policy, view.audience, me, &given.called).await?;
    // Someone from outside isn't to pass for one of its members, or for whoever runs the game.
    if members::is_anothers_name(&mut tx, tenant, place, &called, me).await? {
        return Err(No(SpaceRefused::NameTaken));
    }
    let note = tidy(&given.note);
    let answers = answers(&view.says.questions, &given.answers);
    let written = answers.iter().map(|said| (&said.answer, MAX_ANSWER));
    for (words, most) in written.chain([(&note, MAX_NOTE)]) {
        if words.chars().count() > most || !(words.is_empty() || showable(words)) {
            return Err(No(SpaceRefused::BadNote));
        }
        if state.names.text(words, policy.name_rules(view.audience)) != Verdict::Allow {
            return Err(No(SpaceRefused::NoteBlocked));
        }
    }
    let games = store::games_of(&mut tx, tenant, me).await?;
    if games >= MOST_GAMES {
        return Err(No(SpaceRefused::TooManySeats));
    }
    if games >= MOST_GAMES_NEW && records::is_new(&mut tx, tenant, me).await? {
        return Err(No(SpaceRefused::NewToSeats));
    }
    let seat = match view.way {
        Taking::Request | Taking::Members | Taking::Invited => SeatState::Asked,
        Taking::Instant if has_room(&state, &mut tx, id).await? => SeatState::Playing,
        Taking::Instant => SeatState::Waiting,
    };
    // Counted last, so a name that has to be changed costs nothing.
    let key = tenant.key(&format!("seats:{me}"));
    let done = state.valkey.count(&key, Duration::from_hours(24)).await;
    if done.map_err(unavailable)? > MOST_A_DAY {
        return Err(No(SpaceRefused::TooMany));
    }
    if !store::take(
        &mut tx,
        tenant,
        (id, me),
        (seat, &called),
        (&note, &answers),
    )
    .await?
    {
        return Err(No(SpaceRefused::HasSeat));
    }
    if seat == SeatState::Asked {
        news::tell(&mut tx, tenant, &[made_by], (id, NewsKind::Asked)).await?;
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(Taken { seat })))
}

/// What someone said to each question a game asks now, tidied. A question that's changed since they saw it isn't one any
/// more, and nor is one they left.
fn answers(questions: &[String], given: &[Answered]) -> Vec<Answered> {
    let said = |question: &String| {
        let said = given.iter().find(|said| said.question == *question)?;
        let answer = tidy(&said.answer);
        let question = question.clone();
        (!answer.is_empty()).then_some(Answered { question, answer })
    };
    questions.iter().filter_map(said).collect()
}

/// `POST /api/listings/{listing}/leave`: gives up someone's own seat or one they're offered, stops waiting for one, or
/// takes back that they asked. It works even if they couldn't be shown the listing any more.
async fn leave(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, No> {
    let mut tx = begin(&state).await?;
    store::free(&mut tx, &state.tenant.id, id).await?;
    if !store::leave(&mut tx, &state.tenant.id, (id, me)).await? {
        return Err(No(SpaceRefused::NotFound));
    }
    line::move_up(&state, &mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Whether a game has a free seat that nobody's in line for, once those of anyone who couldn't have one now are let go. The listing is locked
/// until the transaction ends.
async fn has_room(state: &AppState, tx: &mut TenantTx, id: Uuid) -> Result<bool, No> {
    if line::move_up(state, tx, id).await? {
        return Ok(true);
    }
    settle(state, tx, id).await?;
    line::move_up(state, tx, id).await
}

/// Lets go the seats of people who'd no longer be shown the listing, such as someone banned from its space since, and
/// returns the rest. The listing is locked until the transaction ends.
async fn settle(state: &AppState, tx: &mut TenantTx, id: Uuid) -> Result<Vec<store::Row>, No> {
    let (mut keeps, mut goes) = (Vec::new(), Vec::new());
    // Always before its seats, so two of these can't each wait for the other.
    store::free(tx, &state.tenant.id, id).await?;
    for row in store::of_listing(tx, &state.tenant.id, id).await? {
        // An invitation stays, or that it had gone would say why.
        if row.state == SeatState::Invited || shown(state, tx, row.account, id).await?.is_some() {
            keeps.push(row);
        } else {
            goes.push(row.id);
        }
    }
    if !goes.is_empty() {
        store::let_go(tx, &state.tenant.id, &goes).await?;
    }
    Ok(keeps)
}

/// A listing that someone runs, or nothing if they don't.
async fn run_by(state: &AppState, tx: &mut TenantTx, me: Uuid, id: Uuid) -> Result<(), No> {
    let found = shown(state, tx, me, id).await?;
    let runs = found.is_some_and(|(_, _, made_by)| made_by == me);
    runs.then_some(()).ok_or(No(SpaceRefused::NotFound))
}

/// `GET /api/listings/{listing}/seats`: who has a seat, who waits for one and who asked, for whoever runs the game.
async fn seats(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<SeatView>>, No> {
    let mut tx = begin(&state).await?;
    run_by(&state, &mut tx, me, id).await?;
    settle(&state, &mut tx, id).await?;
    line::move_up(&state, &mut tx, id).await?;
    let rows = store::of_listing(&mut tx, &state.tenant.id, id).await?;
    let people: Vec<Uuid> = rows.iter().map(|row| row.account).collect();
    let records = records::of(&mut tx, &state.tenant.id, &people).await?;
    tx.commit().await?;
    let view = |row: store::Row| SeatView {
        id: row.id,
        turnout: row.turnout(),
        // Someone invited hasn't asked for anything, so nothing's said about them.
        record: (row.state != SeatState::Invited)
            .then(|| records.get(&row.account).copied().unwrap_or_default()),
        called: row.called,
        note: row.note,
        answers: row.answers.0,
        until: row.until.filter(|_| row.state == SeatState::Offered),
        state: row.state,
        standby: row.standby,
        regular: row.regular,
        still_coming: row.still_coming,
    };
    Ok(Json(rows.into_iter().map(view).collect()))
}

/// Someone's seat in a listing `me` runs, if they could still have it.
async fn seat_in(
    state: &AppState,
    tx: &mut TenantTx,
    me: Uuid,
    (id, seat): (Uuid, Uuid),
) -> Result<store::Row, No> {
    run_by(state, tx, me, id).await?;
    let rows = settle(state, tx, id).await?;
    let found = rows.into_iter().find(|row| row.id == seat);
    found.ok_or(No(SpaceRefused::NotFound))
}

/// `POST /api/listings/{listing}/seats/{seat}/accept`: gives a seat to someone who asked, or puts them on the
/// waitlist if there's none.
async fn accept(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(at): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    let row = seat_in(&state, &mut tx, me, at).await?;
    if row.state == SeatState::Asked {
        let seat = if has_room(&state, &mut tx, at.0).await? {
            SeatState::Playing
        } else if store::has_started(&mut tx, tenant, at.0).await? {
            // Nobody's offered a seat any more, so there's nothing to wait for.
            return Err(No(SpaceRefused::NoFreeSeat));
        } else {
            SeatState::Waiting
        };
        store::answer(&mut tx, tenant, row.id, seat).await?;
        let kind = if seat == SeatState::Playing {
            NewsKind::Accepted
        } else {
            NewsKind::Waitlisted
        };
        news::tell(&mut tx, tenant, &[row.account], (at.0, kind)).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/listings/{listing}/seats/{seat}/refuse`: says no to someone who asked or waits, or takes back a seat they
/// had or an invitation.
/// Someone it says no to can't ask for this game again.
async fn refuse(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(at): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, No> {
    let mut tx = begin(&state).await?;
    let row = seat_in(&state, &mut tx, me, at).await?;
    if row.state == SeatState::Invited {
        // They never asked, so taking it back leaves them as they were.
        store::let_go(&mut tx, &state.tenant.id, &[row.id]).await?;
    } else {
        store::answer(&mut tx, &state.tenant.id, row.id, SeatState::Refused).await?;
        let told = (at.0, NewsKind::Refused);
        news::tell(&mut tx, &state.tenant.id, &[row.account], told).await?;
    }
    line::move_up(&state, &mut tx, at.0).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/listings/{listing}/seats/{seat}/turnout`: says whether it counts that someone didn't come. Online, whoever
/// runs the game can excuse them. In person, it's theirs to say that they didn't.
async fn turnout(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(at): Path<(Uuid, Uuid)>,
    Json(TurnoutCounts { counts }): Json<TurnoutCounts>,
) -> Result<StatusCode, No> {
    let mut tx = begin(&state).await?;
    let row = seat_in(&state, &mut tx, me, at).await?;
    if !records::say(&mut tx, &state.tenant.id, row.id, counts).await? {
        return Err(No(SpaceRefused::NotFound));
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
