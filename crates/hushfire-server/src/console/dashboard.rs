//! What an operator sees first: whether the server is well, how much it's used, and what's waiting
//! for the team.

use axum::Json;
use axum::extract::State;

use super::protocol::{Dashboard, Waiting};
use super::{Operator, Refused, unavailable};
use crate::moderation::Status;
use crate::moderation::cases::Which;
use crate::moderation::protocol::{AppealRow, CaseRow};
use crate::moderation::{appeals, cases};
use crate::packs::{asking, requests};
use crate::spaces::ownerless;
use crate::updates::UpdateCheck;
use crate::{AppState, VERSION, db};

/// `GET /api/console`. What's waiting is counted from the moderation queues as this operator would
/// see them, so it never gives away a report about them.
///
/// # Errors
///
/// Refuses anyone but an operator.
pub(super) async fn dashboard(
    State(state): State<AppState>,
    Operator(me): Operator,
) -> Result<Json<Dashboard>, Refused> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let now = db::now(&mut tx).await.map_err(unavailable)?;
    let queue = cases::queue(&mut tx, tenant, me, Which::Instance).await;
    let appeals = appeals::queue(&mut tx, tenant, me, Which::Instance).await;
    let ownerless = ownerless::count(&mut tx, tenant).await;
    let packs = asking::count(&mut tx, tenant).await;
    let wanted = requests::count(&mut tx, tenant).await;
    tx.commit().await.map_err(unavailable)?;
    let queue = queue.map_err(unavailable)?;
    let appeals = appeals.map_err(unavailable)?;

    let (open, claimed): (Vec<_>, Vec<_>) =
        queue.iter().partition(|case| case.status == Status::Open);
    let (urgent, reports): (Vec<_>, Vec<_>) = open.into_iter().partition(|case| case.urgent);
    let case = |case: &&CaseRow| (case.opened, case.due);
    let appeal = |row: &AppealRow| {
        let made = row.statement.appeals.last().map_or(row.due, |a| a.made);
        (made, row.due)
    };
    let mail = async {
        match &state.accounts.mailer {
            Some(mailer) => mailer.answers().await,
            None => None,
        }
    };
    let (valkey, mail) = tokio::join!(state.valkey.ping(), mail);
    if let Err(error) = &valkey {
        tracing::warn!(%error, "the console found Valkey isn't answering");
    }
    Ok(Json(Dashboard {
        version: VERSION,
        valkey: valkey.is_ok(),
        mail,
        usage: state.rooms.usage_everywhere().await,
        urgent: waiting(urgent.iter().map(case), now),
        reports: waiting(reports.iter().map(case), now),
        claimed: claimed.len(),
        appeals: waiting(appeals.iter().map(appeal), now),
        ownerless: ownerless.map_err(unavailable)?,
        packs: packs.map_err(unavailable)? + wanted.map_err(unavailable)?,
    }))
}

/// `GET /api/console/update`. It's apart from the dashboard because another site is asked, which can take a while.
///
/// # Errors
///
/// Refuses anyone but an operator.
pub(super) async fn update(State(state): State<AppState>, _: Operator) -> Json<UpdateCheck> {
    Json(state.updates.check(VERSION).await)
}

/// Counts what came in at one time and is due by another.
fn waiting(times: impl Iterator<Item = (i64, i64)>, now: i64) -> Waiting {
    let none = Waiting {
        waiting: 0,
        late: 0,
        oldest: None,
    };
    times.fold(none, |so_far, (came, due)| Waiting {
        waiting: so_far.waiting + 1,
        late: so_far.late + usize::from(due < now),
        oldest: Some(so_far.oldest.map_or(came, |oldest| oldest.min(came))),
    })
}
