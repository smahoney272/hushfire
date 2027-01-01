//! Friends, and whom someone played with lately ([ADR 0134](../../../../docs/adr/0134-friends.md)).
//!
//! Visibility: someone's friends are only theirs. Each knows the other by the name they had where they met. Someone who said no
//! isn't said to have, and someone who can't be asked because of an age or a block is refused as anyone else would be.

pub mod protocol;
mod store;

pub(crate) use store::{called, lock, mate};

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router, middleware};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::AppState;
use crate::account::{self, session};
use crate::db::TenantTx;
use crate::moderation::blocks;
use crate::news::{self, protocol::NewsKind};
use crate::reach;
use crate::safety::{Capacity, Decision, Other, Person, Policy, Question, Rules, RulesError, Tie};
use crate::spaces::protocol::SpaceRefused;
use crate::spaces::routes::{No, SignedIn, begin, unavailable};
use crate::spaces::store::access;
use crate::spaces::{Permission, Place, SpaceId, members};
use crate::tenant::TenantId;
use protocol::{Befriending, Friend, FriendsView, Known};
use store::State as Stands;

/// The most friends someone can have, with those they've asked.
const MOST: i64 = 500;
/// The most people someone can ask in a day.
const MOST_A_DAY: i64 = 20;

/// The routes, if people have accounts here.
pub fn routes(state: &AppState) -> Router<AppState> {
    if !state.tenant.settings.accounts.on() {
        return Router::new();
    }
    Router::new()
        .route("/api/friends", get(friends))
        .route("/api/friends/ask", post(ask))
        .route("/api/friends/{friend}/accept", post(accept))
        .route("/api/friends/{friend}/remove", post(remove))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            session::same_origin,
        ))
}

/// Someone as the policy engine sees them, or `None` if their account is gone.
pub(crate) async fn person(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Option<Person>, sqlx::Error> {
    let Some(row) = account::store::account(tx, tenant, account).await? else {
        return Ok(None);
    };
    account::person(tx, tenant, &row).await.map(Some)
}

/// How someone else stands to an account, or `None` if their account is gone.
pub(crate) async fn other(
    tx: &mut TenantTx,
    tenant: &TenantId,
    me: Uuid,
    whom: Uuid,
) -> Result<Option<Other>, sqlx::Error> {
    let Some(them) = person(tx, tenant, whom).await? else {
        return Ok(None);
    };
    Ok(Some(Other {
        band: them.age.band,
        tie: store::tie(tx, tenant, me, whom).await?,
        blocked: !blocks::between(tx, tenant, me, &[whom]).await?.is_empty(),
        country: them.country,
    }))
}

/// Ends the friendships and requests of someone who's just said they're younger with those the instance's rules now keep
/// them apart from, on both sides. Nobody is told why.
///
/// # Errors
///
/// Returns an error if the database fails, or the rules can't be read.
pub(crate) async fn part_from_those_kept_apart(
    tx: &mut TenantTx,
    tenant: &TenantId,
    rules: &Rules,
    (me, who): (Uuid, Person),
) -> Result<(), RulesError> {
    let policy = rules.read().await?;
    for whom in store::everyone(tx, tenant, me).await? {
        let of = other(tx, tenant, me, whom).await?;
        // Whoever may be in touch may see when the other is about.
        let kept =
            of.is_some_and(|of| policy.decide(who, Question::SeeDoing { of }) == Decision::Allow);
        if !kept {
            store::part(tx, tenant, (me, whom), false).await?;
        }
    }
    Ok(())
}

/// `GET /api/friends`.
async fn friends(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
) -> Result<Json<FriendsView>, No> {
    let tenant = &state.tenant.id;
    let policy = state.rules.read().await.map_err(unavailable)?;
    let mut tx = begin(&state).await?;
    let who = person(&mut tx, tenant, me).await?;
    let who = who.ok_or(No(SpaceRefused::SignedOut))?;
    let mut could = Vec::new();
    for (account, known) in store::played(&mut tx, tenant, me).await? {
        let Some(whom) = other(&mut tx, tenant, me, account).await? else {
            continue;
        };
        // Someone who can't be asked is left out. A gap doesn't say why: most who play have no account.
        let may = |question| policy.decide(who, question) == Decision::Allow;
        if may(Question::BeSuggested { whom }) && may(Question::Befriend { whom }) {
            could.push((whom.tie, account, known));
        }
    }
    let ties: Vec<_> = could.iter().map(|(tie, who, _)| (*who, *tie)).collect();
    let open = reach::may_ask(&mut tx, tenant, &ties).await?;
    could.retain(|(_, account, _)| open.contains(account));
    let mine = reach::chosen(&mut tx, tenant, me).await?.messages;
    // Someone like them, so it's only the settings that say no.
    let writes = |tie| {
        let to = Other {
            band: who.age.band,
            tie,
            blocked: false,
            country: None,
        };
        let capacity = Capacity::Themselves;
        let decided = policy.decide(who, Question::Message { to, capacity });
        mine.include(tie) && !matches!(decided, Decision::Refuse(_))
    };
    let friends = friends_of(&mut tx, tenant, &policy, me).await?;
    Ok(Json(FriendsView {
        writes_to_friends: writes(Tie::Friends),
        writes_to_played: writes(Tie::Strangers),
        friends,
        asking: store::standing(&mut tx, tenant, me, Stands::Asking).await?,
        asked: store::standing(&mut tx, tenant, me, Stands::Asked).await?,
        played: could.into_iter().map(|(_, _, known)| known).collect(),
    }))
}

/// Someone's friends, with what each lets them see.
async fn friends_of(
    tx: &mut TenantTx,
    tenant: &TenantId,
    policy: &Policy,
    me: Uuid,
) -> Result<Vec<Friend>, sqlx::Error> {
    let who = store::friends(tx, tenant, me).await?;
    let accounts: Vec<Uuid> = who.values().copied().collect();
    let mut seen = reach::doing(tx, tenant, policy, (me, &accounts)).await?;
    let known = store::standing(tx, tenant, me, Stands::Friends).await?;
    let friend = |known: Known| Friend {
        doing: who
            .get(&known.id)
            .and_then(|account| seen.remove(account))
            .unwrap_or_default(),
        known,
    };
    Ok(known.into_iter().map(friend).collect())
}

/// Who one of an account's friends is, and what it knows them as.
pub(crate) async fn friend(
    tx: &mut TenantTx,
    tenant: &TenantId,
    me: Uuid,
    id: Uuid,
) -> Result<Option<(Uuid, String)>, sqlx::Error> {
    let who = store::friends(tx, tenant, me).await?;
    let known = store::standing(tx, tenant, me, Stands::Friends).await?;
    let known = known.into_iter().find(|known| known.id == id);
    Ok(known.and_then(|known| Some((*who.get(&id)?, known.name))))
}

/// Someone to ask, what each of the two is called where they met, and the rules there.
pub(crate) struct Met {
    /// Who.
    pub whom: Uuid,
    /// What they're called there.
    pub called: String,
    me: String,
    /// The space they met in, if it wasn't in a game.
    space: Option<Uuid>,
    /// The rules where they met.
    pub policy: Policy,
}

/// Whom they mean, if they did meet.
pub(crate) async fn met(state: &AppState, me: Uuid, asked: Befriending) -> Result<Option<Met>, No> {
    let tenant = &state.tenant.id;
    match asked {
        Befriending::Played(mate) => {
            let policy = (*state.rules.read().await.map_err(unavailable)?).clone();
            let mut tx = begin(state).await?;
            let found = store::mate(&mut tx, tenant, me, mate).await?;
            Ok(found.map(|(whom, called, me)| Met {
                whom,
                called,
                me,
                space: None,
                policy,
            }))
        }
        Befriending::Member { space, member } => {
            let space = SpaceId(space);
            let place = Place::Space(space);
            let policy = state.rules.read_in(place).await?;
            let mut tx = begin(state).await?;
            let access = access(&mut tx, tenant, me, place).await?;
            if !access.is_some_and(|access| access.may(Permission::TakePart)) {
                return Ok(None);
            }
            let Some(whom) = members::account_of(&mut tx, tenant, space, member).await? else {
                return Ok(None);
            };
            let found = store::called(&mut tx, tenant, space, (me, whom)).await?;
            Ok(found.map(|(me, called)| Met {
                whom,
                called,
                me,
                space: Some(space.0),
                policy,
            }))
        }
    }
}

/// `POST /api/friends/ask`: asks someone, or says yes if they've asked already. Whoever asked someone who has said no is
/// told what they'd be told otherwise.
async fn ask(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Json(asked): Json<Befriending>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let met = met(&state, me, asked).await?;
    let met = met.filter(|met| met.whom != me);
    let met = met.ok_or(No(SpaceRefused::NotFound))?;
    let mut tx = begin(&state).await?;
    store::lock(&mut tx, tenant, (me, met.whom)).await?;
    may_befriend(&mut tx, tenant, &met.policy, (me, met.whom)).await?;
    match store::between(&mut tx, tenant, (me, met.whom)).await? {
        (Some(Stands::Friends | Stands::Asked), _) => return Ok(StatusCode::NO_CONTENT),
        (_, Some(Stands::Asked)) => befriend(&mut tx, tenant, (me, met.whom)).await?,
        _ => {
            // They may have chosen not to be asked. It's the same refusal as any other.
            let tie = store::tie(&mut tx, tenant, me, met.whom).await?;
            if reach::may_ask(&mut tx, tenant, &[(met.whom, tie)])
                .await?
                .is_empty()
            {
                return Err(No(SpaceRefused::CantBefriend));
            }
            let (all, today) = store::count(&mut tx, tenant, me).await?;
            if all >= MOST {
                return Err(No(SpaceRefused::TooManyFriends));
            }
            if today >= MOST_A_DAY {
                return Err(No(SpaceRefused::AskedTooMany));
            }
            let pair = (me, met.whom);
            if store::ask(&mut tx, tenant, pair, (&met.me, &met.called), met.space).await? {
                news::tell_of(&mut tx, tenant, (met.whom, me), NewsKind::Befriend).await?;
            }
        }
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Refuses unless one account may ask another to be friends. It says the same whatever the reason.
async fn may_befriend(
    tx: &mut TenantTx,
    tenant: &TenantId,
    policy: &Policy,
    (me, whom): (Uuid, Uuid),
) -> Result<(), No> {
    let who = person(tx, tenant, me).await?;
    let who = who.ok_or(No(SpaceRefused::SignedOut))?;
    let no = No(SpaceRefused::CantBefriend);
    let whom = other(tx, tenant, me, whom).await?.ok_or(no)?;
    match policy.decide(who, Question::Befriend { whom }) {
        Decision::Allow => Ok(()),
        Decision::Safer(_) | Decision::Refuse(_) => Err(no),
    }
}

/// Makes two people friends, one of whom asked the other, and tells whoever asked.
async fn befriend(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (me, asker): (Uuid, Uuid),
) -> Result<(), sqlx::Error> {
    store::befriend(tx, tenant, (me, asker)).await?;
    news::tell_of(tx, tenant, (asker, me), NewsKind::Befriended).await
}

/// `POST /api/friends/{friend}/accept`: says yes to someone who asked.
async fn accept(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let policy = state.rules.read().await.map_err(unavailable)?;
    let gone = No(SpaceRefused::NotFound);
    let mut tx = begin(&state).await?;
    let asker = store::whose(&mut tx, tenant, me, id).await?.ok_or(gone)?;
    store::lock(&mut tx, tenant, (me, asker)).await?;
    // They may have taken it back.
    if store::between(&mut tx, tenant, (me, asker)).await?.0 != Some(Stands::Asking) {
        return Err(gone);
    }
    may_befriend(&mut tx, tenant, &policy, (me, asker)).await?;
    befriend(&mut tx, tenant, (me, asker)).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/friends/{friend}/remove`: stops being friends, says no to someone who asked, or takes back having asked. The
/// other isn't told.
async fn remove(
    State(state): State<AppState>,
    SignedIn(me): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, No> {
    let tenant = &state.tenant.id;
    let gone = No(SpaceRefused::NotFound);
    let mut tx = begin(&state).await?;
    let whom = store::whose(&mut tx, tenant, me, id).await?.ok_or(gone)?;
    store::lock(&mut tx, tenant, (me, whom)).await?;
    match store::between(&mut tx, tenant, (me, whom)).await?.0 {
        Some(Stands::Asking) => store::decline(&mut tx, tenant, (me, whom)).await?,
        Some(Stands::Asked | Stands::Friends) => {
            store::part(&mut tx, tenant, (me, whom), false).await?;
        }
        Some(Stands::Declined) | None => return Err(gone),
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Whether two people are friends.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn are_friends(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
    one: Uuid,
    other: Uuid,
) -> Result<bool, sqlx::Error> {
    let (stands, _) = store::between(tx, tenant, (one, other)).await?;
    Ok(stands == Some(Stands::Friends))
}

/// Notes that these people, each with what they're called, played a game together.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn played(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
    people: &[(Uuid, String)],
) -> Result<(), sqlx::Error> {
    store::note(tx, tenant, people).await
}

/// Parts two people, now that one has blocked the other: they aren't friends, and neither has asked or played with the
/// other as far as their lists say.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn part(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
    pair: (Uuid, Uuid),
) -> Result<(), sqlx::Error> {
    store::part(tx, tenant, pair, true).await?;
    store::forget(tx, tenant, pair).await
}

/// Forgets who played with whom, and who was asked, after 30 days.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn sweep(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
) -> Result<(), sqlx::Error> {
    store::sweep(tx, tenant).await
}

/// What an account's friends and those it asked are called, and how many people it played with lately. It's for its own
/// download, which leaves out who those were: their list does too for some, and says nothing of why.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn of(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<FriendsData, sqlx::Error> {
    let names = |known: Vec<Known>| known.into_iter().map(|one| one.name).collect();
    Ok(FriendsData {
        friends: names(store::standing(tx, tenant, account, Stands::Friends).await?),
        asking: names(store::standing(tx, tenant, account, Stands::Asking).await?),
        asked: names(store::standing(tx, tenant, account, Stands::Asked).await?),
        declined: names(store::standing(tx, tenant, account, Stands::Declined).await?),
        played_with: store::played(tx, tenant, account).await?.len(),
    })
}

/// An account's friends, in its own download.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, serde::Serialize)]
pub struct FriendsData {
    /// Its friends.
    pub friends: Vec<String>,
    /// Those who asked it.
    pub asking: Vec<String>,
    /// Those it asked.
    pub asked: Vec<String>,
    /// Those it said no to in the last 30 days.
    pub declined: Vec<String>,
    /// How many people it played with in the last 30 days and could still ask.
    pub played_with: usize,
}
