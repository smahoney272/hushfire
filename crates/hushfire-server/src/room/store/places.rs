//! Rooms in a space or a group.

use uuid::Uuid;

use crate::db::TenantTx;
use crate::spaces::Place;
use crate::tenant::TenantId;

/// A room in a place, for someone who may take part there.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Found {
    /// Its id, which is all its link has.
    pub id: String,
    /// The game it plays, by its id in the games' catalog.
    pub plays: String,
    /// What its Narrator is called in it.
    pub narrator: String,
    /// How many players are in it.
    pub players: i64,
    /// Whether a game is being played.
    pub playing: bool,
    /// Whether they're in it already.
    pub here: bool,
}

/// The rooms in a place, the first opened first. Locked ones, and those of listed games, are only for the people in
/// them. Someone a moderator took out isn't in it.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn rooms_in(
    tx: &mut TenantTx,
    tenant: &TenantId,
    place: Place,
    account: Uuid,
) -> Result<Vec<Found>, sqlx::Error> {
    sqlx::query_as(
        "WITH people AS (
             SELECT p.room, p.name, p.narrator, p.co_narrator, p.account FROM room_people AS p
             JOIN rooms AS r ON r.tenant = $1 AND r.id = p.room AND r.scope = $2
             WHERE p.tenant = $1 AND NOT EXISTS (
                 SELECT 1 FROM moderation_actions AS a
                 WHERE a.tenant = $1 AND a.kind = 'remove-from-game' AND a.scope = p.room
                   AND (a.subject = p.account OR a.subject_person = p.person)
                   AND a.lifted_at IS NULL)
         ), found AS (
             SELECT r.id, r.plays, n.name AS narrator, r.game IS NOT NULL AS playing,
                 r.locked, r.listing, r.created_at,
                 (SELECT count(*) FROM people WHERE room = r.id
                    AND NOT (people.narrator OR people.co_narrator)) AS players,
                 EXISTS (SELECT 1 FROM people WHERE room = r.id AND account = $3) AS here
             FROM rooms AS r JOIN people AS n ON n.room = r.id AND n.narrator
             WHERE r.tenant = $1 AND r.scope = $2
         )
         SELECT id, plays, narrator, players, playing, here FROM found
         WHERE (locked IS NULL AND listing IS NULL) OR here ORDER BY created_at, id",
    )
    .bind(tenant.as_str())
    .bind(place.id())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

/// Deletes the rooms in a place and in any groups below it, before the place itself goes, and returns
/// their ids. Nobody can open another there meanwhile.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn delete_in(
    tx: &mut TenantTx,
    tenant: &TenantId,
    place: Place,
) -> Result<Vec<String>, sqlx::Error> {
    // A room being opened holds a lock on its place that this waits for.
    sqlx::query("SELECT 1 FROM scopes WHERE tenant = $1 AND (id = $2 OR parent = $2) FOR UPDATE")
        .bind(tenant.as_str())
        .bind(place.id())
        .execute(&mut **tx)
        .await?;
    sqlx::query_scalar(
        "DELETE FROM rooms WHERE tenant = $1 AND scope IN (
             SELECT id FROM scopes WHERE tenant = $1 AND (id = $2 OR parent = $2))
         RETURNING id",
    )
    .bind(tenant.as_str())
    .bind(place.id())
    .fetch_all(&mut **tx)
    .await
}

/// The rooms in teens-only spaces and their groups, or those of them that `who` has a place in.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn for_teens_only(
    tx: &mut TenantTx,
    tenant: &TenantId,
    who: Option<Uuid>,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT r.id FROM rooms AS r
         JOIN scopes AS s ON s.tenant = $1 AND s.id = r.scope AND s.teens_only
         WHERE r.tenant = $1 AND ($2::uuid IS NULL OR EXISTS (
             SELECT 1 FROM room_people AS p
             WHERE p.tenant = $1 AND p.room = r.id AND p.account = $2))",
    )
    .bind(tenant.as_str())
    .bind(who)
    .fetch_all(&mut **tx)
    .await
}
