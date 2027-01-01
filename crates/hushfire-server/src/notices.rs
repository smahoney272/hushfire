//! What operators tell everyone: an announcement, and a restart that's planned
//! ([instances.md sections 5 and 7](../../../docs/design/instances.md#7-updates-and-versions)).
//!
//! Every open app asks about once a minute, so each server answers from what it last read, for
//! [`FRESH`]. While the database is down it goes on saying that.

use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::State;
use serde::Serialize;
use sqlx::PgPool;
use tokio::sync::Mutex;
use tokio::time::Instant;
use uuid::Uuid;

use crate::AppState;
use crate::db::{self, TenantTx};
use crate::moderation::audit::{NewEntry, log};
use crate::moderation::{Actor, Audited, Role, Scope, Someone};
use crate::tenant::TenantId;

/// How long a server says what it read before it reads again.
const FRESH: Duration = Duration::from_secs(10);

/// The most characters in an announcement.
pub const MOST_WORDS: usize = 280;

/// The longest an announcement with an end can be up, in hours.
pub const MOST_HOURS: u16 = 30 * 24;

/// The furthest ahead a restart can be planned, in minutes.
pub const MOST_MINUTES: u16 = 24 * 60;

/// What everyone is told.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Notices {
    /// What the operator has to say.
    pub announcement: Option<Announcement>,
    /// A restart they've planned.
    pub restart: Option<Restart>,
}

/// Something an operator has to say to everyone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Announcement {
    /// New each time, so an app can tell whether its person has hidden it.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What they say, as plain text on one line.
    pub words: String,
    /// When it ends by itself, in seconds since 1970, if it does.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub ends: Option<i64>,
}

/// A restart an operator has planned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Restart {
    /// New each time it's planned.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// How long until it, in seconds, so nobody's clock has to be right. 0 once it's due.
    pub seconds: u32,
}

/// Why nothing was announced or planned.
#[derive(Debug, thiserror::Error)]
pub enum NoticeError {
    /// An announcement has to say something.
    #[error("there's nothing to announce")]
    NoWords,
    /// It's longer than [`MOST_WORDS`].
    #[error("the announcement is too long")]
    TooLong,
    /// It's for no time at all, or too long.
    #[error("that's too soon or too far ahead")]
    BadTime,
    /// The database failed.
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

/// What was read, and when.
type Read = (Instant, Notices);

/// One tenant's notices. Clones share what they last read.
#[derive(Debug, Clone)]
pub struct NoticeBoard {
    db: PgPool,
    tenant: TenantId,
    last: Arc<Mutex<Option<Read>>>,
}

/// Which notice a row is.
#[derive(Debug, Clone, Copy)]
enum Kind {
    Announcement,
    Restart,
}

impl Kind {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Announcement => "announcement",
            Self::Restart => "restart",
        }
    }

    const fn audited(self) -> Audited {
        match self {
            Self::Announcement => Audited::Announced,
            Self::Restart => Audited::RestartPlanned,
        }
    }
}

impl NoticeBoard {
    /// The notices of `tenant`. Nothing is read yet.
    #[must_use]
    pub fn new(db: PgPool, tenant: TenantId) -> Self {
        Self {
            db,
            tenant,
            last: Arc::default(),
        }
    }

    /// What everyone is told, read at most [`FRESH`] ago unless the database is down.
    pub async fn now(&self) -> Notices {
        // Held while it's read, so everyone who asks meanwhile waits for the one answer.
        let mut last = self.last.lock().await;
        if last
            .as_ref()
            .is_none_or(|(read, _)| read.elapsed() >= FRESH)
        {
            let notices = match self.read().await {
                Ok(notices) => notices,
                Err(error) => {
                    tracing::warn!(%error, "the notices to everyone can't be read");
                    // Said again, less the time since, and not asked for again at once.
                    last.as_ref().map_or_default(said_now)
                }
            };
            *last = Some((Instant::now(), notices));
        }
        last.as_ref().map_or_default(said_now)
    }

    /// What everyone is told, read from the database.
    ///
    /// # Errors
    ///
    /// Returns an error if the database fails.
    pub async fn read(&self) -> Result<Notices, sqlx::Error> {
        let mut tx = db::begin(&self.db, &self.tenant).await?;
        let notices = stored(&mut tx, &self.tenant).await?;
        tx.commit().await?;
        Ok(notices)
    }

    /// Announces something for so many hours, or until it's removed, in place of what was. `None`
    /// removes it. Whether `by` is an operator is for whoever calls this to check.
    ///
    /// # Errors
    ///
    /// Returns a [`NoticeError`], having changed nothing.
    pub async fn announce(
        &self,
        by: Uuid,
        words: Option<&str>,
        hours: Option<u16>,
    ) -> Result<(), NoticeError> {
        let words = words.map(|words| words.split_whitespace().collect::<Vec<_>>().join(" "));
        if let Some(words) = &words {
            if words.is_empty() {
                return Err(NoticeError::NoWords);
            }
            if words.chars().count() > MOST_WORDS {
                return Err(NoticeError::TooLong);
            }
        }
        if hours.is_some_and(|hours| !(1..=MOST_HOURS).contains(&hours)) {
            return Err(NoticeError::BadTime);
        }
        let minutes = hours.map(|hours| i32::from(hours) * 60);
        let row = words.as_deref().map(|words| (Some(words), minutes));
        Ok(self.set(by, Kind::Announcement, row).await?)
    }

    /// Plans a restart so many minutes from now, in place of any other, or calls it off with
    /// `None`. It only warns people: the operator does it. Whether `by` is an operator is for whoever
    /// calls this to check.
    ///
    /// # Errors
    ///
    /// Returns a [`NoticeError`], having changed nothing.
    pub async fn plan_restart(&self, by: Uuid, minutes: Option<u16>) -> Result<(), NoticeError> {
        if minutes.is_some_and(|minutes| !(1..=MOST_MINUTES).contains(&minutes)) {
            return Err(NoticeError::BadTime);
        }
        let row = minutes.map(|minutes| (None, Some(i32::from(minutes))));
        Ok(self.set(by, Kind::Restart, row).await?)
    }

    /// Forgets a planned restart that was due, or nearly, because this server has just started.
    ///
    /// # Errors
    ///
    /// Returns an error if the database fails.
    pub async fn restarted(&self) -> Result<(), sqlx::Error> {
        let mut tx = db::begin(&self.db, &self.tenant).await?;
        sqlx::query(
            "DELETE FROM notices WHERE tenant = $1 AND kind = 'restart'
             AND until <= now() + interval '5 minutes'",
        )
        .bind(self.tenant.as_str())
        .execute(&mut *tx)
        .await?;
        tx.commit().await
    }

    /// Puts a notice, its words and how many minutes until its time, in place of the one of its
    /// kind, or leaves none, and writes that in the audit log.
    async fn set(
        &self,
        by: Uuid,
        kind: Kind,
        row: Option<(Option<&str>, Option<i32>)>,
    ) -> Result<(), sqlx::Error> {
        let tenant = &self.tenant;
        // Held until it's saved, so nobody reads the old one after it and keeps saying that.
        let mut last = self.last.lock().await;
        let mut tx = db::begin(&self.db, tenant).await?;
        // One change at a time, so each entry in the log says what was there before.
        sqlx::query(
            "SELECT pg_advisory_xact_lock(hashtextextended('hushfire.told-to-everyone:' || $1, 0))",
        )
        .bind(tenant.as_str())
        .execute(&mut *tx)
        .await?;
        let before = recorded(&mut tx, tenant, kind).await?;
        sqlx::query("DELETE FROM notices WHERE tenant = $1 AND kind = $2")
            .bind(tenant.as_str())
            .bind(kind.as_str())
            .execute(&mut *tx)
            .await?;
        if let Some((words, minutes)) = row {
            sqlx::query(
                "INSERT INTO notices (tenant, kind, words, until)
                 VALUES ($1, $2, $3, now() + make_interval(mins => $4))",
            )
            .bind(tenant.as_str())
            .bind(kind.as_str())
            .bind(words)
            .bind(minutes)
            .execute(&mut *tx)
            .await?;
        }
        let after = recorded(&mut tx, tenant, kind).await?;
        if before.is_some() || after.is_some() {
            let entry = NewEntry {
                scope: Scope::Instance,
                by: Actor::Person(Someone::Account(by), Role::Operator),
                action: kind.audited(),
                target: None,
                thing: None,
                before,
                after,
                reason: None,
                report: None,
            };
            log(&mut tx, tenant, &entry).await?;
        }
        tx.commit().await?;
        *last = None;
        Ok(())
    }
}

/// What was read, as it is now that some time has passed.
fn said_now((read, notices): &Read) -> Notices {
    let passed = u32::try_from(read.elapsed().as_secs()).unwrap_or(u32::MAX);
    let mut notices = notices.clone();
    if let Some(restart) = &mut notices.restart {
        restart.seconds = restart.seconds.saturating_sub(passed);
    }
    notices
}

/// The notices that are up: not an announcement that has ended, nor a restart that never came.
async fn stored(tx: &mut TenantTx, tenant: &TenantId) -> Result<Notices, sqlx::Error> {
    type Row = (Uuid, Option<String>, Option<i64>, Option<i64>);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT id, words, extract(epoch FROM until)::bigint,
                extract(epoch FROM until - now())::bigint
         FROM notices WHERE tenant = $1
           AND CASE kind WHEN 'restart' THEN until > now() - interval '15 minutes'
                         ELSE until IS NULL OR until > now() END",
    )
    .bind(tenant.as_str())
    .fetch_all(&mut **tx)
    .await?;
    let mut notices = Notices::default();
    for (id, words, ends, left) in rows {
        if let Some(words) = words {
            notices.announcement = Some(Announcement { id, words, ends });
        } else {
            let seconds = u32::try_from(left.unwrap_or(0).max(0)).unwrap_or(u32::MAX);
            notices.restart = Some(Restart { id, seconds });
        }
    }
    Ok(notices)
}

/// A notice as the audit log keeps it.
async fn recorded(
    tx: &mut TenantTx,
    tenant: &TenantId,
    kind: Kind,
) -> Result<Option<serde_json::Value>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT jsonb_strip_nulls(jsonb_build_object('words', words, 'until', until))
         FROM notices WHERE tenant = $1 AND kind = $2",
    )
    .bind(tenant.as_str())
    .bind(kind.as_str())
    .fetch_optional(&mut **tx)
    .await
}

/// `GET /api/notices`: what operators tell everyone, for every open app.
pub async fn notices(State(state): State<AppState>) -> Json<Notices> {
    Json(state.notices.now().await)
}
