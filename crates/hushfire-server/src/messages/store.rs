//! Direct messages in the database. Every read here names whose side of the conversation it's for.

use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::protocol::Conversation;
use crate::tenant::TenantId;

type Tx<'a> = Transaction<'a, Postgres>;

/// How many messages are read at a time.
pub(super) const PAGE: i64 = 50;

/// Two people, where they met and what each knows the other as.
#[derive(Debug, Clone)]
pub(super) struct Pair {
    pub(super) me: Uuid,
    pub(super) other: Uuid,
    pub(super) met: Option<Uuid>,
    /// What the other knows them as.
    pub(super) my_name: String,
    /// What they know the other as.
    pub(super) their_name: String,
}

/// Someone's side of a conversation.
#[derive(Debug, Clone, sqlx::FromRow)]
pub(super) struct Side {
    pub(super) other: Uuid,
    pub(super) met: Option<Uuid>,
    /// What they know the other as.
    pub(super) known_as: String,
    /// What the other knows them as.
    pub(super) known_to_other_as: String,
    pub(super) waiting: bool,
    pub(super) other_waits: bool,
    /// Whether the other has something here they haven't read.
    pub(super) other_unread: bool,
    /// How many messages they wrote here that the other could read.
    pub(super) wrote: i64,
}

/// A message as it's kept.
#[derive(Clone, sqlx::FromRow)]
pub(super) struct Row {
    pub(super) id: Uuid,
    pub(super) mine: bool,
    pub(super) words: String,
    pub(super) removed: bool,
    pub(super) at: i64,
}

/// One of the friends, or of those someone played with: who they are, where they met and what each is called.
pub(super) async fn friend(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    me: Uuid,
    id: Uuid,
) -> Result<Option<Pair>, sqlx::Error> {
    let found: Option<(Uuid, Option<Uuid>, String, String)> = sqlx::query_as(
        "SELECT f.friend, f.met, back.known_as, f.known_as FROM friends AS f
         JOIN friends AS back ON back.tenant = $1 AND back.account = f.friend AND back.friend = f.account
         WHERE f.tenant = $1 AND f.account = $2 AND f.id = $3 AND f.state = 'friends'",
    )
    .bind(tenant.as_str())
    .bind(me)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(found.map(|(other, met, my_name, their_name)| Pair {
        me,
        other,
        met,
        my_name,
        their_name,
    }))
}

/// The conversation between two people who met somewhere, if they have one.
pub(super) async fn between(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    pair: &Pair,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT id FROM conversations
         WHERE tenant = $1 AND account = $2 AND other = $3 AND met IS NOT DISTINCT FROM $4",
    )
    .bind(tenant.as_str())
    .bind(pair.me)
    .bind(pair.other)
    .bind(pair.met)
    .fetch_optional(&mut **tx)
    .await
}

/// Opens a conversation. It waits for the other to choose to answer if it's `asking`.
pub(super) async fn open(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    pair: &Pair,
    asking: bool,
) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO conversations (tenant, id, account, other, met, known_as, began, waiting)
         VALUES ($1, $2, $3, $4, $5, $6, true, false), ($1, $2, $4, $3, $5, $7, false, $8)",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(pair.me)
    .bind(pair.other)
    .bind(pair.met)
    .bind(&pair.their_name)
    .bind(&pair.my_name)
    .bind(asking)
    .execute(&mut **tx)
    .await?;
    Ok(id)
}

/// How many conversations someone has begun in the last day.
pub(super) async fn begun_today(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM conversations
         WHERE tenant = $1 AND account = $2 AND began AND opened_at > now() - interval '1 day'",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_one(&mut **tx)
    .await
}

/// Someone's side of a conversation, if it's theirs.
pub(super) async fn side(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    id: Uuid,
) -> Result<Option<Side>, sqlx::Error> {
    sqlx::query_as(
        "SELECT c.other, c.met, c.known_as, back.known_as AS known_to_other_as, c.waiting, back.waiting AS other_waits,
                EXISTS (SELECT 1 FROM direct_messages AS m WHERE m.tenant = $1 AND m.conversation = c.id
                        AND m.writer = c.account AND NOT m.removed AND m.sequence > back.read_to) AS other_unread,
                (SELECT count(*) FROM direct_messages AS m WHERE m.tenant = $1 AND m.conversation = c.id
                 AND m.writer = c.account) AS wrote
         FROM conversations AS c JOIN conversations AS back ON back.tenant = $1 AND back.id = c.id AND back.account = c.other
         WHERE c.tenant = $1 AND c.account = $2 AND c.id = $3",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
}

/// Someone's conversations that have something in them, the last written in first.
pub(super) async fn all(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<Conversation>, sqlx::Error> {
    type Found = (Uuid, String, bool, bool, Option<String>, bool, i64);
    let rows: Vec<Found> = sqlx::query_as(
        "SELECT c.id, c.known_as, c.waiting,
                EXISTS (SELECT 1 FROM direct_messages AS u WHERE u.tenant = $1 AND u.conversation = c.id
                        AND u.writer <> $2 AND NOT u.removed AND u.sequence > c.read_to),
                CASE WHEN NOT last.removed THEN last.words END, last.writer = $2,
                extract(epoch FROM last.sent_at)::bigint
         FROM conversations AS c CROSS JOIN LATERAL (
             SELECT * FROM direct_messages AS m
             WHERE m.tenant = $1 AND m.conversation = c.id AND m.sequence > c.cleared_to
             ORDER BY m.sequence DESC LIMIT 1) AS last
         WHERE c.tenant = $1 AND c.account = $2 ORDER BY last.sequence DESC LIMIT 200",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await?;
    let view = |(id, name, waiting, unread, last, mine, at)| Conversation {
        team: false,
        id,
        name,
        waiting,
        unread,
        last,
        mine,
        at,
    };
    Ok(rows.into_iter().map(view).collect())
}

/// The last messages of a conversation that its reader hasn't deleted, or the last before one of them. The latest is first.
pub(super) async fn read(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    (id, before): (Uuid, Option<Uuid>),
) -> Result<Vec<Row>, sqlx::Error> {
    sqlx::query_as(
        "SELECT m.id, m.writer = $2 AS mine, m.words, m.removed, extract(epoch FROM m.sent_at)::bigint AS at
         FROM direct_messages AS m JOIN conversations AS c ON c.tenant = $1 AND c.id = m.conversation AND c.account = $2
         WHERE m.tenant = $1 AND m.conversation = $3 AND m.sequence > c.cleared_to
           AND ($4::uuid IS NULL OR m.sequence < (
               SELECT sequence FROM direct_messages WHERE tenant = $1 AND conversation = $3 AND id = $4))
         ORDER BY m.sequence DESC LIMIT $5",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(id)
    .bind(before)
    .bind(PAGE + 1)
    .fetch_all(&mut **tx)
    .await
}

/// A message its reader could see, with up to 20 before it and 5 after, the first sent first.
pub(super) async fn round(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    (id, message): (Uuid, Uuid),
) -> Result<Vec<Row>, sqlx::Error> {
    sqlx::query_as(
        "WITH seen AS (
             SELECT m.*, row_number() OVER (ORDER BY m.sequence) AS turn
             FROM direct_messages AS m
             JOIN conversations AS c ON c.tenant = $1 AND c.id = m.conversation AND c.account = $2
             WHERE m.tenant = $1 AND m.conversation = $3 AND m.sequence > c.cleared_to)
         SELECT s.id, s.writer = $2 AS mine, s.words, s.removed, extract(epoch FROM s.sent_at)::bigint AS at
         FROM seen AS s JOIN seen AS it ON it.id = $4
         WHERE s.turn BETWEEN it.turn - 20 AND it.turn + 5 ORDER BY s.turn",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(id)
    .bind(message)
    .fetch_all(&mut **tx)
    .await
}

/// How many direct messages someone has sent in the last minute.
pub(super) async fn sent_lately(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM direct_messages AS m
         JOIN conversations AS c ON c.tenant = $1 AND c.id = m.conversation AND c.account = m.writer
         WHERE m.tenant = $1 AND c.account = $2 AND m.sent_at > now() - interval '1 minute'",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_one(&mut **tx)
    .await
}

/// Keeps a message. Whoever writes has answered, and has read what was there.
pub(super) async fn send(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    (id, words): (Uuid, &str),
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "WITH sent AS (
             INSERT INTO direct_messages (tenant, conversation, writer, words) VALUES ($1, $2, $3, $4)
             RETURNING sequence)
         UPDATE conversations SET waiting = false, read_to = sent.sequence FROM sent
         WHERE tenant = $1 AND id = $2 AND account = $3",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(account)
    .bind(words)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Notes that a conversation doesn't wait for whoever has this side of it.
pub(super) async fn answer(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE conversations SET waiting = false WHERE tenant = $1 AND id = $2 AND account = $3",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(account)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Notes that someone has read up to a message.
pub(super) async fn note_read(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    (id, to): (Uuid, Uuid),
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE conversations AS c SET read_to = greatest(c.read_to, m.sequence) FROM direct_messages AS m
         WHERE c.tenant = $1 AND c.id = $2 AND c.account = $3 AND m.tenant = $1 AND m.conversation = $2 AND m.id = $4",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(account)
    .bind(to)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Deletes what's in a conversation so far, for one of the two.
pub(super) async fn clear(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE conversations AS c SET cleared_to = last.sequence, read_to = last.sequence
         FROM (SELECT coalesce(max(sequence), 0) AS sequence FROM direct_messages
               WHERE tenant = $1 AND conversation = $2) AS last
         WHERE c.tenant = $1 AND c.id = $2 AND c.account = $3",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(account)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Takes back a message for whoever wrote it. Returns whether it was theirs.
pub(super) async fn take_back(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    (id, message): (Uuid, Uuid),
) -> Result<bool, sqlx::Error> {
    let taken = sqlx::query(
        "UPDATE direct_messages SET removed = true
         WHERE tenant = $1 AND conversation = $2 AND writer = $3 AND id = $4",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(account)
    .bind(message)
    .execute(&mut **tx)
    .await?;
    Ok(taken.rows_affected() == 1)
}

/// Whether a moderator of the instance has stopped someone writing for a while.
pub(super) async fn muted(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM moderation_actions
             WHERE tenant = $1 AND subject = $2 AND level = 'instance' AND kind = 'mute-chat'
               AND lifted_at IS NULL AND ends_at > now())",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_one(&mut **tx)
    .await
}

/// Deletes messages sent over `days` ago, and the conversations that leaves with nothing in them.
pub(super) async fn sweep(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    days: i32,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM direct_messages WHERE tenant = $1 AND sent_at < now() - make_interval(days => $2)",
    )
    .bind(tenant.as_str())
    .bind(days)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "DELETE FROM conversations AS c WHERE c.tenant = $1 AND c.opened_at < now() - interval '1 day'
         AND NOT EXISTS (SELECT 1 FROM direct_messages AS m WHERE m.tenant = $1 AND m.conversation = c.id)",
    )
    .bind(tenant.as_str())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// What an account wrote, the first sent first, for its own download.
pub(super) async fn written(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<super::DirectMessageData>, sqlx::Error> {
    sqlx::query_as(
        "SELECT c.known_as AS \"to\", m.words, m.removed AS taken_back,
                to_char(m.sent_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS sent
         FROM direct_messages AS m JOIN conversations AS c ON c.tenant = $1 AND c.id = m.conversation AND c.account = m.writer
         WHERE m.tenant = $1 AND m.writer = $2 ORDER BY m.sequence",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}
