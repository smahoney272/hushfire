//! The team each player was last on, in rooms that spread teams around
//! ([ADR 0084](../../../../../docs/adr/0084-spreading-teams-around.md)).

use std::collections::BTreeMap;

use hushfire_board::TeamId;
use hushfire_engine::id::Name;

use super::{Store, StoreError};
use crate::db::TenantTx;
use crate::room::protocol::PersonId;

impl Store {
    /// The team everyone here was last on: here, or as the same account in another room of the same
    /// space or group.
    ///
    /// # Errors
    ///
    /// Returns an error if the database fails.
    pub async fn last_teams(&self) -> Result<BTreeMap<PersonId, TeamId>, StoreError> {
        let mut tx = self.begin().await?;
        let rows: Vec<(i32, String)> = sqlx::query_as(
            "SELECT DISTINCT ON (here.person) here.person, was.last_team
             FROM room_people AS here
             JOIN rooms AS r ON r.tenant = $1 AND r.id = here.room
             JOIN room_people AS was ON was.tenant = $1 AND was.last_team IS NOT NULL
                 AND ((was.room = here.room AND was.person = here.person)
                      OR (was.account = here.account AND EXISTS (
                          SELECT 1 FROM rooms AS o
                          WHERE o.tenant = $1 AND o.id = was.room AND o.scope = r.scope
                      )))
             WHERE here.tenant = $1 AND here.room = $2
             ORDER BY here.person, was.last_team_at DESC",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        let mut teams = BTreeMap::new();
        for (person, team) in rows {
            // Only teams a pack had were kept, so each reads.
            if let Ok(team) = Name::new(team) {
                teams.insert(PersonId(u16::try_from(person)?), TeamId(team));
            }
        }
        Ok(teams)
    }
}

/// Keeps the team each of these people has just been on.
pub(super) async fn keep(
    tx: &mut TenantTx,
    store: &Store,
    teams: &BTreeMap<PersonId, TeamId>,
) -> Result<(), StoreError> {
    let (people, teams): (Vec<i32>, Vec<&str>) = teams
        .iter()
        .map(|(person, team)| (i32::from(person.0), team.as_str()))
        .unzip();
    sqlx::query(
        "UPDATE room_people AS p SET last_team = was.team, last_team_at = now()
         FROM unnest($3::integer[], $4::text[]) AS was (person, team)
         WHERE p.tenant = $1 AND p.room = $2 AND p.person = was.person",
    )
    .bind(store.tenant.as_str())
    .bind(store.room.as_str())
    .bind(people)
    .bind(teams)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
