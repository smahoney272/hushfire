//! How long things are kept, and deleting them once that's over
//! ([engine.md section 8](../../../docs/design/engine.md#8-storage-and-retention),
//! [ADR 0177](../../../docs/adr/0177-choosing-how-long-things-are-kept.md)).
//!
//! An operator chooses the instance's times in the instance file. A space can keep what's written in it, and how its
//! games went, for less. Reports copy what they need, so nothing here touches them.

use std::time::Duration;

use sqlx::PgPool;

use crate::config::RoomsConfig;
use crate::db::{self, TenantTx};
use crate::spaces::noted;
use crate::tenant::TenantId;
use crate::{AppState, messages, packs};

/// How often what's too old is deleted. It also is whenever someone opens a room.
const EVERY: Duration = Duration::from_hours(1);

/// How many days the instance keeps things for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Keeping {
    /// A room nobody uses, with the names in it.
    pub rooms: u16,
    /// What people write, in rooms and to each other.
    pub chat: u16,
    /// How a game went, if anyone under 18 could be in it. Its summary stays.
    pub minors_games: u16,
}

impl From<RoomsConfig> for Keeping {
    fn from(config: RoomsConfig) -> Self {
        Self {
            rooms: config.keep_days,
            chat: config.keep_chat_days,
            minors_games: config.keep_minors_games_days,
        }
    }
}

impl Default for Keeping {
    fn default() -> Self {
        RoomsConfig::default().into()
    }
}

/// What a [`sweep`] deleted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Swept {
    /// Rooms nobody used.
    pub rooms: u64,
    /// Things people wrote, and how games went.
    pub others: u64,
}

/// Deletes everything of a tenant's that's too old to keep.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn sweep(db: &PgPool, tenant: &TenantId, keeping: Keeping) -> Result<Swept, sqlx::Error> {
    let mut tx = db::begin(db, tenant).await?;
    let chat = i32::from(keeping.chat);
    let rooms = sqlx::query(
        "DELETE FROM rooms WHERE tenant = $1 AND active_at < now() - make_interval(days => $2)",
    )
    .bind(tenant.as_str())
    .bind(i32::from(keeping.rooms))
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let mut others = 0;
    for query in [
        "DELETE FROM room_messages WHERE tenant = $1 AND sent_at <= now() - make_interval(days => $2)",
        "DELETE FROM room_texts WHERE tenant = $1
         AND written_at < extract(epoch FROM now() - make_interval(days => $2))::bigint",
    ] {
        let done = sqlx::query(query).bind(tenant.as_str()).bind(chat);
        others += done.execute(&mut *tx).await?.rows_affected();
    }
    sqlx::query(
        "UPDATE room_people SET pages = NULL, pages_game = NULL, pages_at = NULL
         WHERE tenant = $1 AND pages_at <= now() - make_interval(days => $2)",
    )
    .bind(tenant.as_str())
    .bind(chat)
    .execute(&mut *tx)
    .await?;
    others += sqlx::query("DELETE FROM past_logs WHERE tenant = $1 AND until < now()")
        .bind(tenant.as_str())
        .execute(&mut *tx)
        .await?
        .rows_affected();
    messages::sweep(&mut tx, tenant, chat).await?;
    others += noted::sweep(&mut tx, tenant).await?;
    others += sooner(&mut tx, tenant).await?;
    tx.commit().await?;
    Ok(Swept { rooms, others })
}

/// Deletes what spaces keep for less time than the instance does. Returns how much there was.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn sooner(tx: &mut TenantTx, tenant: &TenantId) -> Result<u64, sqlx::Error> {
    let mut deleted = 0;
    for query in [
        "DELETE FROM room_messages AS m USING rooms AS r, scopes AS s, scopes AS p
         WHERE m.tenant = $1 AND r.tenant = $1 AND s.tenant = $1 AND p.tenant = $1
           AND r.id = m.room AND s.id = r.scope AND p.id = coalesce(s.parent, s.id)
           AND m.sent_at <= now() - make_interval(days => p.keep_chat_days)",
        "DELETE FROM room_texts AS t USING rooms AS r, scopes AS s, scopes AS p
         WHERE t.tenant = $1 AND r.tenant = $1 AND s.tenant = $1 AND p.tenant = $1
           AND r.id = t.room AND s.id = r.scope AND p.id = coalesce(s.parent, s.id)
           AND t.written_at < extract(epoch FROM now() - make_interval(days => p.keep_chat_days))::bigint",
        "UPDATE room_people AS w SET pages = NULL, pages_game = NULL, pages_at = NULL
         FROM rooms AS r, scopes AS s, scopes AS p
         WHERE w.tenant = $1 AND r.tenant = $1 AND s.tenant = $1 AND p.tenant = $1
           AND r.id = w.room AND s.id = r.scope AND p.id = coalesce(s.parent, s.id)
           AND w.pages_at <= now() - make_interval(days => p.keep_chat_days)",
        "DELETE FROM team_messages AS m USING team_threads AS t, scopes AS s, scopes AS p
         WHERE m.tenant = $1 AND t.tenant = $1 AND s.tenant = $1 AND p.tenant = $1
           AND t.id = m.thread AND s.id = t.scope AND p.id = coalesce(s.parent, s.id)
           AND m.sent_at <= now() - make_interval(days => p.keep_chat_days)",
        "DELETE FROM past_logs AS l USING past_games AS g, scopes AS s, scopes AS p
         WHERE l.tenant = $1 AND g.tenant = $1 AND s.tenant = $1 AND p.tenant = $1
           AND g.id = l.past AND s.id = g.scope AND p.id = coalesce(s.parent, s.id)
           AND g.ended_at <= now() - make_interval(days => p.keep_games_days)",
    ] {
        let done = sqlx::query(query).bind(tenant.as_str());
        deleted += done.execute(&mut **tx).await?.rows_affected();
    }
    Ok(deleted)
}

/// Deletes what's too old in an instance, and packs nobody uses any more.
pub(crate) async fn tidy(state: &AppState) -> Result<(), sqlx::Error> {
    let tenant = &state.tenant.id;
    let keeping = Keeping::from(state.tenant.settings.rooms);
    let Swept { rooms, others } = sweep(&state.db, tenant, keeping).await?;
    if rooms + others > 0 {
        tracing::info!(%tenant, rooms, others, "deleted what was too old to keep");
    }
    // Nobody waits on it, so a room still opens if it fails.
    if let Err(error) = packs::sweep(&state.db, tenant, keeping.rooms).await {
        tracing::warn!(%error, "packs nobody uses can't be deleted");
    }
    Ok(())
}

/// Does that every hour, until the server stops.
pub(crate) async fn tidy_forever(state: AppState) {
    let mut every = tokio::time::interval(EVERY);
    loop {
        every.tick().await;
        if let Err(error) = tidy(&state).await {
            tracing::warn!(%error, "what's too old to keep can't be deleted");
        }
    }
}
