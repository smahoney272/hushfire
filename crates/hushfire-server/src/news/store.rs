//! News in the database.

use sqlx::types::Json;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::protocol::{NewsChoices, NewsKind, NewsWay, Paces, QuietHours};
use crate::discord::Snowflake;
use crate::spaces::Place;
use crate::tenant::TenantId;

type Tx<'a> = Transaction<'a, Postgres>;

/// The most that someone's shown of new games, and of everything else, so neither hides the other.
const MOST: i64 = 30;

/// One thing that happened, before it's checked that it's still true.
#[derive(Debug, Clone, sqlx::FromRow)]
pub(super) struct Row {
    pub(super) id: Uuid,
    pub(super) kind: NewsKind,
    pub(super) at: i64,
    pub(super) seen: bool,
    pub(super) listing: Option<Uuid>,
    pub(super) thread: Option<Uuid>,
    pub(super) title: Option<String>,
    pub(super) starts_at: Option<i64>,
    pub(super) asking: i64,
    /// Whether news of a friend or of something written is still so. It's always true of the rest.
    pub(super) stands: bool,
}

/// What happened to someone, the latest first.
pub(super) async fn of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<Row>, sqlx::Error> {
    sqlx::query_as(
        "SELECT n.id, n.kind, extract(epoch FROM n.at)::bigint AS at, n.seen_at IS NOT NULL AS seen, n.listing, n.thread, n.title,
                extract(epoch FROM n.starts_at)::bigint AS starts_at,
                (SELECT count(*) FROM listing_seats AS t
                 WHERE t.tenant = $1 AND t.listing = n.listing AND t.state = 'asked') AS asking,
                CASE WHEN n.thread IS NOT NULL THEN EXISTS (
                         SELECT 1 FROM team_threads AS h
                         JOIN team_messages AS m ON m.tenant = $1 AND m.thread = h.id
                         WHERE h.tenant = $1 AND h.id = n.thread AND NOT m.removed
                           AND m.from_team = (n.kind = 'team-wrote')
                           AND m.sequence > CASE WHEN m.from_team THEN h.read_to ELSE h.team_read_to END)
                     WHEN n.friend IS NULL THEN true
                     WHEN n.kind = 'messaged' THEN EXISTS (
                         SELECT 1 FROM conversations AS c
                         JOIN direct_messages AS m ON m.tenant = $1 AND m.conversation = c.id AND m.writer = c.other
                         WHERE c.tenant = $1 AND c.account = n.account AND c.other = n.friend
                           AND m.sequence > c.read_to AND NOT m.removed)
                     ELSE EXISTS (
                         SELECT 1 FROM friends AS f WHERE f.tenant = $1 AND f.account = n.account AND f.friend = n.friend
                         AND f.state = CASE n.kind WHEN 'befriend' THEN 'asking' ELSE 'friends' END) END AS stands
         FROM (SELECT *, row_number() OVER (PARTITION BY kind IN ('listed', 'found') ORDER BY at DESC, id) AS turn
               FROM news WHERE tenant = $1 AND account = $2) AS n
         WHERE n.turn <= $3 ORDER BY n.at DESC, n.id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(MOST)
    .fetch_all(&mut **tx)
    .await
}

/// Notes that someone has seen some of theirs. Anyone else's stay as they were.
pub(super) async fn see(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    ids: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE news SET seen_at = now()
         WHERE tenant = $1 AND account = $2 AND id = ANY($3) AND seen_at IS NULL",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(ids)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Tells people something about a listed game. If they were told the same of it before, it's new again.
pub(super) async fn add(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    accounts: &[Uuid],
    listing: Uuid,
    kind: NewsKind,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO news (tenant, account, kind, listing) SELECT $1, a.id, $4, $3 FROM unnest($2) AS a (id)
         ON CONFLICT (tenant, account, listing, kind)
         DO UPDATE SET id = excluded.id, at = excluded.at, seen_at = NULL, mailed_at = NULL
         WHERE news.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(accounts)
    .bind(listing)
    .bind(kind)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Tells an account something about another it knows, by this name or the one it knows a friend by. If it was told the same before, it's new again.
pub(super) async fn add_of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    (account, friend): (Uuid, Uuid),
    kind: NewsKind,
    name: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO news (tenant, account, kind, friend, title)
         SELECT $1, $2, $4, $3, known.name FROM (
             SELECT coalesce($5, (SELECT known_as FROM friends WHERE tenant = $1 AND account = $2 AND friend = $3)) AS name
         ) AS known WHERE known.name IS NOT NULL
         ON CONFLICT (tenant, account, friend, kind)
         DO UPDATE SET id = excluded.id, at = excluded.at, seen_at = NULL, mailed_at = NULL, title = excluded.title
         WHERE news.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(friend)
    .bind(kind)
    .bind(name)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Tells an account that something was written in a thread, by the name of whoever wrote. If it was told so before, it's new
/// again.
pub(super) async fn add_thread(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    (thread, kind, name): (Uuid, NewsKind, &str),
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO news (tenant, account, kind, thread, title) VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (tenant, account, thread, kind)
         DO UPDATE SET id = excluded.id, at = excluded.at, seen_at = NULL, mailed_at = NULL, title = excluded.title
         WHERE news.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(kind)
    .bind(thread)
    .bind(name)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Tells everyone with a part in a listed game that it starts at another time, and forgets that it was soon.
pub(super) async fn moved(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    listing: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM news WHERE tenant = $1 AND listing = $2 AND kind IN ('check', 'soon')",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .execute(&mut **tx)
    .await?;
    let people: Vec<Uuid> = sqlx::query_scalar(
        "SELECT account FROM listing_seats
         WHERE tenant = $1 AND listing = $2 AND state IN ('asked', 'playing', 'waiting', 'offered')",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .fetch_all(&mut **tx)
    .await?;
    add(tx, tenant, &people, listing, NewsKind::Moved).await
}

/// Tells everyone with a part in a game that's about to be taken down, but whoever does it: one listing, or all those in a
/// place.
pub(super) async fn taken_down(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    (listing, place): (Option<Uuid>, Option<Place>),
    but: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO news (tenant, account, kind, title, starts_at)
         SELECT $1, part.account, 'removed', l.says->>'title', l.starts_at
         FROM listings AS l JOIN scopes AS p ON p.tenant = $1 AND p.id = l.scope
         CROSS JOIN LATERAL (
             SELECT t.account FROM listing_seats AS t
             WHERE t.tenant = $1 AND t.listing = l.id AND t.state IN ('asked', 'playing', 'waiting', 'offered')
             UNION SELECT l.made_by
         ) AS part
         WHERE l.tenant = $1 AND l.starts_at > now() AND l.hidden_by IS NULL AND part.account <> $4
           AND ($2::uuid IS NULL OR l.id = $2) AND ($3::uuid IS NULL OR coalesce(p.parent, p.id) = $3 OR p.id = $3)",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .bind(place.map(Place::id))
    .bind(but)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Asks those whose game is within a day if they're still coming, and tells those whose game is within the hour. Each is
/// told once, unless the game moves. Someone who listed it or took a seat that late knows already.
pub(super) async fn remind(tx: &mut Tx<'_>, tenant: &TenantId) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO news (tenant, account, kind, listing)
         SELECT $1, t.account, due.kind, l.id
         FROM listings AS l
         CROSS JOIN (VALUES ('check', interval '1 day'), ('soon', interval '1 hour')) AS due (kind, before)
         CROSS JOIN LATERAL (
             SELECT account, coalesce(coming_at, '-infinity') AS since FROM listing_seats
             WHERE tenant = $1 AND listing = l.id AND state = 'playing'
             UNION ALL SELECT l.made_by, l.made_at WHERE due.kind = 'soon'
         ) AS t
         WHERE l.tenant = $1 AND l.hidden_by IS NULL AND l.starts_at BETWEEN now() AND now() + due.before
           AND t.since < l.starts_at - due.before
         ON CONFLICT (tenant, account, listing, kind) DO NOTHING",
    )
    .bind(tenant.as_str())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Forgets what happened over 30 days ago. The rest goes with its listing.
pub(super) async fn sweep(tx: &mut Tx<'_>, tenant: &TenantId) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM news WHERE tenant = $1 AND at < now() - interval '30 days'")
        .bind(tenant.as_str())
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Which topic each kind of news is, as [`Paces`](super::protocol::Paces) names them, and whether it's due by email. A game's
/// news waits a minute, so that someone who's looking at the app sees it there. What's daily goes at 9 in the morning.
macro_rules! due {
    () => {
        "n.seen_at IS NULL AND n.mailed_at IS NULL AND n.at >= c.since AND n.at <= now() - interval '1 minute'
         AND CASE c.paces->>(CASE n.kind WHEN 'offered' THEN 'seats' WHEN 'missed' THEN 'seats'
                                  WHEN 'accepted' THEN 'answers' WHEN 'waitlisted' THEN 'answers' WHEN 'refused' THEN 'answers'
                                  WHEN 'invited' THEN 'invitations' WHEN 'asked' THEN 'asking'
                                  WHEN 'check' THEN 'reminders' WHEN 'soon' THEN 'reminders'
                                  WHEN 'moved' THEN 'changes' WHEN 'removed' THEN 'changes'
                                  WHEN 'listed' THEN 'games' WHEN 'found' THEN 'games'
                                  WHEN 'befriend' THEN 'friends' WHEN 'befriended' THEN 'friends'
                                  WHEN 'messaged' THEN 'messages' WHEN 'team-wrote' THEN 'messages'
                                  WHEN 'team-answered' THEN 'messages' END)
             WHEN 'at-once' THEN true
             WHEN 'daily' THEN now() >= day.nine AND n.at < day.nine
             ELSE false END"
    };
}

/// Whether someone can be sent anything now: it isn't quiet, and nothing was sent in the last five minutes.
macro_rules! open {
    () => {
        "(c.mailed_at IS NULL OR c.mailed_at < now() - interval '5 minutes')
         AND NOT coalesce(CASE WHEN c.quiet_from < c.quiet_until
                               THEN day.hour >= c.quiet_from AND day.hour < c.quiet_until
                               ELSE day.hour >= c.quiet_from OR day.hour < c.quiet_until END, false)"
    };
}

/// The hour it is for someone, and when it's 9 in the morning of their day.
macro_rules! day {
    () => {
        "CROSS JOIN LATERAL (
             SELECT extract(hour FROM now() AT TIME ZONE c.zone) AS hour,
                    (date_trunc('day', now() AT TIME ZONE c.zone) + interval '9 hours') AT TIME ZONE c.zone AS nine
         ) AS day"
    };
}

/// The accounts that are due some news, unless they're being deleted, where the instance can send `email` or by `discord`.
pub(super) async fn to_send(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    (email, discord): (bool, bool),
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "SELECT c.account FROM news_choices AS c
         JOIN accounts AS a ON a.tenant = $1 AND a.id = c.account AND a.deletion_due IS NULL ",
        day!(),
        " WHERE c.tenant = $1 AND ",
        open!(),
        " AND CASE c.way WHEN 'email' THEN $2 ELSE $3 AND NOT c.refused END
          AND EXISTS (SELECT 1 FROM news AS n WHERE n.tenant = $1 AND n.account = c.account AND ",
        due!(),
        ") ORDER BY c.mailed_at NULLS FIRST LIMIT 200",
    ))
    .bind(tenant.as_str())
    .bind(email)
    .bind(discord)
    .fetch_all(&mut **tx)
    .await
}

/// Where someone's news goes.
pub(super) struct Sending {
    pub(super) to: Where,
    pub(super) zone: String,
    pub(super) stop_key: String,
}

/// Where to send it.
pub(super) enum Where {
    /// To this address.
    Email(String),
    /// To this person on Discord.
    Discord(Snowflake),
}

/// Where someone's news goes, if they still have that and nobody else is sending it. Theirs is locked until the
/// transaction ends.
pub(super) async fn sending(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Option<Sending>, sqlx::Error> {
    let found: Option<(String, String, NewsWay)> = sqlx::query_as(concat!(
        "SELECT c.zone, c.stop_key, c.way
         FROM (SELECT * FROM news_choices WHERE tenant = $1 AND account = $2) AS c ",
        day!(),
        " WHERE ",
        open!(),
        " FOR UPDATE OF c SKIP LOCKED",
    ))
    .bind(tenant.as_str())
    .bind(account)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((zone, stop_key, way)) = found else {
        return Ok(None);
    };
    let to = match way {
        NewsWay::Email => address(tx, tenant, account).await?.map(Where::Email),
        NewsWay::Discord => crate::discord::store::account_of(tx, tenant, account)
            .await?
            .map(Where::Discord),
    };
    Ok(to.map(|to| Sending { to, zone, stop_key }))
}

/// What someone's due by email, the latest first.
pub(super) async fn due(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<Row>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT n.id, n.kind, extract(epoch FROM n.at)::bigint AS at, false AS seen, n.listing, n.thread, n.title,
                extract(epoch FROM n.starts_at)::bigint AS starts_at,
                (SELECT count(*) FROM listing_seats AS t
                 WHERE t.tenant = $1 AND t.listing = n.listing AND t.state = 'asked') AS asking,
                CASE WHEN n.thread IS NOT NULL THEN EXISTS (
                         SELECT 1 FROM team_threads AS h
                         JOIN team_messages AS m ON m.tenant = $1 AND m.thread = h.id
                         WHERE h.tenant = $1 AND h.id = n.thread AND NOT m.removed
                           AND m.from_team = (n.kind = 'team-wrote')
                           AND m.sequence > CASE WHEN m.from_team THEN h.read_to ELSE h.team_read_to END)
                     WHEN n.friend IS NULL THEN true
                     WHEN n.kind = 'messaged' THEN EXISTS (
                         SELECT 1 FROM conversations AS c
                         JOIN direct_messages AS m ON m.tenant = $1 AND m.conversation = c.id AND m.writer = c.other
                         WHERE c.tenant = $1 AND c.account = n.account AND c.other = n.friend
                           AND m.sequence > c.read_to AND NOT m.removed)
                     ELSE EXISTS (
                         SELECT 1 FROM friends AS f WHERE f.tenant = $1 AND f.account = n.account AND f.friend = n.friend
                         AND f.state = CASE n.kind WHEN 'befriend' THEN 'asking' ELSE 'friends' END) END AS stands
         FROM news AS n JOIN news_choices AS c ON c.tenant = $1 AND c.account = n.account ",
        day!(),
        " WHERE n.tenant = $1 AND n.account = $2 AND ",
        due!(),
        " ORDER BY n.at DESC, n.id LIMIT $3",
    ))
    .bind(tenant.as_str())
    .bind(account)
    .bind(MOST)
    .fetch_all(&mut **tx)
    .await
}

/// Notes that these have been dealt with, and that an email went if one did.
pub(super) async fn mailed(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    (ids, sent): (&[Uuid], bool),
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE news SET mailed_at = now() WHERE tenant = $1 AND account = $2 AND id = ANY($3)",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(ids)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE news_choices SET mailed_at = now() WHERE tenant = $1 AND account = $2 AND $3",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(sent)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Writes down that Discord won't let our bot write to someone.
pub(super) async fn refuse(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE news_choices SET refused = true WHERE tenant = $1 AND account = $2")
        .bind(tenant.as_str())
        .bind(account)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Whether it has, since they chose.
pub(super) async fn is_refused(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<bool, sqlx::Error> {
    let refused =
        sqlx::query_scalar("SELECT refused FROM news_choices WHERE tenant = $1 AND account = $2")
            .bind(tenant.as_str())
            .bind(account)
            .fetch_optional(&mut **tx)
            .await?;
    Ok(refused.unwrap_or(false))
}

/// The first address an account signs in with, if it has one.
pub(super) async fn address(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT subject FROM account_methods WHERE tenant = $1 AND account = $2 AND kind = 'email'
         ORDER BY added_at, id LIMIT 1",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_optional(&mut **tx)
    .await
}

#[derive(sqlx::FromRow)]
struct Chosen {
    paces: Json<Paces>,
    quiet_from: Option<i16>,
    quiet_until: Option<i16>,
    zone: String,
    way: NewsWay,
}

/// What someone chose. It's nothing by email until they do.
pub(crate) async fn choices(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<NewsChoices, sqlx::Error> {
    let found: Option<Chosen> = sqlx::query_as(
        "SELECT paces, quiet_from, quiet_until, zone, way FROM news_choices
         WHERE tenant = $1 AND account = $2",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(chosen) = found else {
        return Ok(NewsChoices {
            paces: Paces::default(),
            quiet: None,
            zone: "UTC".to_owned(),
            way: NewsWay::Email,
        });
    };
    let hour = |hour: Option<i16>| hour.and_then(|hour| u8::try_from(hour).ok());
    let quiet = hour(chosen.quiet_from).zip(hour(chosen.quiet_until));
    Ok(NewsChoices {
        paces: chosen.paces.0,
        quiet: quiet.map(|(from, until)| QuietHours { from, until }),
        zone: chosen.zone,
        way: chosen.way,
    })
}

/// Keeps what someone chose. If they had nothing by email before, nothing that's happened already is sent.
pub(super) async fn choose(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
    chosen: &NewsChoices,
    stop_key: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO news_choices AS c (tenant, account, paces, quiet_from, quiet_until, zone, stop_key, way)
         VALUES ($1, $2, $3, $4, $5,
                 coalesce((SELECT name FROM pg_timezone_names WHERE name = $6), 'UTC'), $7, $8)
         ON CONFLICT (tenant, account) DO UPDATE
         SET paces = excluded.paces, quiet_from = excluded.quiet_from, quiet_until = excluded.quiet_until,
             zone = excluded.zone, way = excluded.way, refused = false,
             since = CASE WHEN EXISTS (SELECT 1 FROM jsonb_each_text(c.paces) AS had WHERE had.value <> 'never')
                          THEN c.since ELSE now() END
         WHERE c.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(Json(chosen.paces))
    .bind(chosen.quiet.map(|quiet| i16::from(quiet.from)))
    .bind(chosen.quiet.map(|quiet| i16::from(quiet.until)))
    .bind(&chosen.zone)
    .bind(stop_key)
    .bind(chosen.way)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Stops the emails of whoever this key was sent to.
pub(super) async fn stop(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    stop_key: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE news_choices SET paces = $3 WHERE tenant = $1 AND stop_key = $2")
        .bind(tenant.as_str())
        .bind(stop_key)
        .bind(Json(Paces::default()))
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// A time as someone's clock has it, such as "Saturday 2 January at 19:30 (Europe/London)".
pub(super) async fn clock(
    tx: &mut Tx<'_>,
    at: Option<i64>,
    zone: &str,
) -> Result<String, sqlx::Error> {
    let Some(at) = at else {
        return Ok(String::new());
    };
    let day: String = sqlx::query_scalar(
        "SELECT to_char(to_timestamp($1) AT TIME ZONE $2, 'FMDay FMDD FMMonth \"at\" HH24:MI')",
    )
    .bind(at)
    .bind(zone)
    .fetch_one(&mut **tx)
    .await?;
    Ok(format!("{day} ({})", zone.replace('_', " ")))
}
