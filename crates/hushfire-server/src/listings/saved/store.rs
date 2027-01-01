//! Saved searches in the database.

use sqlx::types::Json;
use uuid::Uuid;

use crate::account::secret::Token;
use crate::db::TenantTx;
use crate::listings::protocol::Wanted;
use crate::tenant::TenantId;

/// One of them, with when its owner last looked in microseconds since 1970.
#[derive(Debug, sqlx::FromRow)]
pub(super) struct Row {
    pub(super) id: Uuid,
    pub(super) account: Uuid,
    pub(super) name: String,
    pub(super) wanted: Json<Wanted>,
    pub(super) utc_offset: i16,
    pub(super) seen_at: i64,
    pub(super) linked: bool,
    pub(super) tells: bool,
}

/// Those an account saved, by name, the one a calendar link is for, or all that tell of new games.
pub(super) enum Which<'a> {
    Of(Uuid),
    Linked(&'a Token),
    /// Everyone's that tell of new games.
    Telling,
}

pub(super) async fn find(
    tx: &mut TenantTx,
    tenant: &TenantId,
    which: Which<'_>,
) -> Result<Vec<Row>, sqlx::Error> {
    let (account, link, telling) = match which {
        Which::Of(account) => (Some(account), None, false),
        Which::Linked(token) => (None, Some(token.hash()), false),
        Which::Telling => (None, None, true),
    };
    sqlx::query_as(
        "SELECT id, account, name, wanted, utc_offset, link_hash IS NOT NULL AS linked, tells,
                (extract(epoch FROM seen_at) * 1000000)::bigint AS seen_at
         FROM saved_searches
         WHERE tenant = $1 AND (account = $2 OR link_hash = $3 OR ($4 AND tells)) ORDER BY lower(name), id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(link)
    .bind(telling)
    .fetch_all(&mut **tx)
    .await
}

/// Saves one, unless the account has `most` already.
pub(super) async fn save(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
    (name, wanted, utc_offset): (&str, &Wanted, i16),
    most: i64,
) -> Result<Option<Uuid>, sqlx::Error> {
    // Two at once would each miss the other. The account's row is locked, so they take turns.
    sqlx::query("SELECT 1 FROM accounts WHERE tenant = $1 AND id = $2 FOR UPDATE")
        .bind(tenant.as_str())
        .bind(account)
        .execute(&mut **tx)
        .await?;
    sqlx::query_scalar(
        "INSERT INTO saved_searches (tenant, account, name, wanted, utc_offset)
         SELECT $1, $2, $3, $4, $5
         WHERE (SELECT count(*) FROM saved_searches WHERE tenant = $1 AND account = $2) < $6
         RETURNING id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(name)
    .bind(Json(wanted))
    .bind(utc_offset)
    .bind(most)
    .fetch_optional(&mut **tx)
    .await
}

/// Something done to one of an account's own.
pub(super) enum Doing<'a> {
    /// They've looked, so nothing is new.
    Seen,
    /// Gives it this calendar link in place of any it had, or takes away the one it has.
    Link(Option<&'a Token>),
    /// Has new games it finds in their news, or not.
    Tell(bool),
    Remove,
}

/// Does something to one, if it's this account's. Returns whether it is.
pub(super) async fn act(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (account, id): (Uuid, Uuid),
    doing: Doing<'_>,
) -> Result<bool, sqlx::Error> {
    let query = match doing {
        Doing::Seen => sqlx::query(
            "UPDATE saved_searches SET seen_at = now()
             WHERE tenant = $1 AND account = $2 AND id = $3",
        ),
        Doing::Link(_) => sqlx::query(
            "UPDATE saved_searches SET link_hash = $4
             WHERE tenant = $1 AND account = $2 AND id = $3",
        ),
        Doing::Tell(_) => sqlx::query(
            "UPDATE saved_searches SET tells = $4
             WHERE tenant = $1 AND account = $2 AND id = $3",
        ),
        Doing::Remove => {
            sqlx::query("DELETE FROM saved_searches WHERE tenant = $1 AND account = $2 AND id = $3")
        }
    };
    let query = query.bind(tenant.as_str()).bind(account).bind(id);
    let query = match doing {
        Doing::Link(token) => query.bind(token.map(Token::hash)),
        Doing::Tell(on) => query.bind(on),
        Doing::Seen | Doing::Remove => query,
    };
    Ok(query.execute(&mut **tx).await?.rows_affected() == 1)
}
