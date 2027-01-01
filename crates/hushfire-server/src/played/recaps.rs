//! Looking back on a game that's over ([ADR 0152](../../../../docs/adr/0152-recaps.md)).
//!
//! Visibility: those who were in a game and keep theirs can see how it went. So can members of the space or group it was
//! in, if the space lets them now and everyone in the game was told so before it. Nobody else is told there was a game.
//! It's what everyone in it was shown once it was over. A seat is named only to someone who'd know whose it is: as a friend,
//! or as a space both are in names its members, and to someone who wasn't there only if that person lets them see which
//! games they play.

use std::collections::{BTreeMap, BTreeSet};

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use hushfire_board::board::{Board, BoardError, Saved};
use hushfire_engine::screen::moments::Moment;
use uuid::Uuid;

use super::protocol::{Chapter, ChooseRecaps, GameThere, RecapView, Recaps};
use super::{notes, sharing};
use crate::AppState;
use crate::db::TenantTx;
use crate::friends;
use crate::moderation::Audited;
use crate::moderation::audit::{NewEntry, log};
use crate::safety::{Decision, Policy, Question};
use crate::shown;
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, allowed, begin, unavailable};
use crate::spaces::store::{access, entry};
use crate::spaces::{GroupId, Permission, Place, SpaceId};
use crate::tenant::TenantId;

/// The most games of a space that are listed, the latest ones.
const MOST: i64 = 50;

/// A game to look back on.
#[derive(sqlx::FromRow)]
pub(super) struct Row {
    pub(super) past: Uuid,
    game: String,
    pack: Option<String>,
    started_at: i64,
    minutes: i32,
    log: String,
    /// Whether whoever's looking ran it.
    ran: bool,
}

/// Whoever's looking, and as what.
enum Looking<'a> {
    /// They were in it.
    There,
    /// They're a member of where it was.
    Member(&'a Policy),
}

/// `GET /api/account/games/{game}/recap`: how one of someone's own games went.
pub(super) async fn own(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(line): Path<Uuid>,
) -> Result<Json<RecapView>, No> {
    let mut tx = begin(&state).await?;
    let row = own_row(&state, &mut tx, me, line).await?;
    recap(&state, &mut tx, me, row, &Looking::There).await
}

/// `GET /api/account/games/{game}/replay`: the same game a moment at a time.
pub(super) async fn own_replay(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(line): Path<Uuid>,
) -> Result<Json<Vec<Moment>>, No> {
    let row = own_row(&state, &mut begin(&state).await?, me, line).await?;
    replay(row.log).await
}

/// `GET /api/account/games/{game}/chapters`: when its phases began, for a video of it. Only for those who were in it, who
/// saw when they did.
pub(super) async fn chapters(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(line): Path<Uuid>,
) -> Result<Json<Vec<Chapter>>, No> {
    let row = own_row(&state, &mut begin(&state).await?, me, line).await?;
    let built = tokio::task::spawn_blocking(move || again(&row.log, Board::chapters));
    let chapters = built.await.map_err(unavailable)??;
    let told = chapters.into_iter().map(|c| Chapter {
        when: c.when,
        at: c.at,
    });
    Ok(Json(told.collect()))
}

/// One of someone's own games, if it can be looked back on.
pub(super) async fn own_row(
    state: &AppState,
    tx: &mut TenantTx,
    me: Uuid,
    line: Uuid,
) -> Result<Row, No> {
    let found: Option<Row> = sqlx::query_as(
        "SELECT g.id AS past, g.game, g.pack, extract(epoch FROM g.started_at)::bigint AS started_at,
                (extract(epoch FROM g.ended_at - g.started_at) / 60)::integer AS minutes, l.log, s.ran
         FROM past_seats AS s JOIN past_games AS g ON g.tenant = $1 AND g.id = s.past
         JOIN past_logs AS l ON l.tenant = $1 AND l.past = g.id
         WHERE s.tenant = $1 AND s.account = $2 AND s.id = $3 AND (l.until IS NULL OR l.until > now())",
    )
    .bind(state.tenant.id.as_str())
    .bind(me)
    .bind(line)
    .fetch_optional(&mut **tx)
    .await?;
    found.ok_or(No(SpaceRefused::NotFound))
}

/// The space and the groups in it that someone takes part in, if the space shows its members how its games went.
async fn places(
    tx: &mut TenantTx,
    tenant: &TenantId,
    me: Uuid,
    space: SpaceId,
) -> Result<Vec<Uuid>, sqlx::Error> {
    let member_of: Vec<Uuid> = sqlx::query_scalar(
        "SELECT s.id FROM scope_members AS m JOIN scopes AS s ON s.tenant = $1 AND s.id = m.scope
         WHERE m.tenant = $1 AND m.account = $2 AND (s.id = $3 OR s.parent = $3)
           AND EXISTS (SELECT 1 FROM scopes AS p WHERE p.tenant = $1 AND p.id = $3 AND p.recaps IN ('members', 'anyone'))",
    )
    .bind(tenant.as_str())
    .bind(me)
    .bind(space.0)
    .fetch_all(&mut **tx)
    .await?;
    let mut places = Vec::new();
    for id in member_of {
        let place = if id == space.0 {
            Place::Space(space)
        } else {
            Place::Group(GroupId(id))
        };
        let theirs = access(tx, tenant, me, place).await?;
        if theirs.is_some_and(|access| access.may(Permission::TakePart)) {
            places.push(id);
        }
    }
    Ok(places)
}

/// `GET /api/spaces/{space}/games`: the games played there that its members can look back on, the latest first.
pub(super) async fn there(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
) -> Result<Json<Vec<GameThere>>, No> {
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    let places = places(&mut tx, tenant, me, SpaceId(space)).await?;
    if places.is_empty() {
        return Err(No(SpaceRefused::NotFound));
    }
    let games = sqlx::query_as(
        "SELECT g.id, g.game, g.pack, CASE WHEN s.parent IS NOT NULL THEN s.name END AS \"group\", g.players,
                extract(epoch FROM g.started_at)::bigint AS started_at,
                (extract(epoch FROM g.ended_at - g.started_at) / 60)::integer AS minutes
         FROM past_games AS g JOIN scopes AS s ON s.tenant = $1 AND s.id = g.scope
         JOIN past_logs AS l ON l.tenant = $1 AND l.past = g.id
         WHERE g.tenant = $1 AND g.scope = ANY($2) AND g.for_members AND (l.until IS NULL OR l.until > now())
         ORDER BY g.started_at DESC, g.id LIMIT $3",
    )
    .bind(tenant.as_str())
    .bind(places)
    .bind(MOST);
    Ok(Json(games.fetch_all(&mut *tx).await?))
}

/// `GET /api/spaces/{space}/games/{game}/recap`: how one of them went.
pub(super) async fn one_there(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((space, game)): Path<(Uuid, Uuid)>,
) -> Result<Json<RecapView>, No> {
    let policy = state.rules.read_in(Place::Space(SpaceId(space))).await?;
    let mut tx = begin(&state).await?;
    let row = row_there(&state, &mut tx, me, (SpaceId(space), game)).await?;
    recap(&state, &mut tx, me, row, &Looking::Member(&policy)).await
}

/// `GET /api/spaces/{space}/games/{game}/replay`: the same game a moment at a time.
pub(super) async fn replay_there(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((space, game)): Path<(Uuid, Uuid)>,
) -> Result<Json<Vec<Moment>>, No> {
    let mut tx = begin(&state).await?;
    let row = row_there(&state, &mut tx, me, (SpaceId(space), game)).await?;
    replay(row.log).await
}

/// One of a space's games, if its members can look back on it and this is one of them.
async fn row_there(
    state: &AppState,
    tx: &mut TenantTx,
    me: Uuid,
    (space, game): (SpaceId, Uuid),
) -> Result<Row, No> {
    let tenant = &state.tenant.id;
    let places = places(tx, tenant, me, space).await?;
    let found: Option<Row> = sqlx::query_as(
        "SELECT g.id AS past, g.game, g.pack, extract(epoch FROM g.started_at)::bigint AS started_at,
                (extract(epoch FROM g.ended_at - g.started_at) / 60)::integer AS minutes, l.log, EXISTS (
                    SELECT 1 FROM past_seats AS s WHERE s.tenant = $1 AND s.past = g.id AND s.account = $4 AND s.ran) AS ran
         FROM past_games AS g JOIN past_logs AS l ON l.tenant = $1 AND l.past = g.id
         WHERE g.tenant = $1 AND g.scope = ANY($2) AND g.for_members AND g.id = $3
           AND (l.until IS NULL OR l.until > now())",
    )
    .bind(tenant.as_str())
    .bind(places)
    .bind(game)
    .bind(me)
    .fetch_optional(&mut **tx)
    .await?;
    found.ok_or(No(SpaceRefused::NotFound))
}

/// Reads a kept game again. One that a later version can't read is as gone as one that was deleted.
pub(super) fn again<T>(
    log: &str,
    read: impl Fn(&Board) -> Result<Option<T>, BoardError>,
) -> Result<T, No> {
    let found = Saved::parse(log).and_then(Board::resume);
    let found = found.and_then(|board| read(&board));
    let found = found.unwrap_or_else(|error| {
        tracing::error!(%error, "a game that's over couldn't be read again");
        None
    });
    found.ok_or(No(SpaceRefused::NotFound))
}

/// Builds every moment of a game, away from the threads that answer everyone else: a long game has hundreds.
pub(super) async fn replay(log: String) -> Result<Json<Vec<Moment>>, No> {
    let built = tokio::task::spawn_blocking(move || again(&log, Board::moments));
    built.await.map_err(unavailable)?.map(Json)
}

async fn recap(
    state: &AppState,
    tx: &mut TenantTx,
    me: Uuid,
    row: Row,
    looking: &Looking<'_>,
) -> Result<Json<RecapView>, No> {
    let tenant = &state.tenant.id;
    let went = again(&row.log, Board::recap)?;
    // Only on their own page of it, where they can change it.
    let sharing = match looking {
        Looking::There => sharing::of(tx, tenant, row.past).await?,
        Looking::Member(_) => None,
    };
    let held: Vec<(i16, Uuid)> = sqlx::query_as(
        "SELECT seat, account FROM past_seats
         WHERE tenant = $1 AND past = $2 AND seat IS NOT NULL AND account IS NOT NULL",
    )
    .bind(tenant.as_str())
    .bind(row.past)
    .fetch_all(&mut **tx)
    .await?;
    let held: BTreeMap<Uuid, usize> = held
        .into_iter()
        .filter_map(|(seat, account)| Some((account, usize::try_from(seat).ok()?)))
        .collect();
    let others: Vec<Uuid> = held.keys().copied().filter(|one| *one != me).collect();
    let mut names = super::names(state, tx, me, &others).await?;
    let was_there = matches!(looking, Looking::There) || held.contains_key(&me);
    if let Looking::Member(policy) = looking
        && !was_there
    {
        let shows = who_shows(tx, tenant, me, (&row.game, policy), &others).await?;
        names.retain(|account, _| shows.contains(account));
    }
    let seats = held.values().max().map_or(0, |last| last + 1);
    let mut called = vec![None; seats];
    for (account, name) in names {
        if let Some(seat) = held.get(&account) {
            called[*seat] = Some(name);
        }
    }
    Ok(Json(RecapView {
        game: row.game,
        pack: row.pack,
        started_at: row.started_at,
        minutes: row.minutes,
        names: called,
        ran: row.ran,
        sharing,
        notes: notes::of(tx, tenant, me, row.past).await?,
        you: held.get(&me).and_then(|seat| u16::try_from(*seat).ok()),
        went: Box::new(went),
    }))
}

/// Which of these people let someone who wasn't there see that they played a game.
async fn who_shows(
    tx: &mut TenantTx,
    tenant: &TenantId,
    me: Uuid,
    (game, policy): (&String, &Policy),
    whom: &[Uuid],
) -> Result<BTreeSet<Uuid>, No> {
    let who = friends::person(tx, tenant, me).await?;
    let who = who.ok_or(No(SpaceRefused::SignedOut))?;
    let mut shows = BTreeSet::new();
    for one in whom {
        let Some(of) = friends::other(tx, tenant, me, *one).await? else {
            continue;
        };
        let theirs = shown::chosen(tx, tenant, *one).await?;
        let allowed = policy.decide(who, Question::SeeHistory { of }) == Decision::Allow;
        if allowed && theirs.games && !theirs.hidden.contains(game) {
            shows.insert(*one);
        }
    }
    Ok(shows)
}

/// Who can see how a space's games went.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn of_space(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
) -> Result<Recaps, sqlx::Error> {
    sqlx::query_scalar("SELECT recaps FROM scopes WHERE tenant = $1 AND id = $2")
        .bind(tenant.as_str())
        .bind(space.0)
        .fetch_one(&mut **tx)
        .await
}

/// `POST /api/spaces/{space}/recaps`.
pub(super) async fn choose(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(ChooseRecaps { who }): Json<ChooseRecaps>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let place = Place::Space(SpaceId(space));
    let mut tx = begin(&state).await?;
    let access = allowed(&state, &mut tx, me, place, Permission::ChangeSettings).await?;
    let changed =
        sqlx::query("UPDATE scopes SET recaps = $3 WHERE tenant = $1 AND id = $2 AND recaps <> $3");
    let changed = changed.bind(tenant.as_str()).bind(space).bind(who);
    if changed.execute(&mut *tx).await?.rows_affected() > 0 {
        if who == Recaps::Nobody {
            sqlx::query(
                "DELETE FROM past_logs AS l USING past_games AS g, scopes AS s
                 WHERE l.tenant = $1 AND g.tenant = $1 AND s.tenant = $1 AND g.id = l.past AND s.id = g.scope
                   AND (s.id = $2 OR s.parent = $2)",
            )
            .bind(tenant.as_str())
            .bind(space)
            .execute(&mut *tx)
            .await?;
        }
        let role = access.acted_as(Permission::ChangeSettings);
        let entry = NewEntry {
            after: Some(serde_json::json!({ "recaps": who })),
            ..entry(place, me, role, Audited::RecapsChanged, None)
        };
        log(&mut tx, tenant, &entry).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
