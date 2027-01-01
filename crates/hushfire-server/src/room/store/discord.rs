//! Who in a room talks on Discord, in the database
//! ([ADR 0111](../../../../../docs/adr/0111-discord-voice-bot.md)).

use std::collections::BTreeMap;

use super::{Store, StoreError};
use crate::discord::Snowflake;
use crate::room::protocol::PersonId;

impl Store {
    /// Who someone in the room is on Discord, if their account signs in with it.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be read.
    pub async fn discord_of(&self, person: PersonId) -> Result<Option<Snowflake>, StoreError> {
        let mut tx = self.begin().await?;
        let id: Option<String> = sqlx::query_scalar(
            "SELECT m.subject FROM room_people AS p
             JOIN account_methods AS m ON m.tenant = $1 AND m.account = p.account AND m.kind = 'discord'
             WHERE p.tenant = $1 AND p.room = $2 AND p.person = $3
             ORDER BY m.added_at LIMIT 1",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(i32::from(person.0))
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(id.and_then(|id| id.try_into().ok()))
    }

    /// Everyone in the room who said they talk on Discord, and who they are there.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be read.
    pub async fn on_discord(&self) -> Result<BTreeMap<PersonId, Snowflake>, StoreError> {
        let mut tx = self.begin().await?;
        let rows: Vec<(i32, String)> = sqlx::query_as(
            "SELECT DISTINCT ON (p.person) p.person, m.subject FROM room_people AS p
             JOIN account_methods AS m ON m.tenant = $1 AND m.account = p.account AND m.kind = 'discord'
             WHERE p.tenant = $1 AND p.room = $2 AND p.on_discord
             ORDER BY p.person, m.added_at",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        let known = |(person, id): (i32, String)| {
            Some((PersonId(u16::try_from(person).ok()?), id.try_into().ok()?))
        };
        Ok(rows.into_iter().filter_map(known).collect())
    }

    /// Keeps whether someone talks on Discord here.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn set_on_discord(&self, person: PersonId, on: bool) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        sqlx::query(
            "UPDATE room_people SET on_discord = $4
             WHERE tenant = $1 AND room = $2 AND person = $3",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(i32::from(person.0))
        .bind(on)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
