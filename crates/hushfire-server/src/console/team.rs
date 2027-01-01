//! The instance's team, as operators see and change it
//! ([ADR 0054](../../../../docs/adr/0054-the-team-in-the-console.md)). Making or removing an operator
//! takes the server's `team` command.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use super::protocol::{Appointing, ConsoleRefused, TeamRow};
use super::safeguarding::still_allowed;
use super::{Operator, Refused, no, unavailable};
use crate::moderation::Role;
use crate::moderation::team::{self, Appointed};
use crate::safety::safeguarding::lock;
use crate::{AppState, db};

/// `GET /api/console/team`: everyone in the team, the longest there first.
///
/// # Errors
///
/// Refuses anyone but an operator.
pub(super) async fn members(
    State(state): State<AppState>,
    _: Operator,
) -> Result<Json<Vec<TeamRow>>, Refused> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let members = team::members(&mut tx, tenant).await.map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    let row = |(account, role, address): (_, String, _)| {
        let role = Role::parse(&role).map_err(unavailable)?;
        Ok(TeamRow {
            account,
            role,
            address,
        })
    };
    members
        .into_iter()
        .map(row)
        .collect::<Result<_, _>>()
        .map(Json)
}

/// `POST /api/console/team`: makes someone with an account a moderator or an auditor, or takes them
/// out of the team.
///
/// # Errors
///
/// Refuses anyone but an operator, someone with no account, any change to an operator, a moderator
/// under 18, and losing the last vetted moderator while teens-only spaces depend on them.
pub(super) async fn change(
    State(state): State<AppState>,
    Operator(by): Operator,
    Json(asked): Json<Appointing>,
) -> Result<StatusCode, Refused> {
    let tenant = &state.tenant.id;
    let mut tx = db::begin(&state.db, tenant).await.map_err(unavailable)?;
    let who = team::find(&mut tx, tenant, asked.who.trim())
        .await
        .map_err(unavailable)?
        .ok_or(no(ConsoleRefused::NoAccount))?;
    let role = asked.role.map(Role::from);
    lock(&mut tx, tenant).await.map_err(unavailable)?;
    let done = team::appoint(&mut tx, by, who, role)
        .await
        .map_err(unavailable)?;
    still_allowed(&state, &mut tx).await?;
    tx.commit().await.map_err(unavailable)?;
    state.rooms.check_teens_only(Some(who)).await;
    match done {
        Appointed::Done => Ok(StatusCode::NO_CONTENT),
        Appointed::NoAccount => Err(no(ConsoleRefused::NoAccount)),
        Appointed::Operator => Err(no(ConsoleRefused::OperatorByCommand)),
        Appointed::Under18 => Err(no(ConsoleRefused::Under18)),
        Appointed::NotAllowed => Err(no(ConsoleRefused::NotAllowed)),
    }
}
