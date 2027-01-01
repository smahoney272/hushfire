//! The checklist an operator fills in before the instance offers teens-only spaces, and the adults they've
//! recorded as checked ([ADR 0062](../../../../docs/adr/0062-teens-only-spaces.md)).

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use super::protocol::{ConsoleRefused, ConsoleSafeguarding, FillingIn, Vetting};
use super::{Operator, Refused, no, unavailable};
use crate::db::TenantTx;
use crate::moderation::Role;
use crate::moderation::team;
use crate::safety::safeguarding::{self, Checklist, MOST_HOURS, MOST_IN_LEAD};
use crate::safety::{Audience, settings_now};
use crate::{AppState, db};

/// `GET /api/console/safeguarding`.
///
/// # Errors
///
/// Refuses anyone but an operator.
pub(super) async fn read(
    State(state): State<AppState>,
    _: Operator,
) -> Result<Json<ConsoleSafeguarding>, Refused> {
    let tenant = &state.tenant.id;
    let settings = state.rules.stored().await.map_err(unavailable)?.settings;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let checklist = safeguarding::checklist(&mut tx, tenant).await;
    let ready = safeguarding::is_ready(&mut tx, tenant).await;
    let vetted = safeguarding::everyone(&mut tx, tenant).await;
    tx.commit().await.map_err(unavailable)?;
    Ok(Json(ConsoleSafeguarding {
        checklist: checklist.map_err(unavailable)?,
        ready: ready.map_err(unavailable)?,
        offered: settings.audiences.offers(Audience::TeensOnly),
        vetted: vetted.map_err(unavailable)?,
    }))
}

/// Refuses to leave the instance offering what its checklist no longer allows.
pub(super) async fn still_allowed(state: &AppState, tx: &mut TenantTx) -> Result<(), Refused> {
    let tenant = &state.tenant.id;
    let Some(settings) = settings_now(tx, tenant).await.map_err(unavailable)? else {
        return Ok(());
    };
    safeguarding::allows(tx, tenant, &settings)
        .await
        .map_err(unavailable)?
        .map_err(|_| no(ConsoleRefused::ChecklistInUse))
}

/// `POST /api/console/safeguarding`: fills in the checklist. The Safety settings page shows it at once.
///
/// # Errors
///
/// Refuses anyone but an operator, a lead or a time that can't be, waiving it without agreement, and
/// anything that would leave teens-only spaces on without it.
pub(super) async fn fill_in(
    State(state): State<AppState>,
    Operator(by): Operator,
    Json(asked): Json<FillingIn>,
) -> Result<StatusCode, Refused> {
    let lead = asked.lead.trim();
    if lead.chars().count() > MOST_IN_LEAD {
        return Err(no(ConsoleRefused::TooLong));
    }
    if asked
        .response_hours
        .is_some_and(|hours| !(1..=MOST_HOURS).contains(&hours))
    {
        return Err(no(ConsoleRefused::BadHours));
    }
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    safeguarding::lock(&mut tx, tenant)
        .await
        .map_err(unavailable)?;
    let now = safeguarding::checklist(&mut tx, tenant)
        .await
        .map_err(unavailable)?;
    if asked.waived && !now.waived && !asked.agreed {
        return Err(no(ConsoleRefused::Loosens));
    }
    let to = Checklist {
        lead: (!lead.is_empty()).then(|| lead.to_owned()),
        response_hours: asked.response_hours,
        waived: asked.waived,
    };
    safeguarding::fill_in(&mut tx, tenant, by, &to)
        .await
        .map_err(unavailable)?;
    still_allowed(&state, &mut tx).await?;
    tx.commit().await.map_err(unavailable)?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/console/vetted`: records when someone was checked, or that they no longer count as checked.
/// Teens-only spaces are open or closed to them from then on.
///
/// # Errors
///
/// Refuses anyone but an operator, someone with no account or under 18, a date that isn't one, and the last
/// one in the team while teens-only spaces depend on them.
pub(super) async fn vet(
    State(state): State<AppState>,
    Operator(by): Operator,
    Json(asked): Json<Vetting>,
) -> Result<StatusCode, Refused> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    safeguarding::lock(&mut tx, tenant)
        .await
        .map_err(unavailable)?;
    let whom = team::find(&mut tx, tenant, asked.who.trim())
        .await
        .map_err(unavailable)?
        .ok_or(no(ConsoleRefused::NoAccount))?;
    if let Some(date) = &asked.checked_on {
        if !safeguarding::is_past_date(&mut tx, date)
            .await
            .map_err(unavailable)?
        {
            return Err(no(ConsoleRefused::BadDate));
        }
        // Being vetted takes an adult, as being a moderator does.
        if !team::old_enough(&mut tx, tenant, whom, Some(Role::Moderator))
            .await
            .map_err(unavailable)?
        {
            return Err(no(ConsoleRefused::Under18));
        }
    }
    safeguarding::vet(&mut tx, tenant, by, whom, asked.checked_on.as_deref())
        .await
        .map_err(unavailable)?;
    still_allowed(&state, &mut tx).await?;
    tx.commit().await.map_err(unavailable)?;
    state.rooms.check_teens_only(Some(whom)).await;
    Ok(StatusCode::NO_CONTENT)
}
