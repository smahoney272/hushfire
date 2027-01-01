//! Friends and tablemates in the database.

use std::collections::BTreeMap;

use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::protocol::Known;
use crate::safety::Tie;
use crate::spaces::SpaceId;
use crate::tenant::TenantId;

type Tx<'a> = Transaction<'a, Postgres>;

/// How an account stands to someone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "kebab-case")]
pub(super) enum State {
    /// It asked them.
    Asked,
    /// They asked it.
    Asking,
    /// They asked, and it said no.
    Declined,
    /// They're friends.
    Friends,
}

/// How two people know each other.
pub(super) async fn tie(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    one: Uuid,
    other: Uuid,
) -> Result<Tie, sqlx::Error> {
    let (friends, share): (bool, bool) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM friends WHERE tenant = $1 AND account = $2 AND friend = $3 AND state = 'friends'),
                EXISTS (SELECT 1 FROM scope_members AS a
                        JOIN scope_members AS b ON b.tenant = $1 AND b.scope = a.scope AND b.account = $3
                        JOIN scopes AS s ON s.tenant = $1 AND s.id = a.scope AND s.kind = 'space'
                        WHERE a.tenant = $1 AND a.account = $2)",
    )
    .bind(tenant.as_str())
    .bind(one)
    .bind(other)
    .fetch_one(&mut **tx)
    .await?;
    Ok(if friends {
        Tie::Friends
    } else if share {
        Tie::ShareSpace
    } else {
        Tie::Strangers
    })
}

/// Locks both accounts, always in the same order, so that what happens between them happens in turn.
pub(crate) async fn lock(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    (one, other): (Uuid, Uuid),
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "SELECT 1 FROM accounts WHERE tenant = $1 AND id IN ($2, $3) ORDER BY id FOR UPDATE",
    )
    .bind(tenant.as_str())
    .bind(one)
    .bind(other)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Those an account stands to in some way: friends by name, and others the latest first.
pub(super) async fn standing(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    state: State,
) -> Result<Vec<Known>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, known_as AS name, extract(epoch FROM since)::bigint AS since FROM friends
         WHERE tenant = $1 AND account = $2 AND state = $3
         ORDER BY CASE WHEN state = 'friends' THEN lower(known_as) END, friends.since DESC, id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(state)
    .fetch_all(&mut **tx)
    .await
}

/// Whom an account played with lately and hasn't asked, been asked by or befriended, the latest first.
pub(super) async fn played(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<(Uuid, Known)>, sqlx::Error> {
    let rows: Vec<(Uuid, Uuid, String, i64)> = sqlx::query_as(
        "SELECT t.mate, t.id, t.known_as, extract(epoch FROM t.played_at)::bigint FROM tablemates AS t
         WHERE t.tenant = $1 AND t.account = $2 AND t.played_at > now() - interval '30 days'
           AND NOT EXISTS (SELECT 1 FROM friends AS f WHERE f.tenant = $1 AND f.account = $2 AND f.friend = t.mate
                                                        AND f.state <> 'declined')
         ORDER BY t.played_at DESC, lower(t.known_as), t.id LIMIT 60",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await?;
    let known = |(mate, id, name, since)| (mate, Known { id, name, since });
    Ok(rows.into_iter().map(known).collect())
}

/// Who one of an account's tablemates is, what they're called, and what they know the account as.
pub(crate) async fn mate(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    id: Uuid,
) -> Result<Option<(Uuid, String, String)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT t.mate, t.known_as, back.known_as FROM tablemates AS t
         JOIN tablemates AS back ON back.tenant = $1 AND back.account = t.mate AND back.mate = t.account
         WHERE t.tenant = $1 AND t.account = $2 AND t.id = $3",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
}

/// What two members of a space are called there.
pub(crate) async fn called(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
    (one, other): (Uuid, Uuid),
) -> Result<Option<(String, String)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT a.name, b.name FROM scope_members AS a
         JOIN scope_members AS b ON b.tenant = $1 AND b.scope = $2 AND b.account = $4
         WHERE a.tenant = $1 AND a.scope = $2 AND a.account = $3",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(one)
    .bind(other)
    .fetch_optional(&mut **tx)
    .await
}

/// Who each of an account's friends is, by the row that says so.
pub(super) async fn friends(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<BTreeMap<Uuid, Uuid>, sqlx::Error> {
    let rows: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT id, friend FROM friends WHERE tenant = $1 AND account = $2 AND state = 'friends'",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows.into_iter().collect())
}

/// Whom one of an account's rows is about.
pub(super) async fn whose(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    id: Uuid,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar("SELECT friend FROM friends WHERE tenant = $1 AND account = $2 AND id = $3")
        .bind(tenant.as_str())
        .bind(account)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await
}

/// How each of two people stands to the other.
pub(super) async fn between(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    (one, other): (Uuid, Uuid),
) -> Result<(Option<State>, Option<State>), sqlx::Error> {
    sqlx::query_as(
        "SELECT (SELECT state FROM friends WHERE tenant = $1 AND account = $2 AND friend = $3),
                (SELECT state FROM friends WHERE tenant = $1 AND account = $3 AND friend = $2)",
    )
    .bind(tenant.as_str())
    .bind(one)
    .bind(other)
    .fetch_one(&mut **tx)
    .await
}

/// How many friends an account has with those it asked, and how many it asked in the last day.
pub(super) async fn count(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<(i64, i64), sqlx::Error> {
    sqlx::query_as(
        "SELECT count(*) FILTER (WHERE state IN ('asked', 'friends')),
                count(*) FILTER (WHERE state = 'asked' AND since > now() - interval '1 day')
         FROM friends WHERE tenant = $1 AND account = $2",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_one(&mut **tx)
    .await
}

/// Notes that one account asked another, and what each knows the other as. Returns whether the other should hear of it:
/// they don't if they've said no.
pub(super) async fn ask(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    (from, to): (Uuid, Uuid),
    (from_is, to_is): (&str, &str),
    met: Option<Uuid>,
) -> Result<bool, sqlx::Error> {
    // Having said no themselves before doesn't stop them asking now.
    sqlx::query(
        "INSERT INTO friends (tenant, account, friend, known_as, state, met) VALUES ($1, $2, $3, $4, 'asked', $5)
         ON CONFLICT (tenant, account, friend) DO UPDATE SET state = 'asked', since = now()
         WHERE friends.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(from)
    .bind(to)
    .bind(to_is)
    .bind(met)
    .execute(&mut **tx)
    .await?;
    let told = sqlx::query(
        "INSERT INTO friends (tenant, account, friend, known_as, state, met) VALUES ($1, $2, $3, $4, 'asking', $5)
         ON CONFLICT (tenant, account, friend) DO NOTHING",
    )
    .bind(tenant.as_str())
    .bind(to)
    .bind(from)
    .bind(from_is)
    .bind(met)
    .execute(&mut **tx)
    .await?;
    Ok(told.rows_affected() == 1)
}

/// Makes two people friends, one of whom asked the other.
pub(super) async fn befriend(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    (one, other): (Uuid, Uuid),
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE friends SET state = 'friends', since = now()
         WHERE tenant = $1 AND ((account = $2 AND friend = $3) OR (account = $3 AND friend = $2))",
    )
    .bind(tenant.as_str())
    .bind(one)
    .bind(other)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Notes that an account said no to someone who asked it.
pub(super) async fn decline(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    (account, asker): (Uuid, Uuid),
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE friends SET state = 'declined', since = now()
         WHERE tenant = $1 AND account = $2 AND friend = $3",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(asker)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Everyone an account is friends with, or has asked or been asked by.
pub(super) async fn everyone(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT friend FROM friends WHERE tenant = $1 AND account = $2 ORDER BY friend",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

/// Forgets that two people were friends or that one asked. That one said no is kept unless `all` goes, so that asking,
/// taking it back and asking again doesn't get round it.
pub(super) async fn part(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    (one, other): (Uuid, Uuid),
    all: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM friends WHERE tenant = $1 AND ($4 OR state <> 'declined')
         AND ((account = $2 AND friend = $3) OR (account = $3 AND friend = $2))",
    )
    .bind(tenant.as_str())
    .bind(one)
    .bind(other)
    .bind(all)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Notes that each of these people played with the rest, unless there's a block between them.
pub(super) async fn note(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    people: &[(Uuid, String)],
) -> Result<(), sqlx::Error> {
    let (accounts, names): (Vec<Uuid>, Vec<String>) = people.iter().cloned().unzip();
    sqlx::query(
        "WITH here AS (SELECT DISTINCT ON (p.id) p.id, p.name FROM unnest($2::uuid[], $3::text[]) AS p (id, name)
                       JOIN accounts AS a ON a.tenant = $1 AND a.id = p.id ORDER BY p.id)
         INSERT INTO tablemates (tenant, account, mate, known_as)
         SELECT $1, one.id, other.id, other.name FROM here AS one JOIN here AS other ON other.id <> one.id
         WHERE NOT EXISTS (SELECT 1 FROM blocks AS b WHERE b.tenant = $1
                           AND ((b.blocker = one.id AND b.blocked = other.id)
                             OR (b.blocker = other.id AND b.blocked = one.id)))
         ORDER BY one.id, other.id
         ON CONFLICT (tenant, account, mate) DO UPDATE SET known_as = excluded.known_as, played_at = now()
         WHERE tablemates.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(accounts)
    .bind(names)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Forgets that two people played together.
pub(super) async fn forget(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    (one, other): (Uuid, Uuid),
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM tablemates WHERE tenant = $1
         AND ((account = $2 AND mate = $3) OR (account = $3 AND mate = $2))",
    )
    .bind(tenant.as_str())
    .bind(one)
    .bind(other)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Forgets who played together, and who asked whom, over 30 days ago. Friends stay.
pub(super) async fn sweep(tx: &mut Tx<'_>, tenant: &TenantId) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM tablemates WHERE tenant = $1 AND played_at < now() - interval '30 days'",
    )
    .bind(tenant.as_str())
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "DELETE FROM friends WHERE tenant = $1 AND state <> 'friends' AND since < now() - interval '30 days'",
    )
    .bind(tenant.as_str())
    .execute(&mut **tx)
    .await?;
    Ok(())
}
