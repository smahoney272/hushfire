//! Direct messages between two people, outside any game
//! ([ADR 0135](../../../../docs/adr/0135-direct-messages.md)).
//!
//! Visibility: only the two of them read a conversation, and moderators what one of them reports. Each knows the other by the
//! name they had where they met. Someone who can't be written to because of an age or a block is refused as anyone else
//! would be, and nobody is told that a message was read, deleted or left to wait. What a space's moderators write is in
//! [`team`].

pub mod protocol;
mod store;
mod team;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router, middleware};
use serde::Deserialize;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::account::session;
use crate::db::TenantTx;
use crate::friends;
use crate::moderation::form::{Refused, ReportMade, ThingReport, may_report, refuse, unavailable};
use crate::moderation::store::{NewReport, announce, file_report};
use crate::moderation::{About, Someone, blocks};
use crate::names::Verdict;
use crate::news::{self, protocol::NewsKind};
use crate::reach;
use crate::room::protocol::{ReportRefused, SayRefused};
use crate::room::words::{self, ListedSites};
use crate::safety::{
    AgeBand, Audience, Capacity, Decision, Other, Person, Question, Refusal, Rule, Safer, Tie,
};
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, begin, unavailable as cant};
use crate::spaces::store::access;
use crate::spaces::{Permission, Place, SpaceId, members};
use crate::tenant::TenantId;
use crate::{AppState, db};
use protocol::{
    Addressing, Conversation, ConversationView, DirectMessage, MessageRefusal, MessageRefused,
    Opened, Reading, Sending,
};
use store::{Pair, Side};
pub use team::TeamMessageData;
pub(crate) use team::moderated;

/// The most conversations someone can begin in a day.
const MOST_A_DAY: i64 = 20;
/// The most messages someone can send in a minute.
const MOST_A_MINUTE: i64 = 20;

/// The routes, if people have accounts here.
pub fn routes(state: &AppState) -> Router<AppState> {
    if !state.tenant.settings.accounts.on() {
        return Router::new();
    }
    let of = |path: &str| format!("/api/messages/{{conversation}}{path}");
    Router::new()
        .route("/api/messages", get(all).post(open))
        .route(&of(""), get(read))
        .route(&of("/send"), post(send))
        .route(&of("/answer"), post(answer))
        .route(&of("/read"), post(note_read))
        .route(&of("/clear"), post(clear))
        .route(&of("/block"), post(block))
        .route(&of("/of/{message}/take-back"), post(take_back))
        .route(&of("/of/{message}/report"), post(report))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            session::same_origin,
        ))
        .merge(team::routes(state))
}

/// Why something about messages wasn't done, and its status.
struct Cant(MessageRefused);

impl From<No> for Cant {
    fn from(No(why): No) -> Self {
        Self(match why {
            SpaceRefused::SignedOut => MessageRefused::SignedOut,
            SpaceRefused::NotFound => MessageRefused::NotFound,
            _ => MessageRefused::Unavailable,
        })
    }
}

impl From<sqlx::Error> for Cant {
    fn from(error: sqlx::Error) -> Self {
        No::from(error).into()
    }
}

impl IntoResponse for Cant {
    fn into_response(self) -> Response {
        let status = match self.0 {
            MessageRefused::SignedOut => StatusCode::UNAUTHORIZED,
            MessageRefused::NotFound => StatusCode::NOT_FOUND,
            MessageRefused::NoWords
            | MessageRefused::TooLong
            | MessageRefused::BlockedWord
            | MessageRefused::NoLinks => StatusCode::BAD_REQUEST,
            MessageRefused::CantMessage
            | MessageRefused::YouChose
            | MessageRefused::NotHere
            | MessageRefused::Muted => StatusCode::FORBIDDEN,
            MessageRefused::InGame | MessageRefused::NoAnswerYet => StatusCode::CONFLICT,
            MessageRefused::TooMany | MessageRefused::TooFast => StatusCode::TOO_MANY_REQUESTS,
            MessageRefused::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        };
        (status, Json(MessageRefusal { reason: self.0 })).into_response()
    }
}

/// `GET /api/messages`: someone's conversations, the last written in first.
async fn all(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
) -> Result<Json<Vec<Conversation>>, Cant> {
    let mut tx = begin(&state).await?;
    let mut all = store::all(&mut tx, &state.tenant.id, me).await?;
    all.extend(team::to(&mut tx, &state.tenant.id, me).await?);
    all.sort_by_key(|one| std::cmp::Reverse(one.at));
    Ok(Json(all))
}

/// Whom they mean, and where the two met, if they did.
async fn met(state: &AppState, me: Uuid, to: Addressing) -> Result<Option<Pair>, Cant> {
    let tenant = &state.tenant.id;
    let mut tx = begin(state).await?;
    match to {
        Addressing::Friend(id) => Ok(store::friend(&mut tx, tenant, me, id).await?),
        Addressing::Played(id) => {
            let found = friends::mate(&mut tx, tenant, me, id).await?;
            Ok(found.map(|(other, their_name, my_name)| Pair {
                me,
                other,
                met: None,
                my_name,
                their_name,
            }))
        }
        Addressing::Member { space, member } => {
            let of = SpaceId(space);
            if !takes_part(&mut tx, tenant, me, of).await? {
                return Ok(None);
            }
            let Some(other) = members::account_of(&mut tx, tenant, of, member).await? else {
                return Ok(None);
            };
            let found = friends::called(&mut tx, tenant, of, (me, other)).await?;
            Ok(found.map(|(my_name, their_name)| Pair {
                me,
                other,
                met: Some(space),
                my_name,
                their_name,
            }))
        }
    }
}

/// Whether an account is in a space, and let in.
async fn takes_part(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
    space: SpaceId,
) -> Result<bool, sqlx::Error> {
    let access = access(tx, tenant, account, Place::Space(space)).await?;
    Ok(access.is_some_and(|access| access.may(Permission::TakePart)))
}

/// How one of two people may write to the other now: at once, or for the other to choose whether to answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Allowed {
    /// Whether it waits for the other to choose to answer.
    asking: bool,
    /// The age band of whoever writes.
    band: AgeBand,
}

/// Whether someone may write to someone they met in this space, or in a game. What they share anywhere else doesn't count:
/// they'd have another conversation there, where they may go by other names.
async fn may_write(
    state: &AppState,
    tx: &mut TenantTx,
    (me, other, met): (Uuid, Uuid, Option<Uuid>),
    links: bool,
) -> Result<Allowed, Cant> {
    let tenant = &state.tenant.id;
    let who: Option<Person> = friends::person(tx, tenant, me).await?;
    let who = who.ok_or(Cant(MessageRefused::SignedOut))?;
    let them = friends::person(tx, tenant, other).await?;
    let them = them.ok_or(Cant(MessageRefused::CantMessage))?;
    let mut place = None;
    let tie = if friends::are_friends(tx, tenant, me, other).await? {
        Tie::Friends
    } else if let Some(space) = met.map(SpaceId)
        && takes_part(tx, tenant, me, space).await?
        && takes_part(tx, tenant, other, space).await?
    {
        place = Some(Place::Space(space));
        Tie::ShareSpace
    } else {
        Tie::Strangers
    };
    // Whoever keeps others from writing can't write to them either, or nobody could answer.
    if !reach::chosen(tx, tenant, me).await?.messages.include(tie) {
        return Err(Cant(MessageRefused::YouChose));
    }
    if !reach::chosen(tx, tenant, other)
        .await?
        .messages
        .include(tie)
    {
        return Err(Cant(MessageRefused::CantMessage));
    }
    let policy = if let Some(place) = place {
        state.rules.read_in(place).await.map_err(No::from)?
    } else {
        (*state.rules.read().await.map_err(cant)?).clone()
    };
    let to = Other {
        band: them.age.band,
        tie,
        blocked: !blocks::between(tx, tenant, me, &[other]).await?.is_empty(),
        country: them.country,
    };
    let capacity = Capacity::Themselves;
    let mut decided = policy.decide(who, Question::Message { to, capacity });
    if links && !matches!(decided, Decision::Refuse(_)) {
        decided = policy.decide(who, Question::MessageLink { to });
    }
    let asking = match decided {
        Decision::Allow => false,
        Decision::Safer(Safer::RequestInbox) => true,
        Decision::Refuse(Refusal::Rule { rule, .. }) => {
            return Err(Cant(match rule {
                Rule::DirectMessages => MessageRefused::NotHere,
                Rule::MinorLinks => MessageRefused::NoLinks,
                _ => MessageRefused::CantMessage,
            }));
        }
        Decision::Refuse(Refusal::Private) | Decision::Safer(_) => {
            return Err(Cant(MessageRefused::CantMessage));
        }
    };
    Ok(Allowed {
        asking,
        band: who.age.band,
    })
}

/// `POST /api/messages`: opens the conversation with someone, or finds it. The other sees nothing until there's a message.
async fn open(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Json(to): Json<Addressing>,
) -> Result<Json<Opened>, Cant> {
    let tenant = &state.tenant.id;
    let pair = met(&state, me, to).await?.filter(|pair| pair.other != me);
    let pair = pair.ok_or(Cant(MessageRefused::NotFound))?;
    let mut tx = begin(&state).await?;
    friends::lock(&mut tx, tenant, (me, pair.other)).await?;
    if let Some(id) = store::between(&mut tx, tenant, &pair).await? {
        return Ok(Json(Opened { id }));
    }
    let to = (me, pair.other, pair.met);
    let allowed = may_write(&state, &mut tx, to, false).await?;
    if store::begun_today(&mut tx, tenant, me).await? >= MOST_A_DAY {
        return Err(Cant(MessageRefused::TooMany));
    }
    let id = store::open(&mut tx, tenant, &pair, allowed.asking).await?;
    tx.commit().await?;
    Ok(Json(Opened { id }))
}

/// Someone's side of a conversation, or that there's no such one.
async fn side(tx: &mut TenantTx, tenant: &TenantId, me: Uuid, id: Uuid) -> Result<Side, Cant> {
    let side = store::side(tx, tenant, me, id).await?;
    side.ok_or(Cant(MessageRefused::NotFound))
}

/// Which messages to read.
#[derive(Debug, Deserialize)]
struct Which {
    /// Those before this one, rather than the last.
    before: Option<Uuid>,
}

/// `GET /api/messages/{conversation}`: its last messages, or those before one of them.
async fn read(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
    Query(which): Query<Which>,
) -> Result<Json<ConversationView>, Cant> {
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    let side = side(&mut tx, tenant, me, id).await?;
    let mut rows = store::read(&mut tx, tenant, me, (id, which.before)).await?;
    let page = usize::try_from(store::PAGE).unwrap_or(usize::MAX);
    let earlier = rows.len() > page;
    rows.truncate(page);
    rows.reverse();
    Ok(Json(ConversationView {
        name: side.known_as,
        waiting: side.waiting,
        messages: rows.into_iter().map(shown).collect(),
        earlier,
    }))
}

/// A message as the two of them see it.
fn shown(row: store::Row) -> DirectMessage {
    let words = (!row.removed).then_some(row.words);
    DirectMessage {
        id: row.id,
        mine: row.mine,
        // One that couldn't have a link was refused when it was sent.
        links: words.as_deref().map_or_default(links),
        words,
        at: row.at,
    }
}

/// The links in a message.
fn links(said: &str) -> Vec<String> {
    words::links(said, &ListedSites::default(), |_| true)
}

/// `POST /api/messages/{conversation}/send`.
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
    let to = side(&mut tx, tenant, me, id).await?.other;
    friends::lock(&mut tx, tenant, (me, to)).await?;
    let side = side(&mut tx, tenant, me, id).await?;
    let links = !links(&said).is_empty();
    let allowed = may_write(&state, &mut tx, (me, to, side.met), links).await?;
    if store::muted(&mut tx, tenant, me).await? {
        return Err(Cant(MessageRefused::Muted));
    }
    // Whoever's in a game knows things that others in it don't, and they could be friends.
    if reach::in_game(&mut tx, tenant, me).await? {
        return Err(Cant(MessageRefused::InGame));
    }
    if allowed.asking && side.other_waits && side.wrote > 0 {
        return Err(Cant(MessageRefused::NoAnswerYet));
    }
    if store::sent_lately(&mut tx, tenant, me).await? >= MOST_A_MINUTE {
        return Err(Cant(MessageRefused::TooFast));
    }
    // Both are minors if either is, and what they read is checked as it is in rooms they can join.
    if allowed.band != AgeBand::Adult {
        let policy = state.rules.read().await;
        let policy = policy.map_err(cant)?;
        let rules = policy.name_rules(Audience::TeensOnly);
        if state.names.text(&said, rules) == Verdict::Block {
            return Err(Cant(MessageRefused::BlockedWord));
        }
    }
    store::send(&mut tx, tenant, me, (id, &said)).await?;
    if side.other_waits && !allowed.asking {
        store::answer(&mut tx, tenant, to, id).await?;
    }
    // Once is enough until they've read it.
    if !side.other_unread {
        let known = &side.known_to_other_as;
        news::tell_as(&mut tx, tenant, (to, me), (NewsKind::Messaged, known)).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/messages/{conversation}/answer`: lets a stranger who wrote go on writing.
async fn answer(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, Cant> {
    let mut tx = begin(&state).await?;
    side(&mut tx, &state.tenant.id, me, id).await?;
    store::answer(&mut tx, &state.tenant.id, me, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/messages/{conversation}/read`: notes how far they've read, which the other isn't told.
async fn note_read(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
    Json(Reading { to }): Json<Reading>,
) -> Result<StatusCode, Cant> {
    let mut tx = begin(&state).await?;
    store::note_read(&mut tx, &state.tenant.id, me, (id, to)).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/messages/{conversation}/clear`: deletes what's in it, for whoever asks and not for the other.
async fn clear(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, Cant> {
    let mut tx = begin(&state).await?;
    side(&mut tx, &state.tenant.id, me, id).await?;
    store::clear(&mut tx, &state.tenant.id, me, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/messages/{conversation}/block`: blocks the other, everywhere here. They aren't told.
async fn block(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, Cant> {
    let tenant = &state.tenant.id;
    let mut tx = begin(&state).await?;
    let side = side(&mut tx, tenant, me, id).await?;
    blocks::block(&mut tx, tenant, me, side.other, &side.known_as).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/messages/{conversation}/of/{message}/take-back`: takes back one of their own. Moderators can still read it.
async fn take_back(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path((id, message)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, Cant> {
    let mut tx = begin(&state).await?;
    if !store::take_back(&mut tx, &state.tenant.id, me, (id, message)).await? {
        return Err(Cant(MessageRefused::NotFound));
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/messages/{conversation}/of/{message}/report`: reports what the other wrote, with what's round it. It goes to
/// the instance's team wherever they met, because what two people say to each other isn't their space's to read.
///
/// # Errors
///
/// Refuses one that says too much, a message that isn't there or is their own, and an account that has made too many reports
/// today.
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
    let side = store::side(&mut tx, tenant, me, id).await;
    let side = side.map_err(unavailable)?.ok_or_else(gone)?;
    let round = store::round(&mut tx, tenant, me, (id, message)).await;
    let round = round.map_err(unavailable)?;
    if !round.iter().any(|row| row.id == message && !row.mine) {
        return Err(gone());
    }
    let said = |row: &store::Row| {
        serde_json::json!({
            "id": row.id,
            "by_reporter": row.mine,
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
        subject: Some(Someone::Account(side.other)),
        photo: None,
        category: given.category,
        words,
        evidence: serde_json::json!({ "version": 1, "direct": {
            "message": message,
            "reported": side.known_as,
            "reporter": side.known_to_other_as,
            "messages": round.iter().map(said).collect::<Vec<_>>(),
        }}),
    };
    let id = file_report(&mut tx, tenant, &report)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    announce(id, report.category);
    Ok((StatusCode::CREATED, Json(ReportMade { report: id })))
}

/// Forgets what was written over `days` ago.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn sweep(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
    days: i32,
) -> Result<(), sqlx::Error> {
    store::sweep(tx, tenant, days).await?;
    team::sweep(tx, tenant, days).await
}

/// What an account wrote as one of a space's moderators, or to them, in its own download.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn written_to_teams(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<TeamMessageData>, sqlx::Error> {
    team::written(tx, tenant, account).await
}

/// What an account wrote to others, in its own download.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn written(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<DirectMessageData>, sqlx::Error> {
    store::written(tx, tenant, account).await
}

/// A direct message an account wrote in the last 30 days, in its own download.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, serde::Serialize, sqlx::FromRow)]
pub struct DirectMessageData {
    /// What it knows whoever it wrote to as.
    pub to: String,
    /// What it says.
    pub words: String,
    /// When it was sent.
    pub sent: String,
    /// Whether it took the message back.
    pub taken_back: bool,
}
