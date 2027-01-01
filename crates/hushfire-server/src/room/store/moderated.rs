//! What moderators do to a room, and its lock, in the database.

use std::collections::{BTreeMap, BTreeSet};

use uuid::Uuid;

use super::names::called;
use super::{Part, Store, StoreError};
use crate::db::TenantTx;
use crate::moderation::actions::{self, InRoom};
use crate::moderation::audit::{self, NewEntry};
use crate::moderation::{Actor, Audited, Role, Scope, Someone};
use crate::room::protocol::{Corrected, Introduction, Lock, PersonId};
use crate::safety::{AgeBand, Country};
use crate::spaces::Place;
use crate::tenant::TenantId;

/// What moderators can change about a room from outside it.
#[derive(Debug)]
pub struct Moderation {
    /// Who locked it, if it's locked.
    pub locked: Option<Lock>,
    /// What was done to people in it.
    pub told: Vec<InRoom>,
    /// What everyone in it is called, and their photos.
    pub called: Vec<(PersonId, Introduction, Option<Uuid>)>,
    /// The messages they've taken down.
    pub taken: BTreeSet<Uuid>,
    /// What the safety rules go by for everyone, which someone can correct.
    pub people: BTreeMap<PersonId, Known>,
}

/// What the safety rules go by for someone in a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Known {
    /// Their age band.
    pub band: AgeBand,
    /// Their account's rough country, if it has one.
    pub country: Option<Country>,
}

impl Store {
    /// What moderators have done here, or `None` if there's no such room.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be read.
    pub async fn moderation(&self) -> Result<Option<Moderation>, StoreError> {
        let mut tx = self.begin().await?;
        let found: Option<Option<String>> =
            sqlx::query_scalar("SELECT locked FROM rooms WHERE tenant = $1 AND id = $2")
                .bind(self.tenant.as_str())
                .bind(self.room.as_str())
                .fetch_optional(&mut *tx)
                .await?;
        let Some(locked) = found else {
            return Ok(None);
        };
        let told = actions::in_room(&mut tx, &self.tenant, self.room()).await?;
        let called = called(&mut tx, &self.tenant, self.room()).await?;
        let taken = self.taken(&mut tx).await?;
        let people = self.who_they_are(&mut tx).await?;
        tx.commit().await?;
        let locked = locked.as_deref().map(Lock::parse).transpose()?;
        Ok(Some(Moderation {
            locked,
            told,
            called,
            taken,
            people,
        }))
    }

    /// What the safety rules go by for everyone here.
    pub(super) async fn who_they_are(
        &self,
        tx: &mut TenantTx,
    ) -> Result<BTreeMap<PersonId, Known>, StoreError> {
        let rows: Vec<(i32, String, Option<String>)> = sqlx::query_as(
            "SELECT p.person, p.age_band, a.country FROM room_people AS p
             LEFT JOIN accounts AS a ON a.tenant = p.tenant AND a.id = p.account
             WHERE p.tenant = $1 AND p.room = $2",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .fetch_all(&mut **tx)
        .await?;
        rows.into_iter()
            .map(|(person, band, country)| {
                let known = Known {
                    band: AgeBand::parse(&band)?,
                    country: country.as_deref().map(Country::parse).transpose()?,
                };
                Ok((PersonId(u16::try_from(person)?), known))
            })
            .collect()
    }

    /// Someone in the room has seen what was done to them.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn see(
        &self,
        action: Uuid,
        account: Option<Uuid>,
        person: PersonId,
    ) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        let here = Some((self.room(), person));
        actions::see(&mut tx, &self.tenant, action, account, here).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Gives someone here a part, and the lead they take it from, if they do, is a co-Narrator from now on. It
    /// goes in the audit log. Nobody who runs the game holds a seat or stays muted.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn give_part(
        &self,
        person: PersonId,
        part: Part,
        by: Someone,
        whom: Someone,
    ) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        if matches!(part, Part::Lead | Part::Host) {
            sqlx::query(
                "UPDATE room_people SET narrator = false, co_narrator = $3
                 WHERE tenant = $1 AND room = $2 AND narrator",
            )
            .bind(self.tenant.as_str())
            .bind(self.room.as_str())
            .bind(part == Part::Lead)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query(
            "UPDATE room_people SET narrator = $4, co_narrator = $5, stands_by = false,
                 seat = CASE WHEN $6 THEN NULL ELSE seat END,
                 muted = muted AND NOT $6,
                 voice_may = CASE WHEN $6 THEN NULL ELSE voice_may END
             WHERE tenant = $1 AND room = $2 AND person = $3",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(i32::from(person.0))
        .bind(matches!(part, Part::Lead | Part::Host))
        .bind(part == Part::CoNarrator)
        .bind(matches!(part, Part::Lead | Part::CoNarrator))
        .execute(&mut *tx)
        .await?;
        let part = match part {
            Part::Lead => "lead",
            Part::CoNarrator => "co-narrator",
            Part::Host => "host",
            Part::Player => "player",
            Part::Standby => "standby",
            Part::Watcher => "watcher",
        };
        let part = serde_json::json!({ "part": part });
        let entry = self.did(by, Audited::NarratorsChanged, Some(whom), Some(part));
        audit::log(&mut tx, &self.tenant, &entry).await?;
        tx.commit().await?;
        Ok(())
    }

    /// What goes in the audit log when a Narrator uses one of their powers over people.
    pub(super) fn did(
        &self,
        by: Someone,
        action: Audited,
        target: Option<Someone>,
        after: Option<serde_json::Value>,
    ) -> NewEntry {
        NewEntry {
            scope: Scope::Room(self.room().to_owned()),
            by: Actor::Person(by, Role::Narrator),
            action,
            target,
            thing: None,
            before: None,
            after,
            reason: None,
            report: None,
        }
    }

    /// Notes in the audit log that a moderator put a game right, for the space or group the room is in.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn put_right(
        &self,
        place: Place,
        (by, role): (Someone, Role),
        done: &Corrected,
    ) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        let entry = NewEntry {
            scope: place.into(),
            by: Actor::Person(by, role),
            reason: Some(done.why.clone()),
            ..self.did(
                by,
                Audited::GameCorrected,
                None,
                Some(serde_json::to_value(&done.what)?),
            )
        };
        audit::log(&mut tx, &self.tenant, &entry).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Whoever leads the room sends someone out of it, which goes in the audit log.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn send_out(
        &self,
        person: PersonId,
        by: Someone,
        whom: Someone,
    ) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        sqlx::query("DELETE FROM room_people WHERE tenant = $1 AND room = $2 AND person = $3")
            .bind(self.tenant.as_str())
            .bind(self.room.as_str())
            .bind(i32::from(person.0))
            .execute(&mut *tx)
            .await?;
        let entry = self.did(by, Audited::PersonRemoved, Some(whom), None);
        audit::log(&mut tx, &self.tenant, &entry).await?;
        tx.commit().await?;
        Ok(())
    }

    /// The Narrator locks the room, or unlocks it with `None`, which goes in the audit log. Returns
    /// whether it was done: not if a moderator has locked it.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn lock(&self, lock: Option<Lock>, by: Someone) -> Result<bool, StoreError> {
        let mut tx = self.begin().await?;
        let done = sqlx::query(
            "UPDATE rooms SET locked = $3
             WHERE tenant = $1 AND id = $2 AND locked IS DISTINCT FROM 'moderator'",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(lock.map(Lock::as_str))
        .execute(&mut *tx)
        .await?;
        if done.rows_affected() != 1 {
            return Ok(false);
        }
        let locked = serde_json::json!({ "locked": lock.is_some() });
        let entry = self.did(by, Audited::LockChanged, None, Some(locked));
        audit::log(&mut tx, &self.tenant, &entry).await?;
        tx.commit().await?;
        Ok(true)
    }
}

/// A moderator locks a room, so nobody else can join it and its Narrator can't unlock it.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn lock_down(
    tx: &mut TenantTx,
    tenant: &TenantId,
    room: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE rooms SET locked = $3 WHERE tenant = $1 AND id = $2")
        .bind(tenant.as_str())
        .bind(room)
        .bind(Lock::Moderator.as_str())
        .execute(&mut **tx)
        .await?;
    Ok(())
}
