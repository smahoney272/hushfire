//! Seats in the database.

use sqlx::types::Json;
use uuid::Uuid;

use crate::db::TenantTx;
use crate::listings::protocol::{Answered, Invitee, SeatState, Turnout};
use crate::listings::records;
use crate::moderation::store::Tx;
use crate::tenant::TenantId;

/// Someone's seat, or that they asked for one.
#[derive(Debug, sqlx::FromRow)]
#[expect(clippy::struct_excessive_bools, reason = "each is a column of its own")]
pub(super) struct Row {
    pub(super) id: Uuid,
    pub(super) account: Uuid,
    pub(super) state: SeatState,
    /// Whether they stand by.
    pub(super) standby: bool,
    /// Whether they're a regular.
    pub(super) regular: bool,
    /// Whether they've said they're still coming, if they have a seat and are being asked.
    pub(super) still_coming: Option<bool>,
    /// Whether they have a seat and the game has started.
    started: bool,
    /// Whether they came, as far as anyone can tell.
    came: bool,
    absence: Option<String>,
    pub(super) called: String,
    pub(super) note: String,
    pub(super) answers: Json<Vec<Answered>>,
    /// How long the seat they're offered is kept for them, in seconds since 1970.
    pub(super) until: Option<i64>,
}

impl Row {
    pub(super) fn turnout(&self) -> Option<Turnout> {
        Turnout::of(self.started, self.came, self.absence.as_deref())
    }
}

/// How many people have a seat in a listing or are offered one. It's locked until the transaction ends, so its last seat can't be taken
/// twice.
pub(crate) async fn taken(
    tx: &mut TenantTx,
    tenant: &TenantId,
    listing: Uuid,
) -> Result<i64, sqlx::Error> {
    sqlx::query("SELECT 1 FROM listings WHERE tenant = $1 AND id = $2 FOR UPDATE")
        .bind(tenant.as_str())
        .bind(listing)
        .execute(&mut **tx)
        .await?;
    sqlx::query_scalar(
        "SELECT count(*) FROM listing_seats
         WHERE tenant = $1 AND listing = $2 AND state IN ('playing', 'offered')",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .fetch_one(&mut **tx)
    .await
}

/// Locks a listing the same way, and returns how many of its seats are free.
pub(super) async fn free(
    tx: &mut TenantTx,
    tenant: &TenantId,
    listing: Uuid,
) -> Result<i64, sqlx::Error> {
    let taken = taken(tx, tenant, listing).await?;
    let seats: Option<i32> = sqlx::query_scalar(
        "SELECT (says->>'seats')::int FROM listings WHERE tenant = $1 AND id = $2",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(i64::from(seats.unwrap_or(0)) - taken)
}

/// Everyone who has a seat, is offered one, waits for one, asked for one or was invited by name, in that order, and
/// then as they asked. Those
/// who wait are in the order they'll be offered one.
pub(super) async fn of_listing(
    tx: &mut TenantTx,
    tenant: &TenantId,
    listing: Uuid,
) -> Result<Vec<Row>, sqlx::Error> {
    sqlx::query_as(
        "SELECT t.id, t.account, t.state, t.standby, t.called, t.note, t.answers,
                EXISTS (SELECT 1 FROM regulars AS r
                        WHERE r.tenant = $1 AND r.series = l.series AND r.account = t.account) AS regular,
                extract(epoch FROM t.offered_until)::bigint AS until,
                CASE WHEN t.state = 'playing' AND l.starts_at BETWEEN now() AND now() + interval '1 day'
                     THEN coalesce(t.coming_at >= l.starts_at - interval '1 day', false) END AS still_coming,
                t.state = 'playing' AND l.starts_at <= now() AS started,
                t.came_at IS NOT NULL OR l.says->>'area' IS NOT NULL AS came, t.absence
         FROM listing_seats AS t JOIN listings AS l ON l.tenant = $1 AND l.id = t.listing
         WHERE t.tenant = $1 AND t.listing = $2 AND t.state NOT IN ('refused', 'missed', 'declined')
           -- Someone who only followed the link hasn't said what to call them.
           AND (t.state <> 'invited' OR t.called <> '')
         ORDER BY array_position(ARRAY['playing', 'offered', 'waiting', 'asked', 'invited'], t.state),
                  CASE WHEN t.state = 'waiting' THEN t.waits_from ELSE t.asked_at END, t.id",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .fetch_all(&mut **tx)
    .await
}

/// How many games that haven't started someone has a seat in, waits for one or asked for one.
pub(super) async fn games_of(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
) -> Result<i64, sqlx::Error> {
    // Two at once would each miss the other. The account's row is locked, so they take turns.
    sqlx::query("SELECT 1 FROM accounts WHERE tenant = $1 AND id = $2 FOR UPDATE")
        .bind(tenant.as_str())
        .bind(account)
        .execute(&mut **tx)
        .await?;
    sqlx::query_scalar(
        "SELECT count(*) FROM listing_seats AS t JOIN listings AS l ON l.tenant = $1 AND l.id = t.listing
         WHERE t.tenant = $1 AND t.account = $2 AND t.state IN ('playing', 'offered', 'waiting', 'asked')
           AND l.starts_at > now()",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_one(&mut **tx)
    .await
}

/// Gives someone a seat, or notes that they asked for one or wait for one. Returns whether it did: not if they'd done so
/// already. An offer they missed or an invitation doesn't count.
pub(super) async fn take(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (listing, account): (Uuid, Uuid),
    (state, called): (SeatState, &str),
    (note, answers): (&str, &[Answered]),
) -> Result<bool, sqlx::Error> {
    sqlx::query(
        "DELETE FROM listing_seats
         WHERE tenant = $1 AND listing = $2 AND account = $3
           AND state IN ('missed', 'invited', 'declined')",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .bind(account)
    .execute(&mut **tx)
    .await?;
    records::comes_back(tx, tenant, (listing, account)).await?;
    let taken = sqlx::query(
        "INSERT INTO listing_seats (tenant, listing, account, state, called, note, answers, waits_from, coming_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, CASE WHEN $4 = 'waiting' THEN clock_timestamp() END,
                 CASE WHEN $4 = 'playing' THEN now() END) ON CONFLICT (tenant, listing, account) DO NOTHING",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .bind(account)
    .bind(state)
    .bind(called)
    .bind(note)
    .bind(Json(answers))
    .execute(&mut **tx)
    .await?;
    Ok(taken.rows_affected() == 1)
}

/// Gives up someone's own seat, or takes back that they asked. One that was refused stays refused, and an invitation is
/// turned down, so they can't be asked again.
pub(super) async fn leave(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (listing, account): (Uuid, Uuid),
) -> Result<bool, sqlx::Error> {
    let declined = sqlx::query(
        "UPDATE listing_seats SET state = 'declined'
         WHERE tenant = $1 AND listing = $2 AND account = $3 AND state = 'invited'",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .bind(account)
    .execute(&mut **tx)
    .await?;
    if declined.rows_affected() == 1 {
        return Ok(true);
    }
    records::gives_up(tx, tenant, (listing, account)).await?;
    let left = sqlx::query(
        "DELETE FROM listing_seats
         WHERE tenant = $1 AND listing = $2 AND account = $3 AND state NOT IN ('refused', 'declined')",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .bind(account)
    .execute(&mut **tx)
    .await?;
    Ok(left.rows_affected() == 1)
}

/// Answers someone who asked, or takes back a seat they had. What they wrote goes with a refusal. Someone who's to wait goes last.
pub(super) async fn answer(
    tx: &mut TenantTx,
    tenant: &TenantId,
    id: Uuid,
    state: SeatState,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE listing_seats
         SET state = $3, note = CASE WHEN $3 = 'refused' THEN '' ELSE note END,
             answers = CASE WHEN $3 = 'refused' THEN '[]' ELSE answers END,
             waits_from = CASE WHEN $3 = 'waiting' THEN clock_timestamp() END, standby = false,
             coming_at = CASE WHEN $3 = 'playing' THEN now() END,
             given_at = CASE WHEN $3 = 'playing' THEN now() END
         WHERE tenant = $1 AND id = $2",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(state)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Lets go the seats of people who couldn't have one now.
pub(super) async fn let_go(
    tx: &mut TenantTx,
    tenant: &TenantId,
    ids: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM listing_seats WHERE tenant = $1 AND id = ANY($2)")
        .bind(tenant.as_str())
        .bind(ids)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// The members of a listing's space, and of its group if it's in one, who don't run it and haven't asked for a seat or been
/// asked, by name.
pub(super) async fn to_invite(
    tx: &mut TenantTx,
    tenant: &TenantId,
    listing: Uuid,
) -> Result<Vec<Invitee>, sqlx::Error> {
    sqlx::query_as(
        "SELECT m.id, m.name FROM listings AS l
         JOIN scopes AS p ON p.tenant = $1 AND p.id = l.scope
         JOIN scope_members AS m ON m.tenant = $1 AND m.scope = coalesce(p.parent, p.id)
         WHERE l.tenant = $1 AND l.id = $2 AND m.account <> l.made_by
           AND EXISTS (SELECT 1 FROM scope_members AS g
                       WHERE g.tenant = $1 AND g.scope = p.id AND g.account = m.account)
           AND NOT EXISTS (SELECT 1 FROM listing_seats AS t
                           WHERE t.tenant = $1 AND t.listing = l.id AND t.account = m.account)
         ORDER BY lower(m.name), m.id",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .fetch_all(&mut **tx)
    .await
}

/// How many people have been invited to a listed game by name, whatever they said.
pub(super) async fn invited(
    tx: &mut TenantTx,
    tenant: &TenantId,
    listing: Uuid,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM listing_seats
         WHERE tenant = $1 AND listing = $2 AND state IN ('invited', 'declined') AND called <> ''",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .fetch_one(&mut **tx)
    .await
}

/// Invites a member of a listing's space by what they're called there. Returns their account, or `None` if there's no such
/// member, or they've been asked or asked themself.
pub(super) async fn invite(
    tx: &mut TenantTx,
    tenant: &TenantId,
    listing: Uuid,
    member: Uuid,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO listing_seats (tenant, listing, account, state, called)
         SELECT $1, l.id, m.account, 'invited', m.name FROM listings AS l
         JOIN scopes AS p ON p.tenant = $1 AND p.id = l.scope
         JOIN scope_members AS m ON m.tenant = $1 AND m.scope = coalesce(p.parent, p.id)
         WHERE l.tenant = $1 AND l.id = $2 AND m.id = $3 AND m.account <> l.made_by
         ON CONFLICT (tenant, listing, account) DO NOTHING RETURNING account",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .bind(member)
    .fetch_optional(&mut **tx)
    .await
}

/// Invites whoever followed a listing's link, unless they've a seat, asked for one or were refused.
pub(super) async fn follow(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (listing, account): (Uuid, Uuid),
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO listing_seats AS t (tenant, listing, account, state, called)
         VALUES ($1, $2, $3, 'invited', '')
         ON CONFLICT (tenant, listing, account) DO UPDATE SET state = 'invited'
         WHERE t.tenant = $1 AND t.state IN ('missed', 'declined')",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .bind(account)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Whether a listed game has started.
pub(super) async fn has_started(
    tx: &mut TenantTx,
    tenant: &TenantId,
    listing: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT starts_at <= now() FROM listings WHERE tenant = $1 AND id = $2")
        .bind(tenant.as_str())
        .bind(listing)
        .fetch_one(&mut **tx)
        .await
}

/// Takes back the offers in a listing that have run out, and the seats of those who didn't say in time that they're still
/// coming, if it lets those go. Someone who stands by still does if it's the start that ended
/// theirs. Returns the accounts that had one and don't now.
pub(super) async fn miss(
    tx: &mut TenantTx,
    tenant: &TenantId,
    listing: Uuid,
) -> Result<Vec<Uuid>, sqlx::Error> {
    let offered: Vec<(Uuid, SeatState)> = sqlx::query_as(
        "UPDATE listing_seats AS t
         SET state = CASE WHEN over.stays THEN 'waiting' ELSE 'missed' END, standby = over.stays,
             note = CASE WHEN over.stays THEN t.note ELSE '' END,
             answers = CASE WHEN over.stays THEN t.answers ELSE '[]' END
         FROM (SELECT s.id, s.standby AND l.starts_at <= now() AS stays
               FROM listing_seats AS s JOIN listings AS l ON l.tenant = $1 AND l.id = s.listing
               WHERE s.tenant = $1 AND s.listing = $2 AND s.state = 'offered' AND s.offered_until <= now()) AS over
         WHERE t.tenant = $1 AND t.id = over.id RETURNING t.account, t.state",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .fetch_all(&mut **tx)
    .await?;
    let silent: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE listing_seats AS t SET state = 'missed', note = '', answers = '[]' FROM listings AS l
         WHERE t.tenant = $1 AND t.listing = $2 AND t.state = 'playing' AND l.tenant = $1 AND l.id = t.listing
           AND l.starts_at > now() AND l.answer_by <= now()
           AND coalesce(t.coming_at < l.starts_at - interval '1 day', true)
         RETURNING t.account",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .fetch_all(&mut **tx)
    .await?;
    let missed = offered
        .into_iter()
        .filter(|(_, state)| *state == SeatState::Missed);
    Ok(missed.map(|(account, _)| account).chain(silent).collect())
}

/// Notes that someone who has a seat is still coming.
pub(super) async fn still_coming(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (listing, account): (Uuid, Uuid),
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE listing_seats SET coming_at = now()
         WHERE tenant = $1 AND listing = $2 AND account = $3 AND state = 'playing'",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .bind(account)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// The seat and account of whoever has waited longest, unless the game has started.
pub(super) async fn next_in_line(
    tx: &mut TenantTx,
    tenant: &TenantId,
    listing: Uuid,
) -> Result<Option<(Uuid, Uuid)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT t.id, t.account FROM listing_seats AS t
         JOIN listings AS l ON l.tenant = $1 AND l.id = t.listing
         WHERE t.tenant = $1 AND t.listing = $2 AND t.state = 'waiting' AND l.starts_at > now()
         ORDER BY t.waits_from, t.id LIMIT 1",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .fetch_optional(&mut **tx)
    .await
}

/// Offers someone who's waiting a seat, for a quarter of the time until the game starts: at least 10 minutes, at most a
/// day, and never past the start.
pub(super) async fn offer(
    tx: &mut TenantTx,
    tenant: &TenantId,
    seat: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE listing_seats AS t
         SET state = 'offered',
             offered_until = least(l.starts_at, now() + least(interval '1 day',
                 greatest(interval '10 minutes', (l.starts_at - now()) / 4)))
         FROM listings AS l
         WHERE t.tenant = $1 AND t.id = $2 AND l.tenant = $1 AND l.id = t.listing",
    )
    .bind(tenant.as_str())
    .bind(seat)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Gives someone the seat they're offered. Returns whether they were.
pub(super) async fn take_offer(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (listing, account): (Uuid, Uuid),
) -> Result<bool, sqlx::Error> {
    let taken = sqlx::query(
        "UPDATE listing_seats SET state = 'playing', standby = false, coming_at = now()
         WHERE tenant = $1 AND listing = $2 AND account = $3 AND state = 'offered'",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .bind(account)
    .execute(&mut **tx)
    .await?;
    Ok(taken.rows_affected() == 1)
}

/// Has someone in line stand by, or not any more. Returns whether they're in line.
pub(super) async fn stand_by(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (listing, account): (Uuid, Uuid),
    on: bool,
) -> Result<bool, sqlx::Error> {
    let done = sqlx::query(
        "UPDATE listing_seats SET standby = $4
         WHERE tenant = $1 AND listing = $2 AND account = $3 AND state IN ('waiting', 'offered')",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .bind(account)
    .bind(on)
    .execute(&mut **tx)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// The listings where an offer has run out, a seat is to be let go, or someone's waiting for a game to come while a seat is free.
pub(super) async fn due(tx: &mut TenantTx, tenant: &TenantId) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT l.id FROM listings AS l JOIN listing_seats AS t ON t.tenant = $1 AND t.listing = l.id
         WHERE l.tenant = $1
         GROUP BY l.tenant, l.id
         HAVING bool_or(t.state = 'offered' AND t.offered_until <= now())
             OR (l.starts_at > now() AND l.answer_by <= now()
                 AND bool_or(t.state = 'playing' AND coalesce(t.coming_at < l.starts_at - interval '1 day', true)))
             OR (l.starts_at > now() AND bool_or(t.state = 'waiting')
                 AND count(*) FILTER (WHERE t.state IN ('playing', 'offered')) < (l.says->>'seats')::int)",
    )
    .bind(tenant.as_str())
    .fetch_all(&mut **tx)
    .await
}

/// Lets go any seat either of two people has in the other's games, now that one has blocked the other.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn part(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    (one, other): (Uuid, Uuid),
) -> Result<(), sqlx::Error> {
    super::regulars::part(tx, tenant, (one, other)).await?;
    sqlx::query(
        "DELETE FROM listing_seats AS t USING listings AS l
         WHERE t.tenant = $1 AND l.tenant = $1 AND l.id = t.listing
           AND ((t.account = $2 AND l.made_by = $3) OR (t.account = $3 AND l.made_by = $2))",
    )
    .bind(tenant.as_str())
    .bind(one)
    .bind(other)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// How someone comes to a listed game's room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Comes {
    /// They have a seat in the game.
    ToPlay,
    /// They stand by, in case someone else doesn't come.
    ToStandBy,
}

/// How someone comes to a listed game's room, if they have a seat in the game, stand by for it or are in the room already.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn comes_to(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (listing, room): (Uuid, &str),
    account: Uuid,
) -> Result<Option<Comes>, sqlx::Error> {
    // Nothing is found for someone who has no part in it.
    let stands_by: Option<bool> = sqlx::query_scalar(
        "SELECT bool_and(found.stands_by) FROM (
             SELECT standby AS stands_by FROM listing_seats
             WHERE tenant = $1 AND listing = $2 AND account = $4 AND (state = 'playing' OR standby)
             UNION ALL
             SELECT stands_by FROM room_people WHERE tenant = $1 AND room = $3 AND account = $4) AS found",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .bind(room)
    .bind(account)
    .fetch_one(&mut **tx)
    .await?;
    Ok(stands_by.map(|stands_by| {
        if stands_by {
            Comes::ToStandBy
        } else {
            Comes::ToPlay
        }
    }))
}
