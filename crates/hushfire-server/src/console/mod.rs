//! The operator console: running the instance from the app
//! ([instances.md section 5](../../../../docs/design/instances.md#5-the-operator-console)). Only
//! operators can use it. Its safety settings go through [`Rules::change`](crate::safety::Rules::change),
//! which holds the guard rails and writes the audit log.
//! Auditors can read that log here, and nothing else.

mod dashboard;
mod games;
mod log;
mod notices;
mod packs;
pub mod protocol;
mod publishers;
mod safeguarding;
mod spaces;
mod statements;
mod team;

use axum::extract::{DefaultBodyLimit, FromRequestParts, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router, middleware};
use uuid::Uuid;

use crate::AppState;
use crate::account::AccountError;
use crate::account::protocol::AccountRefused;
use crate::account::session::{self, CurrentSession};
use crate::moderation::team::is_operator;
use crate::packs::MOST_UPLOADED;
use crate::safety::{ChangeError, InvalidSettings, Preset};
use protocol::{
    ChangingCountry, ChangingSafety, ConsoleCountries, ConsoleRefusal, ConsoleRefused,
    ConsoleSafety, PresetSettings,
};

/// The console's routes, if the instance has accounts. Every request that changes something must
/// come from the instance's own page.
pub fn routes(state: &AppState) -> Router<AppState> {
    if !state.tenant.settings.accounts.on() {
        return Router::new();
    }
    Router::new()
        .route("/api/console", get(dashboard::dashboard))
        .route("/api/console/announcement", post(notices::announce))
        .route("/api/console/games", get(games::games).post(games::change))
        .route("/api/console/log", get(log::log))
        .route("/api/console/notices", get(notices::notices))
        .route("/api/console/packs", get(packs::installed))
        .route(
            "/api/console/packs/asked",
            get(packs::asked).post(packs::answer),
        )
        .route(
            "/api/console/packs/check",
            post(packs::check).layer(DefaultBodyLimit::max(MOST_UPLOADED)),
        )
        .route("/api/console/packs/remove", post(packs::remove))
        .route(
            "/api/console/packs/{fingerprint}",
            put(packs::install).layer(DefaultBodyLimit::max(MOST_UPLOADED)),
        )
        .route(
            "/api/console/publishers",
            get(publishers::trusted).post(publishers::change),
        )
        .route("/api/console/restart", post(notices::plan_restart))
        .route("/api/console/spaces", get(spaces::list))
        .route(
            "/api/console/spaces/{space}/owner",
            post(spaces::give_owner),
        )
        .route("/api/console/team", get(team::members).post(team::change))
        .route(
            "/api/console/safeguarding",
            get(safeguarding::read).post(safeguarding::fill_in),
        )
        .route("/api/console/transparency", get(statements::transparency))
        .route("/api/console/words", post(statements::change))
        .route("/api/console/update", get(dashboard::update))
        .route("/api/console/vetted", post(safeguarding::vet))
        .route("/api/console/safety", get(safety).post(change_safety))
        .route(
            "/api/console/countries",
            get(countries).post(change_country),
        )
        .route("/api/spaces/{space}/log", get(log::of_space))
        .route("/api/groups/{group}/log", get(log::of_group))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            session::same_origin,
        ))
}

/// A refusal, as the app is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    reason: ConsoleRefused,
    loosens: Vec<&'static str>,
}

const fn no(reason: ConsoleRefused) -> Refused {
    Refused {
        reason,
        loosens: Vec::new(),
    }
}

fn unavailable(error: impl std::fmt::Display) -> Refused {
    tracing::error!(%error, "a console request failed");
    no(ConsoleRefused::Unavailable)
}

impl IntoResponse for Refused {
    fn into_response(self) -> Response {
        let status = match self.reason {
            ConsoleRefused::SignedOut => StatusCode::UNAUTHORIZED,
            ConsoleRefused::NotAllowed | ConsoleRefused::WrongOrigin => StatusCode::FORBIDDEN,
            ConsoleRefused::Loosens
            | ConsoleRefused::Stale
            | ConsoleRefused::OutOfDate
            | ConsoleRefused::PackChanged
            | ConsoleRefused::OperatorByCommand
            | ConsoleRefused::HasOwner
            | ConsoleRefused::CantOwn
            | ConsoleRefused::ChecklistInUse
            | ConsoleRefused::Under18 => StatusCode::CONFLICT,
            ConsoleRefused::NoAccount => StatusCode::NOT_FOUND,
            ConsoleRefused::PackTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            ConsoleRefused::NoAudience
            | ConsoleRefused::NoGames
            | ConsoleRefused::NoReason
            | ConsoleRefused::NoWords
            | ConsoleRefused::TooLong
            | ConsoleRefused::TeensOnly
            | ConsoleRefused::UnvettedStaff
            | ConsoleRefused::BadHours
            | ConsoleRefused::BadDate
            | ConsoleRefused::MixedAdults => StatusCode::BAD_REQUEST,
            ConsoleRefused::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        };
        let Self { reason, loosens } = self;
        (status, Json(ConsoleRefusal { reason, loosens })).into_response()
    }
}

/// The account someone is signed in to.
async fn signed_in(parts: &mut Parts, state: &AppState) -> Result<Uuid, Refused> {
    let current = CurrentSession::from_request_parts(parts, state).await;
    let current = current.map_err(|error| match error {
        AccountError::Refused(AccountRefused::SignedOut) => no(ConsoleRefused::SignedOut),
        _ => no(ConsoleRefused::Unavailable),
    })?;
    Ok(current.account)
}

/// An operator of the instance. Extracting it refuses everyone else, moderators included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Operator(pub Uuid);

impl FromRequestParts<AppState> for Operator {
    type Rejection = Refused;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Refused> {
        let account = signed_in(parts, state).await?;
        let operator = is_operator(&state.db, &state.tenant.id, account).await;
        if operator.map_err(unavailable)? {
            Ok(Self(account))
        } else {
            Err(no(ConsoleRefused::NotAllowed))
        }
    }
}

/// Why a change to the settings wasn't made, as the console says it.
fn not_changed(error: ChangeError) -> Refused {
    match error {
        ChangeError::Loosens(loosens) => Refused {
            reason: ConsoleRefused::Loosens,
            loosens,
        },
        ChangeError::Stale => no(ConsoleRefused::Stale),
        ChangeError::Invalid(InvalidSettings::NoAudience) => no(ConsoleRefused::NoAudience),
        ChangeError::Invalid(InvalidSettings::TeensOnly) => no(ConsoleRefused::TeensOnly),
        ChangeError::Invalid(InvalidSettings::UnvettedStaff) => no(ConsoleRefused::UnvettedStaff),
        ChangeError::Invalid(InvalidSettings::MixedAdults) => no(ConsoleRefused::MixedAdults),
        ChangeError::Invalid(InvalidSettings::NotByCountry) => no(ConsoleRefused::OutOfDate),
        ChangeError::Rules(error) => unavailable(error),
    }
}

/// `GET /api/console/countries`.
///
/// # Errors
///
/// Refuses anyone but an operator.
pub async fn countries(
    State(state): State<AppState>,
    _: Operator,
) -> Result<Json<ConsoleCountries>, Refused> {
    let (stored, by_country) = state.rules.all_stored().await.map_err(unavailable)?;
    Ok(Json(ConsoleCountries {
        version: by_country.version,
        looks_up: state.accounts.places.is_some(),
        settings: stored.settings,
        countries: by_country.beyond(stored.settings),
    }))
}

/// `POST /api/console/countries`: changes what's stricter for one country's people, which applies at once on every
/// server.
///
/// # Errors
///
/// Refuses anyone but an operator, a setting that's about places, settings someone else has changed meanwhile, and
/// loosening any without agreement, saying which.
pub async fn change_country(
    State(state): State<AppState>,
    Operator(by): Operator,
    Json(asked): Json<ChangingCountry>,
) -> Result<StatusCode, Refused> {
    let wanted = (asked.country, asked.settings);
    let changed = state
        .rules
        .change_country(by, asked.version, wanted, asked.loosen);
    changed.await.map_err(not_changed)?;
    Ok(StatusCode::NO_CONTENT)
}

/// `GET /api/console/safety`.
///
/// # Errors
///
/// Refuses anyone but an operator.
pub async fn safety(
    State(state): State<AppState>,
    _: Operator,
) -> Result<Json<ConsoleSafety>, Refused> {
    let stored = state.rules.stored().await.map_err(unavailable)?;
    let presets = Preset::ALL.map(|preset| PresetSettings {
        preset,
        settings: preset.settings(),
    });
    Ok(Json(ConsoleSafety {
        version: stored.version,
        from_file: stored.from_file,
        settings: stored.settings,
        presets: presets.into(),
    }))
}

/// `POST /api/console/safety`: changes the settings, which apply at once on every server.
///
/// # Errors
///
/// Refuses anyone but an operator, settings that aren't whole or can't be in force together, settings
/// someone else has changed meanwhile, and loosening any without agreement, saying which.
pub async fn change_safety(
    State(state): State<AppState>,
    Operator(by): Operator,
    Json(asked): Json<ChangingSafety>,
) -> Result<StatusCode, Refused> {
    let settings = protocol::whole(asked.settings).ok_or(no(ConsoleRefused::OutOfDate))?;
    state
        .rules
        .change(by, asked.version, settings, asked.loosen)
        .await
        .map_err(not_changed)?;
    state.rooms.check_teens_only(None).await;
    Ok(StatusCode::NO_CONTENT)
}
