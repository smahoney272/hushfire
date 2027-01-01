//! The link people watch a room from ([ADR 0096](../../../../../docs/adr/0096-watching-a-room.md)).

use sqlx::PgPool;

use crate::db;
use crate::room::identity::RoomId;
use crate::tenant::TenantId;

use super::{Store, StoreError};

/// The room that a watch link is for, if there's one.
///
/// # Errors
///
/// Returns a [`StoreError`] if the database can't be read.
pub async fn watched(
    db: &PgPool,
    tenant: &TenantId,
    link: &RoomId,
) -> Result<Option<RoomId>, StoreError> {
    let mut tx = db::begin(db, tenant).await?;
    let room: Option<String> =
        sqlx::query_scalar("SELECT id FROM rooms WHERE tenant = $1 AND watch = $2")
            .bind(tenant.as_str())
            .bind(link.as_str())
            .fetch_optional(&mut *tx)
            .await?;
    tx.commit().await?;
    Ok(room.and_then(|id| id.parse().ok()))
}

impl Store {
    /// Gives the room a watch link, or takes it away, and with it everyone who watches.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn let_watch(&self, link: Option<&RoomId>) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        sqlx::query("UPDATE rooms SET watch = $3, active_at = now() WHERE tenant = $1 AND id = $2")
            .bind(self.tenant.as_str())
            .bind(self.room.as_str())
            .bind(link.map(RoomId::as_str))
            .execute(&mut *tx)
            .await?;
        if link.is_none() {
            sqlx::query("DELETE FROM room_people WHERE tenant = $1 AND room = $2 AND watches")
                .bind(self.tenant.as_str())
                .bind(self.room.as_str())
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}
