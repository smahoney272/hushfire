//! What people would rather be dealt, kept while they're in the room
//! ([ADR 0082](../../../../../docs/adr/0082-preferences-in-the-deal.md)).

use hushfire_board::{TeamId, Wish};
use hushfire_engine::id::Name;

use super::{Store, StoreError};
use crate::room::protocol::PersonId;

impl Store {
    /// Keeps what someone would rather be dealt.
    ///
    /// # Errors
    ///
    /// Returns an error if the database fails.
    pub async fn wish(&self, person: PersonId, wish: &Wish) -> Result<(), StoreError> {
        let avoids: Vec<&str> = wish.avoids.iter().map(TeamId::as_str).collect();
        let mut tx = self.begin().await?;
        sqlx::query(
            "UPDATE room_people SET rather_simple = $4, rather_not = $5
             WHERE tenant = $1 AND room = $2 AND person = $3",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(i32::from(person.0))
        .bind(wish.simple)
        .bind(avoids)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }
}

/// A wish as it was kept.
pub(super) fn read(simple: bool, avoids: Vec<String>) -> Wish {
    // Only teams a pack had were kept, so each reads.
    let teams = avoids.into_iter().filter_map(|team| Name::new(team).ok());
    Wish {
        simple,
        avoids: teams.map(TeamId).collect(),
    }
}
