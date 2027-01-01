//! What people in a room are called, in the database.

use uuid::Uuid;

use super::{Store, StoreError};
use crate::account::{photo, profile};
use crate::db::TenantTx;
use crate::moderation::store::{Tx, announce, columns};
use crate::moderation::{Category, Someone, actions};
use crate::names::Names;
use crate::names::store::{self as names, Asking, Flagged};
use crate::room::protocol::{Introduction, JoinError, PersonId};
use crate::tenant::TenantId;

impl Store {
    /// Checks what someone wants to be called: [`names::check`].
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be read.
    pub async fn check_name(
        &self,
        names: &Names,
        asking: Asking<'_>,
    ) -> Result<Result<Vec<Flagged>, JoinError>, StoreError> {
        let mut tx = self.begin().await?;
        let checked = names::check(names, &mut tx, &self.tenant, asking).await?;
        tx.commit().await?;
        Ok(checked)
    }

    /// The picture and the photo an account has now, for the room to keep.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be read.
    pub async fn pictures_of(
        &self,
        account: Option<Uuid>,
    ) -> Result<(Option<String>, Option<Uuid>), StoreError> {
        let Some(account) = account else {
            return Ok((None, None));
        };
        let mut tx = self.begin().await?;
        let picture = profile::of(&mut tx, &self.tenant, account).await?.picture;
        let photo = photo::of(&mut tx, &self.tenant, account).await?;
        tx.commit().await?;
        Ok((picture.map(|picture| picture.as_str().to_owned()), photo))
    }

    /// Shows a moderator what the check flagged about someone here. They've already been let in, so
    /// a failure is only logged.
    pub async fn flag(&self, game: Option<i32>, who: Someone, flagged: Vec<Flagged>) {
        if flagged.is_empty() {
            return;
        }
        let filed = async {
            let mut tx = self.begin().await?;
            let room = (self.room(), game);
            let filed = names::flag(&mut tx, &self.tenant, room, who, flagged).await?;
            tx.commit().await?;
            Ok::<_, StoreError>(filed)
        };
        match filed.await {
            Ok(filed) => {
                for report in filed {
                    announce(report, Category::Other);
                }
            }
            Err(error) => tracing::error!(%error, "a flagged name couldn't be shown to moderators"),
        }
    }

    /// Someone who had to has chosen another name. Returns whether they still had to.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn rename(
        &self,
        person: PersonId,
        account: Option<Uuid>,
        action: Uuid,
        intro: &Introduction,
    ) -> Result<bool, StoreError> {
        let mut tx = self.begin().await?;
        let renamed = sqlx::query(
            "UPDATE room_people SET name = $5, pronouns = $6, renamed_by = NULL
             WHERE tenant = $1 AND room = $2 AND person = $3 AND renamed_by = $4",
        )
        .bind(self.tenant.as_str())
        .bind(self.room())
        .bind(i32::from(person.0))
        .bind(action)
        .bind(&intro.name)
        .bind(&intro.pronouns)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        let here = Some((self.room(), person));
        actions::see(&mut tx, &self.tenant, action, account, here).await?;
        tx.commit().await?;
        Ok(renamed == 1)
    }
}

/// What everyone in a room is called now, and the photos they still have.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(super) async fn called(
    tx: &mut TenantTx,
    tenant: &TenantId,
    room: &str,
) -> Result<Vec<(PersonId, Introduction, Option<Uuid>)>, StoreError> {
    let rows: Vec<(i32, String, Option<String>, Option<Uuid>)> = sqlx::query_as(
        "SELECT person, name, pronouns, photo FROM room_people WHERE tenant = $1 AND room = $2",
    )
    .bind(tenant.as_str())
    .bind(room)
    .fetch_all(&mut **tx)
    .await?;
    rows.into_iter()
        .map(|(person, name, pronouns, photo)| {
            let person = PersonId(u16::try_from(person)?);
            Ok((person, Introduction { name, pronouns }, photo))
        })
        .collect()
}

/// What someone goes by in a room now, unless they've been told to choose another name and haven't.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn called_now(
    tx: &mut TenantTx,
    tenant: &TenantId,
    room: &str,
    who: Someone,
) -> Result<Option<Introduction>, sqlx::Error> {
    let (account, person) = columns(Some(who));
    let row: Option<(String, Option<String>)> = sqlx::query_as(
        "SELECT name, pronouns FROM room_people
         WHERE tenant = $1 AND room = $2 AND (account = $3 OR person = $4)
           AND renamed_by IS NULL",
    )
    .bind(tenant.as_str())
    .bind(room)
    .bind(account)
    .bind(person)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(row.map(|(name, pronouns)| Introduction { name, pronouns }))
}

/// Takes the name an action is about from whoever it's done to: a guest in their room, an account in
/// every room where it goes by that name. Until they choose another they go by a number, which
/// needs no translating.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn take_name(
    tx: &mut TenantTx,
    tenant: &TenantId,
    action: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE room_people AS q SET name = '#' || q.person, pronouns = NULL, renamed_by = a.id
         FROM moderation_actions AS a
         WHERE q.tenant = $1 AND a.tenant = $1 AND a.id = $2 AND a.kind = 'force-rename'
           AND q.name = a.called AND q.renamed_by IS NULL
           AND (q.account = a.subject OR (q.room = a.scope AND q.person = a.subject_person))",
    )
    .bind(tenant.as_str())
    .bind(action)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Gives a name back to whoever hasn't chosen another, now that the action has been undone. If
/// someone else in the room has taken it meanwhile, a number tells them apart.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn give_name_back(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE room_people AS q
         SET name = CASE WHEN EXISTS (
                 SELECT 1 FROM room_people AS o
                 WHERE o.tenant = $1 AND o.room = q.room AND lower(o.name) = lower(a.called))
             THEN a.called || ' ' || q.person ELSE a.called END,
             pronouns = a.called_pronouns, renamed_by = NULL
         FROM moderation_actions AS a
         WHERE q.tenant = $1 AND a.tenant = $1 AND a.id = $2 AND q.renamed_by = a.id",
    )
    .bind(tenant.as_str())
    .bind(action)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
