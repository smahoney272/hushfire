//! Which games people can start here: those the instance file enables and those of the packs an operator has
//! installed, less any an operator has turned off in the console
//! ([instances.md section 5](../../../docs/design/instances.md#5-the-operator-console)).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, PoisonError, RwLock};

use hushfire_board::catalog::{Catalog, Entry};
use hushfire_board::words::fetched_by;
use sqlx::PgPool;
use uuid::Uuid;

use crate::db::{self, TenantTx};
use crate::moderation::audit::{NewEntry, log};
use crate::moderation::{Actor, Audited, Role, Scope, Someone};
use crate::packs::{Packs, PacksError};
use crate::spaces::SpaceId;
use crate::tenant::TenantId;

/// Why the games couldn't be read or changed.
#[derive(Debug, thiserror::Error)]
pub enum GamesError {
    /// The database failed.
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    /// The packs couldn't be read.
    #[error(transparent)]
    Packs(#[from] PacksError),
}

/// Why the games weren't changed.
#[derive(Debug, thiserror::Error)]
pub enum ChangeGames {
    /// There'd be nothing to play.
    #[error("at least one game has to be offered")]
    NoGames,
    /// The instance doesn't have one of them.
    #[error("the instance doesn't have that game")]
    NotEnabled,
    /// They couldn't be read or written.
    #[error(transparent)]
    Games(#[from] GamesError),
}

impl From<sqlx::Error> for ChangeGames {
    fn from(error: sqlx::Error) -> Self {
        Self::Games(error.into())
    }
}

/// One tenant's games. Clones share what they last read.
#[derive(Debug, Clone)]
pub struct Games {
    db: PgPool,
    tenant: TenantId,
    packs: Packs,
    /// What the instance file enables, as it says it.
    file: Arc<[String]>,
    off: Arc<RwLock<BTreeSet<String>>>,
}

impl Games {
    /// The games of `tenant`, from its `packs`, whose instance file enables `file`. Nothing is read yet.
    #[must_use]
    pub fn new(db: PgPool, tenant: TenantId, packs: Packs, file: &[String]) -> Self {
        Self {
            db,
            tenant,
            packs,
            file: file.into(),
            off: Arc::default(),
        }
    }

    /// The same games, from `packs`.
    #[must_use]
    pub fn with_packs(self, packs: Packs) -> Self {
        Self { packs, ..self }
    }

    /// Every game the file allows, by id, in its order, then those of installed packs.
    ///
    /// # Errors
    ///
    /// Returns a [`GamesError`] if the packs can't be read.
    pub async fn enabled(&self) -> Result<Vec<String>, GamesError> {
        Ok(self.enabled_in(&*self.packs.catalog().await?))
    }

    fn enabled_in(&self, catalog: &Catalog) -> Vec<String> {
        let games = self.allowed(catalog).into_iter();
        games.map(|game| game.id().to_owned()).collect()
    }

    /// The games the file allows, then those of the packs an operator has installed (ADR 0100).
    fn allowed<'c>(&self, catalog: &'c Catalog) -> Vec<&'c Entry> {
        let mut games = catalog.offered(&self.file);
        for game in catalog.games() {
            let has = games.iter().any(|allowed| allowed.id() == game.id());
            if !has && fetched_by(game.compiled()).is_some() {
                games.push(game);
            }
        }
        games
    }

    /// The games people can start now, by id, read from the database.
    ///
    /// # Errors
    ///
    /// Returns a [`GamesError`] if they can't be read.
    pub async fn offered(&self) -> Result<Vec<String>, GamesError> {
        self.offered_in(None).await
    }

    /// The same with those of a space's own packs, last, if it's in one.
    ///
    /// # Errors
    ///
    /// Returns a [`GamesError`] if they can't be read.
    pub async fn offered_in(&self, space: Option<SpaceId>) -> Result<Vec<String>, GamesError> {
        let enabled = self.enabled_in(&*self.packs.catalog_in(space).await?);
        let mut tx = db::begin(&self.db, &self.tenant).await?;
        let off = turned_off(&mut tx, &self.tenant).await?;
        tx.commit().await?;
        let offered = left(enabled, &off);
        self.publish(off);
        Ok(offered)
    }

    /// The games a space has besides everyone's, and the fingerprints their packs are fetched by.
    ///
    /// # Errors
    ///
    /// Returns a [`GamesError`] if they can't be read.
    pub async fn own(&self, space: SpaceId) -> Result<(Vec<String>, Vec<String>), GamesError> {
        let everyones = self.offered().await?;
        let mut games = self.offered_in(Some(space)).await?;
        games.retain(|game| !everyones.contains(game));
        let catalog = self.packs.catalog_in(Some(space)).await?;
        let packs = games.iter().filter_map(|id| catalog.find(id));
        let packs: BTreeSet<_> = packs.filter_map(|g| fetched_by(g.compiled())).collect();
        Ok((games, packs.into_iter().collect()))
    }

    /// What `content.enabled_games` amounts to, as this server last read it: for telling the app,
    /// while the database is down too. Nothing is decided by it.
    #[must_use]
    pub fn last_read(&self) -> Vec<String> {
        let off = self.off.read().unwrap_or_else(PoisonError::into_inner);
        match self.packs.last_read() {
            Ok(catalog) if !off.is_empty() || !self.packs().is_empty() => {
                left(self.enabled_in(&catalog), &off)
            }
            _ => self.file.to_vec(),
        }
    }

    /// The fingerprints of the packs of the games allowed, as this server last read them, but for packs that
    /// come with the app.
    #[must_use]
    pub fn packs(&self) -> Vec<String> {
        let Ok(catalog) = self.packs.last_read() else {
            return Vec::new();
        };
        let games = self.allowed(&catalog).into_iter();
        let packs: BTreeSet<_> = games.filter_map(|g| fetched_by(g.compiled())).collect();
        packs.into_iter().collect()
    }

    /// Offers each of these games or stops, for the instance operator `by`. Whether they are one is
    /// for whoever calls this to check. Games it doesn't name stay as they are.
    ///
    /// # Errors
    ///
    /// Returns a [`ChangeGames`], having changed nothing.
    pub async fn change(
        &self,
        by: Uuid,
        changes: &BTreeMap<String, bool>,
    ) -> Result<(), ChangeGames> {
        let enabled = self.enabled().await?;
        if !changes.keys().all(|game| enabled.contains(game)) {
            return Err(ChangeGames::NotEnabled);
        }
        let mut tx = db::begin(&self.db, &self.tenant).await?;
        // One change at a time, so two operators can't each turn off what the other leaves on.
        sqlx::query(
            "SELECT pg_advisory_xact_lock(hashtextextended('hushfire.game-offers:' || $1, 0))",
        )
        .bind(self.tenant.as_str())
        .execute(&mut *tx)
        .await?;
        let mut off = turned_off(&mut tx, &self.tenant).await?;
        for (game, &offered) in changes {
            if offered != off.contains(game) {
                continue;
            }
            if offered {
                off.remove(game);
            } else {
                off.insert(game.clone());
            }
            set(&mut tx, &self.tenant, by, game, offered).await?;
        }
        if enabled.iter().all(|game| off.contains(game)) {
            return Err(ChangeGames::NoGames);
        }
        tx.commit().await?;
        self.publish(off);
        Ok(())
    }

    fn publish(&self, off: BTreeSet<String>) {
        *self.off.write().unwrap_or_else(PoisonError::into_inner) = off;
    }
}

/// The enabled games that aren't turned off. If a change to the file leaves none, they all are
/// offered: the file has the last word on what an instance is for.
fn left(enabled: Vec<String>, off: &BTreeSet<String>) -> Vec<String> {
    if enabled.iter().all(|game| off.contains(game)) {
        return enabled;
    }
    enabled.into_iter().filter(|g| !off.contains(g)).collect()
}

async fn turned_off(tx: &mut TenantTx, tenant: &TenantId) -> Result<BTreeSet<String>, sqlx::Error> {
    let games: Vec<String> = sqlx::query_scalar("SELECT game FROM games_off WHERE tenant = $1")
        .bind(tenant.as_str())
        .fetch_all(&mut **tx)
        .await?;
    Ok(games.into_iter().collect())
}

/// Writes one change, and that `by` made it in the audit log.
async fn set(
    tx: &mut TenantTx,
    tenant: &TenantId,
    by: Uuid,
    game: &str,
    offered: bool,
) -> Result<(), sqlx::Error> {
    let written = if offered {
        sqlx::query("DELETE FROM games_off WHERE tenant = $1 AND game = $2")
    } else {
        sqlx::query("INSERT INTO games_off (tenant, game) VALUES ($1, $2)")
    };
    written
        .bind(tenant.as_str())
        .bind(game)
        .execute(&mut **tx)
        .await?;
    let entry = NewEntry {
        scope: Scope::Instance,
        by: Actor::Person(Someone::Account(by), Role::Operator),
        action: Audited::GameChanged,
        target: None,
        thing: Some(game.to_owned()),
        before: Some(serde_json::json!({ "offered": !offered })),
        after: Some(serde_json::json!({ "offered": offered })),
        reason: None,
        report: None,
    };
    log(tx, tenant, &entry).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_games_off_never_leaves_none() {
        let off = |games: &[&str]| games.iter().map(|&g| g.to_owned()).collect();
        let enabled = || vec!["werewolf".to_owned(), "low-tide".to_owned()];
        assert_eq!(left(enabled(), &off(&[])), enabled());
        assert_eq!(left(enabled(), &off(&["werewolf"])), ["low-tide"]);
        assert_eq!(left(enabled(), &off(&["mistfall"])), enabled());
        // The file used to enable another.
        assert_eq!(left(enabled(), &off(&["werewolf", "low-tide"])), enabled());
    }
}
