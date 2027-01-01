//! What a space's moderators write to a member as moderators, and what the member answers
//! ([ADR 0141](../../../../docs/adr/0141-writing-as-moderators.md)).
//!
//! Visibility: the member and everyone who moderates the space read all of it. The member is never told which moderator
//! wrote. A thread with nothing in it isn't there for the member, and nobody else is told that there's one at all.

use std::collections::BTreeSet;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::{Json, Router, routing::get, routing::post};
use uuid::Uuid;

use super::protocol::{
    Conversation, MessageRefused, Opened, Reading, Sending, TeamMessage, TeamThread,
    TeamThreadView, WritingTo,
};
use super::{Cant, MOST_A_MINUTE, Which, store as direct, takes_part};
use crate::account::session;
use crate::db::{self, TenantTx};
use crate::moderation::audit::log;
use crate::moderation::form::{Refused, ReportMade, ThingReport, may_report, refuse, unavailable};
use crate::moderation::store::{NewReport, Tx, announce, file_report};
use crate::moderation::{About, Audited, Role, Someone, blocks};
use crate::names::Verdict;
use crate::news::{self, protocol::NewsKind};
use crate::room::protocol::{ReportRefused, SayRefused};
use crate::room::words;
use crate::safety::{Audience, Capacity, Decision, Other, Question, Tie};
use crate::spaces::routes::{No, SignedIn, audience_of, begin, unavailable as cant};
use crate::spaces::store::{access, entry};
use crate::spaces::{Permission, Place, SpaceId, members};
use crate::tenant::TenantId;
use crate::{AppState, friends, reach};

/// The routes, for the rest of the messages' to guard with their own.
pub(super) fn routes(state: &AppState) -> Router<AppState> {
    let of = |path: &str| format!("/api/team-messages/{{thread}}{path}");
    Router::new()
        .route("/api/spaces/{space}/team-messages", get(all).post(open))
        .route(&of(""), get(read))
        .route(&of("/send"), post(send))
        .route(&of("/read"), post(note_read))
        .route(&of("/of/{message}/take-back"), post(take_back))
        .route(&of("/of/{message}/report"), post(report))
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            session::same_origin,
        ))
}

/// The role someone moderates a space in, if they do. The instance's team doesn't by being that: it reads what's reported.
async fn moderates(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
    space: SpaceId,
) -> Result<Option<Role>, sqlx::Error> {
    let access = access(tx, tenant, account, Place::Space(space)).await?;
    Ok(access.and_then(|access| access.own_role(Permission::Moderate)))
}

/// Which of these threads an account reads as one of the space's moderators.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn moderated(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
    threads: &[Uuid],
) -> Result<BTreeSet<Uuid>, sqlx::Error> {
    if threads.is_empty() {
        return Ok(BTreeSet::new());
    }
    let of: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT id, scope FROM team_threads WHERE tenant = $1 AND id = ANY($2) AND account <> $3",
    )
    .bind(tenant.as_str())
    .bind(threads)
    .bind(account)
    .fetch_all(&mut **tx)
    .await?;
    let mut theirs = BTreeSet::new();
    for (id, scope) in of {
        if moderates(tx, tenant, account, SpaceId(scope))
            .await?
            .is_some()
        {
            theirs.insert(id);
        }
    }
    Ok(theirs)
}

/// A thread, as one side of it.
#[derive(sqlx::FromRow)]
struct Side {
    scope: Uuid,
    /// The member.
    account: Uuid,
    space: String,
    /// What the member's called there, if they're still in it.
    member: Option<String>,
    /// Whether the member has something from the moderators that they haven't read, and the other way round.
    unread: bool,
    team_unread: bool,
    /// Whether whoever asks reads it as a moderator.
    #[sqlx(default)]
    team: bool,
}

/// Someone's side of a thread, if it's theirs to read.
async fn side(tx: &mut TenantTx, tenant: &TenantId, me: Uuid, id: Uuid) -> Result<Side, Cant> {
    let gone = || Cant(MessageRefused::NotFound);
    let found: Option<Side> = sqlx::query_as(
        "SELECT t.scope, t.account, s.name AS space, m.name AS member,
                EXISTS (SELECT 1 FROM team_messages AS w WHERE w.tenant = $1 AND w.thread = t.id
                        AND w.from_team AND NOT w.removed AND w.sequence > t.read_to) AS unread,
                EXISTS (SELECT 1 FROM team_messages AS w WHERE w.tenant = $1 AND w.thread = t.id
                        AND NOT w.from_team AND NOT w.removed AND w.sequence > t.team_read_to) AS team_unread
         FROM team_threads AS t JOIN scopes AS s ON s.tenant = $1 AND s.id = t.scope
         LEFT JOIN scope_members AS m ON m.tenant = $1 AND m.scope = t.scope AND m.account = t.account
         WHERE t.tenant = $1 AND t.id = $2",
    )
    .bind(tenant.as_str())
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    let side = found.ok_or_else(gone)?;
    if side.account == me {
        let begun: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM team_messages WHERE tenant = $1 AND thread = $2)",
        )
        .bind(tenant.as_str())
        .bind(id)
        .fetch_one(&mut **tx)
        .await?;
        return begun.then_some(side).ok_or_else(gone);
    }
    if moderates(tx, tenant, me, SpaceId(side.scope))
        .await?
        .is_none()
    {
        return Err(gone());
    }
    Ok(Side { team: true, ..side })
}

/// `GET /api/spaces/{space}/team-messages`: whom the space's moderators have written to, the last written in first. A
/// moderator isn't shown one about themself here.
async fn all(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
) -> Result<Json<Vec<TeamThread>>, Cant> {
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    if moderates(&mut tx, tenant, me, SpaceId(space))
        .await?
        .is_none()
    {
        return Err(Cant(MessageRefused::NotFound));
    }
    let threads = sqlx::query_as(
        "SELECT t.id, m.name AS member, last.from_team,
                CASE WHEN NOT last.removed THEN last.words END AS last,
                extract(epoch FROM last.sent_at)::bigint AS at,
                EXISTS (SELECT 1 FROM team_messages AS u WHERE u.tenant = $1 AND u.thread = t.id
                        AND NOT u.from_team AND NOT u.removed AND u.sequence > t.team_read_to) AS unread
         FROM team_threads AS t CROSS JOIN LATERAL (
             SELECT * FROM team_messages AS w WHERE w.tenant = $1 AND w.thread = t.id
             ORDER BY w.sequence DESC LIMIT 1) AS last
         LEFT JOIN scope_members AS m ON m.tenant = $1 AND m.scope = t.scope AND m.account = t.account
         WHERE t.tenant = $1 AND t.scope = $2 AND t.account <> $3 ORDER BY last.sequence DESC LIMIT 200",
    )
    .bind(tenant.as_str())
    .bind(space)
    .bind(me)
    .fetch_all(&mut *tx)
    .await?;
    Ok(Json(threads))
}

/// Whether someone can be written to by a moderator of a space now.
async fn can_reach(
    state: &AppState,
    tx: &mut TenantTx,
    (me, member, space): (Uuid, Uuid, SpaceId),
) -> Result<(), Cant> {
    let tenant = &state.tenant.id;
    let no = Cant(MessageRefused::CantMessage);
    if !takes_part(tx, tenant, member, space).await? {
        return Err(no);
    }
    let who = friends::person(tx, tenant, me).await?;
    let who = who.ok_or(Cant(MessageRefused::SignedOut))?;
    let Some(them) = friends::person(tx, tenant, member).await? else {
        return Err(no);
    };
    let to = Other {
        band: them.age.band,
        tie: Tie::ShareSpace,
        blocked: !blocks::between(tx, tenant, me, &[member]).await?.is_empty(),
        country: them.country,
    };
    let policy = state.rules.read_in(Place::Space(space)).await;
    let asked = Question::Message {
        to,
        capacity: Capacity::Moderator,
    };
    match policy.map_err(No::from)?.decide(who, asked) {
        Decision::Allow => Ok(()),
        Decision::Refuse(_) | Decision::Safer(_) => Err(no),
    }
}

/// `POST /api/spaces/{space}/team-messages`: opens the thread with a member, or finds it. Another moderator can't have one:
/// they'd read it as the team.
async fn open(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(WritingTo { member }): Json<WritingTo>,
) -> Result<Json<Opened>, Cant> {
    let tenant = &state.tenant.id;
    let space = SpaceId(space);
    let gone = Cant(MessageRefused::NotFound);
    let mut tx = begin(&state).await?;
    if moderates(&mut tx, tenant, me, space).await?.is_none() {
        return Err(gone);
    }
    let found = members::account_of(&mut tx, tenant, space, member).await?;
    let account = found.ok_or(gone)?;
    if moderates(&mut tx, tenant, account, space).await?.is_some() {
        return Err(Cant(MessageRefused::CantMessage));
    }
    can_reach(&state, &mut tx, (me, account, space)).await?;
    sqlx::query(
        "INSERT INTO team_threads (tenant, scope, account) VALUES ($1, $2, $3)
         ON CONFLICT (tenant, scope, account) DO NOTHING",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(account)
    .execute(&mut *tx)
    .await?;
    let id = sqlx::query_scalar(
        "SELECT id FROM team_threads WHERE tenant = $1 AND scope = $2 AND account = $3",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(account)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Opened { id }))
}

/// A message as it's kept.
#[derive(Clone, sqlx::FromRow)]
struct Row {
    id: Uuid,
    writer: Uuid,
    from_team: bool,
    words: String,
    removed: bool,
    at: i64,
    /// What its writer is called there, if they're still in the space.
    called: Option<String>,
}

/// `GET /api/team-messages/{thread}`: its last messages, or those before one of them.
async fn read(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
    Query(which): Query<Which>,
) -> Result<Json<TeamThreadView>, Cant> {
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    let side = side(&mut tx, tenant, me, id).await?;
    let mut rows: Vec<Row> = sqlx::query_as(
        "SELECT w.id, w.writer, w.from_team, w.words, w.removed, extract(epoch FROM w.sent_at)::bigint AS at, m.name AS called
         FROM team_messages AS w
         LEFT JOIN scope_members AS m ON m.tenant = $1 AND m.scope = $3 AND m.account = w.writer
         WHERE w.tenant = $1 AND w.thread = $2 AND ($4::uuid IS NULL OR w.sequence < (
             SELECT sequence FROM team_messages WHERE tenant = $1 AND thread = $2 AND id = $4))
         ORDER BY w.sequence DESC LIMIT $5",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(side.scope)
    .bind(which.before)
    .bind(direct::PAGE + 1)
    .fetch_all(&mut *tx)
    .await?;
    let page = usize::try_from(direct::PAGE).unwrap_or(usize::MAX);
    let earlier = rows.len() > page;
    rows.truncate(page);
    rows.reverse();
    let shown = |row: Row| TeamMessage {
        id: row.id,
        from_team: row.from_team,
        mine: row.writer == me,
        // The member isn't told which of the moderators it was.
        by: row.called.filter(|_| side.team && row.from_team),
        words: (!row.removed).then_some(row.words),
        at: row.at,
    };
    Ok(Json(TeamThreadView {
        messages: rows.into_iter().map(shown).collect(),
        team: side.team,
        scope: side.scope,
        space: side.space,
        member: side.member,
        earlier,
    }))
}

/// `POST /api/team-messages/{thread}/send`: writes as the space's moderators, or answers them.
async fn send(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
    Json(Sending { words: given }): Json<Sending>,
) -> Result<StatusCode, Cant> {
    let tenant = &state.tenant.id;
    let said = words::check(&given).map_err(|why| match why {
        SayRefused::TooLong => Cant(MessageRefused::TooLong),
        _ => Cant(MessageRefused::NoWords),
    })?;
    let mut tx = begin(&state).await?;
    // Two at once would each tell the other side.
    sqlx::query("SELECT 1 FROM team_threads WHERE tenant = $1 AND id = $2 FOR UPDATE")
        .bind(tenant.as_str())
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let side = side(&mut tx, tenant, me, id).await?;
    let space = SpaceId(side.scope);
    if side.team {
        can_reach(&state, &mut tx, (me, side.account, space)).await?;
    } else if !takes_part(&mut tx, tenant, me, space).await? {
        return Err(Cant(MessageRefused::CantMessage));
    }
    if direct::muted(&mut tx, tenant, me).await? {
        return Err(Cant(MessageRefused::Muted));
    }
    // A moderator can be in the same game as the member, and know things they don't.
    if reach::in_game(&mut tx, tenant, me).await? {
        return Err(Cant(MessageRefused::InGame));
    }
    let lately: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM team_messages
         WHERE tenant = $1 AND writer = $2 AND sent_at > now() - interval '1 minute'",
    )
    .bind(tenant.as_str())
    .bind(me)
    .fetch_one(&mut *tx)
    .await?;
    if lately >= MOST_A_MINUTE {
        return Err(Cant(MessageRefused::TooFast));
    }
    let policy = state.rules.read_in(Place::Space(space)).await;
    let policy = policy.map_err(cant)?;
    let audience = audience_of(&policy).unwrap_or(Audience::Mixed);
    if state.names.text(&said, policy.name_rules(audience)) == Verdict::Block {
        return Err(Cant(MessageRefused::BlockedWord));
    }
    keep(&mut tx, tenant, (id, me), (side.team, &said)).await?;
    if side.team {
        let place = Place::Space(space);
        let theirs = access(&mut tx, tenant, me, place).await?;
        let theirs = theirs.ok_or(Cant(MessageRefused::NotFound))?;
        let role = theirs.acted_as(Permission::Moderate);
        let done = entry(place, me, role, Audited::MemberWritten, Some(side.account));
        log(&mut tx, tenant, &done).await?;
    }
    tell(&mut tx, tenant, id, &side).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Keeps a message. Whoever writes has read what was there.
async fn keep(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (thread, writer): (Uuid, Uuid),
    (from_team, words): (bool, &str),
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "WITH sent AS (
             INSERT INTO team_messages (tenant, thread, writer, from_team, words) VALUES ($1, $2, $3, $4, $5)
             RETURNING sequence)
         UPDATE team_threads SET read_to = CASE WHEN $4 THEN read_to ELSE sent.sequence END,
                                 team_read_to = CASE WHEN $4 THEN sent.sequence ELSE team_read_to END
         FROM sent WHERE tenant = $1 AND id = $2",
    )
    .bind(tenant.as_str())
    .bind(thread)
    .bind(writer)
    .bind(from_team)
    .bind(words)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Tells the member that the moderators wrote, or those of the moderators who did that the member answered. Once is enough
/// until it's been read.
async fn tell(
    tx: &mut TenantTx,
    tenant: &TenantId,
    id: Uuid,
    side: &Side,
) -> Result<(), sqlx::Error> {
    if side.team {
        if !side.unread {
            let told = (id, NewsKind::TeamWrote, side.space.as_str());
            news::tell_thread(tx, tenant, side.account, told).await?;
        }
        return Ok(());
    }
    if side.team_unread {
        return Ok(());
    }
    let wrote: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT writer FROM team_messages WHERE tenant = $1 AND thread = $2 AND from_team",
    )
    .bind(tenant.as_str())
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    let name = side.member.as_deref().unwrap_or_default();
    for one in wrote {
        if moderates(tx, tenant, one, SpaceId(side.scope))
            .await?
            .is_some()
        {
            news::tell_thread(tx, tenant, one, (id, NewsKind::TeamAnswered, name)).await?;
        }
    }
    Ok(())
}

/// `POST /api/team-messages/{thread}/read`: notes how far the member has read, or the moderators have between them. Neither
/// is told.
async fn note_read(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
    Json(Reading { to }): Json<Reading>,
) -> Result<StatusCode, Cant> {
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    let side = side(&mut tx, tenant, me, id).await?;
    sqlx::query(
        "UPDATE team_threads AS t
         SET read_to = CASE WHEN $4 THEN t.read_to ELSE greatest(t.read_to, w.sequence) END,
             team_read_to = CASE WHEN $4 THEN greatest(t.team_read_to, w.sequence) ELSE t.team_read_to END
         FROM team_messages AS w
         WHERE t.tenant = $1 AND t.id = $2 AND w.tenant = $1 AND w.thread = $2 AND w.id = $3",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(to)
    .bind(side.team)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/team-messages/{thread}/of/{message}/take-back`: takes back one of their own.
async fn take_back(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((id, message)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, Cant> {
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    side(&mut tx, tenant, me, id).await?;
    let taken = sqlx::query(
        "UPDATE team_messages SET removed = true
         WHERE tenant = $1 AND thread = $2 AND writer = $3 AND id = $4",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(me)
    .bind(message)
    .execute(&mut *tx)
    .await?;
    if taken.rows_affected() == 0 {
        return Err(Cant(MessageRefused::NotFound));
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/team-messages/{thread}/of/{message}/report`: the member reports what a moderator wrote. It goes to the
/// instance's team, with what's round it and who wrote it, which the member isn't told.
///
/// # Errors
///
/// Refuses one that says too much, a message that isn't there or isn't from the moderators, and an account that has made
/// too many reports today.
async fn report(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((id, message)): Path<(Uuid, Uuid)>,
    Json(given): Json<ThingReport>,
) -> Result<(StatusCode, Json<ReportMade>), Refused> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let words = may_report(&mut tx, tenant, me, &given.words).await?;
    let gone = || refuse(ReportRefused::NotHere);
    let side = side(&mut tx, tenant, me, id).await.map_err(|_| gone())?;
    let round = round(&mut tx, tenant, side.scope, (id, message)).await;
    let round = round.map_err(unavailable)?;
    let about = round.iter().find(|row| row.id == message && row.from_team);
    let about = about.filter(|_| !side.team).ok_or_else(gone)?;
    let said = |row: &Row| {
        serde_json::json!({
            "id": row.id,
            "by_reporter": !row.from_team,
            "words": row.words,
            "taken_back": row.removed,
            "at": row.at,
        })
    };
    let report = NewReport {
        place: None,
        room: None,
        reporter: Some(Someone::Account(me)),
        about: About::Person,
        subject: Some(Someone::Account(about.writer)),
        photo: None,
        category: given.category,
        words,
        evidence: serde_json::json!({ "version": 1, "direct": {
            "message": message,
            "reported": about.called.as_deref().unwrap_or_default(),
            "reporter": side.member.as_deref().unwrap_or_default(),
            "for_space": side.space,
            "messages": round.iter().map(said).collect::<Vec<_>>(),
        }}),
    };
    let id = file_report(&mut tx, tenant, &report).await;
    let id = id.map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    announce(id, report.category);
    Ok((StatusCode::CREATED, Json(ReportMade { report: id })))
}

/// A message with up to 20 before it and 5 after, the first sent first.
async fn round(
    tx: &mut TenantTx,
    tenant: &TenantId,
    scope: Uuid,
    (id, message): (Uuid, Uuid),
) -> Result<Vec<Row>, sqlx::Error> {
    sqlx::query_as(
        "WITH sent AS (
             SELECT *, row_number() OVER (ORDER BY sequence) AS turn
             FROM team_messages WHERE tenant = $1 AND thread = $2)
         SELECT s.id, s.writer, s.from_team, s.words, s.removed, extract(epoch FROM s.sent_at)::bigint AS at, m.name AS called
         FROM sent AS s JOIN sent AS it ON it.id = $3
         LEFT JOIN scope_members AS m ON m.tenant = $1 AND m.scope = $4 AND m.account = s.writer
         WHERE s.turn BETWEEN it.turn - 20 AND it.turn + 5 ORDER BY s.turn",
    )
    .bind(tenant.as_str())
    .bind(id)
    .bind(message)
    .bind(scope)
    .fetch_all(&mut **tx)
    .await
}

/// What the moderators of someone's spaces have written to them, as they list it among their conversations.
pub(super) async fn to(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<Conversation>, sqlx::Error> {
    type Found = (Uuid, String, bool, Option<String>, bool, i64);
    let rows: Vec<Found> = sqlx::query_as(
        "SELECT t.id, s.name,
                EXISTS (SELECT 1 FROM team_messages AS u WHERE u.tenant = $1 AND u.thread = t.id
                        AND u.from_team AND NOT u.removed AND u.sequence > t.read_to),
                CASE WHEN NOT last.removed THEN last.words END, NOT last.from_team,
                extract(epoch FROM last.sent_at)::bigint
         FROM team_threads AS t JOIN scopes AS s ON s.tenant = $1 AND s.id = t.scope
         CROSS JOIN LATERAL (SELECT * FROM team_messages AS w WHERE w.tenant = $1 AND w.thread = t.id
                             ORDER BY w.sequence DESC LIMIT 1) AS last
         WHERE t.tenant = $1 AND t.account = $2",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await?;
    let view = |(id, name, unread, last, mine, at)| Conversation {
        id,
        name,
        team: true,
        waiting: false,
        unread,
        last,
        mine,
        at,
    };
    Ok(rows.into_iter().map(view).collect())
}

/// Deletes messages sent over `days` ago, and the threads that leaves with nothing in them.
pub(super) async fn sweep(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    days: i32,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM team_messages WHERE tenant = $1 AND sent_at < now() - make_interval(days => $2)",
    )
    .bind(tenant.as_str())
    .bind(days)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "DELETE FROM team_threads AS t WHERE t.tenant = $1 AND t.opened_at < now() - interval '1 day'
         AND NOT EXISTS (SELECT 1 FROM team_messages AS w WHERE w.tenant = $1 AND w.thread = t.id)",
    )
    .bind(tenant.as_str())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// What an account wrote as a moderator, or to a space's moderators, for its own download.
pub(super) async fn written(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<TeamMessageData>, sqlx::Error> {
    sqlx::query_as(
        "SELECT s.name AS space, w.from_team AS as_moderator, w.words, w.removed AS taken_back,
                to_char(w.sent_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS sent
         FROM team_messages AS w JOIN team_threads AS t ON t.tenant = $1 AND t.id = w.thread
         JOIN scopes AS s ON s.tenant = $1 AND s.id = t.scope
         WHERE w.tenant = $1 AND w.writer = $2 ORDER BY w.sequence",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

/// A message an account wrote as one of a space's moderators, or to them, in the last 30 days.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, serde::Serialize, sqlx::FromRow)]
pub struct TeamMessageData {
    /// The space.
    pub space: String,
    /// Whether it was written as a moderator there.
    pub as_moderator: bool,
    /// What it says.
    pub words: String,
    /// When it was sent.
    pub sent: String,
    /// Whether it took the message back.
    pub taken_back: bool,
}
