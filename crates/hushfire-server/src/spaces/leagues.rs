//! Leagues: seasons of games a space chooses to run, with standings only it sees
//! ([ADR 0145](../../../../docs/adr/0145-leagues.md)).
//!
//! Visibility: everyone in the space sees a league's standings, which name only those who joined it. A game is in them
//! once everything hidden in it has been shown, so they never say anything its players don't know.

use std::collections::{BTreeMap, BTreeSet};

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Serialize;
use uuid::Uuid;

use super::protocol::{
    LeagueView, Leagues, MakingLeague, NextSeason, Season, SpaceRefused, Standing,
};
use super::routes::{No, SignedIn, allowed, audience_of, begin, check_place_name};
use super::store::{Tx, entry, space_of};
use super::{Access, GroupId, Permission, Place, SpaceId, members};
use crate::AppState;
use crate::db::TenantTx;
use crate::moderation::Audited;
use crate::moderation::audit::{NewEntry, log};
use crate::safety::Audience;
use crate::tenant::TenantId;

/// The most a space can have.
const MOST: i64 = 5;
/// How many seasons of each are kept, with the one being played.
const SEASONS_KEPT: i32 = 12;
/// The points for playing a game to its end.
const FOR_PLAYING: i64 = 1;
/// The points for winning one, besides those.
const FOR_WINNING: i64 = 2;

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/spaces/{space}/leagues", get(of_space).post(make))
        .route("/api/groups/{group}/leagues", get(of_group))
        .route("/api/spaces/{space}/leagues/{league}/join", post(join))
        .route("/api/spaces/{space}/leagues/{league}/leave", post(leave))
        .route("/api/spaces/{space}/leagues/{league}/season", post(next))
        .route("/api/spaces/{space}/leagues/{league}/remove", post(remove))
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    name: String,
    season: i32,
}

/// How one player's games have gone in a season. Someone who has joined and not played yet has none, in no season.
#[derive(sqlx::FromRow)]
struct Played {
    league: Uuid,
    member: Uuid,
    me: bool,
    season: Option<i32>,
    games: i64,
    wins: i64,
}

/// `GET /api/spaces/{space}/leagues`: its leagues with their standings, for its members.
async fn of_space(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
) -> Result<Json<Leagues>, No> {
    list(&state, me, Place::Space(SpaceId(space))).await
}

/// `GET /api/groups/{group}/leagues`: those of the group's space, for the group's members.
async fn of_group(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(group): Path<Uuid>,
) -> Result<Json<Leagues>, No> {
    list(&state, me, Place::Group(GroupId(group))).await
}

async fn list(state: &AppState, me: Uuid, place: Place) -> Result<Json<Leagues>, No> {
    let tenant = &state.tenant.id;
    let mut tx = begin(state).await?;
    let access = allowed(state, &mut tx, me, place, Permission::TakePart).await?;
    let space = space_of(&mut tx, tenant, place).await?;
    let space = space.ok_or(No(SpaceRefused::NotFound))?;
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT id, name, season FROM leagues WHERE tenant = $1 AND scope = $2 ORDER BY made_at, id",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .fetch_all(&mut *tx)
    .await?;
    let played = played(&mut tx, tenant, space, me).await?;
    // Only those the space's own page lists, so nobody it hides is named here.
    let there = members::members(&mut tx, tenant, Place::Space(space), false, false).await?;
    tx.commit().await?;
    let names: BTreeMap<Uuid, String> = there.into_iter().map(|m| (m.id, m.name)).collect();
    Ok(Json(Leagues {
        manages: matches!(place, Place::Space(_)) && access.may(Permission::ChangeSettings),
        most: MOST,
        leagues: rows
            .into_iter()
            .map(|row| shown(row, &played, &names))
            .collect(),
    }))
}

async fn played(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
    me: Uuid,
) -> Result<Vec<Played>, sqlx::Error> {
    sqlx::query_as(
        "SELECT p.league, m.id AS member, p.account = $3 AS me, r.season,
                count(r.game) AS games, count(*) FILTER (WHERE r.won) AS wins
         FROM league_players AS p
         JOIN scope_members AS m ON m.tenant = $1 AND m.scope = p.scope AND m.account = p.account
         LEFT JOIN league_results AS r
             ON r.tenant = $1 AND r.league = p.league AND r.account = p.account
         WHERE p.tenant = $1 AND p.scope = $2
         GROUP BY p.league, m.id, p.account, r.season",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(me)
    .fetch_all(&mut **tx)
    .await
}

/// A league with the season being played first, which has everyone who joined, then the others with those who played.
fn shown(row: Row, played: &[Played], names: &BTreeMap<Uuid, String>) -> LeagueView {
    let here = || played.iter().filter(|p| p.league == row.id);
    let mut seasons: BTreeSet<i32> = here().filter_map(|p| p.season).collect();
    seasons.insert(row.season);
    let standings = |season: i32| {
        let games = |p: &&Played| p.season == Some(season);
        let mut people: Vec<Standing> = here()
            .filter(games)
            .filter_map(|p| standing(p, names, (p.games, p.wins)))
            .collect();
        if season == row.season {
            let playing: BTreeSet<Uuid> = here().filter(games).map(|p| p.member).collect();
            let mut others: BTreeMap<Uuid, &Played> = here().map(|p| (p.member, p)).collect();
            others.retain(|member, _| !playing.contains(member));
            people.extend(others.values().filter_map(|p| standing(p, names, (0, 0))));
        }
        people.sort_by(|a, b| b.points.cmp(&a.points).then_with(|| a.name.cmp(&b.name)));
        let points: Vec<i64> = people.iter().map(|p| p.points).collect();
        for person in &mut people {
            // Those with as many points share a place.
            person.place = 1 + points.iter().filter(|p| **p > person.points).count();
        }
        Season { season, people }
    };
    LeagueView {
        id: row.id,
        season: row.season,
        joined: here().any(|p| p.me),
        seasons: seasons.iter().rev().copied().map(standings).collect(),
        name: row.name,
    }
}

fn standing(
    who: &Played,
    names: &BTreeMap<Uuid, String>,
    (games, wins): (i64, i64),
) -> Option<Standing> {
    Some(Standing {
        place: 0,
        name: names.get(&who.member)?.clone(),
        me: who.me,
        points: games * FOR_PLAYING + wins * FOR_WINNING,
        games,
        wins,
    })
}

/// `POST /api/spaces/{space}/leagues`: starts one, for whoever changes the space's settings.
async fn make(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(space): Path<Uuid>,
    Json(MakingLeague { name }): Json<MakingLeague>,
) -> Result<StatusCode, No> {
    let place = Place::Space(SpaceId(space));
    let tenant = &state.tenant.id;
    let policy = state.rules.read_in(place).await?;
    let audience = audience_of(&policy).unwrap_or(Audience::Mixed);
    let mut tx = begin(&state).await?;
    let access = allowed(&state, &mut tx, me, place, Permission::ChangeSettings).await?;
    let name = check_place_name(&state, &mut tx, &policy, audience, &name).await?;
    // The space is locked, so two at once can't both be the last.
    sqlx::query("SELECT 1 FROM scopes WHERE tenant = $1 AND id = $2 FOR UPDATE")
        .bind(tenant.as_str())
        .bind(space)
        .execute(&mut *tx)
        .await?;
    let there: i64 =
        sqlx::query_scalar("SELECT count(*) FROM leagues WHERE tenant = $1 AND scope = $2")
            .bind(tenant.as_str())
            .bind(space)
            .fetch_one(&mut *tx)
            .await?;
    if there >= MOST {
        return Err(No(SpaceRefused::TooManyLeagues));
    }
    sqlx::query("INSERT INTO leagues (tenant, scope, name) VALUES ($1, $2, $3)")
        .bind(tenant.as_str())
        .bind(space)
        .bind(&name)
        .execute(&mut *tx)
        .await?;
    note(
        &mut tx,
        tenant,
        (me, &access, place),
        Audited::LeagueMade,
        name,
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn note(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (me, access, place): (Uuid, &Access, Place),
    did: Audited,
    league: String,
) -> Result<(), No> {
    let role = access.acted_as(Permission::ChangeSettings);
    let entry = NewEntry {
        thing: Some(league),
        ..entry(place, me, role, did, None)
    };
    Ok(log(tx, tenant, &entry).await?)
}

/// `POST /api/spaces/{space}/leagues/{league}/join`: has this member's games count in it from now on.
async fn join(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((space, league)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, No> {
    let place = Place::Space(SpaceId(space));
    let mut tx = begin(&state).await?;
    allowed(&state, &mut tx, me, place, Permission::TakePart).await?;
    let name = name_of(&mut tx, &state.tenant.id, SpaceId(space), league).await?;
    name.ok_or(No(SpaceRefused::NotFound))?;
    sqlx::query(
        "INSERT INTO league_players (tenant, league, account, scope) VALUES ($1, $2, $3, $4)
         ON CONFLICT DO NOTHING",
    )
    .bind(state.tenant.id.as_str())
    .bind(league)
    .bind(me)
    .bind(space)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/spaces/{space}/leagues/{league}/leave`: takes this member out of it, with all their results.
async fn leave(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((space, league)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, No> {
    let mut tx = begin(&state).await?;
    sqlx::query(
        "DELETE FROM league_players
         WHERE tenant = $1 AND league = $2 AND account = $3 AND scope = $4",
    )
    .bind(state.tenant.id.as_str())
    .bind(league)
    .bind(me)
    .bind(space)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/spaces/{space}/leagues/{league}/season`: starts the next season, with nobody having any points.
async fn next(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((space, league)): Path<(Uuid, Uuid)>,
    Json(NextSeason { after }): Json<NextSeason>,
) -> Result<StatusCode, No> {
    let place = Place::Space(SpaceId(space));
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    let access = allowed(&state, &mut tx, me, place, Permission::ChangeSettings).await?;
    let name = name_of(&mut tx, tenant, SpaceId(space), league).await?;
    let name = name.ok_or(No(SpaceRefused::NotFound))?;
    // Two people pressing it at once start one season.
    let season: Option<i32> = sqlx::query_scalar(
        "UPDATE leagues SET season = season + 1
         WHERE tenant = $1 AND id = $2 AND season = $3 RETURNING season",
    )
    .bind(tenant.as_str())
    .bind(league)
    .bind(after)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(season) = season {
        sqlx::query(
            "DELETE FROM league_results WHERE tenant = $1 AND league = $2 AND season <= $3",
        )
        .bind(tenant.as_str())
        .bind(league)
        .bind(season - SEASONS_KEPT)
        .execute(&mut *tx)
        .await?;
        let who = (me, &access, place);
        note(&mut tx, tenant, who, Audited::LeagueSeason, name).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/spaces/{space}/leagues/{league}/remove`: deletes one with its standings.
async fn remove(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((space, league)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, No> {
    let place = Place::Space(SpaceId(space));
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    let access = allowed(&state, &mut tx, me, place, Permission::ChangeSettings).await?;
    if let Some(name) = name_of(&mut tx, tenant, SpaceId(space), league).await? {
        sqlx::query("DELETE FROM leagues WHERE tenant = $1 AND id = $2")
            .bind(tenant.as_str())
            .bind(league)
            .execute(&mut *tx)
            .await?;
        let who = (me, &access, place);
        note(&mut tx, tenant, who, Audited::LeagueRemoved, name).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What a space's league is called, if it has it.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn name_of(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    space: SpaceId,
    league: Uuid,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar("SELECT name FROM leagues WHERE tenant = $1 AND id = $2 AND scope = $3")
        .bind(tenant.as_str())
        .bind(league)
        .bind(space.0)
        .fetch_optional(&mut **tx)
        .await
}

/// Which of a room's games one is.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Game<'a> {
    pub(crate) room: &'a str,
    pub(crate) number: i32,
}

/// Counts a game in its league for each of those who played it and have joined, with whether they won. The season is the
/// one being played now.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn count(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    league: Uuid,
    game: Game<'_>,
    played: &[(Uuid, bool)],
) -> Result<(), sqlx::Error> {
    let (accounts, won): (Vec<Uuid>, Vec<bool>) = played.iter().copied().unzip();
    sqlx::query(
        "INSERT INTO league_results (tenant, league, account, room, game, season, won)
         SELECT p.tenant, p.league, p.account, $3, $4, l.season, w.won
         FROM unnest($5::uuid[], $6::boolean[]) AS w (account, won)
         JOIN league_players AS p ON p.tenant = $1 AND p.league = $2 AND p.account = w.account
         JOIN leagues AS l ON l.tenant = $1 AND l.id = $2
         ON CONFLICT (tenant, league, account, room, game) DO UPDATE SET won = EXCLUDED.won",
    )
    .bind(tenant.as_str())
    .bind(league)
    .bind(game.room)
    .bind(game.number)
    .bind(accounts)
    .bind(won)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Takes a game back out, when its Narrator goes back to before its end.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn uncount(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    league: Uuid,
    game: Game<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM league_results WHERE tenant = $1 AND league = $2 AND room = $3 AND game = $4",
    )
    .bind(tenant.as_str())
    .bind(league)
    .bind(game.room)
    .bind(game.number)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// One season of a league someone's in, for their download.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct LeagueData {
    /// What the league is called.
    pub name: String,
    /// The space it's in.
    pub space: String,
    /// The season, or none if none of their games has counted yet.
    pub season: Option<i32>,
    /// How many of their games counted.
    pub games: i64,
    /// How many of those they won.
    pub wins: i64,
}

/// The leagues an account is in, with how each season went.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn of_account(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<LeagueData>, sqlx::Error> {
    sqlx::query_as(
        "SELECT l.name, s.name AS space, r.season,
                count(r.game) AS games, count(*) FILTER (WHERE r.won) AS wins
         FROM league_players AS p
         JOIN leagues AS l ON l.tenant = $1 AND l.id = p.league
         JOIN scopes AS s ON s.tenant = $1 AND s.id = p.scope
         LEFT JOIN league_results AS r
             ON r.tenant = $1 AND r.league = p.league AND r.account = p.account
         WHERE p.tenant = $1 AND p.account = $2
         GROUP BY l.id, l.name, s.name, r.season ORDER BY s.name, l.name, l.id, r.season",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}
