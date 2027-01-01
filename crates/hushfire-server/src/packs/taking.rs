//! Reporting a pack and taking one down ([ADR 0100](../../../../docs/adr/0100-installing-packs.md)).

use hushfire_board::catalog::{Catalog, Entry};
use serde_json::{Value, json};
use uuid::Uuid;

use super::{lock, mark_unused};
use crate::db::TenantTx;
use crate::moderation::audit::{NewEntry, log};
use crate::moderation::store::Tx;
use crate::moderation::{Actor, Audited, Scope};
use crate::tenant::TenantId;

/// The most bytes of a pack's words that a report keeps.
const MOST_KEPT: usize = 100 * 1024;

/// What a report about a pack keeps, and who added it.
#[derive(Debug)]
pub struct Reported {
    /// What the pack was and what it said.
    pub evidence: Value,
    /// Who added it for a space, if they did and are still here.
    pub added_by: Option<Uuid>,
}

/// What to keep with a report about a stored pack. The pack itself may go before anyone reads the report.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn reported(
    tx: &mut TenantTx,
    tenant: &TenantId,
    fingerprint: &str,
) -> Result<Option<Reported>, sqlx::Error> {
    let found: Option<(String, Option<Uuid>)> = sqlx::query_as(
        "SELECT p.document, (
             SELECT s.added_by FROM space_packs AS s
             WHERE s.tenant = $1 AND s.fingerprint = p.fingerprint AND s.added_by IS NOT NULL
             ORDER BY s.scope LIMIT 1)
         FROM packs AS p WHERE p.tenant = $1 AND p.fingerprint = $2",
    )
    .bind(tenant.as_str())
    .bind(fingerprint)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(found.map(|(document, added_by)| Reported {
        evidence: kept(fingerprint, &document),
        added_by,
    }))
}

fn kept(fingerprint: &str, document: &str) -> Value {
    let compiled = match Catalog::default().add_stored(fingerprint, document) {
        Ok(compiled) => compiled,
        Err(error) => {
            tracing::error!(%error, %fingerprint, "a reported pack can't be read");
            return json!({ "fingerprint": fingerprint });
        }
    };
    let pack = &compiled.pack;
    let mut words = String::new();
    let mut whole = true;
    for (language, messages) in &pack.text {
        for message in messages.values() {
            let line = format!("[{language}] {message}\n");
            whole &= words.len() + line.len() <= MOST_KEPT;
            if whole {
                words.push_str(&line);
            }
        }
    }
    json!({
        "fingerprint": fingerprint,
        "id": pack.id.as_str(),
        "version": pack.version.to_string(),
        "licence": pack.licence.to_string(),
        "words": words,
        "whole": whole,
    })
}

/// The pack a case is about, if it can still be taken down.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn to_take(
    tx: &mut TenantTx,
    tenant: &TenantId,
    case: Uuid,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT r.about_id FROM reports AS r
         WHERE r.tenant = $1 AND r.id = $2 AND r.about = 'pack' AND NOT EXISTS (
             SELECT 1 FROM taken_packs AS t WHERE t.tenant = $1 AND t.fingerprint = r.about_id)",
    )
    .bind(tenant.as_str())
    .bind(case)
    .fetch_optional(&mut **tx)
    .await
}

/// Whether this version was taken down.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(super) async fn is_taken(
    tx: &mut TenantTx,
    tenant: &TenantId,
    fingerprint: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM taken_packs WHERE tenant = $1 AND fingerprint = $2)",
    )
    .bind(tenant.as_str())
    .bind(fingerprint)
    .fetch_one(&mut **tx)
    .await
}

/// Takes a pack down everywhere: nobody can play a new game of it, fetch it or add it again. Each space that had
/// added it, or asked for it, can read so in its log. Returns the rooms that may have been going to play it.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn take_down(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (fingerprint, action): (&str, Uuid),
    by: Actor,
    reason: &str,
) -> Result<Vec<String>, sqlx::Error> {
    lock(tx, tenant).await?;
    sqlx::query("INSERT INTO taken_packs (tenant, fingerprint, action) VALUES ($1, $2, $3)")
        .bind(tenant.as_str())
        .bind(fingerprint)
        .bind(action)
        .execute(&mut **tx)
        .await?;
    sqlx::query("DELETE FROM installed_packs WHERE tenant = $1 AND fingerprint = $2")
        .bind(tenant.as_str())
        .bind(fingerprint)
        .execute(&mut **tx)
        .await?;
    let spaces: Vec<(Uuid, String)> = sqlx::query_as(
        "DELETE FROM space_packs WHERE tenant = $1 AND fingerprint = $2 RETURNING scope, pack",
    )
    .bind(tenant.as_str())
    .bind(fingerprint)
    .fetch_all(&mut **tx)
    .await?;
    let asking: Vec<(Uuid, String)> = sqlx::query_as(
        "DELETE FROM space_pack_requests WHERE tenant = $1 AND fingerprint = $2 RETURNING scope, pack",
    )
    .bind(tenant.as_str())
    .bind(fingerprint)
    .fetch_all(&mut **tx)
    .await?;
    let had = spaces.into_iter().map(|had| (had, Audited::PackRemoved));
    let asked = asking.into_iter().map(|had| (had, Audited::PackRefused));
    for ((space, pack), action) in had.chain(asked) {
        let entry = NewEntry {
            scope: Scope::Space(space.to_string()),
            by,
            action,
            target: None,
            thing: Some(pack),
            before: None,
            after: None,
            reason: Some(reason.to_owned()),
            report: None,
        };
        log(tx, tenant, &entry).await?;
    }
    let document: Option<String> = sqlx::query_scalar(
        "DELETE FROM packs WHERE tenant = $1 AND fingerprint = $2 RETURNING document",
    )
    .bind(tenant.as_str())
    .bind(fingerprint)
    .fetch_optional(&mut **tx)
    .await?;
    mark_unused(tx, tenant).await?;
    let mut alone = Catalog::default();
    // One this version can't read has no games here.
    let _ = document.map(|document| alone.add_stored(fingerprint, &document));
    let games: Vec<&str> = alone.games().map(Entry::id).collect();
    sqlx::query_scalar("SELECT id FROM rooms WHERE tenant = $1 AND plays = ANY($2)")
        .bind(tenant.as_str())
        .bind(games)
        .fetch_all(&mut **tx)
        .await
}

/// Lets the pack an action took down be added again, now that it's been undone. It doesn't put it back.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn allow_again(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    action: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM taken_packs WHERE tenant = $1 AND action = $2")
        .bind(tenant.as_str())
        .bind(action)
        .execute(&mut **tx)
        .await?;
    Ok(())
}
