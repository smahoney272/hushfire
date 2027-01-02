//! Rooms: a game for people who were sent a link, with the server as its authority
//! ([ADR 0021](../../../../docs/adr/0021-online-rooms.md)).
//!
//! Each open room is one task (`table`) that owns the game and takes everything in turn, so
//! nothing inside a room needs a lock. Every step is written to Postgres ([`store`]) before anyone
//! is told of it. A room with nobody connected stops, and starts again from Postgres when someone
//! comes back, on this server or another.
//!
//! Visibility: a connection belongs to one person. A player is only ever sent what
//! [`Feeds`](hushfire_engine::screen::feed::Feeds) gives their seat, and the same room message as
//! everyone else. Nobody's age band is ever sent, to anyone.
//!
//! Ages: everyone gives their age before they open or join a room, and the [`Policy`] checks their
//! band against the room's audience on every way in: opening, joining by the invite link, and
//! connecting, which is how anyone rejoins or reconnects.
//!
//! Places: a room in a space or a group goes by its rules, and only the people who may take part there
//! can be in it. A listed game's room takes those who have a seat in it instead ([`listed`]), and one for people who were
//! put together takes them ([`quick`]). Any other room takes whoever has its link ([`hosting`]).
//!
//! Blocks: someone signed in comes in as their account, and a block between it and anyone in the
//! room keeps them out ([ADR 0047](../../../../docs/adr/0047-blocks-between-accounts.md)).

mod hosting;
pub mod identity;
pub(crate) mod listed;
pub mod nodes;
pub mod protocol;
pub(crate) mod quick;
mod side;
#[cfg(feature = "simulated-players")]
mod simulated;
pub mod socket;
pub mod store;
mod table;
pub mod voice;
pub mod words;

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::IntoResponse;
use hushfire_board::board::changed_limits;
use hushfire_board::catalog::{Catalog, Entry};
use hushfire_board::words::fetched_by;
use hushfire_board::{Board, BoardError, RunBy, SetupChanges, Wish};
use hushfire_engine::id::Name;
use hushfire_engine::screen::feed::Feeds;
use hushfire_engine::screen::message::{Aid, ViewUpdate};
use hushfire_engine::screen::view::Status;
use hushfire_engine::visibility::Viewer;
use sqlx::PgPool;
use tokio::sync::{mpsc, oneshot, watch};
use uuid::Uuid;

use self::hosting::Hosting;
use self::identity::{Key, KeyHash, RoomId, check};
use self::nodes::{Nodes, NodesError};
use self::protocol::{
    Admission, Introduction, JoinError, Joining, Opening, PersonId, Refusal, Restored, Restoring,
};
use self::store::{Belongs, Games, Member, Part, Store, StoreError};
use self::table::ToTable;
use self::words::ListedSites;
use crate::AppState;
use crate::account;
use crate::client::ClientAddress;
use crate::db;
use crate::discord::{
    Bot,
    caller::{self, Caller},
    store::Tables,
};
use crate::limits::{self, Limited};
use crate::metrics::Metrics;
use crate::names::Names;
use crate::names::store::Asking;
use crate::packs::Packs;
use crate::retention::{self, Keeping};
use crate::safety::{self, Age, AgeError, Audience, Born, Month, Person, Rule, Rules};
use crate::setup;
use crate::tenant::TenantId;
use voice::livekit::LiveKit;

/// How long things take. Tests shorten them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timing {
    /// How long someone can be gone before the table sees it, so a brief drop isn't shown.
    pub absence: Duration,
    /// How long the Narrator can be gone before the game pauses. It's longer, so a look at another app doesn't
    /// stop everyone.
    pub narrator: Duration,
    /// How long a room stays open with nobody in it.
    pub idle: Duration,
    /// How long after a deadline an answer still counts.
    pub grace: Duration,
    /// How long people in side rooms have after they're called back, to finish what they're saying.
    pub called_back: Duration,
    /// How long each minute of the delay for people watching is.
    pub delay_minute: Duration,
    /// How long each minute is before a gone player's seat is offered.
    pub offer_minute: Duration,
    /// How often a quiet connection is checked.
    pub heartbeat: Duration,
    /// How long a room stays a server's after it was last heard of, where an instance has several.
    pub lease: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            absence: Duration::from_secs(10),
            narrator: Duration::from_secs(30),
            idle: Duration::from_mins(1),
            grace: Duration::from_secs(2),
            called_back: Duration::from_secs(10),
            delay_minute: Duration::from_mins(1),
            offer_minute: Duration::from_mins(1),
            heartbeat: Duration::from_secs(20),
            lease: Duration::from_secs(15),
        }
    }
}

/// How often what closed rooms left on Discord is cleared up.
const TIDIES_DISCORD: Duration = Duration::from_mins(1);

/// How many messages can wait for a room. Connections that send more wait their turn.
const QUEUE: usize = 256;

/// How many connections one person can have at once, such as a phone and a laptop. A new one past
/// this ends their oldest.
pub const MAX_CONNECTIONS: usize = 4;

type Open = HashMap<RoomId, OpenRoom>;

/// A room open on this server.
#[derive(Debug, Clone)]
struct OpenRoom {
    table: mpsc::Sender<ToTable>,
    /// How much it's being used, which its table keeps up to date.
    usage: watch::Receiver<Usage>,
    /// Which opening of the room this is, so one that has closed doesn't give up the next one's lease.
    opening: Uuid,
}

/// Where a room is.
#[derive(Debug)]
enum Found {
    /// Open on this server.
    Here(mpsc::Sender<ToTable>),
    /// On the server at this address.
    At(String),
}

/// How much rooms are being used.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Usage {
    /// How many people are connected, each counted once in a room. Simulated players aren't.
    pub people: usize,
    /// How many games are being played, online or at a real table with phones.
    pub games: usize,
}

/// Every room of one tenant open on this server.
#[derive(Debug, Clone)]
pub struct Rooms {
    db: PgPool,
    tenant: TenantId,
    timing: Timing,
    rules: Rules,
    /// Which names can be used.
    names: Names,
    /// The sites whose links work in every chat.
    listed: ListedSites,
    /// The packs installed, for the games they play.
    packs: Packs,
    /// The server that carries their voice, if they have it.
    voice: Option<LiveKit>,
    /// Our bot on Discord, if the instance has one.
    bot: Option<Bot>,
    /// Where how long they take is counted.
    metrics: Metrics,
    /// How long what's written in them is kept.
    keeping: Keeping,
    open: Arc<Mutex<Open>>,
    /// The servers the instance runs on, if there can be more than one.
    nodes: Option<Nodes>,
    /// How rooms seat simulated players, in a development build.
    #[cfg(feature = "simulated-players")]
    simulated: simulated::Setup,
}

impl Rooms {
    /// No rooms of `tenant` open yet. `rules` say who may be in which room.
    #[must_use]
    pub fn new(db: PgPool, tenant: TenantId, timing: Timing, rules: Rules) -> Self {
        Self {
            timing,
            rules,
            names: Names::default(),
            listed: ListedSites::default(),
            packs: Packs::new(db.clone(), tenant.clone()),
            voice: None,
            bot: None,
            metrics: Metrics::default(),
            keeping: Keeping::default(),
            open: Arc::default(),
            nodes: None,
            db,
            tenant,
            #[cfg(feature = "simulated-players")]
            simulated: simulated::Setup::default(),
        }
    }

    /// The same rooms, checking names with `names`.
    #[must_use]
    pub fn with_names(self, names: Names) -> Self {
        Self { names, ..self }
    }

    /// The same rooms, for games of `packs`.
    #[must_use]
    pub fn with_packs(self, packs: Packs) -> Self {
        Self { packs, ..self }
    }

    /// The same rooms, counting how long they take in `metrics`.
    #[must_use]
    pub fn with_metrics(self, metrics: Metrics) -> Self {
        Self { metrics, ..self }
    }

    /// The sites that links work to anywhere.
    pub(crate) const fn listed_sites(&self) -> &ListedSites {
        &self.listed
    }

    /// The same rooms, where links to `listed` sites work in every chat.
    #[must_use]
    pub fn with_links(self, listed: ListedSites) -> Self {
        Self { listed, ..self }
    }

    /// The same rooms, with voice carried by `server`.
    #[must_use]
    pub fn with_voice(self, server: LiveKit) -> Self {
        Self {
            voice: Some(server),
            ..self
        }
    }

    /// The voice server, and what it calls a room.
    fn voice_of(&self, id: &RoomId) -> Option<(LiveKit, String)> {
        let server = self.voice.clone()?;
        let name = server.name_of(&self.tenant, id);
        Some((server, name))
    }

    /// The same rooms, which keep things as long as an operator chose.
    #[must_use]
    pub fn keeping(self, keeping: Keeping) -> Self {
        Self { keeping, ..self }
    }

    /// The same rooms, which can talk on Discord through `bot`.
    #[must_use]
    pub fn with_bot(self, bot: Bot) -> Self {
        Self {
            bot: Some(bot),
            ..self
        }
    }

    /// Our bot, and what moves a room's people.
    fn caller_of(&self, id: &RoomId) -> Option<(Bot, Caller)> {
        let bot = self.bot.clone()?;
        let tables = Tables::new(self.db.clone(), self.tenant.clone());
        let caller = Caller::start(bot.clone(), tables, id.clone());
        Some((bot, caller))
    }

    /// Clears up on Discord after rooms that aren't open here.
    ///
    /// # Errors
    ///
    /// Returns an error if the database can't be used.
    pub async fn tidy_discord(&self) -> Result<(), sqlx::Error> {
        let Some(bot) = &self.bot else {
            return Ok(());
        };
        let tables = Tables::new(self.db.clone(), self.tenant.clone());
        let is_open = |room: String| self.is_open_anywhere(room);
        caller::tidy(bot, &tables, is_open).await
    }

    /// Does that every so often, for as long as the server runs.
    pub async fn keep_discord_tidy(self) {
        let mut every = tokio::time::interval(TIDIES_DISCORD);
        loop {
            every.tick().await;
            if self.leads()
                && let Err(error) = self.tidy_discord().await
            {
                tracing::warn!(%error, "rooms on Discord can't be tidied");
            }
        }
    }

    /// Simulated players play in `style`, instead of a little quicker than people. Tests have them
    /// answer at once.
    #[cfg(feature = "simulated-players")]
    #[must_use]
    pub fn with_simulated(self, style: hushfire_sim::player::Style) -> Self {
        Self {
            simulated: self.simulated.with_style(style),
            ..self
        }
    }

    /// Notes where the server listens, so simulated players can connect to it. Only a development
    /// build seats any.
    pub fn listening(&self, address: std::net::SocketAddr) {
        #[cfg(feature = "simulated-players")]
        self.simulated.listening(address);
        #[cfg(not(feature = "simulated-players"))]
        let _ = address;
    }

    /// How many rooms are open.
    #[must_use]
    pub fn open_rooms(&self) -> usize {
        self.lock().len()
    }

    /// How much this server's rooms are being used.
    #[must_use]
    pub fn usage(&self) -> Usage {
        self.lock().values().fold(Usage::default(), |total, room| {
            let here = *room.usage.borrow();
            Usage {
                people: total.people + here.people,
                games: total.games + here.games,
            }
        })
    }

    /// How long things take.
    #[must_use]
    pub fn timing(&self) -> Timing {
        self.timing
    }

    /// The rows of one of this tenant's rooms.
    fn store(&self, id: &RoomId) -> Store {
        Store::new(self.db.clone(), self.tenant.clone(), id.clone()).keeping(self.keeping)
    }

    fn lock(&self) -> MutexGuard<'_, Open> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sends a room a question and waits for its answer, opening the room if needed. `None` if
    /// there's no such room.
    async fn ask<T>(
        &self,
        id: &RoomId,
        question: impl Fn(oneshot::Sender<T>) -> ToTable,
    ) -> Result<Option<(T, mpsc::Sender<ToTable>)>, StoreError> {
        // A room can stop between being found and being asked. The second try opens it again.
        for _ in 0..2 {
            let Some(table) = self.find(id).await? else {
                return Ok(None);
            };
            let (reply, answer) = oneshot::channel();
            if table.send(question(reply)).await.is_ok()
                && let Ok(answer) = answer.await
            {
                return Ok(Some((answer, table)));
            }
        }
        Err(StoreError::Replaced)
    }

    /// Makes whoever has `key` in a room an account's, so they keep their place on any device
    /// signed in to it ([ADR 0026](../../../../docs/adr/0026-accounts-and-sign-in.md)).
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the room can't be opened or written.
    pub async fn give_account(
        &self,
        id: &RoomId,
        key: &KeyHash,
        account: Uuid,
        age: Age,
    ) -> Result<Result<(), SeatRefused>, StoreError> {
        let question = |reply| ToTable::GiveAccount {
            key: key.clone(),
            account,
            age,
            reply,
        };
        let answer = self.ask(id, question).await?;
        Ok(answer.map_or(Err(SeatRefused::NotFound), |(given, _)| given))
    }

    /// Tells open rooms that a moderator did something. One that isn't open reads it when it opens.
    pub async fn refresh_all(&self, rooms: &[String]) {
        self.tell_each(rooms, || ToTable::Refresh).await;
    }

    /// Has the open rooms for teens only check who's in them again, or those of them that
    /// `who` is in, now that something they're let in by has changed. If that fails, they check when someone
    /// next connects.
    pub async fn check_teens_only(&self, who: Option<Uuid>) {
        let found = async {
            let mut tx = db::begin(&self.db, &self.tenant).await?;
            let rooms = store::for_teens_only(&mut tx, &self.tenant, who).await?;
            tx.commit().await?;
            Ok::<_, sqlx::Error>(rooms)
        };
        match found.await {
            Ok(rooms) => self.refresh_all(&rooms).await,
            Err(error) => tracing::error!(%error, "teens-only rooms couldn't be checked again"),
        }
    }

    /// Ends open rooms that have just been deleted with the space or group they were in.
    pub async fn end(&self, rooms: &[String]) {
        self.tell_each(rooms, || ToTable::Deleted).await;
    }

    /// Which of `rooms` anyone is connected to. Simulated players don't count.
    pub async fn with_people(&self, rooms: &[String]) -> BTreeSet<String> {
        let mut found: BTreeSet<_> = {
            let open = self.lock();
            let has_people = |room: &&String| {
                let id = room.parse::<RoomId>().ok();
                let here = id.and_then(|id| open.get(&id));
                here.is_some_and(|r| r.usage.borrow().people > 0)
            };
            rooms.iter().filter(has_people).cloned().collect()
        };
        if let Some(nodes) = &self.nodes {
            match nodes.with_people(rooms).await {
                Ok(others) => found.extend(others),
                Err(error) => {
                    tracing::warn!(%error, "who's in rooms on other servers isn't known");
                }
            }
        }
        found
    }

    /// Tells a room something, if it's open.
    async fn tell(&self, room: &str, what: fn() -> ToTable) {
        let Ok(id) = room.parse::<RoomId>() else {
            return;
        };
        let table = self.lock().get(&id).map(|room| room.table.clone());
        match table {
            // Fails only if the room has just stopped, and then it reads it when it opens.
            Some(table) => drop(table.send(what()).await),
            None => self.tell_elsewhere(&id, what).await,
        }
    }

    /// A whole game as its Narrator sees it, for a moderator: once it's over, or at once if it's
    /// `urgent`.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the game can't be read.
    pub async fn record(&self, id: &RoomId, game: i32, urgent: bool) -> Result<Record, StoreError> {
        let Some((saved, open)) = self.store(id).game(game).await? else {
            return Ok(Record::Gone);
        };
        let board = Board::resume(saved)?;
        let authority = board.authority().map_err(BoardError::from)?;
        let over = authority.view(Viewer::Public).table.status == Status::Ended;
        if open && !over && !urgent {
            return Ok(Record::Playing);
        }
        // Nobody keeps this screen up to date, so its edition is never compared.
        let mut screen = Feeds::new().join(&authority, Viewer::Truth, None, 0);
        screen.add_texts(|id| board.text(id).map(str::to_owned));
        Ok(Record::Open(Box::new(screen)))
    }

    /// The room that a watch link is for, if there's one.
    async fn watched(&self, link: &str) -> Result<Option<RoomId>, StoreError> {
        match link.parse() {
            Ok(link) => store::watched(&self.db, &self.tenant, &link).await,
            Err(_) => Ok(None),
        }
    }

    /// A way to say something to a room, wherever it is, opening it if needed.
    async fn find(&self, id: &RoomId) -> Result<Option<mpsc::Sender<ToTable>>, StoreError> {
        match self.look_for(id).await? {
            None => Ok(None),
            Some(Found::Here(table)) => Ok(Some(table)),
            Some(Found::At(address)) => match &self.nodes {
                Some(nodes) => Ok(Some(nodes.link(id, &address).await?)),
                None => Ok(None),
            },
        }
    }

    /// Finds where a room is, and opens it here if it's nowhere.
    async fn look_for(&self, id: &RoomId) -> Result<Option<Found>, StoreError> {
        if let Some(room) = self.lock().get(id) {
            return Ok(Some(Found::Here(room.table.clone())));
        }
        // Checked first, so guessing ids opens nothing.
        if !self.store(id).exists().await? {
            return Ok(None);
        }
        let opening = Uuid::new_v4();
        if let Some(nodes) = &self.nodes
            && let Some(at) = nodes.claim(id, opening).await.map_err(NodesError::from)?
        {
            return Ok(Some(Found::At(at)));
        }
        let mut open = self.lock();
        if let Some(room) = open.get(id) {
            return Ok(Some(Found::Here(room.table.clone())));
        }
        let (table, inbox) = mpsc::channel(QUEUE);
        let (in_use, usage) = watch::channel(Usage::default());
        let room = OpenRoom {
            table: table.clone(),
            usage,
            opening,
        };
        open.insert(id.clone(), room);
        let span = tracing::info_span!("room", tenant = %self.tenant);
        tokio::spawn(tracing::Instrument::instrument(
            table::run(self.clone(), id.clone(), inbox, in_use),
            span,
        ));
        Ok(Some(Found::Here(table)))
    }

    /// Takes a room off the list, unless something has arrived for it in the meantime.
    /// Returns whether it did.
    fn close_if_quiet(&self, id: &RoomId, inbox: &mpsc::Receiver<ToTable>) -> bool {
        let mut open = self.lock();
        let quiet = inbox.is_empty();
        if quiet {
            let closed = open.remove(id);
            drop(open);
            self.closed(id, closed);
        }
        quiet
    }

    /// Takes a room off the list.
    fn close(&self, id: &RoomId) {
        let closed = self.lock().remove(id);
        self.closed(id, closed);
    }

    /// Lets another server have a room that has closed here.
    fn closed(&self, id: &RoomId, room: Option<OpenRoom>) {
        if let (Some(nodes), Some(room)) = (self.nodes.clone(), room) {
            let id = id.clone();
            tokio::spawn(async move { nodes.release(&id, room.opening).await });
        }
    }
}

/// What became of asking for a whole game.
#[derive(Debug)]
pub enum Record {
    /// It, as its Narrator sees it.
    Open(Box<ViewUpdate>),
    /// It's still being played.
    Playing,
    /// It has been deleted, or the server never had it.
    Gone,
}

/// Why someone in a room can't be made an account's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SeatRefused {
    /// There's no such room, or the key isn't of someone in it who can have an account.
    NotFound,
    /// They're already another account's.
    SeatTaken,
    /// The account is already someone else in the room.
    AlreadySeated,
    /// The rules don't let it be in the room, for a reason that's never told.
    Private,
}

type Refused = (StatusCode, Json<Refusal>);

fn refuse(reason: JoinError) -> Refused {
    let status = match reason {
        JoinError::BadName
        | JoinError::BadDate
        | JoinError::BadAudience
        | JoinError::BadGame
        | JoinError::GameForAdults
        | JoinError::BadProof
        | JoinError::NameBlocked
        | JoinError::PronounsBlocked
        | JoinError::Impersonates
        | JoinError::NameChanged => StatusCode::BAD_REQUEST,
        JoinError::NameTaken
        | JoinError::NameInSpace
        | JoinError::Full
        | JoinError::Locked
        | JoinError::NotYet
        | JoinError::AlreadyHere => StatusCode::CONFLICT,
        JoinError::NotFound | JoinError::WrongCode => StatusCode::NOT_FOUND,
        JoinError::Refused
        | JoinError::Audience
        | JoinError::Banned
        | JoinError::NotOpen
        | JoinError::MembersOnly
        | JoinError::NoSeat
        | JoinError::CantHost
        | JoinError::NoLeague => StatusCode::FORBIDDEN,
        JoinError::TooMany => StatusCode::TOO_MANY_REQUESTS,
        JoinError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
    };
    (status, Json(Refusal { reason }))
}

/// What someone said on the age screen. The month and year go no further than this.
fn declared(born: Born) -> Result<Age, JoinError> {
    Age::declared(born, Month::now()).map_err(|error| match error {
        AgeError::BadDate => JoinError::BadDate,
        // Said the same way as any other rule that keeps someone out, so it gives nothing away.
        AgeError::Under13 => JoinError::Refused,
    })
}

/// Why someone can't be in a room, as they're told it.
pub(crate) const fn barred(refusal: safety::Refusal) -> JoinError {
    match refusal {
        // Another room may do, and nothing says whether it's their age or a block.
        safety::Refusal::Rule {
            rule: Rule::Audience,
            ..
        }
        | safety::Refusal::Private => JoinError::Audience,
        // It's their own account, and it says so there too.
        safety::Refusal::Rule {
            rule: Rule::Banned, ..
        } => JoinError::Banned,
        safety::Refusal::Rule { .. } => JoinError::Refused,
    }
}

fn unavailable(error: impl std::error::Error) -> Refused {
    tracing::error!(%error, "a room request failed");
    refuse(JoinError::Unavailable)
}

/// Someone coming in, who may have said how old they are. Signed in, they come as their account
/// (and if they also gave an age, the younger of the two counts). Guests must give one.
async fn newcomer(
    state: &AppState,
    headers: &HeaderMap,
    age: Option<Age>,
) -> Result<(Person, Option<Uuid>), Refused> {
    let arriving = account::arriving(state, headers).await;
    let Some(arriving) = arriving.map_err(|_| refuse(JoinError::Unavailable))? else {
        let Some(age) = age else {
            return Err(refuse(JoinError::BadDate));
        };
        return Ok((Person::guest(age), None));
    };
    let who = match age {
        Some(given) => Person {
            age: given.younger(arriving.who.age),
            ..arriving.who
        },
        None => arriving.who,
    };
    Ok((who, Some(arriving.account)))
}

/// Counts one more room opened or joined from a connection, and refuses one too many.
async fn spend(state: &AppState, client: ClientAddress, what: Limited) -> Result<(), Refused> {
    if limits::spend(state, client, what)
        .await
        .map_err(unavailable)?
    {
        Ok(())
    } else {
        Err(refuse(JoinError::TooMany))
    }
}

/// `POST /api/rooms`: opens a room. Whoever opens it is its Narrator.
///
/// # Errors
///
/// Returns a [`Refusal`] if the name can't be used, the connection has opened too many rooms, or the
/// database can't be reached.
pub async fn create(
    State(state): State<AppState>,
    client: ClientAddress,
    headers: HeaderMap,
    Json(given): Json<Opening>,
) -> Result<(StatusCode, Json<Admission>), Refused> {
    let Opening {
        who,
        born,
        audience,
        place,
        league,
        game,
        relay,
        rules,
        modifiers,
        changes,
        spread_teams,
        without,
    } = given;
    if !setup::is_open(&state).await.map_err(unavailable)? {
        return Err(refuse(JoinError::NotOpen));
    }
    let restore = relay
        .map(|r| proof(&r.proof).map_err(|_| JoinError::BadProof))
        .transpose()
        .map_err(refuse)?;
    let age = born.map(declared).transpose().map_err(refuse)?;
    let hosting = Hosting::read(&state, place, audience).await?;
    let (arrives, account) = newcomer(&state, &headers, age).await?;
    let new = NewRoom {
        by: Arrival {
            intro: check(&who).map_err(refuse)?,
            who: arrives,
            // An in-person game's board is a device, not a seat (ADR 0026).
            account: account.filter(|_| restore.is_none()),
        },
        hosting,
        game,
        rules,
        modifiers,
        changes,
        spread_teams,
        without,
        restore,
        listing: None,
        party: None,
        league,
    };
    let admission = open(&state, client, new).await?;
    Ok((StatusCode::CREATED, Json(admission)))
}

/// Someone coming into a room, or opening one.
struct Arrival {
    intro: Introduction,
    who: Person,
    account: Option<Uuid>,
}

/// A room to open.
struct NewRoom {
    /// Whoever opens it.
    by: Arrival,
    hosting: Hosting,
    /// The game to play, or the first that suits its audience.
    game: Option<String>,
    /// Whether the rules run it.
    rules: bool,
    modifiers: BTreeSet<Name>,
    changes: SetupChanges,
    spread_teams: bool,
    without: BTreeSet<Aid>,
    /// What restores it, if it relays an in-person game.
    restore: Option<KeyHash>,
    /// The listing it's the room of.
    listing: Option<Uuid>,
    /// Those who were put together to play in it, if they were.
    party: Option<Uuid>,
    /// The league its games count in, if they do.
    league: Option<Uuid>,
}

/// Opens a room, with whoever opens it as its Narrator or its host.
async fn open(state: &AppState, client: ClientAddress, new: NewRoom) -> Result<Admission, Refused> {
    let NewRoom {
        by: Arrival {
            intro,
            who,
            account,
        },
        hosting,
        game,
        rules,
        modifiers,
        changes,
        spread_teams,
        without,
        restore,
        listing,
        party,
        league,
    } = new;
    let (policy, audience) = (&hosting.policy, hosting.audience);
    // Whether they may open one in a space is settled below.
    policy
        .enter_place(who, audience)
        .map_err(|rule| refuse(barred(rule)))?;
    let id = RoomId::random().map_err(unavailable)?;
    let store = state.rooms.store(&id);
    let scope = hosting.settle(state, account, &intro).await?;
    hosting
        .check_league(state, league, restore.is_some())
        .await?;
    let asking = Asking {
        intro: &intro,
        rules: policy.name_rules(audience),
        narrator: true,
        account,
        not: None,
    };
    let flagged = store.check_name(&state.names, asking).await;
    let flagged = flagged.map_err(unavailable)?.map_err(refuse)?;
    let offered = if restore.is_some() {
        // It's already being played at a real table, so turning it off since doesn't stop it.
        state.games.enabled().await
    } else {
        state.games.offered_in(hosting.space).await
    };
    let offered = offered.map_err(unavailable)?;
    let catalog = state.packs.catalog_in(hosting.space).await;
    let catalog = catalog.map_err(unavailable)?;
    let game = asked_for(&catalog, &offered, game.as_deref(), audience).map_err(refuse)?;
    let part = part_of_opener(game, rules, restore.is_some()).map_err(refuse)?;
    let games = Games {
        plays: game.id(),
        pack: fetched_by(game.compiled()),
        modifiers: chosen(game, modifiers, restore.is_some()).map_err(refuse)?,
        changes: changed(game, changes, restore.is_some()).map_err(refuse)?,
        // An in-person game is dealt on its board.
        spread_teams: spread_teams && restore.is_none(),
        without,
    };
    // Counted last, so a name that has to be changed costs nothing.
    spend(state, client, Limited::Room).await?;
    retention::tidy(state).await.map_err(unavailable)?;
    let key = Key::random().map_err(unavailable)?;
    let (picture, photo) = store.pictures_of(account).await.map_err(unavailable)?;
    let narrator = Member {
        id: PersonId(0),
        key: key.hash(),
        intro,
        picture,
        photo,
        age: who.age,
        country: who.country,
        part,
        account,
        wish: Wish::default(),
    };
    store
        .create(
            Belongs {
                scope,
                listing,
                party,
                league,
            },
            audience,
            &games,
            &narrator,
            restore.as_ref(),
        )
        .await
        .map_err(unavailable)?;
    store.flag(None, narrator.someone(), flagged).await;
    Ok(Admission {
        room: id.as_str().to_owned(),
        key: key.expose(),
    })
}

/// The game someone asks to play in a room for this audience, or the first one that suits it.
fn asked_for<'c>(
    catalog: &'c Catalog,
    offered: &[String],
    asked: Option<&str>,
    audience: Audience,
) -> Result<&'c Entry, JoinError> {
    let suits = |game: &&Entry| audience.suits(game.pack().rating);
    let Some(id) = asked else {
        let mut games = offered.iter().filter_map(|id| catalog.find(id));
        return games.find(suits).ok_or(JoinError::BadGame);
    };
    let found = offered.iter().find(|game| *game == id);
    let game = found.and_then(|id| catalog.find(id));
    let game = game.ok_or(JoinError::BadGame)?;
    Some(game).filter(suits).ok_or(JoinError::GameForAdults)
}

/// What whoever opens a room does there: runs its games, or hosts them where the rules do.
fn part_of_opener(game: &Entry, rules: bool, relays: bool) -> Result<Part, JoinError> {
    let narrator = game.narrator();
    let (by, part) = if rules {
        (RunBy::Rules, Part::Host)
    } else {
        (RunBy::Narrator, Part::Lead)
    };
    // An in-person game is its Narrator's device's to run.
    if narrator.allows(by) && !(rules && relays) {
        Ok(part)
    } else {
        Err(JoinError::BadGame)
    }
}

/// The modifiers a room's games are played with, if the game takes them. An in-person game already has
/// its own, so any this server doesn't know are only left out of what it tells players.
fn chosen(
    game: &Entry,
    modifiers: BTreeSet<Name>,
    relays: bool,
) -> Result<BTreeSet<Name>, JoinError> {
    if game.takes(&modifiers) {
        Ok(modifiers)
    } else if relays {
        Ok(BTreeSet::new())
    } else {
        Err(JoinError::BadGame)
    }
}

/// What's changed of a room's setup, if its game can be played that way. An in-person game is already being played
/// so, and changes this server can't follow are only left out of what it tells players.
fn changed(game: &Entry, changes: SetupChanges, relays: bool) -> Result<SetupChanges, JoinError> {
    match changed_limits(game, &changes) {
        Ok(_) => Ok(changes),
        Err(_) if relays => Ok(SetupChanges::default()),
        Err(_) => Err(JoinError::BadGame),
    }
}

/// `POST /api/rooms/{room}/people`: joins a room's lobby as a player, from its invite link.
///
/// # Errors
///
/// Returns a [`Refusal`] if they can't join.
pub async fn join(
    State(state): State<AppState>,
    client: ClientAddress,
    Path(room): Path<String>,
    headers: HeaderMap,
    Json(given): Json<Joining>,
) -> Result<(StatusCode, Json<Admission>), Refused> {
    let id = room.parse().ok();
    come_in(&state, client, &headers, given, By::Invite(id), room).await
}

/// `POST /api/watch/{link}/people`: watches a room, from its watch link. They're only ever told that link, since the
/// room's own id is what invites people to play.
///
/// # Errors
///
/// Returns a [`Refusal`] if they can't watch.
pub async fn watch(
    State(state): State<AppState>,
    client: ClientAddress,
    Path(link): Path<String>,
    headers: HeaderMap,
    Json(given): Json<Joining>,
) -> Result<(StatusCode, Json<Admission>), Refused> {
    come_in(&state, client, &headers, given, By::Watching, link).await
}

/// How someone comes into a room.
enum By {
    /// The invite link, with the room it's for if it could be one's.
    Invite(Option<RoomId>),
    /// The watch link.
    Watching,
}

async fn come_in(
    state: &AppState,
    client: ClientAddress,
    headers: &HeaderMap,
    given: Joining,
    by: By,
    link: String,
) -> Result<(StatusCode, Json<Admission>), Refused> {
    let Joining { who, born } = given;
    let age = born.map(declared).transpose().map_err(refuse)?;
    let intro = check(&who).map_err(refuse)?;
    // Counted before the room is found, so asking for rooms that aren't there is limited too.
    spend(state, client, Limited::Join).await?;
    let (id, watches) = match by {
        By::Invite(id) => (id, false),
        By::Watching => (state.rooms.watched(&link).await.map_err(unavailable)?, true),
    };
    let id = id.ok_or_else(|| refuse(JoinError::NotFound))?;
    let (who, account) = newcomer(state, headers, age).await?;
    let arrival = Arrival {
        intro,
        who,
        account,
    };
    let key = ask_in(state, &id, arrival, watches).await?;
    Ok((StatusCode::CREATED, Json(Admission { room: link, key })))
}

/// Asks a room to let someone in, and returns the key that proves who they are there.
async fn ask_in(
    state: &AppState,
    id: &RoomId,
    Arrival {
        intro,
        who,
        account,
    }: Arrival,
    watches: bool,
) -> Result<String, Refused> {
    let key = Key::random().map_err(unavailable)?;
    let hash = key.hash();
    let question = |reply| ToTable::Join {
        intro: intro.clone(),
        key: hash.clone(),
        who,
        account,
        watches,
        reply,
    };
    // The room goes by what was last read.
    state.rules.read().await.map_err(unavailable)?;
    let joined = state.rooms.ask(id, question).await.map_err(unavailable)?;
    match joined {
        None => Err(refuse(JoinError::NotFound)),
        Some((Err(reason), _)) => Err(refuse(reason)),
        Some((Ok(()), _)) => Ok(key.expose()),
    }
}

/// The largest backup a board may keep, in bytes. A whole game, with its pack, is far smaller.
pub const MAX_BACKUP_BYTES: usize = 4 * 1024 * 1024;

/// Reads the proof from a backup code: 32 bytes in lowercase hexadecimal. The server keeps only
/// its hash.
fn proof(given: &str) -> Result<KeyHash, JoinError> {
    let hex = given.len() == 64
        && given
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    if hex {
        Ok(KeyHash::of(given))
    } else {
        Err(JoinError::WrongCode)
    }
}

/// The key in an `Authorization: Bearer` header, hashed.
fn bearer(headers: &HeaderMap) -> Option<KeyHash> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let key = value.strip_prefix("Bearer ")?;
    Some(KeyHash::of(key))
}

/// `PUT /api/rooms/{room}/backup`: keeps an in-person game's backup, encrypted on its board, in
/// place of the last one ([ADR 0037](../../../../docs/adr/0037-in-person-relay-and-backup.md)).
/// Only the Narrator's key, in an `Authorization: Bearer` header, can.
///
/// # Errors
///
/// Returns a [`Refusal`] if the key isn't the Narrator's of a relaying room, or the database can't
/// be reached. Which of the two isn't said.
pub async fn back_up(
    State(state): State<AppState>,
    Path(room): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, Refused> {
    let id: RoomId = room.parse().map_err(|_| refuse(JoinError::NotFound))?;
    let key = bearer(&headers).ok_or_else(|| refuse(JoinError::NotFound))?;
    let kept = state
        .rooms
        .store(&id)
        .back_up(&key, &body)
        .await
        .map_err(unavailable)?;
    if kept {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(refuse(JoinError::NotFound))
    }
}

/// `GET /api/rooms/{room}/backup`: the in-person game's last backup, encrypted as its board sent
/// it, for the Narrator's key. `204 No Content` if there's none yet.
///
/// # Errors
///
/// Returns a [`Refusal`] if the key isn't the Narrator's of a relaying room.
pub async fn backup(
    State(state): State<AppState>,
    Path(room): Path<String>,
    headers: HeaderMap,
) -> Result<axum::response::Response, Refused> {
    let id: RoomId = room.parse().map_err(|_| refuse(JoinError::NotFound))?;
    let key = bearer(&headers).ok_or_else(|| refuse(JoinError::NotFound))?;
    let found = state
        .rooms
        .store(&id)
        .backup(&key)
        .await
        .map_err(unavailable)?;
    match found {
        None => Err(refuse(JoinError::NotFound)),
        Some(None) => Ok(StatusCode::NO_CONTENT.into_response()),
        Some(Some(bytes)) => {
            let kind = [(header::CONTENT_TYPE, "application/octet-stream")];
            Ok((kind, bytes).into_response())
        }
    }
}

/// `POST /api/rooms/{room}/restore/check`: whether the proof would restore the room's game, without doing it. A board whose
/// key no longer works asks, to tell a game that has moved from a room that's gone
/// ([ADR 0168](../../../../docs/adr/0168-moving-a-game.md)).
///
/// # Errors
///
/// Returns a [`Refusal`] if the proof is wrong or there's no such room.
pub async fn can_restore(
    State(state): State<AppState>,
    Path(room): Path<String>,
    Json(given): Json<Restoring>,
) -> Result<StatusCode, Refused> {
    let id: RoomId = room.parse().map_err(|_| refuse(JoinError::NotFound))?;
    let proof = proof(&given.proof).map_err(refuse)?;
    let store = state.rooms.store(&id);
    if store.can_restore(&proof).await.map_err(unavailable)? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(refuse(JoinError::WrongCode))
    }
}

/// `POST /api/rooms/{room}/restore`: restores an in-person game on another device, with the proof
/// from its backup code. The Narrator gets a new key, and the old device's no longer works.
///
/// # Errors
///
/// Returns a [`Refusal`] if the proof is wrong or the room doesn't relay a game.
pub async fn restore(
    State(state): State<AppState>,
    Path(room): Path<String>,
    Json(given): Json<Restoring>,
) -> Result<Json<Restored>, Refused> {
    let id: RoomId = room.parse().map_err(|_| refuse(JoinError::NotFound))?;
    let proof = proof(&given.proof).map_err(refuse)?;
    let key = Key::random().map_err(unavailable)?;
    let hash = key.hash();
    let question = |reply| ToTable::Restore {
        proof: proof.clone(),
        key: hash.clone(),
        reply,
    };
    match state.rooms.ask(&id, question).await.map_err(unavailable)? {
        Some((true, _)) => Ok(Json(Restored { key: key.expose() })),
        Some((false, _)) | None => Err(refuse(JoinError::WrongCode)),
    }
}
