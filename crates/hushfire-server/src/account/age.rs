//! Correcting an age ([ADR 0174](../../../../docs/adr/0174-correcting-an-age.md)).
//!
//! Someone who says they're younger than their account does is taken at their word at once, with everything that
//! follows from it. Someone who says they're older waits for a moderator, so nobody makes themselves an adult to
//! reach one of their spaces.
//!
//! Visibility: a month and year of birth is never shown. The account's owner is told the age group it has and whether
//! they're waiting. The team is told both age groups, for as long as someone waits.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use uuid::Uuid;

use super::protocol::{AccountRefused, AgeAsked, AgeCorrected};
use super::session::{self, CurrentSession};
use super::{AccountError, manage, no, person, store, unavailable};
use crate::db::{self, TenantTx};
use crate::mail::{Letter, Why};
use crate::moderation::audit::{self, NewEntry};
use crate::moderation::desk::{self, ModerationError};
use crate::moderation::protocol::{AgeRequest, Agreeing, Because, ModerationRefused};
use crate::moderation::store::{NewAction, act, decode};
use crate::moderation::who::Moderator;
use crate::moderation::{Actor, Audited, Category, Measure, Role, Scope, Someone, actions, team};
use crate::safety::{Age, AgeBand, AgeError, Born, Decision, Month, Person, Question};
use crate::tenant::TenantId;
use crate::{AppState, friends, spaces};

/// What someone is told when the age they give means they can't have an account. It's worded as every other refusal is,
/// without an age.
const CLOSED: &str = "The month and year of birth you gave mean you can't have an account here. Your account will be \
                      deleted in 7 days. If you made a mistake, appeal before then and say so.";

/// What an account has now: its month and year of birth, and its band.
struct Now {
    born: Month,
    band: AgeBand,
}

async fn now(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Option<Now>, sqlx::Error> {
    let row: Option<(i16, i16, String)> = sqlx::query_as(
        "SELECT born_year, born_month, age_band FROM accounts
         WHERE tenant = $1 AND id = $2 FOR UPDATE",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_optional(&mut **tx)
    .await?;
    row.map(|(year, month, band)| {
        Ok(Now {
            born: month_of(year, month)?,
            band: AgeBand::parse(&band).map_err(decode)?,
        })
    })
    .transpose()
}

fn month_of(year: i16, month: i16) -> Result<Month, sqlx::Error> {
    let wrong = |error: std::num::TryFromIntError| sqlx::Error::Decode(Box::new(error));
    Ok(Month {
        year: u16::try_from(year).map_err(wrong)?,
        month: u8::try_from(month).map_err(wrong)?,
    })
}

/// Sets when an account's owner was born, and their band with it, since the hourly sweep never moves one down.
async fn set(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
    born: Month,
    band: AgeBand,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE accounts SET born_year = $3, born_month = $4, age_band = $5 WHERE tenant = $1 AND id = $2",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(i16::try_from(born.year).unwrap_or(i16::MAX))
    .bind(i16::from(born.month))
    .bind(band.as_str())
    .execute(&mut **tx)
    .await?;
    forget(tx, tenant, account).await
}

/// Takes back whatever an account asked for.
async fn forget(tx: &mut TenantTx, tenant: &TenantId, account: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM age_requests WHERE tenant = $1 AND account = $2")
        .bind(tenant.as_str())
        .bind(account)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Keeps an older age for a moderator to see. It takes the place of one asked for before.
async fn ask(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
    born: Month,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO age_requests (tenant, account, born_year, born_month) VALUES ($1, $2, $3, $4)
         ON CONFLICT (tenant, account) DO UPDATE
         SET born_year = EXCLUDED.born_year, born_month = EXCLUDED.born_month, asked_at = now(), refused = NULL
         WHERE age_requests.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(i16::try_from(born.year).unwrap_or(i16::MAX))
    .bind(i16::from(born.month))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// What an account's owner is told of the older age they asked for, if they did.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(super) async fn asked(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Option<AgeAsked>, sqlx::Error> {
    let found: Option<Option<String>> =
        sqlx::query_scalar("SELECT refused FROM age_requests WHERE tenant = $1 AND account = $2")
            .bind(tenant.as_str())
            .bind(account)
            .fetch_optional(&mut **tx)
            .await?;
    Ok(found.map(|refused| AgeAsked { refused }))
}

const fn entry(action: Audited, by: Actor, account: Uuid) -> NewEntry {
    NewEntry {
        scope: Scope::Instance,
        by,
        action,
        target: Some(Someone::Account(account)),
        thing: None,
        before: None,
        after: None,
        reason: None,
        report: None,
    }
}

/// `POST /api/account/age`: corrects the month and year of birth of the signed-in account. Someone younger than it said
/// is that age at once. Someone older waits for a moderator, unless they're an adult either way.
///
/// # Errors
///
/// Refuses a date that isn't one, an age that's older and still too young for the instance, and an operator who'd be
/// under 18: someone else has to run the instance first.
pub async fn correct(
    State(state): State<AppState>,
    current: CurrentSession,
    Json(born): Json<Born>,
) -> Result<Response, AccountError> {
    let tenant = &state.tenant.id;
    let me = current.account;
    let policy = state.rules.read().await.map_err(unavailable)?;
    let age = match Age::declared(born, Month::now()) {
        Ok(age) => Some(age),
        Err(AgeError::BadDate) => return Err(no(AccountRefused::BadDate)),
        Err(AgeError::Under13) => None,
    };
    let given = Month {
        year: born.year,
        month: born.month,
    };
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let had = now(&mut tx, tenant, me).await.map_err(unavailable)?;
    let had = had.ok_or(no(AccountRefused::SignedOut))?;
    let row = store::account(&mut tx, tenant, me)
        .await
        .map_err(unavailable)?;
    let country = row.and_then(|row| row.country);
    // The band they'd have, if they're let in.
    let age = age.filter(|age| {
        let who = Person {
            country,
            ..Person::guest(*age)
        };
        policy.decide(who, Question::MakeAccount) == Decision::Allow
    });
    let younger = given > had.born;
    if younger && age.is_none_or(|age| age.band != AgeBand::Adult) {
        let role = team::role_of(&mut tx, tenant, me).await;
        if role.map_err(unavailable)? == Some(Role::Operator) {
            return Err(no(AccountRefused::RunsInstance));
        }
    }
    let mut rooms = Vec::new();
    match age {
        None if younger => return close(&state, tx, me).await,
        // They're too young either way. They were let in before the instance raised its age.
        None => return Err(no(AccountRefused::Refused)),
        Some(_) if given == had.born => forget(&mut tx, tenant, me).await.map_err(unavailable)?,
        Some(age) if younger => {
            rooms = grow_younger(&state, &mut tx, me, (&had, given, age)).await?;
        }
        Some(age) if age.band == AgeBand::Adult && had.band == AgeBand::Adult => {
            set(&mut tx, tenant, me, given, age.band)
                .await
                .map_err(unavailable)?;
        }
        Some(_) => ask(&mut tx, tenant, me, given).await.map_err(unavailable)?,
    }
    let account = manage::view(&mut tx, tenant, me).await?;
    tx.commit().await.map_err(unavailable)?;
    state.rooms.refresh_all(&rooms).await;
    let corrected = AgeCorrected {
        account: Some(account),
        decision: None,
    };
    Ok(Json(corrected).into_response())
}

/// Makes someone as young as they say, and ends what they had only as an adult or an older teenager. Returns the rooms to
/// tell.
async fn grow_younger(
    state: &AppState,
    tx: &mut TenantTx,
    me: Uuid,
    (had, born, age): (&Now, Month, Age),
) -> Result<Vec<String>, AccountError> {
    let tenant = &state.tenant.id;
    set(tx, tenant, me, born, age.band)
        .await
        .map_err(unavailable)?;
    let rooms = younger_in_rooms(tx, tenant, me, age.band)
        .await
        .map_err(unavailable)?;
    if had.band == AgeBand::Adult && age.band != AgeBand::Adult {
        sqlx::query_scalar::<_, bool>("SELECT underage_leaves_team($1)")
            .bind(me)
            .fetch_one(&mut **tx)
            .await
            .map_err(unavailable)?;
        for mine in [
            "DELETE FROM photos WHERE tenant = $1 AND account = $2",
            "DELETE FROM vetted WHERE tenant = $1 AND account = $2",
        ] {
            sqlx::query(mine)
                .bind(tenant.as_str())
                .bind(me)
                .execute(&mut **tx)
                .await
                .map_err(unavailable)?;
        }
    }
    let row = store::account(tx, tenant, me).await.map_err(unavailable)?;
    let row = row.ok_or(no(AccountRefused::SignedOut))?;
    let who = person(tx, tenant, &row).await.map_err(unavailable)?;
    spaces::younger::leave_what_isnt_theirs(tx, tenant, &state.rules, (me, who))
        .await
        .map_err(unavailable)?;
    friends::part_from_those_kept_apart(tx, tenant, &state.rules, (me, who))
        .await
        .map_err(unavailable)?;
    let corrected = entry(Audited::AgeCorrected, Actor::System, me);
    audit::log(tx, tenant, &corrected)
        .await
        .map_err(unavailable)?;
    Ok(rooms)
}

/// Their band in each room they're in, unless it's younger there already. Returns every room they're in.
async fn younger_in_rooms(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
    band: AgeBand,
) -> Result<Vec<String>, sqlx::Error> {
    let older: Vec<&str> = AgeBand::ALL
        .into_iter()
        .filter(|other| *other > band)
        .map(AgeBand::as_str)
        .collect();
    sqlx::query(
        "UPDATE room_people SET age_band = $3 WHERE tenant = $1 AND account = $2 AND age_band = ANY($4)",
    )
    .bind(tenant.as_str())
    .bind(account)
    .bind(band.as_str())
    .bind(older)
    .execute(&mut **tx)
    .await?;
    sqlx::query_scalar("SELECT room FROM room_people WHERE tenant = $1 AND account = $2")
        .bind(tenant.as_str())
        .bind(account)
        .fetch_all(&mut **tx)
        .await
}

/// Closes the account of someone too young to have one. It's a ban they can appeal, in case they gave the wrong date, and
/// the account is deleted after the usual wait. What they gave isn't kept.
async fn close(state: &AppState, mut tx: TenantTx, me: Uuid) -> Result<Response, AccountError> {
    let tenant = &state.tenant.id;
    forget(&mut tx, tenant, me).await.map_err(unavailable)?;
    let ban = NewAction {
        report: None,
        scope: Scope::Instance,
        acting_for: None,
        subject: Some(Someone::Account(me)),
        rule: Some(Category::Underage),
        measure: Measure::Ban(None),
        by: Actor::System,
        reason: CLOSED.to_owned(),
    };
    let decision = act(&mut tx, tenant, &ban).await.map_err(unavailable)?;
    store::start_deletion(&mut tx, tenant, me)
        .await
        .map_err(unavailable)?;
    let rooms = actions::rooms_touched(&mut tx, tenant, decision)
        .await
        .map_err(unavailable)?;
    let told = manage::email_addresses(&mut tx, tenant, me).await?;
    tx.commit().await.map_err(unavailable)?;
    state.rooms.refresh_all(&rooms).await;
    let name = &state.tenant.settings.identity.name;
    let subject = format!("About your {name} account");
    desk::tell(state, &told, &subject, CLOSED, decision).await;
    let corrected = Json(AgeCorrected {
        account: None,
        decision: Some(decision),
    });
    Ok(session::with_cookie(
        corrected.into_response(),
        session::clear_cookie(),
    ))
}

/// Those waiting for an older age, the first first, but for whoever asks.
///
/// # Errors
///
/// Returns an error if the database fails.
pub(crate) async fn waiting(
    tx: &mut TenantTx,
    tenant: &TenantId,
    me: Uuid,
) -> Result<Vec<AgeRequest>, sqlx::Error> {
    type Row = (Uuid, i16, i16, i64, String, Option<String>, i64);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT r.account, r.born_year, r.born_month, extract(epoch FROM r.asked_at)::bigint, a.age_band, p.name,
                extract(epoch FROM a.created_at)::bigint
         FROM age_requests AS r
         JOIN accounts AS a ON a.tenant = $1 AND a.id = r.account AND a.deletion_due IS NULL
         LEFT JOIN profiles AS p ON p.tenant = $1 AND p.account = r.account
         WHERE r.tenant = $1 AND r.refused IS NULL AND r.account <> $2
         ORDER BY r.asked_at, r.account",
    )
    .bind(tenant.as_str())
    .bind(me)
    .fetch_all(&mut **tx)
    .await?;
    let today = Month::now();
    let mut waiting = Vec::with_capacity(rows.len());
    for (account, year, month, asked, band, name, made) in rows {
        let born = month_of(year, month)?;
        // They passed the age screen's checks when they asked, and only get older.
        let Ok(to) = AgeBand::of(as_given(born), today) else {
            continue;
        };
        waiting.push(AgeRequest {
            account,
            name,
            from: band,
            to: to.as_str().to_owned(),
            made,
            asked,
        });
    }
    Ok(waiting)
}

const fn as_given(born: Month) -> Born {
    Born {
        year: born.year,
        month: born.month,
    }
}

/// `POST /api/moderation/ages/{account}`: agrees that someone is as old as they say, or doesn't. They're told why.
///
/// # Errors
///
/// Refuses anyone outside the team, whoever asked, and an account that isn't waiting.
pub async fn agree(
    State(state): State<AppState>,
    me: Moderator,
    Path(account): Path<Uuid>,
    Json(given): Json<Agreeing>,
) -> Result<StatusCode, ModerationError> {
    let reason = desk::said(&given.reason, Because::MOST)?;
    if account == me.account {
        return Err(desk::no(ModerationRefused::NotAllowed));
    }
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant)
        .await
        .map_err(desk::unavailable)?;
    let asked: Option<(i16, i16)> = sqlx::query_as(
        "SELECT born_year, born_month FROM age_requests
         WHERE tenant = $1 AND account = $2 AND refused IS NULL FOR UPDATE",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_optional(&mut *tx)
    .await
    .map_err(desk::unavailable)?;
    let (year, month) = asked.ok_or(desk::no(ModerationRefused::Settled))?;
    let born = month_of(year, month).map_err(desk::unavailable)?;
    let action = if given.agree {
        let band = AgeBand::of(as_given(born), Month::now()).map_err(desk::unavailable)?;
        set(&mut tx, tenant, account, born, band)
            .await
            .map_err(desk::unavailable)?;
        Audited::AgeAgreed
    } else {
        sqlx::query("UPDATE age_requests SET refused = $3 WHERE tenant = $1 AND account = $2")
            .bind(tenant.as_str())
            .bind(account)
            .bind(reason)
            .execute(&mut *tx)
            .await
            .map_err(desk::unavailable)?;
        Audited::AgeRefused
    };
    let done = NewEntry {
        reason: Some(reason.to_owned()),
        ..entry(action, me.actor(), account)
    };
    audit::log(&mut tx, tenant, &done)
        .await
        .map_err(desk::unavailable)?;
    let told = manage::email_addresses(&mut tx, tenant, account)
        .await
        .map_err(crate::moderation::who::account_error)?;
    tx.commit().await.map_err(desk::unavailable)?;
    let name = &state.tenant.settings.identity.name;
    let what = if given.agree {
        "has the age you gave now"
    } else {
        "still has the age it had"
    };
    let letter = Letter::new(format!("The age on your {name} account"), Why::Account)
        .says(format!("Your {name} account {what}.\n\n{reason}"));
    manage::notify(&state, &told, &letter).await;
    Ok(StatusCode::NO_CONTENT)
}
