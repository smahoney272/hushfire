//! What players write to be read once someone's dead, until it's found
//! ([ADR 0186](../../../../../docs/adr/0186-wills-and-deafening.md)).

use std::collections::BTreeMap;

use sqlx::types::Json;

use super::{Store, StoreError};
use crate::room::protocol::{PersonId, WillPage};

/// What someone's written on each of their pages.
pub type Pages = BTreeMap<WillPage, String>;

impl Store {
    /// Everyone's pages in one of the room's games.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be read.
    pub async fn pages(&self, game: i32) -> Result<BTreeMap<PersonId, Pages>, StoreError> {
        let mut tx = self.begin().await?;
        let rows: Vec<(i32, Json<Pages>)> = sqlx::query_as(
            "SELECT person, pages FROM room_people
             WHERE tenant = $1 AND room = $2 AND pages_game = $3
               AND pages_at > now() - make_interval(days => (SELECT chat_days($1, $2, $4)))",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(game)
        .bind(i32::from(self.keeping.chat))
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        rows.into_iter()
            .map(|(person, Json(pages))| Ok((PersonId(u16::try_from(person)?), pages)))
            .collect()
    }

    /// Keeps someone's pages in a game, in place of any they had.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn keep_pages(
        &self,
        game: i32,
        person: PersonId,
        pages: &Pages,
    ) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        sqlx::query(
            "UPDATE room_people SET pages = $4, pages_game = $5, pages_at = now()
             WHERE tenant = $1 AND room = $2 AND person = $3",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(i32::from(person.0))
        .bind(Json(pages))
        .bind(game)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Deletes everyone's pages, once a game is over.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn forget_pages(&self) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        sqlx::query(
            "UPDATE room_people SET pages = NULL, pages_game = NULL, pages_at = NULL
             WHERE tenant = $1 AND room = $2 AND pages IS NOT NULL",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
