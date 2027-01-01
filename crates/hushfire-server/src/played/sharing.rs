//! Sharing how a game went with anyone who has its link ([ADR 0156](../../../../docs/adr/0156-sharing-a-recap.md)).
//!
//! Visibility: a game can be shared if its space lets its games be now, everyone in it was told so before it, and its words
//! come with the app or a pack that everyone here is offered. Only those who were in it can see its link, make it or turn it
//! off. Anyone with the link sees how it went by seat number. It names nobody and has nothing that anyone wrote, whoever's
//! looking.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderName, StatusCode};
use hushfire_board::board::Board;
use hushfire_engine::screen::moments::Moment;
use uuid::Uuid;

use super::protocol::{SharedRecap, Sharing, SharingGame};
use super::recaps::{again, own_row, replay};
use crate::AppState;
use crate::account::secret::Token;
use crate::client::ClientAddress;
use crate::db::TenantTx;
use crate::limits::{self, Limited};
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, begin, unavailable};
use crate::tenant::TenantId;

/// Asks search engines to leave an answer out.
const UNLISTED: [(HeaderName, &str); 1] = [(HeaderName::from_static("x-robots-tag"), "noindex")];

/// A game that can be shared.
#[derive(sqlx::FromRow)]
struct Shareable {
    game: String,
    pack: Option<String>,
    started_at: i64,
    minutes: i32,
    log: String,
    link: Option<String>,
}

/// Which game is asked about.
enum Which<'a> {
    /// By its id.
    Past(Uuid),
    /// By the secret in its link.
    Link(&'a Token),
}

async fn shareable(
    tx: &mut TenantTx,
    tenant: &TenantId,
    which: Which<'_>,
) -> Result<Option<Shareable>, sqlx::Error> {
    let (past, link) = match which {
        Which::Past(past) => (Some(past), None),
        Which::Link(link) => (None, Some(link.expose())),
    };
    sqlx::query_as(
        "SELECT g.game, g.pack, extract(epoch FROM g.started_at)::bigint AS started_at,
                (extract(epoch FROM g.ended_at - g.started_at) / 60)::integer AS minutes, l.log, l.link
         FROM past_logs AS l JOIN past_games AS g ON g.tenant = $1 AND g.id = l.past
         JOIN scopes AS s ON s.tenant = $1 AND s.id = g.scope
         JOIN scopes AS p ON p.tenant = $1 AND p.id = coalesce(s.parent, s.id)
         WHERE l.tenant = $1 AND (l.past = $2 OR l.link = $3) AND g.for_anyone AND p.recaps = 'anyone'
           AND (l.until IS NULL OR l.until > now())
           AND (g.pack IS NULL OR EXISTS (
               SELECT 1 FROM installed_packs AS i WHERE i.tenant = $1 AND i.fingerprint = g.pack))",
    )
    .bind(tenant.as_str())
    .bind(past)
    .bind(link)
    .fetch_optional(&mut **tx)
    .await
}

/// Whether a game can be shared, and its link if it has one, for someone who was in it.
pub(super) async fn of(
    tx: &mut TenantTx,
    tenant: &TenantId,
    past: Uuid,
) -> Result<Option<Sharing>, sqlx::Error> {
    let found = shareable(tx, tenant, Which::Past(past)).await?;
    Ok(found.map(|game| Sharing { link: game.link }))
}

/// `POST /api/account/games/{game}/share`: makes the link of a game someone was in, or turns it off. A game has one link,
/// whoever makes it. One that's made after another was turned off is new. It can be turned off even where games can't be
/// shared any more.
pub(super) async fn choose(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(line): Path<Uuid>,
    Json(SharingGame { shared }): Json<SharingGame>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let token = shared
        .then(Token::random)
        .transpose()
        .map_err(unavailable)?;
    let mut tx = begin(&state).await?;
    let past = own_row(&state, &mut tx, me, line).await?.past;
    if shared && of(&mut tx, tenant, past).await?.is_none() {
        return Err(No(SpaceRefused::NotFound));
    }
    sqlx::query(
        "UPDATE past_logs SET link = CASE WHEN $3::text IS NOT NULL THEN coalesce(link, $3) END
         WHERE tenant = $1 AND past = $2",
    )
    .bind(tenant.as_str())
    .bind(past)
    .bind(token.as_ref().map(Token::expose))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The game a link leads to. Every try is counted, so that nobody can keep the server busy.
async fn followed(state: &AppState, client: ClientAddress, link: &str) -> Result<Shareable, No> {
    let spent = limits::spend(state, client, Limited::Recap).await;
    if !spent.map_err(unavailable)? {
        return Err(No(SpaceRefused::TooMany));
    }
    let gone = No(SpaceRefused::NotFound);
    let link = Token::parse(link).ok_or(gone)?;
    let mut tx = begin(state).await?;
    let found = shareable(&mut tx, &state.tenant.id, Which::Link(&link)).await?;
    found.ok_or(gone)
}

/// `GET /api/recaps/{link}`: how a shared game went, for anyone.
pub(super) async fn recap(
    State(state): State<AppState>,
    client: ClientAddress,
    Path(link): Path<String>,
) -> Result<([(HeaderName, &'static str); 1], Json<SharedRecap>), No> {
    let game = followed(&state, client, &link).await?;
    let went = again(&game.log, Board::recap)?;
    let recap = SharedRecap {
        game: game.game,
        pack: game.pack,
        started_at: game.started_at,
        minutes: game.minutes,
        went: Box::new(went),
    };
    Ok((UNLISTED, Json(recap)))
}

/// `GET /api/recaps/{link}/replay`: the same game a moment at a time.
pub(super) async fn moments(
    State(state): State<AppState>,
    client: ClientAddress,
    Path(link): Path<String>,
) -> Result<([(HeaderName, &'static str); 1], Json<Vec<Moment>>), No> {
    let game = followed(&state, client, &link).await?;
    Ok((UNLISTED, replay(game.log).await?))
}
