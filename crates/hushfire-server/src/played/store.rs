//! Games that are over, in the database.

use std::collections::BTreeMap;

use hushfire_board::board::Board;
use hushfire_board::{EndedAs, TeamId};
use hushfire_engine::id::{Name, SeatId};
use serde::Serialize;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::notes;
use super::protocol::YourEnd;
use crate::kept::plays;
use crate::listings;
use crate::room::store::StoreError;
use crate::safety::Audience;
use crate::tenant::TenantId;

type Tx<'a> = Transaction<'a, Postgres>;

/// A game that's over, and who was in it.
#[derive(Debug)]
pub(crate) struct Ended<'a> {
    /// The room, and which of its games this is.
    pub(crate) at: (&'a str, i32),
    /// The game.
    pub(crate) board: &'a Board,
    /// The sides that won.
    pub(crate) sides: Vec<TeamId>,
    /// What each player ended as, with the account of whoever held the seat, if it has one.
    pub(crate) seats: BTreeMap<SeatId, (Option<Uuid>, EndedAs)>,
    /// Whether everyone here was told that the space's members can see how it went.
    pub(crate) for_members: bool,
    /// Whether they were told it can be shared with anyone.
    pub(crate) for_anyone: bool,
    /// Whether it had a Narrator.
    pub(crate) narrated: bool,
    /// The accounts of its Narrators.
    pub(crate) ran: Vec<Uuid>,
}

/// Keeps a game, if anyone in it keeps theirs.
///
/// # Errors
///
/// Returns an error if the database fails, or the game can't be written.
pub(crate) async fn keep(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    ended: &Ended<'_>,
    minors_days: u16,
) -> Result<(), StoreError> {
    let Ended { board, seats, .. } = ended;
    let all = seats.values().filter_map(|(account, _)| *account);
    let all: Vec<Uuid> = all.chain(ended.ran.iter().copied()).collect();
    // Locked, so that someone who's just turned it off isn't put back.
    let keep: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM accounts WHERE tenant = $1 AND id = ANY($2) AND keeps_games ORDER BY id FOR SHARE",
    )
    .bind(tenant.as_str())
    .bind(&all)
    .fetch_all(&mut **tx)
    .await?;
    if keep.is_empty() {
        return Ok(());
    }
    let modifiers: Vec<&str> = board.modifiers().iter().map(Name::as_str).collect();
    let sides: Vec<&str> = ended.sides.iter().map(|side| side.0.as_str()).collect();
    let nobody = sides.is_empty() && !seats.values().any(|(_, ended)| ended.won);
    let (room, number) = ended.at;
    let past: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO past_games (tenant, room, number, game, pack, modifiers, setup, players, narrated, sides,
                                 drawn, started_at, ended_at, scope, for_members, listing, for_anyone)
         SELECT $1, $2, $3, $4, $5, $6,
                (SELECT p.played FROM published_setups AS p WHERE p.tenant = $1 AND p.played = $7 AND p.hidden_by IS NULL),
                $8, $9, $10, $11, g.started_at, greatest(now(), g.started_at), r.scope, $12, r.listing, $13
         FROM room_games AS g JOIN rooms AS r ON r.tenant = $1 AND r.id = $2
         WHERE g.tenant = $1 AND g.room = $2 AND g.game = $3
         ON CONFLICT (tenant, room, number) DO NOTHING RETURNING id",
    )
    .bind(tenant.as_str())
    .bind(room)
    .bind(number)
    .bind(board.game())
    .bind(board.fetched_by())
    .bind(&modifiers)
    .bind(plays::key(board.game(), board.modifiers(), board.changes()))
    .bind(i16::try_from(seats.len()).unwrap_or(i16::MAX))
    .bind(ended.narrated)
    .bind(&sides)
    .bind(nobody)
    .bind(ended.for_members)
    .bind(ended.for_anyone)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(past) = past else {
        return Ok(());
    };
    keep_log(tx, tenant, past, (board, minors_days)).await?;
    for (seat, (account, ended)) in seats {
        let account = account.filter(|account| keep.contains(account));
        sqlx::query(
            "INSERT INTO past_seats (tenant, past, account, ran, role, side, won, seat)
             VALUES ($1, $2, $3, false, $4, $5, $6, $7)",
        )
        .bind(tenant.as_str())
        .bind(past)
        .bind(account)
        .bind(ended.role.as_ref().map(Name::as_str))
        .bind(ended.side.as_ref().map(|side| side.0.as_str()))
        .bind(ended.won)
        .bind(i16::try_from(seat.0).unwrap_or(i16::MAX))
        .execute(&mut **tx)
        .await?;
    }
    sqlx::query(
        "INSERT INTO past_seats (tenant, past, account, ran, won)
         SELECT $1, $2, id, true, false FROM accounts WHERE tenant = $1 AND id = ANY($3) AND id = ANY($4)
         ON CONFLICT DO NOTHING",
    )
    .bind(tenant.as_str())
    .bind(past)
    .bind(&ended.ran)
    .bind(&keep)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Keeps what's needed to look back on a game, unless its space has that off. Where anyone under 18 could be in it, it goes
/// after `minors_days`, and the summary stays.
async fn keep_log(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    past: Uuid,
    (board, minors_days): (&Board, u16),
) -> Result<(), StoreError> {
    let log = board.without_words().map_err(StoreError::from)?;
    sqlx::query(
        "INSERT INTO past_logs (tenant, past, log, until)
         SELECT $1, g.id, $3, CASE WHEN r.audience <> $4 THEN now() + make_interval(days => $5) END
         FROM past_games AS g JOIN rooms AS r ON r.tenant = $1 AND r.id = g.room
         LEFT JOIN scopes AS s ON s.tenant = $1 AND s.id = g.scope
         LEFT JOIN scopes AS p ON p.tenant = $1 AND p.id = coalesce(s.parent, s.id)
         WHERE g.tenant = $1 AND g.id = $2 AND p.recaps IS DISTINCT FROM 'nobody'",
    )
    .bind(tenant.as_str())
    .bind(past)
    .bind(log)
    .bind(Audience::AdultsOnly.as_str())
    .bind(i32::from(minors_days))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Forgets a game, when its Narrator goes back to before its end.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn forget(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    (room, number): (&str, i32),
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM past_games WHERE tenant = $1 AND room = $2 AND number = $3")
        .bind(tenant.as_str())
        .bind(room)
        .bind(number)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Forgets the games nobody keeps any more.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn sweep(tx: &mut Tx<'_>, tenant: &TenantId) -> Result<(), sqlx::Error> {
    // A Narrator's line says nothing without them.
    sqlx::query("DELETE FROM past_seats WHERE tenant = $1 AND ran AND account IS NULL")
        .bind(tenant.as_str())
        .execute(&mut **tx)
        .await?;
    sqlx::query(
        "DELETE FROM past_games AS g WHERE g.tenant = $1 AND NOT EXISTS (
             SELECT 1 FROM past_seats AS s WHERE s.tenant = $1 AND s.past = g.id AND s.account IS NOT NULL)",
    )
    .bind(tenant.as_str())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// A game someone was in.
#[derive(Debug, sqlx::FromRow)]
pub(super) struct Row {
    pub(super) id: Uuid,
    pub(super) past: Uuid,
    pub(super) game: String,
    pub(super) pack: Option<String>,
    pub(super) modifiers: Vec<String>,
    pub(super) setup: Option<String>,
    pub(super) players: i16,
    pub(super) narrated: bool,
    pub(super) started_at: i64,
    pub(super) minutes: i32,
    pub(super) sides: Vec<String>,
    pub(super) drawn: bool,
    pub(super) ran: bool,
    /// Itself, if it can be looked back on.
    pub(super) recap: Option<Uuid>,
    #[sqlx(flatten)]
    pub(super) ended: YourEnd,
}

/// The latest games someone was in.
pub(super) async fn played(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    most: i64,
) -> Result<Vec<Row>, sqlx::Error> {
    sqlx::query_as(
        "SELECT s.id, s.past, g.game, g.pack, g.modifiers, p.name AS setup, g.players, g.narrated,
                extract(epoch FROM g.started_at)::bigint AS started_at,
                (extract(epoch FROM g.ended_at - g.started_at) / 60)::integer AS minutes,
                g.sides, g.drawn, s.ran, s.role, s.side, s.won,
                (SELECT l.past FROM past_logs AS l WHERE l.tenant = $1 AND l.past = g.id AND (l.until IS NULL OR l.until > now())) AS recap
         FROM past_seats AS s
         JOIN past_games AS g ON g.tenant = $1 AND g.id = s.past
         LEFT JOIN published_setups AS p ON p.tenant = $1 AND p.played = g.setup AND p.hidden_by IS NULL
         WHERE s.tenant = $1 AND s.account = $2 ORDER BY g.started_at DESC, s.id LIMIT $3",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(most)
    .fetch_all(&mut **tx)
    .await
}

/// Who else was in these games and keeps theirs.
pub(super) async fn others(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    me: Uuid,
    past: &[Uuid],
) -> Result<Vec<(Uuid, Uuid)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT past, account FROM past_seats
         WHERE tenant = $1 AND past = ANY($3) AND account IS NOT NULL AND account <> $2",
    )
    .bind(tenant.as_str())
    .bind(me)
    .bind(past)
    .fetch_all(&mut **tx)
    .await
}

/// The spaces an account is in, besides its own.
pub(super) async fn spaces_of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT s.id FROM scope_members AS m JOIN scopes AS s ON s.tenant = $1 AND s.id = m.scope
         WHERE m.tenant = $1 AND m.account = $2 AND s.kind = 'space' ORDER BY s.id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

/// Which of these accounts are in a space, each with the id it has there.
pub(super) async fn members_among(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: Uuid,
    whom: &[Uuid],
) -> Result<Vec<(Uuid, Uuid)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT account, id FROM scope_members WHERE tenant = $1 AND scope = $2 AND account = ANY($3)",
    )
    .bind(tenant.as_str())
    .bind(space)
    .bind(whom)
    .fetch_all(&mut **tx)
    .await
}

/// Which of these accounts are friends, each with what they're called.
pub(super) async fn friends_among(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    whom: &[Uuid],
) -> Result<Vec<(Uuid, String)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT friend, known_as FROM friends
         WHERE tenant = $1 AND account = $2 AND friend = ANY($3) AND state = 'friends'",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(whom)
    .fetch_all(&mut **tx)
    .await
}

/// Whether an account keeps its games.
pub(super) async fn keeps(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT keeps_games FROM accounts WHERE tenant = $1 AND id = $2")
        .bind(tenant.as_str())
        .bind(account)
        .fetch_one(&mut **tx)
        .await
}

/// Changes that. Turning it off takes the account out of every game it was in.
pub(super) async fn choose(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    keeps: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE accounts SET keeps_games = $3 WHERE tenant = $1 AND id = $2")
        .bind(tenant.as_str())
        .bind(account)
        .bind(keeps)
        .execute(&mut **tx)
        .await?;
    if !keeps {
        sqlx::query("UPDATE past_seats SET account = NULL WHERE tenant = $1 AND account = $2")
            .bind(tenant.as_str())
            .bind(account)
            .execute(&mut **tx)
            .await?;
        listings::template_games::forget(tx, tenant, account).await?;
        notes::forget(tx, tenant, account, None).await?;
        sweep(tx, tenant).await?;
    }
    Ok(())
}

/// Takes an account out of one game, by the id of its line in it. Returns whether it was in it.
pub(super) async fn leave(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    line: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query(
        "DELETE FROM past_notes AS n USING past_seats AS s
         WHERE n.tenant = $1 AND n.account = $2 AND s.tenant = $1 AND s.account = $2 AND s.id = $3 AND n.past = s.past",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(line)
    .execute(&mut **tx)
    .await?;
    let left = sqlx::query(
        "UPDATE past_seats SET account = NULL WHERE tenant = $1 AND account = $2 AND id = $3",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(line)
    .execute(&mut **tx)
    .await?;
    sweep(tx, tenant).await?;
    Ok(left.rows_affected() > 0)
}

/// One of an account's games, for its download.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct PastGameData {
    /// The game, by its id.
    pub game: String,
    /// The rule changes it was played with.
    pub modifiers: Vec<String>,
    /// How many played.
    pub players: i16,
    /// When it started, in seconds since 1970.
    pub started_at: i64,
    /// How long it lasted, in minutes.
    pub minutes: i32,
    /// The sides that won, by id.
    pub sides: Vec<String>,
    /// Whether they ran it.
    pub ran: bool,
    /// The role they ended with.
    pub role: Option<String>,
    /// The side they ended on.
    pub side: Option<String>,
    /// Whether they won.
    pub won: bool,
}

/// Every game an account was in, the latest first.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn of_account(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<PastGameData>, sqlx::Error> {
    let games = played(tx, tenant, account, i64::MAX).await?;
    let data = |row: Row| PastGameData {
        game: row.game,
        modifiers: row.modifiers,
        players: row.players,
        started_at: row.started_at,
        minutes: row.minutes,
        sides: row.sides,
        ran: row.ran,
        role: row.ended.role,
        side: row.ended.side,
        won: row.ended.won,
    };
    Ok(games.into_iter().map(data).collect())
}
