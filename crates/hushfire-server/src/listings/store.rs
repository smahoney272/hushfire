//! Listings in the database.

use std::collections::{BTreeMap, BTreeSet};

use sqlx::types::Json;
use uuid::Uuid;

use super::protocol::{
    Comfort, Experience, FollowWhat, Reason, Saying, SeatState, Taking, Talking,
};
use super::records::{self, said_so};
use super::template_games;
use crate::account::protocol::Kudo;
use crate::db::TenantTx;
use crate::safety::Audience;
use crate::spaces::{GroupId, Joining, Place, SpaceId};
use crate::tenant::TenantId;

/// A listing, with what's shown of where it is.
#[expect(clippy::struct_excessive_bools, reason = "each is a column of its own")]
#[derive(Debug, Clone, sqlx::FromRow)]
pub(super) struct Row {
    pub(super) id: Uuid,
    pub(super) made_by: Uuid,
    pub(super) starts_at: i64,
    pub(super) says: Json<Saying>,
    space: Uuid,
    group_id: Option<Uuid>,
    pub(super) space_name: String,
    group_name: Option<String>,
    joining: Option<String>,
    /// What whoever made it is called in the space, if they're still in it.
    pub(super) called: Option<String>,
    /// How many people have thanked whoever made it, for each thing.
    pub(super) kudos: Json<BTreeMap<Kudo, u32>>,
    /// Whether they have a seat that would go on their record if they gave it up now.
    pub(super) late_to_leave: bool,
    /// How many hours before the start that begins.
    pub(super) late_hours: i16,
    /// How many weeks apart it's played, if it repeats.
    pub(super) weeks: Option<i16>,
    /// Whether whoever's looking is one of its regulars.
    pub(super) regular: bool,
    /// What whoever's looking follows of it.
    pub(super) follows: Json<Vec<FollowWhat>>,
    /// How many seats nobody has, is offered or waits for.
    free: i64,
    /// How many people wait for one.
    waiting: i64,
    /// How many of them are ahead of whoever's looking or are them, if they wait too.
    turn: Option<i64>,
    /// How many of those in line stand by.
    standby: i64,
    /// How long the seat they're offered is kept for them.
    pub(super) until: Option<i64>,
    /// Whether whoever's looking stands by.
    pub(super) stands_by: bool,
    /// Whether whoever's looking has said they're still coming, if they have a seat and are being asked.
    pub(super) still_coming: Option<bool>,
    /// When the seats of those who haven't are let go.
    pub(super) answer_by: Option<i64>,
    /// How it takes whoever's looking.
    pub(super) way: Taking,
    /// What became of the seat of whoever's looking, if they have one or asked.
    pub(super) seat: Option<SeatState>,
    /// What they're to be called there.
    pub(super) known_as: Option<String>,
    /// Its room, which only those who play are to know of.
    pub(super) room: Option<String>,
    /// Its address, for them alone too.
    pub(super) address: Option<String>,
    /// Whether it's being streamed about now.
    pub(super) live: bool,
    /// Whether its place features it.
    pub(super) featured: bool,
    #[sqlx(flatten)]
    fits: Fits,
    score: i32,
}

/// Which of the things that put a listing nearer the top it has.
#[derive(Debug, Clone, Copy, sqlx::FromRow)]
struct Fits {
    #[sqlx(rename = "fits_seats")]
    seats: bool,
    #[sqlx(rename = "fits_language")]
    language: bool,
    #[sqlx(rename = "fits_hour")]
    hour: bool,
    #[sqlx(flatten)]
    soon: Soon,
}

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
struct Soon {
    #[sqlx(rename = "fits_day")]
    day: bool,
    #[sqlx(rename = "fits_week")]
    week: bool,
}

impl Row {
    pub(super) fn at(&self) -> After {
        After {
            score: self.score,
            starts_at: self.starts_at,
            id: self.id,
        }
    }

    /// Why it's where it is, if those that fit best come first.
    pub(super) fn why(&self, asked: &Asked) -> Vec<Reason> {
        let Fits {
            seats,
            language,
            hour,
            soon: Soon { day, week },
        } = self.fits;
        let reasons = [
            (seats, Reason::Seats),
            (language, Reason::Language),
            (day, Reason::Day),
            (week, Reason::Week),
            (hour, Reason::Hour),
        ];
        let has = reasons.into_iter().filter(|(has, _)| *has && asked.ranked);
        has.map(|(_, reason)| reason).collect()
    }

    /// How many seats are free. One that was said to have fewer than it had taken has none.
    pub(super) fn free(&self) -> u8 {
        u8::try_from(self.free.max(0)).unwrap_or(u8::MAX)
    }

    /// How many people wait for a seat.
    pub(super) fn waiting(&self) -> u32 {
        u32::try_from(self.waiting).unwrap_or(u32::MAX)
    }

    /// How many of those in line stand by.
    pub(super) fn standby(&self) -> u32 {
        u32::try_from(self.standby).unwrap_or(u32::MAX)
    }

    /// Where whoever's looking is on the waitlist, from 1, if they're on it.
    pub(super) fn turn(&self) -> Option<u32> {
        self.turn
            .map(|turn| u32::try_from(turn).unwrap_or(u32::MAX))
    }

    pub(super) fn place(&self) -> Place {
        self.group_id
            .map_or(Place::Space(SpaceId(self.space)), |id| {
                Place::Group(GroupId(id))
            })
    }

    /// The group's name, unless only the people in it know it's there.
    pub(super) fn group_shown(&self) -> Option<String> {
        let open = self.joining.as_deref() == Some(Joining::Open.as_str());
        self.group_name.clone().filter(|_| open)
    }
}

/// Where a page of the directory starts: after a listing, by how well that fits, when it starts and its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct After {
    pub(super) score: i32,
    pub(super) starts_at: i64,
    pub(super) id: Uuid,
}

/// Which listings to look among.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Among {
    /// Every one that hasn't started.
    #[default]
    Everyones,
    /// Those whoever's looking runs, has a seat in or asked for one, started or not.
    Theirs,
    /// Those of spaces that chose to be in the instance's feed.
    TheFeeds,
    /// Those of this space and its groups.
    OneSpace(Uuid),
}

/// What to look for, as the query has it. `None` is anything.
#[derive(Debug, Clone, Default)]
pub(super) struct Asked {
    /// As `to_tsquery` reads it.
    pub(super) words: Option<String>,
    pub(super) game: Option<String>,
    pub(super) from: Option<i64>,
    pub(super) until: Option<i64>,
    pub(super) minutes: Option<i32>,
    pub(super) narrated: Option<bool>,
    /// Any of these.
    pub(super) talking: Option<Vec<Talking>>,
    /// Any of these.
    pub(super) experience: Option<Vec<Experience>>,
    pub(super) taking: Option<Taking>,
    pub(super) language: Option<String>,
    /// All of these.
    pub(super) comforts: BTreeSet<Comfort>,
    pub(super) in_person: Option<bool>,
    pub(super) costs: Option<bool>,
    /// Only those with a free seat.
    pub(super) free: bool,
    /// Whom it's for, which the caller has to check: a place's settings say, and not the listing.
    pub(super) audience: Option<Audience>,
    /// Which listings to look among.
    pub(super) among: Among,
    /// Made after this, in microseconds since 1970.
    pub(super) since: Option<i64>,
    /// Whether those that fit best come first.
    pub(super) ranked: bool,
    /// When they asked, in seconds since 1970.
    pub(super) as_of: i64,
    /// The language they're using the app in.
    pub(super) theirs: String,
    /// How far ahead of UTC their clock is, in minutes.
    pub(super) utc_offset: i32,
}

/// The next `most` listings, for `me`, of games that haven't started, in spaces that list theirs. Who may see each is for
/// the caller.
pub(super) async fn next(
    tx: &mut TenantTx,
    tenant: &TenantId,
    me: Uuid,
    asked: &Asked,
    after: Option<After>,
    most: i64,
) -> Result<Vec<Row>, sqlx::Error> {
    find(tx, (tenant, me), asked, after, None, most).await
}

/// One listing, by the same rules.
pub(super) async fn one(
    tx: &mut TenantTx,
    tenant: &TenantId,
    me: Uuid,
    id: Uuid,
) -> Result<Option<Row>, sqlx::Error> {
    let asked = Asked::default();
    Ok(find(tx, (tenant, me), &asked, None, Some(id), 1)
        .await?
        .pop())
}

/// One listing, if it's what they asked for.
pub(super) async fn fits(
    tx: &mut TenantTx,
    tenant: &TenantId,
    me: Uuid,
    asked: &Asked,
    id: Uuid,
) -> Result<Option<Row>, sqlx::Error> {
    let found = find(tx, (tenant, me), asked, None, Some(id), 1).await?;
    Ok(found.into_iter().next())
}

/// The games listed over two minutes ago that nobody's been told of, the first listed first.
pub(super) async fn unannounced(
    tx: &mut TenantTx,
    tenant: &TenantId,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT id FROM listings
         WHERE tenant = $1 AND announced_at IS NULL AND made_at < now() - interval '2 minutes'
           AND starts_at > now() AND hidden_by IS NULL
         ORDER BY made_at, id LIMIT 50",
    )
    .bind(tenant.as_str())
    .fetch_all(&mut **tx)
    .await
}

/// Notes that people are being told of one. Returns whether they hadn't been.
pub(super) async fn announce(
    tx: &mut TenantTx,
    tenant: &TenantId,
    id: Uuid,
) -> Result<bool, sqlx::Error> {
    let done = sqlx::query(
        "UPDATE listings SET announced_at = now()
         WHERE tenant = $1 AND id = $2 AND announced_at IS NULL",
    )
    .bind(tenant.as_str())
    .bind(id)
    .execute(&mut **tx)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// A game that has started is only for those in it, until its listing goes, or while it's streamed. How long that is comes
/// from what the listing says, and one played online has to have opened its room.
///
/// The words searched are those a listing shows, so a group only its members know of has to stay out of them.
const FIND: &str = concat!("
    SELECT l.id, l.made_by, extract(epoch FROM l.starts_at)::bigint AS starts_at, l.says,
           s.id AS space, s.name AS space_name, m.name AS called,
           told.free, told.way, line.waiting, line.standby, line.turn, line.until, coalesce(mine.standby, false) AS stands_by,
           CASE WHEN mine.state = 'playing' AND l.starts_at BETWEEN now() AND now() + interval '1 day'
                THEN coalesce(mine.coming_at >= l.starts_at - interval '1 day', false) END AS still_coming,
           (SELECT q.weeks FROM game_series AS q WHERE q.tenant = $1 AND q.id = l.series) AS weeks,
           EXISTS (SELECT 1 FROM regulars AS r WHERE r.tenant = $1 AND r.series = l.series AND r.account = $24) AS regular,
           l.late_hours, coalesce(mine.state = 'playing'
                AND l.starts_at BETWEEN now() AND now() + l.late_hours * interval '1 hour' AND ",
           said_so!("mine"), ", false) AS late_to_leave,
           extract(epoch FROM l.answer_by)::bigint AS answer_by, mine.state AS seat, mine.called AS known_as, l.address,
           told.live, l.featured_at IS NOT NULL AS featured,
           (SELECT r.id FROM rooms AS r WHERE r.tenant = $1 AND r.listing = l.id) AS room, fit.seats AS fits_seats,
           (SELECT coalesce(jsonb_object_agg(k.kind, k.people), '{}')
            FROM (SELECT kind, count(*) AS people FROM kudos
                  WHERE tenant = $1 AND given_to = l.made_by AND NOT EXISTS (
                      SELECT 1 FROM profiles AS p
                      WHERE p.tenant = $1 AND p.account = l.made_by AND NOT p.shows_kudos)
                  GROUP BY kind) AS k) AS kudos,
           (SELECT coalesce(jsonb_agg(CASE WHEN f.person IS NULL THEN 'space' ELSE 'person' END ORDER BY f.person), '[]')
            FROM follows AS f WHERE f.tenant = $1 AND f.account = $24 AND f.space = s.id
                                AND (f.person IS NULL OR f.person = l.made_by)) AS follows,
           CASE WHEN p.kind = 'group' THEN p.id END AS group_id,
           CASE WHEN p.kind = 'group' THEN p.name END AS group_name,
           CASE WHEN p.kind = 'group' THEN p.joining END AS joining,
           fit.language AS fits_language, fit.day AS fits_day, fit.week AS fits_week, fit.hour AS fits_hour,
           rank.score
    FROM listings AS l
    JOIN scopes AS p ON p.tenant = $1 AND p.id = l.scope
    JOIN scopes AS s ON s.tenant = $1 AND s.id = coalesce(p.parent, p.id)
    LEFT JOIN scope_members AS m
        ON m.tenant = $1 AND m.scope = s.id AND m.account = l.made_by
    LEFT JOIN listing_seats AS mine
        ON mine.tenant = $1 AND mine.listing = l.id AND mine.account = $24
    CROSS JOIN LATERAL (
        SELECT (l.says->>'seats')::bigint - (
                   SELECT count(*) FROM listing_seats AS t
                   WHERE t.tenant = $1 AND t.listing = l.id AND t.state IN ('playing', 'offered', 'waiting')) AS free,
               l.says->>'stream' IS NOT NULL
                   AND l.starts_at BETWEEN now() - (l.says->>'minutes')::int * interval '1 minute' AND now()
                   AND (l.says->>'area' IS NOT NULL OR EXISTS (
                        SELECT 1 FROM rooms AS r WHERE r.tenant = $1 AND r.listing = l.id)) AS live,
               lower(split_part(l.says->>'language', '-', 1)) AS spoken,
               extract(epoch FROM l.starts_at)::bigint - $18 AS ahead,
               CASE WHEN l.says->>'taking' = 'invited' OR mine.state = 'invited' THEN 'instant'
                    WHEN l.says->>'taking' <> 'members' THEN l.says->>'taking'
                    WHEN EXISTS (SELECT 1 FROM scope_members AS n
                                 WHERE n.tenant = $1 AND n.scope = s.id AND n.account = $24) THEN 'instant'
                    ELSE 'request' END AS way
    ) AS told
    CROSS JOIN LATERAL (
        SELECT count(*) FILTER (WHERE t.state = 'waiting') AS waiting,
               count(*) FILTER (WHERE t.standby) AS standby,
               CASE WHEN mine.state = 'waiting'
                    THEN count(*) FILTER (WHERE t.state = 'waiting'
                                              AND (t.waits_from, t.id) <= (mine.waits_from, mine.id)) END AS turn,
               CASE WHEN mine.state = 'offered'
                    THEN extract(epoch FROM least(mine.offered_until, l.starts_at))::bigint END AS until
        FROM listing_seats AS t WHERE t.tenant = $1 AND t.listing = l.id AND t.state IN ('waiting', 'offered')
    ) AS line
    CROSS JOIN LATERAL (
        SELECT told.free > 0 AS seats, told.spoken = $19 AS language, told.ahead < 86400 AS day,
               told.ahead BETWEEN 86400 AND 604799 AS week,
               extract(hour FROM l.starts_at AT TIME ZONE 'UTC' + make_interval(mins => $20))
                   BETWEEN 8 AND 22 AS hour
    ) AS fit
    CROSS JOIN LATERAL (
        SELECT CASE WHEN $17 THEN 16 * fit.seats::int + 4 * fit.language::int + 2 * fit.hour::int + 2 * fit.day::int
                   + fit.week::int ELSE 0 END AS score
    ) AS rank
    WHERE l.tenant = $1 AND s.lists_games AND l.hidden_by IS NULL
      AND (l.says->>'taking' <> 'invited' OR l.made_by = $24 OR mine.state <> 'declined')
      AND (l.starts_at > now() OR (told.live AND NOT $26) OR ((l.made_by = $24 OR mine.state IN ('asked', 'playing') OR mine.standby) AND ($26 OR l.id = $5)))
      AND ($2::int IS NULL
           OR (-rank.score, l.starts_at, l.id) > (-$2::int, to_timestamp($3), $4::uuid))
      AND ($5::uuid IS NULL OR l.id = $5)
      AND ($6::text IS NULL OR to_tsquery('simple', $6) @@ to_tsvector('simple', concat_ws(' ',
           l.says->>'title', l.says->>'about', l.says->>'area', l.says->>'game', s.name,
           CASE WHEN p.kind = 'group' AND p.joining = 'open' THEN p.name END)))
      AND ($7::text IS NULL OR l.says->>'game' = $7)
      AND ($8::bigint IS NULL OR l.starts_at >= to_timestamp($8))
      AND ($9::bigint IS NULL OR l.starts_at < to_timestamp($9))
      AND ($10::int IS NULL OR (l.says->>'minutes')::int <= $10)
      AND ($11::boolean IS NULL OR (l.says->>'narrated')::boolean = $11)
      AND ($12::jsonb = 'null' OR $12 @> (l.says->'talking'))
      AND ($13::jsonb = 'null' OR $13 @> (l.says->'experience'))
      AND ($14::jsonb = 'null' OR $14 = to_jsonb(told.way))
      AND ($15::text IS NULL OR told.spoken = $15)
      AND l.says->'comforts' @> $16
      AND ($22::bigint IS NULL OR (extract(epoch FROM l.made_at) * 1000000)::bigint > $22)
      AND ($23::boolean IS NULL OR (l.says->>'area' IS NOT NULL) = $23)
      AND (NOT $25 OR told.free > 0)
      AND ($27::boolean IS NULL OR (l.says->'cost' IS NOT NULL) = $27)
      AND (NOT $28 OR s.in_feed)
      AND ($29::uuid IS NULL OR s.id = $29)
      AND (NOT $26 OR l.made_by = $24 OR mine.state NOT IN ('refused', 'declined'))
    ORDER BY rank.score DESC, l.starts_at, l.id LIMIT $21");

async fn find(
    tx: &mut TenantTx,
    (tenant, me): (&TenantId, Uuid),
    asked: &Asked,
    after: Option<After>,
    only: Option<Uuid>,
    most: i64,
) -> Result<Vec<Row>, sqlx::Error> {
    sqlx::query_as(FIND)
        .bind(tenant.as_str())
        .bind(after.map(|after| after.score))
        .bind(after.map(|after| after.starts_at))
        .bind(after.map(|after| after.id))
        .bind(only)
        .bind(&asked.words)
        .bind(&asked.game)
        .bind(asked.from)
        .bind(asked.until)
        .bind(asked.minutes)
        .bind(asked.narrated)
        .bind(Json(&asked.talking))
        .bind(Json(&asked.experience))
        .bind(Json(asked.taking))
        .bind(&asked.language)
        .bind(Json(&asked.comforts))
        .bind(asked.ranked)
        .bind(asked.as_of)
        .bind(&asked.theirs)
        .bind(asked.utc_offset)
        .bind(most)
        .bind(asked.since)
        .bind(asked.in_person)
        .bind(me)
        .bind(asked.free)
        .bind(asked.among == Among::Theirs)
        .bind(asked.costs)
        .bind(asked.among == Among::TheFeeds)
        .bind(match asked.among {
            Among::OneSpace(space) => Some(space),
            _ => None,
        })
        .fetch_all(&mut **tx)
        .await
}

/// Whether games in a place can be listed: its space says so. A personal space's never can.
pub(crate) async fn lists_games(
    tx: &mut TenantTx,
    tenant: &TenantId,
    place: Place,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM scopes AS p JOIN scopes AS s
                 ON s.tenant = $1 AND s.id = coalesce(p.parent, p.id)
             WHERE p.tenant = $1 AND p.id = $2 AND s.lists_games)",
    )
    .bind(tenant.as_str())
    .bind(place.id())
    .fetch_one(&mut **tx)
    .await
}

/// Says whether a space's games can be listed. Returns whether that changed anything. Turning it off takes down
/// the ones there are.
pub(super) async fn set_lists_games(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
    on: bool,
) -> Result<bool, sqlx::Error> {
    let changed = sqlx::query(
        "UPDATE scopes SET lists_games = $3, in_feed = in_feed AND $3
         WHERE tenant = $1 AND id = $2 AND lists_games <> $3",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(on)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    if !on {
        sqlx::query(
            "DELETE FROM listings AS l USING scopes AS p
             WHERE l.tenant = $1 AND p.tenant = $1 AND p.id = l.scope AND coalesce(p.parent, p.id) = $2",
        )
        .bind(tenant.as_str())
        .bind(space.0)
        .execute(&mut **tx)
        .await?;
    }
    Ok(changed > 0)
}

/// Whether the games listed in a place are in the instance's feed, if it has one: its space says so.
pub(super) async fn in_feed(
    tx: &mut TenantTx,
    tenant: &TenantId,
    place: Place,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM scopes AS p JOIN scopes AS s
                 ON s.tenant = $1 AND s.id = coalesce(p.parent, p.id)
             WHERE p.tenant = $1 AND p.id = $2 AND s.in_feed)",
    )
    .bind(tenant.as_str())
    .bind(place.id())
    .fetch_one(&mut **tx)
    .await
}

/// Says whether they are. Returns whether that changed anything.
pub(super) async fn set_in_feed(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
    on: bool,
) -> Result<bool, sqlx::Error> {
    let changed = sqlx::query(
        "UPDATE scopes SET in_feed = $3 WHERE tenant = $1 AND id = $2 AND in_feed <> $3",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(on)
    .execute(&mut **tx)
    .await?;
    Ok(changed.rows_affected() > 0)
}

/// How many hours before a game a space says it's late to give up a seat.
pub(crate) async fn late_hours(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
) -> Result<i16, sqlx::Error> {
    sqlx::query_scalar("SELECT late_hours FROM scopes WHERE tenant = $1 AND id = $2")
        .bind(tenant.as_str())
        .bind(space.0)
        .fetch_one(&mut **tx)
        .await
}

/// Changes it, for games listed from now on. Returns whether that changed anything.
pub(super) async fn set_late_hours(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
    hours: i16,
) -> Result<bool, sqlx::Error> {
    let changed = sqlx::query(
        "UPDATE scopes SET late_hours = $3 WHERE tenant = $1 AND id = $2 AND late_hours <> $3",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(hours)
    .execute(&mut **tx)
    .await?;
    Ok(changed.rows_affected() > 0)
}

/// Lists a game, unless whoever makes it has `most` waiting to start.
pub(super) async fn make(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (place, by): (Place, Uuid),
    (starts_at, says, address, template): (i64, &Saying, Option<&str>, Option<Uuid>),
    most: i64,
) -> Result<Option<Uuid>, sqlx::Error> {
    // Two at once would each miss the other. The account's row is locked, so they take turns.
    sqlx::query("SELECT 1 FROM accounts WHERE tenant = $1 AND id = $2 FOR UPDATE")
        .bind(tenant.as_str())
        .bind(by)
        .execute(&mut **tx)
        .await?;
    let waiting: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM listings WHERE tenant = $1 AND made_by = $2 AND starts_at > now()",
    )
    .bind(tenant.as_str())
    .bind(by)
    .fetch_one(&mut **tx)
    .await?;
    if waiting >= most {
        return Ok(None);
    }
    sqlx::query_scalar(
        "INSERT INTO listings (tenant, scope, made_by, starts_at, says, address, answer_by, late_hours, template)
         VALUES ($1, $2, $3, to_timestamp($4), $5, $6,
                 -- None if that would be as late as the start.
                 CASE WHEN $7 THEN nullif(least(greatest(to_timestamp($4) - interval '2 hours', now() + interval '2 hours'),
                                                to_timestamp($4)), to_timestamp($4)) END,
                 (SELECT s.late_hours FROM scopes AS p
                  JOIN scopes AS s ON s.tenant = $1 AND s.id = coalesce(p.parent, p.id)
                  WHERE p.tenant = $1 AND p.id = $2),
                 -- Only one they could have used here.
                 (SELECT t.id FROM listing_templates AS t JOIN scopes AS p ON p.tenant = $1 AND p.id = $2
                  WHERE t.tenant = $1 AND t.id = $8 AND t.hidden_by IS NULL
                    AND (t.account = $3 OR t.everyone OR t.scope = coalesce(p.parent, p.id))))
         RETURNING id",
    )
    .bind(tenant.as_str())
    .bind(place.id())
    .bind(by)
    .bind(starts_at)
    .bind(Json(says))
    .bind(address)
    .bind(says.lets_go)
    .bind(template)
    .fetch_one(&mut **tx)
    .await
    .map(Some)
}

/// Where a listing is, who made it and what it's called, whether or not it can be seen now, unless a moderator hid
/// it.
pub(super) async fn whose(
    tx: &mut TenantTx,
    tenant: &TenantId,
    id: Uuid,
) -> Result<Option<(Place, Uuid, String)>, sqlx::Error> {
    let found: Option<(Uuid, String, Uuid, String)> = sqlx::query_as(
        "SELECT p.id, p.kind, l.made_by, l.says->>'title' FROM listings AS l
         JOIN scopes AS p ON p.tenant = $1 AND p.id = l.scope
         WHERE l.tenant = $1 AND l.id = $2 AND l.hidden_by IS NULL",
    )
    .bind(tenant.as_str())
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(found.map(|(place, kind, by, title)| {
        let place = if kind == "group" {
            Place::Group(GroupId(place))
        } else {
            Place::Space(SpaceId(place))
        };
        (place, by, title)
    }))
}

/// The next games someone lists in a space and its groups, the soonest first.
pub(super) async fn run_by(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (space, account): (SpaceId, Uuid),
    most: i64,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT l.id FROM listings AS l JOIN scopes AS p ON p.tenant = $1 AND p.id = l.scope
         WHERE l.tenant = $1 AND l.made_by = $3 AND coalesce(p.parent, p.id) = $2
           AND l.hidden_by IS NULL AND l.starts_at > now()
         ORDER BY l.starts_at, l.id LIMIT $4",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(account)
    .bind(most)
    .fetch_all(&mut **tx)
    .await
}

/// What a listing says it costs, if it isn't free to play.
pub(super) async fn price(
    tx: &mut TenantTx,
    tenant: &TenantId,
    listing: Uuid,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar::<_, Option<String>>(
        "SELECT says->'cost'->>'price' FROM listings WHERE tenant = $1 AND id = $2",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .fetch_optional(&mut **tx)
    .await
    .map(Option::flatten)
}

/// When a listed game starts, in seconds since 1970.
/// Whether one says where it's streamed.
pub(super) async fn is_streamed(
    tx: &mut TenantTx,
    tenant: &TenantId,
    id: Uuid,
) -> Result<bool, sqlx::Error> {
    let found: Option<bool> = sqlx::query_scalar(
        "SELECT says->>'stream' IS NOT NULL FROM listings WHERE tenant = $1 AND id = $2",
    )
    .bind(tenant.as_str())
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(found == Some(true))
}

pub(super) async fn starts_at(
    tx: &mut TenantTx,
    tenant: &TenantId,
    id: Uuid,
) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT extract(epoch FROM starts_at)::bigint FROM listings WHERE tenant = $1 AND id = $2",
    )
    .bind(tenant.as_str())
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
}

/// Changes one that hasn't started. Returns whether there was one. If it starts at another time, everyone's asked again
/// whether they're coming. Nobody's seat is let go within two hours of a change to when it would be.
pub(super) async fn change(
    tx: &mut TenantTx,
    tenant: &TenantId,
    id: Uuid,
    (starts_at, says, address): (i64, &Saying, Option<&str>),
) -> Result<bool, sqlx::Error> {
    sqlx::query(
        "UPDATE listing_seats AS t
         SET coming_at = NULL,
             -- A seat that's kept for someone is let go in time for whoever's next.
             offered_until = CASE WHEN t.state = 'offered'
                 THEN least(t.offered_until, now() + (to_timestamp($3) - now()) / 2) END
         FROM listings AS l
         WHERE t.tenant = $1 AND t.listing = $2 AND l.tenant = $1 AND l.id = $2 AND l.starts_at <> to_timestamp($3)",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(starts_at)
    .execute(&mut **tx)
    .await?;
    let changed = sqlx::query(
        "UPDATE listings AS l
         SET starts_at = to_timestamp($3), says = $4, address = $5,
             answer_by = CASE WHEN NOT $6 THEN NULL
                              WHEN l.answer_by IS NOT NULL AND l.starts_at = to_timestamp($3) THEN l.answer_by
                              WHEN due.at < to_timestamp($3) THEN due.at END
         FROM (SELECT greatest(to_timestamp($3) - interval '2 hours', now() + interval '2 hours') AS at) AS due
         WHERE l.tenant = $1 AND l.id = $2 AND l.starts_at > now()",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(starts_at)
    .bind(Json(says))
    .bind(address)
    .bind(says.lets_go)
    .execute(&mut **tx)
    .await?;
    Ok(changed.rows_affected() == 1)
}

pub(super) async fn remove(
    tx: &mut TenantTx,
    tenant: &TenantId,
    id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM listings WHERE tenant = $1 AND id = $2")
        .bind(tenant.as_str())
        .bind(id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// The secret in the link to a listing, if it has one.
pub(super) async fn invite(
    tx: &mut TenantTx,
    tenant: &TenantId,
    id: Uuid,
) -> Result<Option<String>, sqlx::Error> {
    let found: Option<Option<String>> =
        sqlx::query_scalar("SELECT invite FROM listings WHERE tenant = $1 AND id = $2")
            .bind(tenant.as_str())
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?;
    Ok(found.flatten())
}

/// Gives a listing a link with this secret, or none.
pub(super) async fn set_invite(
    tx: &mut TenantTx,
    tenant: &TenantId,
    id: Uuid,
    invite: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE listings SET invite = $3 WHERE tenant = $1 AND id = $2")
        .bind(tenant.as_str())
        .bind(id)
        .bind(invite)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Deletes those of games that started over a day ago, once who came to them has been written down.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn sweep(tx: &mut TenantTx, tenant: &TenantId) -> Result<(), sqlx::Error> {
    records::write(tx, tenant).await?;
    template_games::write(tx, tenant).await?;
    sqlx::query("DELETE FROM listings WHERE tenant = $1 AND starts_at < now() - interval '1 day'")
        .bind(tenant.as_str())
        .execute(&mut **tx)
        .await?;
    Ok(())
}
