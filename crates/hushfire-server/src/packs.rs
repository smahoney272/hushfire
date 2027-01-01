//! Packs that aren't built in, stored by fingerprint, and the catalog they make with those that are
//! ([ADR 0099](../../../docs/adr/0099-storing-packs.md)).

pub(crate) mod art;
pub mod asking;
mod licences;
pub(crate) mod making;
pub mod protocol;
pub mod publishers;
pub mod report;
pub mod requests;
pub mod taking;

use std::collections::BTreeMap;
use std::io::Cursor;
use std::sync::{Arc, PoisonError, RwLock};

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS};
use axum::response::{IntoResponse, Response};
use hushfire_board::catalog::{self, Catalog, Entry, InstallError};
use hushfire_board::check::{self, Checked, Refused};
use hushfire_board::words::PackWords;
use hushfire_packs::{Limits, ReadError, read_zip};
use sqlx::PgPool;
use tokio::sync::Semaphore;
use uuid::Uuid;

use self::art::Picture;
use crate::AppState;
use crate::db::{self, TenantTx};
use crate::spaces::SpaceId;
use crate::tenant::TenantId;

pub use licences::{Licences, NotALicence};

/// The largest zip that can be uploaded, in bytes: the most a pack may hold, and room for the zip's own list.
pub const MOST_UPLOADED: usize = 9 * 1024 * 1024;
/// How many packs this server compiles at once. Others wait their turn.
const AT_ONCE: usize = 2;
/// How many spaces' catalogs this server keeps, so it doesn't make each again for every room.
const MOST_KEPT: usize = 50;

/// Why the catalog couldn't be read.
#[derive(Debug, thiserror::Error)]
pub enum PacksError {
    /// The database failed.
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    /// A pack built in, or stored, couldn't be read.
    #[error(transparent)]
    BuiltIn(#[from] InstallError),
    /// Checking one stopped before it was done.
    #[error("checking a pack stopped: {0}")]
    Checking(String),
}

/// The fingerprints of the packs installed, in order: the instance's, then a space's.
type Installed = Vec<String>;

/// What `[packs]` in the instance file says of the packs that can be installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackRules {
    /// The licences they can have.
    pub licences: Licences,
    /// Whether spaces have packs of their own.
    pub in_spaces: bool,
    /// Whether people can publish setups for everyone.
    pub published_setups: bool,
}

impl Default for PackRules {
    fn default() -> Self {
        Self {
            licences: Licences::default(),
            in_spaces: true,
            published_setups: true,
        }
    }
}

/// A catalog, and what was installed when it was made.
#[derive(Debug)]
struct Made {
    from: Installed,
    catalog: Arc<Catalog>,
}

/// One tenant's packs. Clones share what they last read.
#[derive(Debug, Clone)]
pub struct Packs {
    db: PgPool,
    tenant: TenantId,
    /// The catalog made from what was last found installed.
    made: Arc<RwLock<Option<Made>>>,
    /// The same for the spaces that have packs of their own.
    in_spaces: Arc<RwLock<BTreeMap<SpaceId, Made>>>,
    rules: PackRules,
    checking: Arc<Semaphore>,
}

impl Packs {
    /// The packs of `tenant`. Nothing is read yet.
    #[must_use]
    pub fn new(db: PgPool, tenant: TenantId) -> Self {
        Self {
            db,
            tenant,
            made: Arc::default(),
            in_spaces: Arc::default(),
            rules: PackRules::default(),
            checking: Arc::new(Semaphore::new(AT_ONCE)),
        }
    }

    /// Installs packs by these rules from now on.
    pub fn follow(&mut self, rules: PackRules) {
        self.rules = rules;
    }

    /// Whether spaces have packs of their own here.
    #[must_use]
    pub const fn are_in_spaces(&self) -> bool {
        self.rules.in_spaces
    }

    /// Whether people can publish setups for everyone.
    #[must_use]
    pub const fn publishes_setups(&self) -> bool {
        self.rules.published_setups
    }

    /// Checks a pack in a zip against what's installed now, for the whole instance or for one space. Nothing is
    /// kept. The first error is why the file can't be read as a pack at all.
    ///
    /// # Errors
    ///
    /// Returns a [`PacksError`] if it can't be checked.
    pub async fn check(
        &self,
        zip: Bytes,
        space: Option<SpaceId>,
    ) -> Result<Result<Checked, ReadError>, PacksError> {
        let checked = self.check_whole(zip, space).await?;
        Ok(checked.map(|(checked, _)| checked))
    }

    /// The same, with the pictures in the zip.
    ///
    /// # Errors
    ///
    /// Returns a [`PacksError`] if it can't be checked.
    pub(crate) async fn check_whole(
        &self,
        zip: Bytes,
        space: Option<SpaceId>,
    ) -> Result<Result<(Checked, Vec<Picture>), ReadError>, PacksError> {
        let everywhere = self.catalog().await?;
        let catalog = self.catalog_in(space).await?;
        let licences = self.rules.licences.clone();
        let stopped = |error: &dyn std::fmt::Display| PacksError::Checking(error.to_string());
        let turn = self.checking.acquire().await.map_err(|e| stopped(&e))?;
        // Compiling keeps a thread busy, so it isn't one that answers players.
        let checked = tokio::task::spawn_blocking(move || {
            let files = read_zip(Cursor::new(zip), &Limits::default())?;
            let mut checked = check::check(&files, &catalog, licences.ids());
            if space.is_some() {
                keep_apart(&mut checked, &everywhere);
            }
            let pictures = art::pictures_in(files, &checked);
            Ok((checked, pictures))
        });
        let mut checked = checked.await.map_err(|error| stopped(&error))?;
        drop(turn);
        if let Ok((found, _)) = &mut checked
            && let Some(pack) = &found.pack
        {
            let mut tx = db::begin(&self.db, &self.tenant).await?;
            if taking::is_taken(&mut tx, &self.tenant, pack.fingerprint.as_str()).await? {
                found.refused = Some(Refused::TakenDown);
            }
            tx.commit().await?;
        }
        Ok(checked)
    }

    /// Checks a stored pack against what's installed now for the whole instance, or for one space.
    ///
    /// # Errors
    ///
    /// Returns a [`PacksError`] if it can't be checked, or this version can't play it.
    pub async fn check_stored(
        &self,
        fingerprint: &str,
        document: &str,
        space: Option<SpaceId>,
    ) -> Result<Checked, PacksError> {
        let catalog = self.catalog_in(space).await?;
        let licences = self.rules.licences.ids();
        let mut checked = check::check_stored(fingerprint, document, &catalog, licences)?;
        if space.is_some() {
            keep_apart(&mut checked, &*self.catalog().await?);
        }
        Ok(checked)
    }

    /// Every game that can be played anywhere now. It's made again only when what's installed has changed, and
    /// whoever has an earlier one keeps it as it was. A stored pack this version can't play is left
    /// out, and the log says so.
    ///
    /// # Errors
    ///
    /// Returns a [`PacksError`] if they can't be read.
    pub async fn catalog(&self) -> Result<Arc<Catalog>, PacksError> {
        let mut tx = db::begin(&self.db, &self.tenant).await?;
        let installed = everywhere(&mut tx, &self.tenant).await?;
        if let Some(made) = self.made_from(&installed) {
            tx.commit().await?;
            return Ok(made);
        }
        let documents = documents(&mut tx, &self.tenant, &installed).await?;
        tx.commit().await?;
        let made = Made {
            catalog: Arc::new(with(catalog::built_in()?, &documents)),
            from: installed,
        };
        let catalog = Arc::clone(&made.catalog);
        *self.made.write().unwrap_or_else(PoisonError::into_inner) = Some(made);
        Ok(catalog)
    }

    /// The same with a space's own packs, if it's in one and spaces have them here. The instance's come first:
    /// one of the space's with the name of a pack or a game it has since installed is left out.
    ///
    /// # Errors
    ///
    /// Returns a [`PacksError`] if they can't be read.
    pub async fn catalog_in(&self, space: Option<SpaceId>) -> Result<Arc<Catalog>, PacksError> {
        let base = self.catalog().await?;
        let Some(space) = space.filter(|_| self.rules.in_spaces) else {
            return Ok(base);
        };
        let mut tx = db::begin(&self.db, &self.tenant).await?;
        let own = of_space(&mut tx, &self.tenant, space).await?;
        if own.is_empty() {
            tx.commit().await?;
            return Ok(base);
        }
        let mut from = everywhere(&mut tx, &self.tenant).await?;
        from.extend(own.iter().cloned());
        if let Some(made) = self.made_in(space, &from) {
            tx.commit().await?;
            return Ok(made);
        }
        let documents = documents(&mut tx, &self.tenant, &own).await?;
        tx.commit().await?;
        let catalog = Arc::new(with(&base, &documents));
        let made = Made {
            from,
            catalog: Arc::clone(&catalog),
        };
        self.keep(space, made);
        Ok(catalog)
    }

    /// Keeps a space's catalog, in place of the others' if there are too many.
    fn keep(&self, space: SpaceId, made: Made) {
        let mut kept = self
            .in_spaces
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        if kept.len() >= MOST_KEPT {
            kept.clear();
        }
        kept.insert(space, made);
    }

    fn made_from(&self, installed: &Installed) -> Option<Arc<Catalog>> {
        let made = self.made.read().unwrap_or_else(PoisonError::into_inner);
        made.as_ref()?.if_from(installed)
    }

    fn made_in(&self, space: SpaceId, installed: &Installed) -> Option<Arc<Catalog>> {
        let made = self
            .in_spaces
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        made.get(&space)?.if_from(installed)
    }

    /// A game as an earlier version of its pack has it, if that's kept and this server can still play it.
    ///
    /// # Errors
    ///
    /// Returns a [`PacksError`] if it can't be read.
    pub async fn version(
        &self,
        fingerprint: &str,
        game: &str,
    ) -> Result<Option<Entry>, PacksError> {
        let Some(document) = read(&self.db, &self.tenant, fingerprint).await? else {
            return Ok(None);
        };
        let documents = [(fingerprint.to_owned(), document)];
        Ok(with(&Catalog::default(), &documents).find(game).cloned())
    }

    /// A space's own packs and nothing else, whether or not they can be played there now.
    ///
    /// # Errors
    ///
    /// Returns a [`PacksError`] if they can't be read.
    pub async fn own(&self, space: SpaceId) -> Result<Catalog, PacksError> {
        let mut tx = db::begin(&self.db, &self.tenant).await?;
        let own = of_space(&mut tx, &self.tenant, space).await?;
        let documents = documents(&mut tx, &self.tenant, &own).await?;
        tx.commit().await?;
        Ok(with(&Catalog::default(), &documents))
    }

    /// The catalog this server last made, or the games built in if it has made none: for telling the app
    /// while the database is down too.
    ///
    /// # Errors
    ///
    /// Returns an [`InstallError`] if the packs built in can't be read.
    pub fn last_read(&self) -> Result<Arc<Catalog>, InstallError> {
        let made = self.made.read().unwrap_or_else(PoisonError::into_inner);
        match made.as_ref() {
            Some(made) => Ok(Arc::clone(&made.catalog)),
            None => Ok(Arc::new(catalog::built_in()?.clone())),
        }
    }
}

impl Made {
    /// The catalog, if it's of exactly these.
    fn if_from(&self, installed: &Installed) -> Option<Arc<Catalog>> {
        (self.from == *installed).then(|| Arc::clone(&self.catalog))
    }
}

/// Refuses a space's pack with the id of one the whole instance has, which a space can't change.
fn keep_apart(checked: &mut Checked, everywhere: &Catalog) {
    let theirs = checked.pack.as_deref().map(|new| &new.pack.id);
    if theirs.is_some_and(|id| everywhere.pack(id).is_some()) {
        checked.refused = Some(Refused::NameTaken);
    }
}

/// A catalog with these stored packs too.
fn with(base: &Catalog, documents: &[(String, String)]) -> Catalog {
    let mut catalog = base.clone();
    for (fingerprint, document) in documents {
        if let Err(error) = catalog.add_stored(fingerprint, document) {
            tracing::error!(%error, %fingerprint, "an installed pack can't be played");
        }
    }
    catalog
}

/// The packs installed for the whole instance.
async fn everywhere(tx: &mut TenantTx, tenant: &TenantId) -> Result<Installed, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT fingerprint FROM installed_packs WHERE tenant = $1 ORDER BY fingerprint",
    )
    .bind(tenant.as_str())
    .fetch_all(&mut **tx)
    .await
}

/// A space's own packs.
async fn of_space(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
) -> Result<Installed, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT fingerprint FROM space_packs WHERE tenant = $1 AND scope = $2 ORDER BY fingerprint",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .fetch_all(&mut **tx)
    .await
}

/// The documents with these fingerprints, each with its own.
async fn documents(
    tx: &mut TenantTx,
    tenant: &TenantId,
    fingerprints: &Installed,
) -> Result<Vec<(String, String)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT fingerprint, document FROM packs WHERE tenant = $1 AND fingerprint = ANY($2)
         ORDER BY fingerprint",
    )
    .bind(tenant.as_str())
    .bind(fingerprints)
    .fetch_all(&mut **tx)
    .await
}

/// Lets one change be made at a time, so that nothing is marked as unused while it's being installed.
async fn lock(tx: &mut TenantTx, tenant: &TenantId) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('hushfire.installing:' || $1, 0))")
        .bind(tenant.as_str())
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Stores a game's pack.
async fn store(tx: &mut TenantTx, tenant: &TenantId, game: &Entry) -> Result<(), sqlx::Error> {
    let compiled = game.compiled();
    sqlx::query(
        // One taken down since it was checked isn't stored, and so can't be installed.
        "INSERT INTO packs (tenant, fingerprint, document, unused_since)
         SELECT $1, $2, $3, NULL WHERE NOT EXISTS (
             SELECT 1 FROM taken_packs WHERE tenant = $1 AND fingerprint = $2)
         ON CONFLICT (tenant, fingerprint) DO UPDATE SET unused_since = NULL
             WHERE packs.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(compiled.fingerprint.as_str())
    .bind(&compiled.json)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Stores a game's pack and plays every new game of it with this version, in place of any other. Whoever
/// calls this has made sure it may be installed, and that the catalog takes it.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn install(
    tx: &mut TenantTx,
    tenant: &TenantId,
    game: &Entry,
) -> Result<(), sqlx::Error> {
    lock(tx, tenant).await?;
    store(tx, tenant, game).await?;
    let compiled = game.compiled();
    sqlx::query(
        "INSERT INTO installed_packs (tenant, pack, fingerprint) VALUES ($1, $2, $3)
         ON CONFLICT (tenant, pack) DO UPDATE SET fingerprint = excluded.fingerprint
             WHERE installed_packs.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(compiled.pack.id.as_str())
    .bind(compiled.fingerprint.as_str())
    .execute(&mut **tx)
    .await?;
    mark_unused(tx, tenant).await
}

/// The same for new games in one space and its groups, added `by` someone there who may have gone since.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn install_in(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (space, by): (SpaceId, Option<Uuid>),
    game: &Entry,
) -> Result<(), sqlx::Error> {
    lock(tx, tenant).await?;
    store(tx, tenant, game).await?;
    let compiled = game.compiled();
    sqlx::query(
        "INSERT INTO space_packs (tenant, scope, pack, fingerprint, added_by)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (tenant, scope, pack) DO UPDATE
             SET fingerprint = excluded.fingerprint, added_by = excluded.added_by,
                 refused_because = NULL
             WHERE space_packs.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(compiled.pack.id.as_str())
    .bind(compiled.fingerprint.as_str())
    .bind(by)
    .execute(&mut **tx)
    .await?;
    mark_unused(tx, tenant).await
}

/// Stops offering a pack. What's stored of it stays for the rooms that played it, until [`sweep`]. Says
/// whether it was installed.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn uninstall(
    tx: &mut TenantTx,
    tenant: &TenantId,
    pack: &str,
) -> Result<bool, sqlx::Error> {
    lock(tx, tenant).await?;
    let gone = sqlx::query("DELETE FROM installed_packs WHERE tenant = $1 AND pack = $2")
        .bind(tenant.as_str())
        .bind(pack)
        .execute(&mut **tx)
        .await?;
    mark_unused(tx, tenant).await?;
    Ok(gone.rows_affected() > 0)
}

/// The same for a space's own pack.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn uninstall_in(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
    pack: &str,
) -> Result<bool, sqlx::Error> {
    lock(tx, tenant).await?;
    let gone =
        sqlx::query("DELETE FROM space_packs WHERE tenant = $1 AND scope = $2 AND pack = $3")
            .bind(tenant.as_str())
            .bind(space.0)
            .bind(pack)
            .execute(&mut **tx)
            .await?;
    mark_unused(tx, tenant).await?;
    Ok(gone.rows_affected() > 0)
}

/// Marks the packs that nobody has installed and no room plays any more, from when it's first seen: a space's go
/// with it.
async fn mark_unused(tx: &mut TenantTx, tenant: &TenantId) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE packs AS p SET unused_since = now()
         WHERE p.tenant = $1 AND p.unused_since IS NULL
           AND NOT EXISTS (SELECT 1 FROM installed_packs AS i
                           WHERE i.tenant = $1 AND i.fingerprint = p.fingerprint)
           AND NOT EXISTS (SELECT 1 FROM space_packs AS s
                           WHERE s.tenant = $1 AND s.fingerprint = p.fingerprint)
           AND NOT EXISTS (SELECT 1 FROM space_pack_requests AS q
                           WHERE q.tenant = $1 AND q.fingerprint = p.fingerprint)
           AND NOT EXISTS (SELECT 1 FROM rooms AS r
                           WHERE r.tenant = $1 AND r.pack = p.fingerprint)",
    )
    .bind(tenant.as_str())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Deletes the packs nothing has used for longer than rooms are kept. Returns how many.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn sweep(db: &PgPool, tenant: &TenantId, keep_days: u16) -> Result<u64, sqlx::Error> {
    let mut tx = db::begin(db, tenant).await?;
    lock(&mut tx, tenant).await?;
    mark_unused(&mut tx, tenant).await?;
    let gone = sqlx::query(
        "DELETE FROM packs WHERE tenant = $1 AND unused_since < now() - make_interval(days => $2)",
    )
    .bind(tenant.as_str())
    .bind(i32::from(keep_days))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(gone.rows_affected())
}

/// `GET /api/packs/{fingerprint}`: a stored pack, as it was compiled. Anyone may read one, as anyone at a
/// table can read its roles. What's at an address never changes, so browsers keep it.
///
/// # Errors
///
/// Answers `404` if there's no such pack, and `503` if it can't be read.
pub async fn pack(
    State(state): State<AppState>,
    Path(fingerprint): Path<String>,
) -> Result<Response, StatusCode> {
    let document = found(&state, &fingerprint).await?;
    let headers = [
        (CONTENT_TYPE, "application/json"),
        (CACHE_CONTROL, "public, max-age=31536000, immutable"),
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ];
    Ok((headers, document).into_response())
}

/// `GET /api/packs/{fingerprint}/words`: what a screen needs to word and lay out a stored pack's games, and
/// none of its rules. A later version of the server may say more, so browsers keep it only for a while.
///
/// # Errors
///
/// Answers `404` if there's no such pack, or this version can't play it, and `503` if it can't be read.
pub async fn words(
    State(state): State<AppState>,
    Path(fingerprint): Path<String>,
) -> Result<Response, StatusCode> {
    let document = found(&state, &fingerprint).await?;
    let words = PackWords::read(&fingerprint, &document).map_err(|error| {
        tracing::error!(%error, %fingerprint, "a stored pack can't be worded");
        StatusCode::NOT_FOUND
    })?;
    Ok(([(CACHE_CONTROL, "public, max-age=3600")], Json(words)).into_response())
}

async fn found(state: &AppState, fingerprint: &str) -> Result<String, StatusCode> {
    let found = read(&state.db, &state.tenant.id, fingerprint).await;
    found
        .map_err(|error| {
            tracing::error!(%error, "a pack can't be read");
            StatusCode::SERVICE_UNAVAILABLE
        })?
        .ok_or(StatusCode::NOT_FOUND)
}

async fn read(
    db: &PgPool,
    tenant: &TenantId,
    fingerprint: &str,
) -> Result<Option<String>, sqlx::Error> {
    let mut tx = db::begin(db, tenant).await?;
    let document =
        sqlx::query_scalar("SELECT document FROM packs WHERE tenant = $1 AND fingerprint = $2")
            .bind(tenant.as_str())
            .bind(fingerprint)
            .fetch_optional(&mut *tx)
            .await?;
    tx.commit().await?;
    Ok(document)
}
