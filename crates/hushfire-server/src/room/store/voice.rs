//! The controls over a room's voice, in the database
//! ([ADR 0107](../../../../../docs/adr/0107-controls-over-voice.md)).

use std::collections::BTreeMap;

use uuid::Uuid;

use super::{Store, StoreError};
use crate::db::TenantTx;
use crate::moderation::{Audited, Someone, audit};
use crate::room::protocol::PersonId;
use crate::room::protocol::voice::{VoiceMay, VoiceRules};
use crate::tenant::TenantId;

const fn kept(may: VoiceMay) -> Option<&'static str> {
    match may {
        VoiceMay::Talk => None,
        VoiceMay::Listen => Some("listen"),
        VoiceMay::Nothing => Some("nothing"),
    }
}

/// A room's voice, as it was left.
#[derive(Debug, Clone, Default)]
pub struct StoredVoice {
    /// The rules for it.
    pub rules: VoiceRules,
    /// What the Narrator lets people do in it, where that isn't everything.
    pub limits: BTreeMap<PersonId, VoiceMay>,
}

impl Store {
    /// How many whole hours ago the account of someone in the room was made, if they have one.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be read.
    pub async fn account_hours(&self, person: PersonId) -> Result<Option<u32>, StoreError> {
        let mut tx = self.begin().await?;
        let hours: Option<i64> = sqlx::query_scalar(
            "SELECT floor(extract(epoch FROM now() - a.created_at) / 3600)::bigint
             FROM room_people AS p JOIN accounts AS a ON a.tenant = $1 AND a.id = p.account
             WHERE p.tenant = $1 AND p.room = $2 AND p.person = $3",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(i32::from(person.0))
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(hours.map(|hours| u32::try_from(hours).unwrap_or(0)))
    }

    /// The Narrator lets someone do more or less in voice, which goes in the audit log.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn limit_voice(
        &self,
        person: PersonId,
        may: VoiceMay,
        by: Someone,
        whom: Someone,
    ) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        sqlx::query(
            "UPDATE room_people SET voice_may = $4 WHERE tenant = $1 AND room = $2 AND person = $3",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(i32::from(person.0))
        .bind(kept(may))
        .execute(&mut *tx)
        .await?;
        let may = serde_json::json!({ "may": may });
        let entry = self.did(by, Audited::VoiceLimited, Some(whom), Some(may));
        audit::log(&mut tx, &self.tenant, &entry).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Changes the rules for voice.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn set_voice_rules(&self, rules: VoiceRules) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        sqlx::query(
            "UPDATE rooms SET voice_hold = $3, voice_cameras = $4, voice_side_cameras = $5
             WHERE tenant = $1 AND id = $2",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(rules.hold)
        .bind(rules.cameras)
        .bind(rules.side_cameras)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Notes that someone has come into voice.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn came_into_voice(&self, person: PersonId) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        sqlx::query(
            "UPDATE room_people SET used_voice = true
             WHERE tenant = $1 AND room = $2 AND person = $3 AND NOT used_voice",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(i32::from(person.0))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub(super) async fn voice(&self, tx: &mut TenantTx) -> Result<StoredVoice, StoreError> {
        let (hold, cameras, side_cameras) = sqlx::query_as(
            "SELECT voice_hold, voice_cameras, voice_side_cameras FROM rooms
             WHERE tenant = $1 AND id = $2",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .fetch_one(&mut **tx)
        .await?;
        let limited: Vec<(i32, bool)> = sqlx::query_as(
            "SELECT person, voice_may = 'nothing' FROM room_people
             WHERE tenant = $1 AND room = $2 AND voice_may IS NOT NULL",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .fetch_all(&mut **tx)
        .await?;
        let read = |(person, nothing)| {
            let may = if nothing {
                VoiceMay::Nothing
            } else {
                VoiceMay::Listen
            };
            Ok((PersonId(u16::try_from(person)?), may))
        };
        Ok(StoredVoice {
            rules: VoiceRules {
                hold,
                cameras,
                side_cameras,
            },
            limits: limited
                .into_iter()
                .map(read)
                .collect::<Result<_, StoreError>>()?,
        })
    }
}

/// Lets everyone whose voice was taken away for a game have it back, once it's over.
pub(super) async fn give_back(tx: &mut TenantTx, store: &Store) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE room_people SET voice_may = NULL
         WHERE tenant = $1 AND room = $2 AND voice_may = 'nothing'",
    )
    .bind(store.tenant.as_str())
    .bind(store.room.as_str())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Whether someone a report is about has come into the voice of the room it's from.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn has_used(
    tx: &mut TenantTx,
    tenant: &TenantId,
    room: &str,
    who: Someone,
) -> Result<bool, sqlx::Error> {
    let (account, guest): (Option<Uuid>, Option<i32>) = match who {
        Someone::Account(account) => (Some(account), None),
        Someone::Guest(person) => (None, Some(i32::from(person.0))),
    };
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM room_people
         WHERE tenant = $1 AND room = $2 AND used_voice AND (account = $3 OR person = $4))",
    )
    .bind(tenant.as_str())
    .bind(room)
    .bind(account)
    .bind(guest)
    .fetch_one(&mut **tx)
    .await
}
