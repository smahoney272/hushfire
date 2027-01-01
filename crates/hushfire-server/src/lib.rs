//! Hushfire game server.
//!
//! An axum server that owns game state and sends each client only its projection. This crate is
//! the shell: instance configuration, Postgres with migrations, Valkey, health checks, and the
//! rooms that games are played in. Everything it stores belongs to a [tenant](tenant).

pub mod account;
pub mod client;
pub mod config;
pub mod console;
pub mod db;
pub mod discord;
pub mod friends;
pub mod games;
pub mod http;
pub mod kept;
pub mod limits;
pub mod listings;
pub mod logging;
pub mod mail;
pub mod messages;
pub mod metrics;
pub mod moderation;
pub mod names;
pub mod news;
pub mod notices;
pub mod packs;
pub mod place;
pub mod played;
pub mod reach;
pub mod retention;
pub mod room;
pub mod safety;
pub mod seed;
pub mod setup;
pub mod shown;
pub mod spaces;
pub mod tenant;
pub mod traces;
pub mod updates;
pub mod valkey;
pub mod webapp;

use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::middleware;
use axum::routing::{get, post};
use sqlx::PgPool;
use tokio::net::TcpListener;
use tower_http::trace::TraceLayer;

use crate::account::Accounts;
use crate::client::ClientAddressSource;
use crate::config::{InstanceConfig, MigrationMode, OnlineRooms, PublicConfig};
use crate::discord::commands::Commands;
use crate::games::Games;
use crate::limits::Limits;
use crate::mail::{Letter, Mailer, Why};
use crate::metrics::Metrics;
use crate::moderation::audit;
use crate::names::Names;
use crate::notices::NoticeBoard;
use crate::packs::{PackRules, Packs};
use crate::room::voice::livekit::{LiveKit, VoiceError};
use crate::room::words::ListedSites;
use crate::room::{Rooms, Timing};
use crate::safety::Rules;
use crate::setup::Opened;
use crate::tenant::{Tenant, TenantId};
use crate::updates::{Updates, UpdatesConfig};
use crate::valkey::Valkey;
use crate::webapp::{WebApp, WebAppError};

/// The version of this server build.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What every request handler can reach.
#[derive(Debug, Clone)]
pub struct AppState {
    /// The database pool.
    pub db: PgPool,
    /// The shared connection to Valkey.
    pub valkey: Valkey,
    /// The tenant this server serves, from its configuration, and its settings. Version 1 serves
    /// one tenant per deployment (ADR 0027).
    pub tenant: Arc<Tenant>,
    /// The tenant's safety rules, which can change while the server runs.
    pub rules: Rules,
    /// Whether the instance is known to be set up.
    pub opened: Opened,
    /// The tenant's rooms open on this server.
    pub rooms: Rooms,
    /// Which games people can start.
    pub games: Games,
    /// The packs installed, with those built in.
    pub packs: Packs,
    /// What operators tell everyone.
    pub notices: NoticeBoard,
    /// Which names and other text can be used.
    pub names: Names,
    /// What signing in needs besides the database.
    pub accounts: Accounts,
    /// Where a request's address is learned, for rate limits and places.
    pub client: ClientAddressSource,
    /// How much one connection can do.
    pub limits: Limits,
    /// How many days the audit log is kept for.
    pub keep_audit_log_days: u16,
    /// What's counted for the operator's monitoring.
    pub metrics: Metrics,
    /// What people can ask the bot on Discord.
    pub commands: Commands,
    /// The instance's Discord bot, if it has one.
    pub bot: Option<discord::Bot>,
    /// The web app, if this server sends it.
    pub app: Option<WebApp>,
    /// Looks for newer releases.
    pub updates: Updates,
}

impl AppState {
    /// Builds the state from the database pool, the Valkey connection, and the tenant with its
    /// settings.
    #[must_use]
    pub fn new(db: PgPool, valkey: Valkey, tenant: TenantId, settings: PublicConfig) -> Self {
        let rules = Rules::new(db.clone(), tenant.clone(), &settings);
        let packs = Packs::new(db.clone(), tenant.clone());
        let enabled = &settings.content.enabled_games;
        let metrics = Metrics::default();
        Self {
            rooms: Rooms::new(db.clone(), tenant.clone(), Timing::default(), rules.clone())
                .keeping(settings.rooms.into())
                .with_packs(packs.clone())
                .with_metrics(metrics.clone()),
            metrics,
            commands: Commands::default(),
            bot: None,
            app: None,
            updates: Updates::new(UpdatesConfig::default()),
            opened: Opened::default(),
            names: Names::default(),
            notices: NoticeBoard::new(db.clone(), tenant.clone()),
            games: Games::new(db.clone(), tenant.clone(), packs.clone(), enabled),
            packs,
            rules,
            db,
            valkey,
            tenant: Arc::new(Tenant {
                id: tenant,
                settings: Arc::new(settings),
            }),
            accounts: Accounts::default(),
            client: ClientAddressSource::default(),
            limits: Limits::default(),
            keep_audit_log_days: audit::USUAL_DAYS,
        }
    }

    /// The same state, with what signing in needs: the instance's address and its mailer.
    #[must_use]
    pub fn with_accounts(mut self, accounts: Accounts) -> Self {
        self.accounts = accounts;
        self
    }

    /// The same state, where packs are installed by these rules.
    #[must_use]
    pub fn with_packs(mut self, rules: PackRules) -> Self {
        self.packs.follow(rules);
        self.games = self.games.with_packs(self.packs.clone());
        self.rooms = self.rooms.with_packs(self.packs.clone());
        self
    }

    /// The same state, checking names and other text with `names`.
    #[must_use]
    pub fn with_names(mut self, names: Names) -> Self {
        self.rooms = self.rooms.with_names(names.clone());
        self.names = names;
        self
    }

    /// The same state, where links to `listed` sites work in every chat.
    #[must_use]
    pub fn with_links(mut self, listed: ListedSites) -> Self {
        self.rooms = self.rooms.with_links(listed);
        self
    }

    /// The same state, with voice in rooms, carried by `server`.
    #[must_use]
    pub fn with_voice(mut self, server: LiveKit) -> Self {
        self.rooms = self.rooms.with_voice(server);
        self
    }

    /// The same state, whose rooms can talk on Discord through `bot`.
    #[must_use]
    pub fn with_bot(mut self, bot: discord::Bot) -> Self {
        self.rooms = self.rooms.with_bot(bot.clone());
        self.bot = Some(bot);
        self
    }

    /// The same state, keeping the audit log for `days`.
    #[must_use]
    pub const fn with_audit_log_kept(mut self, days: u16) -> Self {
        self.keep_audit_log_days = days;
        self
    }

    /// The same state, holding each connection to `limits`.
    #[must_use]
    pub const fn with_limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// The same state, learning each request's address from `client`.
    #[must_use]
    pub const fn with_client_address(mut self, client: ClientAddressSource) -> Self {
        self.client = client;
        self
    }
}

/// Why the server stopped.
#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    /// The database failed during startup.
    #[error(transparent)]
    Db(#[from] db::DbError),
    /// The mail settings couldn't be used.
    #[error(transparent)]
    Mail(#[from] mail::MailError),
    /// Discord sign-in couldn't be set up.
    #[error("Discord sign-in can't be offered: {0}")]
    Discord(#[from] account::discord::DiscordSetupError),
    /// The Discord bot couldn't be set up.
    #[error("rooms can't talk on Discord: {0}")]
    Bot(#[from] discord::BotError),
    /// Voice couldn't be set up.
    #[error("rooms can't have voice: {0}")]
    Voice(#[from] VoiceError),
    /// Passkeys couldn't be set up for the instance's address.
    #[error("passkeys can't be offered at server.public_url: {0}")]
    Passkeys(webauthn_rs::prelude::WebauthnError),
    /// The place database couldn't be read.
    #[error(transparent)]
    Places(#[from] place::PlacesError),
    /// The web app can't be served.
    #[error("the web app can't be served: {0}")]
    WebApp(#[from] WebAppError),
    /// The audit log isn't as it was written.
    #[error(transparent)]
    Audit(#[from] audit::Fault),
    /// The safety settings couldn't be read or written.
    #[error(transparent)]
    Rules(#[from] safety::RulesError),
    /// The games offered couldn't be read.
    #[error(transparent)]
    Games(#[from] games::GamesError),
    /// A setup code couldn't be made.
    #[error(transparent)]
    Setup(#[from] setup::SetupError),
    /// Nobody here has that account id or email address.
    #[error("there's no account with that id or email address")]
    NoAccount,
    /// The instance sends no email.
    #[error("this instance sends no email: its file has no [mail] section")]
    NoMail,
    /// It isn't an email address.
    #[error("that isn't an email address: {0}")]
    BadAddress(#[from] lettre::address::AddressError),
    /// A moderator has to be 18 or over.
    #[error("a moderator has to be 18 or over, and that account isn't an adult's")]
    Under18,
    /// Valkey failed during startup.
    #[error(transparent)]
    Valkey(#[from] valkey::ValkeyError),
    /// The listener failed.
    #[error("server I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Every route the server answers. Those for rooms exist only if the instance has them on.
pub fn router(state: AppState) -> Router {
    let rooms = match state.tenant.settings.rooms.online {
        OnlineRooms::Off => Router::new(),
        OnlineRooms::InviteOnly | OnlineRooms::Public => Router::new()
            .route("/api/names/reviews", post(names::review::send))
            .route("/api/rooms", post(room::create))
            .route("/api/rooms/{room}/people", post(room::join))
            .route("/api/watch/{link}/people", post(room::watch))
            .route(
                "/api/rooms/{room}/backup",
                get(room::backup)
                    .put(room::back_up)
                    .layer(DefaultBodyLimit::max(room::MAX_BACKUP_BYTES)),
            )
            .route("/api/rooms/{room}/restore", post(room::restore))
            .route("/api/rooms/{room}/restore/check", post(room::can_restore))
            .route("/rooms/{room}/ws", get(room::socket::connect))
            .route("/rooms/watch/{link}/ws", get(room::socket::watch)),
    };
    Router::new()
        .route("/health/live", get(http::live))
        .route("/health/ready", get(http::ready))
        .route("/api/instance", get(http::instance))
        .route("/api/notices", get(notices::notices))
        .route(
            "/api/packs/make",
            get(packs::making::starts).post(packs::making::made),
        )
        .route("/api/packs/{fingerprint}", get(packs::pack))
        .route("/api/packs/{fingerprint}/words", get(packs::words))
        .route(
            "/api/packs/{fingerprint}/art/{name}",
            get(packs::art::picture),
        )
        .route("/api/safety", get(http::safety))
        .route("/api/reports", post(moderation::form::send))
        .merge(rooms)
        .merge(setup::routes(&state))
        .merge(spaces::routes::routes(&state))
        .merge(listings::routes(&state))
        .merge(friends::routes(&state))
        .merge(messages::routes(&state))
        .merge(kept::published::routes(&state))
        .merge(played::routes(&state))
        .merge(reach::routes(&state))
        .merge(shown::routes(&state))
        .merge(news::routes(&state))
        .merge(room::quick::routes(&state))
        .merge(account::routes(&state))
        .merge(console::routes(&state))
        .merge(moderation::standing::routes(&state))
        .merge(discord::commands::routes(&state))
        .fallback(webapp::app)
        .layer(middleware::from_fn_with_state(
            state.metrics.clone(),
            metrics::count,
        ))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

/// The state with the instance's Discord bot, if it has one.
fn with_discord(mut state: AppState, config: &InstanceConfig) -> Result<AppState, ServeError> {
    if let Some((app, token)) = config
        .discord
        .as_ref()
        .and_then(|d| Some((d, d.bot.clone()?)))
    {
        let ours = &config.server.public_url;
        let bot = discord::Bot::new(app.client_id.clone(), token, &app.site, ours)?;
        state = state.with_bot(bot.clone());
        if app.commands {
            state.commands = Commands::of(bot.clone());
        }
        tokio::spawn(async move {
            match bot.answers().await {
                Ok(()) => tracing::info!("the Discord bot is let in"),
                Err(error) => tracing::error!(%error, "the Discord bot isn't let in"),
            }
        });
    }
    Ok(state)
}

/// Checks Valkey answers, prepares the database as the configuration asks, and returns the shared
/// state.
///
/// # Errors
///
/// Returns an error if Valkey doesn't answer, or if migrations are due and the database can't be
/// reached or migrated.
pub async fn prepare(config: &InstanceConfig) -> Result<AppState, ServeError> {
    // Every instance needs Valkey, so a server that can't reach it doesn't start.
    let valkey = Valkey::connect_lazy(&config.valkey)?;
    valkey.ping().await?;
    tracing::info!(address = valkey.address(), "valkey answers");
    let pool = db::connect_lazy(&config.database)?;
    if config.database.migrations == MigrationMode::OnStartup {
        let owner = db::connect_owner(&config.database).await?;
        db::migrate(&owner).await?;
        db::record_start(&owner, VERSION).await?;
        owner.close().await;
        tracing::info!("database migrated");
        // The database answers, so a login that could bypass row-level security is found now,
        // with the reason, rather than at the first request.
        db::check_server_login(&config.database).await?;
    }
    tracing::info!(tenant = %config.tenant, "serving one tenant");
    let missing = config.public.missing();
    if !missing.is_empty() {
        tracing::warn!(
            ?missing,
            "people can't see who runs this instance or what its terms are, and its Safety settings \
             page says so: see deploy/README.md"
        );
    }
    let mailer = config.mail.as_ref().map(Mailer::new).transpose()?;
    if let Some(mailer) = mailer.clone() {
        // Nobody waits for it. The log says if the SMTP server doesn't let the instance in.
        tokio::spawn(async move {
            if mailer.answers().await == Some(true) {
                tracing::info!("the SMTP server answers");
            }
        });
    }
    let mut accounts = Accounts::new(config.server.public_url.clone(), mailer);
    if config.public.accounts.offers(config::SignInMethod::Passkey) {
        accounts = accounts
            .with_passkeys(&config.public.identity.name)
            .map_err(ServeError::Passkeys)?;
    }
    if let Some(discord) = config
        .discord
        .as_ref()
        .filter(|_| config.public.accounts.offers(config::SignInMethod::Discord))
    {
        accounts = accounts.with_discord(discord, &discord.site)?;
    }
    if let Some(path) = &config.server.place_database {
        let places = place::Places::open(path)?;
        tracing::info!(?places, "places are shown beside sessions");
        accounts = accounts.with_places(places);
    }
    let mut state = AppState::new(
        pool,
        valkey.clone(),
        config.tenant.clone(),
        config.public.clone(),
    )
    .with_accounts(accounts)
    .with_names(config.names.clone())
    .with_packs(config.packs.clone())
    .with_links(config.links.clone())
    .with_client_address(config.server.client_address)
    .with_limits(config.limits)
    .with_audit_log_kept(config.database.keep_audit_log_days);
    if let Some(voice) = &config.voice {
        let server = LiveKit::new(voice)?;
        state = state.with_voice(server.clone());
        // Games are played in writing while it's away, so the server starts without it.
        tokio::spawn(async move {
            match server.answers().await {
                Ok(()) => tracing::info!("the voice server answers"),
                Err(error) => tracing::error!(%error, "the voice server doesn't answer"),
            }
        });
    }
    state = with_discord(state, config)?;
    state.app = WebApp::open(config)?;
    state.updates = Updates::new(config.updates.as_ref().clone());
    if let Some(nodes) = &config.nodes {
        state.rooms = state.rooms.with_nodes(valkey, nodes);
    }
    match state.rules.read().await {
        Ok(_) => {}
        // Whoever runs the migrations may not have yet. The rules are read when they're needed.
        Err(error) if config.database.migrations == MigrationMode::Manual => {
            tracing::warn!(%error, "the safety settings can't be read yet");
        }
        Err(error) => return Err(error.into()),
    }
    // What the app is told is what was last read, so it's read once before anyone asks.
    match state.games.offered().await {
        Ok(_) => {}
        Err(error) if config.database.migrations == MigrationMode::Manual => {
            tracing::warn!(%error, "the games offered can't be read yet");
        }
        Err(error) => return Err(error.into()),
    }
    // It's only a notice, so failing to forget it stops nothing.
    if let Err(error) = state.notices.restarted().await {
        tracing::warn!(%error, "a planned restart that's over can't be cleared");
    }
    Ok(state)
}

/// Connects to Postgres as the owner of the tables and applies any pending migrations, without
/// starting the server.
///
/// # Errors
///
/// Returns an error if there's no migration URL, the database can't be reached or a migration
/// fails.
pub async fn migrate_database(config: &InstanceConfig) -> Result<(), ServeError> {
    let owner = db::connect_owner(&config.database).await?;
    db::migrate(&owner).await?;
    Ok(())
}

/// Connects to Postgres as the owner of the tables, applies pending migrations, and runs the
/// idempotent development seeder.
///
/// # Errors
///
/// Returns an error if there's no migration URL, the database can't be reached, migrations fail,
/// or seeding fails.
pub async fn seed_database(config: &InstanceConfig) -> Result<seed::SeedReport, ServeError> {
    let owner = db::connect_owner(&config.database).await?;
    let report = seed::run(&owner, &config.tenant, &config.public).await?;
    Ok(report)
}

/// Checks the whole audit log, and that it still has the entry `kept` was taken from, if it's
/// given. Connects as the server does, which can read the log and not change it.
///
/// # Errors
///
/// Returns an error if the database can't be reached, or a [`audit::Fault`] if the log isn't
/// intact.
pub async fn check_audit_log(
    config: &InstanceConfig,
    kept: Option<audit::Mark>,
) -> Result<audit::Checked, ServeError> {
    let pool = db::connect_lazy(&config.database)?;
    let mut tx = db::begin(&pool, &config.tenant)
        .await
        .map_err(db::DbError::from)?;
    let checked = audit::check(&mut tx, &config.tenant, kept)
        .await
        .map_err(db::DbError::from)?;
    Ok(checked?)
}

/// The reports waiting for the operator, urgent ones first. Connects as the server does.
///
/// # Errors
///
/// Returns an error if the database can't be reached.
pub async fn waiting_reports(
    config: &InstanceConfig,
) -> Result<Vec<moderation::store::Listed>, ServeError> {
    let pool = db::connect_lazy(&config.database)?;
    let mut tx = db::begin(&pool, &config.tenant)
        .await
        .map_err(db::DbError::from)?;
    let listed = moderation::store::waiting(&mut tx, &config.tenant)
        .await
        .map_err(db::DbError::from)?;
    Ok(listed)
}

/// One report with its evidence, for the operator. That it was read goes in the audit log, which
/// can't say by whom: whoever runs the server's commands has no account here.
///
/// # Errors
///
/// Returns an error if the database can't be reached.
pub async fn read_report(
    config: &InstanceConfig,
    id: uuid::Uuid,
) -> Result<Option<moderation::store::Report>, ServeError> {
    let tenant = &config.tenant;
    let pool = db::connect_lazy(&config.database)?;
    let mut tx = db::begin(&pool, tenant).await.map_err(db::DbError::from)?;
    let found = moderation::store::report(&mut tx, tenant, id)
        .await
        .map_err(db::DbError::from)?;
    if found.is_some() {
        let entry = audit::NewEntry {
            scope: moderation::Scope::Instance,
            by: moderation::Actor::System,
            action: moderation::Audited::EvidenceRead,
            target: None,
            thing: None,
            before: None,
            after: None,
            reason: None,
            report: Some(id),
        };
        audit::log(&mut tx, tenant, &entry)
            .await
            .map_err(db::DbError::from)?;
    }
    tx.commit().await.map_err(db::DbError::from)?;
    Ok(found)
}

/// Someone in the instance's team.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamMember {
    /// Their account.
    pub account: uuid::Uuid,
    /// Their role, as it's stored.
    pub role: String,
    /// An email address to know them by, if they have one.
    pub address: Option<String>,
}

/// Everyone in the instance's team, once `change` has given an account, by id or email address, a
/// role in it, or taken it out with no role. Connects as the owner of the tables, because the
/// server can't make or remove an operator.
///
/// # Errors
///
/// Returns an error if there's no migration URL, the database can't be reached, or there's no such
/// account, or it's to be a moderator and isn't an adult's.
pub async fn team(
    config: &InstanceConfig,
    change: Option<(&str, Option<moderation::Role>)>,
) -> Result<Vec<TeamMember>, ServeError> {
    let tenant = &config.tenant;
    let owner = db::connect_owner(&config.database).await?;
    let mut tx = db::begin(&owner, tenant).await.map_err(db::DbError::from)?;
    if let Some((who, role)) = change {
        let account = moderation::team::find(&mut tx, tenant, who)
            .await
            .map_err(db::DbError::from)?
            .ok_or(ServeError::NoAccount)?;
        if !moderation::team::old_enough(&mut tx, tenant, account, role)
            .await
            .map_err(db::DbError::from)?
        {
            return Err(ServeError::Under18);
        }
        moderation::team::set_role(&mut tx, tenant, account, role)
            .await
            .map_err(db::DbError::from)?;
    }
    let members = moderation::team::members(&mut tx, tenant)
        .await
        .map_err(db::DbError::from)?;
    tx.commit().await.map_err(db::DbError::from)?;
    let member = |(account, role, address)| TeamMember {
        account,
        role,
        address,
    };
    Ok(members.into_iter().map(member).collect())
}

/// Sends a test message to an address, with nothing but the instance's `[mail]` settings.
///
/// # Errors
///
/// Returns an error if the instance sends no email, that isn't an address, or the message can't be
/// sent, saying why.
pub async fn test_mail(config: &InstanceConfig, to: &str) -> Result<(), ServeError> {
    let mail = config.mail.as_ref().ok_or(ServeError::NoMail)?;
    let mailer = Mailer::new(mail)?;
    let name = &config.public.identity.name;
    let letter = Letter::new(format!("A test from {name}"), Why::Test)
        .says("If you can read this, the server can send email.")
        .says(
            "If it was in your spam folder, sign-in codes will be too. The deployment guide says how \
             to fix that.",
        );
    let site = &config.server.public_url;
    mailer
        .send(letter.to(to.parse()?, &config.public, site))
        .await?;
    Ok(())
}

/// A new code to set the instance up with, or `None` if it's open already. Connects as the server
/// does.
///
/// # Errors
///
/// Returns an error if the database can't be reached.
pub async fn setup_code(config: &InstanceConfig) -> Result<Option<String>, ServeError> {
    let pool = db::connect_lazy(&config.database)?;
    if setup::is_finished(&pool, &config.tenant).await? {
        return Ok(None);
    }
    let code = setup::new_code(&pool, &config.tenant).await?;
    Ok(Some(code.display()))
}

/// Serves on `listener` until `shutdown` resolves, then finishes open requests.
///
/// # Errors
///
/// Returns an error if the listener fails.
pub async fn serve(
    listener: TcpListener,
    state: AppState,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> Result<(), ServeError> {
    state.rooms.listening(listener.local_addr()?);
    let mut linked = None;
    if let Some(nodes) = state.rooms.nodes() {
        let links = TcpListener::bind(nodes.listen()).await?;
        tracing::info!(address = %nodes.listen(), "other servers can reach this one's rooms");
        linked = Some(tokio::spawn(room::nodes::answering::serve_forever(
            links,
            state.rooms.clone(),
        )));
    }
    let keeping = tokio::spawn(state.rooms.clone().keep_leases());
    let rooms = state.rooms.clone();
    let sweeper = state.tenant.settings.accounts.on().then(|| {
        tokio::spawn(account::sweep_forever(
            state.db.clone(),
            state.tenant.id.clone(),
        ))
    });
    let auditor = tokio::spawn(audit::tend_forever(
        state.db.clone(),
        state.tenant.id.clone(),
        state.keep_audit_log_days,
    ));
    let keeper = tokio::spawn(moderation::cases::tend_forever(
        state.db.clone(),
        state.tenant.id.clone(),
    ));
    let tidier = tokio::spawn(retention::tidy_forever(state.clone()));
    let usher = (state.tenant.settings.rooms.online == OnlineRooms::Public)
        .then(|| tokio::spawn(listings::keep_moving(state.clone())));
    let postie = (state.tenant.settings.accounts.on()
        && (state.accounts.mailer.is_some() || state.bot.is_some()))
    .then(|| tokio::spawn(news::keep_sending(state.clone())));
    let greeter = tokio::spawn(setup::announce(state.clone()));
    let caller = tokio::spawn(state.rooms.clone().keep_discord_tidy());
    let posting = tokio::spawn(listings::keep_posted(state.clone()));
    let following = tokio::spawn(spaces::discord_roles::keep_following(state.clone()));
    // Discord tries our address as it's told, so this waits for the server.
    let commands = tokio::spawn(state.commands.clone().set_up(state.clone()));
    // Each request knows its connection's address, for rate limits and places.
    let app = router(state).into_make_service_with_connect_info::<SocketAddr>();
    let served = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown)
        .await;
    keeping.abort();
    if let Some(linked) = linked {
        linked.abort();
    }
    rooms.leave().await;
    auditor.abort();
    keeper.abort();
    tidier.abort();
    greeter.abort();
    caller.abort();
    commands.abort();
    posting.abort();
    following.abort();
    for task in [usher, postie].into_iter().flatten() {
        task.abort();
    }
    if let Some(sweeper) = sweeper {
        sweeper.abort();
    }
    served?;
    Ok(())
}
