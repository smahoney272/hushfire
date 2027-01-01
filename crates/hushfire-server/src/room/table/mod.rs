//! One open room: the task that owns it.

mod blocks;
mod captions;
mod chat;
mod discord;
mod ending;
mod game;
mod hosted;
mod messages;
mod moderated;
mod narrators;
mod offers;
mod pages;
mod people;
mod place;
mod plays;
mod putting_right;
mod relayed;
mod report;
mod seeing;
mod side;
mod talks;
mod teams;
mod telling;
mod thanks;
mod voice;
mod watching;
mod wishes;

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::extract::ws::Utf8Bytes;
use hushfire_board::{Action, Board, BoardError, Timer, When};
use hushfire_engine::id::{DeadlineId, SeatId};
use hushfire_engine::name;
use hushfire_engine::screen::feed::Feeds;
use hushfire_engine::screen::message::{Aid, DeadlineEnd, FromScreen, Outcome, Person, Place};
use hushfire_engine::screen::view::Status;
use hushfire_engine::visibility::Viewer;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;
use tracing::Instrument as _;
use uuid::Uuid;

use super::identity::{Credential, KeyHash, RoomId, random};
use super::protocol::discord::DiscordTalk;
use super::protocol::voice::Voice;
use super::protocol::{
    Closed, Corrected, Incoming, Introduction, JoinError, LobbyPerson, Lock, Outgoing, PersonId,
    RoomMessage, RoomRequest, SideRooms, Watching,
};
#[cfg(feature = "simulated-players")]
use super::simulated::Seats;
use super::store::{Member, Part, Store, StoreError};
use super::words::ListedSites;
use super::{Rooms, SeatRefused, Timing, Usage};
use crate::metrics::Metrics;
use crate::names::Names;
use crate::packs::{Packs, PacksError};
use crate::played::protocol::Recaps;
use crate::safety::{self as rules, Age, Audience, Rules, RulesError};
use crate::spaces::SpaceId;
use crate::spaces::settings::SettingsError;
use crate::traces;
use chat::Talk;
use discord::OnDiscord;
use moderated::Moderated;
use place::HouseRules;
use plays::{Choice, Plays};
use relayed::Relayed;
use seeing::{Seeing, Sees};
use voice::Voices;

/// What a deadline that ran out while nobody was here gets, in seconds. The server being down
/// shouldn't cost anyone their turn.
const SECOND_CHANCE: u32 = 60;

/// The longest a room sleeps with nothing to do.
const LONGEST_SLEEP: Duration = Duration::from_hours(1);

/// Something for a room to do.
#[derive(Debug)]
pub(super) enum ToTable {
    /// Someone wants to join the lobby.
    Join {
        /// What to call them.
        intro: Introduction,
        /// How to recognise their device.
        key: KeyHash,
        /// Their age, as they said on the age screen, and whether they're banned.
        who: rules::Person,
        /// Their account, if they're signed in.
        account: Option<Uuid>,
        /// Whether they come to watch, from the watch link.
        watches: bool,
        /// Whether they're in.
        reply: oneshot::Sender<Result<(), JoinError>>,
    },
    /// A device has connected.
    Connect {
        /// Who it is.
        who: Credential,
        /// Whether it came by the watch link. Someone who watches comes in by no other way.
        watches: bool,
        /// What its screen has.
        have: Option<Place>,
        /// Where to send messages. The connection ends when this is dropped.
        outbox: mpsc::Sender<Utf8Bytes>,
        /// The connection's number and the longest message it may send, or why this device can't
        /// come in.
        reply: oneshot::Sender<Result<(u64, usize), Box<RoomMessage>>>,
    },
    /// A device said something.
    Said {
        /// Which connection.
        connection: u64,
        /// What it said.
        message: Incoming,
    },
    /// A device has gone.
    Gone {
        /// Which connection.
        connection: u64,
    },
    /// Someone in the room has made an account, or signed in to one, and keeps their place.
    GiveAccount {
        /// The key their device was given.
        key: KeyHash,
        /// The account.
        account: Uuid,
        /// The account's age.
        age: Age,
        /// Whether it's theirs now.
        reply: oneshot::Sender<Result<(), SeatRefused>>,
    },
    /// Someone with a relayed game's backup code is restoring it on another device. Whoever
    /// presents `key` is its Narrator from now on, and the old device is told it's replaced.
    Restore {
        /// SHA-256 of the proof from the backup code.
        proof: KeyHash,
        /// The Narrator's new key.
        key: KeyHash,
        /// Whether the proof was right.
        reply: oneshot::Sender<bool>,
    },
    /// A moderator has done something that may change who's in the room, or its lock.
    Refresh,
    /// The space or group the room was in has been deleted, and the room with it.
    Deleted,
    /// Another server runs the room now.
    Elsewhere,
}

/// Why a room stops early. Everyone's connection drops, and comes back to the room as Postgres
/// has it.
#[derive(Debug, thiserror::Error)]
enum TableError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Rules(#[from] RulesError),
    #[error(transparent)]
    Place(#[from] SettingsError),
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error(transparent)]
    Game(#[from] BoardError),
    #[error(transparent)]
    Packs(#[from] PacksError),
    #[error("a message can't be written: {0}")]
    Message(#[from] serde_json::Error),
    #[error("no randomness: {0}")]
    Random(#[from] getrandom::Error),
}

/// Why a room isn't running any more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stopped {
    /// Nobody has been here for a while.
    Idle,
    /// The room was closed.
    Closed,
}

/// Whether a room carries on after a message.
type Carry = std::ops::ControlFlow<Stopped>;

/// Runs a room until nobody is in it.
pub(super) async fn run(
    rooms: Rooms,
    id: RoomId,
    mut inbox: mpsc::Receiver<ToTable>,
    in_use: watch::Sender<Usage>,
) {
    let store = rooms.store(&id);
    let rules = rooms.rules.clone();
    let opened = Table::open(
        store,
        rooms.timing,
        rules,
        rooms.names.clone(),
        rooms.packs.clone(),
        rooms.listed.clone(),
        #[cfg(feature = "simulated-players")]
        Seats::new(rooms.simulated.clone(), id.clone()),
    );
    match opened.await {
        Ok(Some(mut table)) => {
            table.voices.carried_by(rooms.voice_of(&id));
            if let Err(error) = table.moved_by(rooms.caller_of(&id)).await {
                tracing::error!(%error, "who talks on Discord can't be read");
            }
            let idle = loop {
                match table.run(&mut inbox, &in_use, &rooms.metrics).await {
                    // Someone arriving at this moment keeps it open.
                    Ok(Stopped::Idle) if !rooms.close_if_quiet(&id, &inbox) => {}
                    Ok(Stopped::Idle) => break true,
                    Ok(Stopped::Closed) => break false,
                    Err(error) => {
                        tracing::error!(%error, "a room stopped");
                        break false;
                    }
                }
            };
            // Before anyone's connection ends, so none of them comes back to open it again.
            #[cfg(feature = "simulated-players")]
            table.simulated.stop().await;
            if idle {
                return;
            }
        }
        Ok(None) => {}
        Err(error) => tracing::error!(%error, "a room can't be opened"),
    }
    rooms.close(&id);
}

/// One browser.
#[derive(Debug)]
struct Connection {
    person: PersonId,
    outbox: mpsc::Sender<Utf8Bytes>,
    /// Whose view it was last sent, so it gets a whole new one when that changes.
    sees: Option<Sees>,
    /// What it was last told of the chat, so it's told only when that changes.
    chat: Option<chat::Told>,
    /// What it was last told of the side rooms.
    side: Option<SideRooms>,
    /// Who it was last told runs the game.
    narrators: Option<(Vec<LobbyPerson>, Vec<PersonId>)>,
    /// What it was last told of who's watching.
    watching: Option<Watching>,
    /// What it was last told of voice.
    voice: Option<Voice>,
    /// What it was last told of talking on Discord.
    discord: Option<DiscordTalk>,
    /// What it was last told of who has asked to pause.
    asks: Option<hosted::AsksTold>,
    /// The seats it was last told can be taken.
    offered: Vec<SeatId>,
    /// Whether they moderate the place the room is in.
    moderates: bool,
    /// The days and nights it was last told can be gone back to, if any can.
    begun: Option<Vec<When>>,
}

/// Whether the table is shown someone as connected, and since when they've been gone.
#[derive(Debug, Clone, Copy)]
struct Presence {
    shown: bool,
    gone: Option<Instant>,
}

/// A game being played.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each says something of its own"
)]
struct Playing {
    number: i32,
    board: Board,
    feeds: Feeds,
    /// What those watching who are shown the truth as it happens have been sent.
    shown: Feeds,
    /// Who holds each seat, including seats that have since left the game or been undone. Only
    /// a [live](Self::live) seat is anyone's now.
    seats: BTreeMap<SeatId, PersonId>,
    /// The seats in the game now, in table order.
    live: Vec<SeatId>,
    /// Those of them everyone sees are alive.
    alive: Vec<SeatId>,
    /// Everyone who has held a seat, since the room opened here.
    played: BTreeSet<PersonId>,
    /// The last thing a moderator put right. A restart forgets it.
    corrected: Option<Corrected>,
    /// How many batches are in Postgres.
    written: usize,
    /// Whether it's night.
    night: bool,
    /// Whether players each ask one of two Narrators.
    two: bool,
    /// Which day it is, if the game counts them.
    day: Option<u32>,
    /// Whether it's over.
    ended: bool,
    /// Whether it's been counted as played since the room opened here.
    counted: bool,
    /// Whether it's been kept for those who played it, and counted in the room's league if it has one.
    noted: bool,
    /// Whether it's paused.
    paused: bool,
    /// When each deadline that had run out when the room opened was meant to end, and when it
    /// does.
    moved: BTreeMap<DeadlineId, (u32, u32)>,
    /// The end of each deadline's timer that was last acted on, so none is acted on twice.
    fired: BTreeMap<DeadlineId, u32>,
    /// What players leave to be read once someone's dead.
    left: pages::Left,
    /// Who has asked to pause, where the rules run the game. A restart forgets it.
    asks: hosted::Asks,
    /// What everyone was last told about people, deadlines and who's waiting.
    told: Option<(Vec<Person>, Vec<DeadlineEnd>, Vec<LobbyPerson>)>,
}

impl Playing {
    fn new(
        number: i32,
        board: Board,
        seats: BTreeMap<SeatId, PersonId>,
    ) -> Result<Self, BoardError> {
        let now = unix_now();
        let moved = board
            .timers()
            .into_iter()
            .filter_map(|timer| Some((timer.id, timer.ends_at?)))
            .filter(|(_, end)| *end <= now)
            .map(|(id, end)| (id, (end, now.saturating_add(SECOND_CHANCE))))
            .collect();
        // Whatever was over when the room last closed was noted then.
        let noted = board.ending()?.is_some();
        let mut playing = Self {
            number,
            written: board.saved().batches().count(),
            board,
            feeds: Feeds::new(),
            shown: Feeds::new(),
            seats,
            live: Vec::new(),
            alive: Vec::new(),
            played: BTreeSet::new(),
            corrected: None,
            night: false,
            two: false,
            day: None,
            ended: false,
            counted: false,
            noted,
            paused: false,
            moved,
            fired: BTreeMap::new(),
            left: pages::Left::default(),
            asks: hosted::Asks::default(),
            told: None,
        };
        playing.notice()?;
        Ok(playing)
    }

    /// Notes what the room needs to know about where the game is.
    fn notice(&mut self) -> Result<(), BoardError> {
        let authority = self.board.authority()?;
        self.live.clone_from(&authority.state().seats);
        let table = authority.view(Viewer::Public).table;
        let alive = table.seats.iter().filter(|seat| seat.alive);
        self.alive = alive.map(|seat| seat.seat).collect();
        self.played.extend(self.seats.values().copied());
        self.two = narrators::has_two(&table);
        self.night = table.night.is_some();
        self.day = table.day;
        self.ended = table.status == Status::Ended;
        self.paused = table.paused.is_some();
        Ok(())
    }

    /// Who holds this seat now, if it's in the game.
    fn holder(&self, seat: SeatId) -> Option<PersonId> {
        self.live
            .contains(&seat)
            .then(|| self.seats.get(&seat).copied())
            .flatten()
    }

    /// The running deadlines and when each ends, in seconds since 1970, soonest first.
    fn deadlines(&self) -> Vec<(DeadlineId, u32)> {
        if self.ended {
            return Vec::new();
        }
        ends(&self.board.timers(), &self.moved, &self.fired)
    }
}

struct Table {
    store: Store,
    timing: Timing,
    /// Who may be in this room.
    rules: HouseRules,
    /// Which names can be used.
    names: Names,
    /// Who this room is for. It never changes.
    audience: Audience,
    /// The packs installed, for the game it plays.
    packs: Packs,
    /// The space it's in, which can have packs of its own.
    space: Option<SpaceId>,
    /// The game it plays.
    plays: Plays,
    /// Whether players are a little less likely to be on the team they were last on.
    spreads_teams: bool,
    /// Whether players choose where they sit.
    chooses_seats: bool,
    /// The league its games count in, and its name.
    league: Option<(Uuid, String)>,
    /// Who can see how its games went, if it's in a space.
    recaps: Option<Recaps>,
    /// The aids its players do without.
    without: BTreeSet<Aid>,
    /// The end of the link people watch from, if they can.
    watch: Option<RoomId>,
    /// Who watching is shown more than the table.
    seeing: Seeing,
    /// The Narrator, the players in the order they sit, then anyone who watches.
    members: Vec<Member>,
    presence: BTreeMap<PersonId, Presence>,
    playing: Option<Playing>,
    /// What a room that relays an in-person game knows of it, instead of a game of its own
    /// ([ADR 0037](../../../../../docs/adr/0037-in-person-relay-and-backup.md)).
    relayed: Option<Relayed>,
    connections: BTreeMap<u64, Connection>,
    next_connection: u64,
    /// What the room knows of its chat.
    talk: Talk,
    /// Who's Narrator 1 and who's Narrator 2, in games that have two.
    two: narrators::Two,
    /// Which of those who run its games may run them alone, as last read.
    may_run: BTreeSet<PersonId>,
    /// Who's in its voice.
    voices: Voices,
    /// Its talk on Discord, if it has any.
    discord: OnDiscord,
    /// The highest number anyone here has had.
    last_person: u16,
    /// Who locked the room, if it's locked.
    locked: Option<Lock>,
    /// Who moderators took out, and the warnings nobody has seen.
    moderated: Moderated,
    /// Since when nobody but simulated players has been connected.
    empty_since: Option<Instant>,
    /// The simulated players this table seated, in a development build.
    #[cfg(feature = "simulated-players")]
    simulated: Seats,
}

impl Table {
    async fn open(
        store: Store,
        timing: Timing,
        rules: Rules,
        names: Names,
        packs: Packs,
        listed: ListedSites,
        #[cfg(feature = "simulated-players")] simulated: Seats,
    ) -> Result<Option<Self>, TableError> {
        let Some(stored) = store.load().await? else {
            return Ok(None);
        };
        let listed_as = stored.listing.map(|id| (id, store.room().to_owned()));
        let party = stored.party.map(|id| (id, store.room().to_owned()));
        let rules = HouseRules::open(rules, stored.place, listed_as, party).await?;
        let now = Instant::now();
        // Everyone gets the usual time to come back before they're shown as gone.
        let here = Presence {
            shown: true,
            gone: Some(now),
        };
        let relayed = stored.relayed.then(|| Relayed::new(stored.seats.clone()));
        let playing = match stored.game {
            Some((number, saved)) => {
                let board = Board::resume(saved)?;
                Some(Playing::new(number, board, stored.seats)?)
            }
            None => None,
        };
        let choice = Choice {
            id: stored.plays,
            pack: stored.pack,
            modifiers: stored.modifiers,
            changes: stored.changes,
        };
        let mut table = Self {
            store,
            timing,
            rules,
            names,
            relayed,
            audience: stored.audience,
            plays: Plays::read(&packs, stored.space, stored.audience, choice).await?,
            packs,
            space: stored.space,
            spreads_teams: stored.spreads_teams,
            chooses_seats: stored.chooses_seats,
            league: stored.league,
            recaps: stored.recaps,
            without: stored.without,
            watch: stored.watch,
            seeing: Seeing::default(),
            presence: stored.members.iter().map(|m| (m.id, here)).collect(),
            members: stored.members,
            playing,
            connections: BTreeMap::new(),
            next_connection: 0,
            talk: Talk::new(listed, stored.chat_rules, stored.muted, stored.taken),
            may_run: BTreeSet::new(),
            two: stored.two,
            voices: Voices::new(stored.voice),
            discord: OnDiscord::default(),
            last_person: stored.last_person,
            locked: stored.locked,
            moderated: Moderated::new(stored.told),
            empty_since: Some(now),
            #[cfg(feature = "simulated-players")]
            simulated,
        };
        table.send_out_removed()?;
        table.read_who_may_run().await?;
        Ok(Some(table))
    }

    /// Handles everything that happens, until the room closes or has been empty for a while.
    async fn run(
        &mut self,
        inbox: &mut mpsc::Receiver<ToTable>,
        in_use: &watch::Sender<Usage>,
        metrics: &Metrics,
    ) -> Result<Stopped, TableError> {
        loop {
            let wakes = self.wakes_at();
            let message = tokio::select! {
                message = inbox.recv() => match message {
                    Some(message) => Some(message),
                    None => return Ok(Stopped::Closed),
                },
                told = self.discord.next() => {
                    self.heard_from_discord(told)?;
                    None
                }
                () = tokio::time::sleep_until(wakes) => None,
            };
            let started = Instant::now();
            let step = traces::room();
            if let Carry::Break(stopped) = self.update(message).instrument(step).await? {
                return Ok(stopped);
            }
            in_use.send_replace(self.usage());
            metrics.room_updated(started.elapsed());
            let idle = |since: Instant| since.elapsed() >= self.timing.idle;
            if self.empty_since.is_some_and(idle) {
                return Ok(Stopped::Idle);
            }
        }
    }

    /// Does what someone asks, or what's due, and tells everyone what changed for them.
    async fn update(&mut self, message: Option<ToTable>) -> Result<Carry, TableError> {
        if let Some(message) = message
            && let Carry::Break(stopped) = self.handle(message).await?
        {
            return Ok(Carry::Break(stopped));
        }
        self.time_up().await?;
        self.pause_without_narrator().await?;
        self.pass_on_hosting().await?;
        self.tell_seeing()?;
        self.tell_room()?;
        self.settle_two().await?;
        self.tell_narrators()?;
        self.tell_asks()?;
        self.tell_offers()?;
        self.tell_putting_right()?;
        self.tell_side()?;
        self.tell_watching()?;
        self.tell_voice()?;
        self.tell_discord()?;
        self.tell_chat().await?;
        Ok(Carry::Continue(()))
    }

    /// How much the room is being used.
    fn usage(&self) -> Usage {
        let here = self.connections.values().map(|c| c.person);
        let people: BTreeSet<_> = here.filter(|&p| !self.is_simulated(p)).collect();
        let playing = self.playing.as_ref().is_some_and(|p| !p.ended) || self.relayed.is_some();
        Usage {
            people: people.len(),
            games: usize::from(playing),
        }
    }

    /// When there's next something to do if nobody says anything.
    fn wakes_at(&self) -> Instant {
        let now = Instant::now();
        let absences = self
            .presence
            .values()
            .filter(|p| p.shown && self.is_playing() && !self.is_private())
            .filter_map(|p| Some(p.gone? + self.timing.absence))
            .min();
        let narrator = self
            .pauses_without_narrator()
            .then(|| self.runners_gone())
            .flatten();
        let narrator = narrator.map(|since| since + self.timing.narrator);
        let empty = self.empty_since.map(|since| since + self.timing.idle);
        let deadlines = self.playing.as_ref().map(Playing::deadlines);
        let soonest = deadlines.and_then(|all| all.first().map(|(_, end)| *end));
        let deadline = soonest.map(|end| now + until(end) + self.timing.grace);
        let speaks = self.moderated.next_to_speak().map(|wait| now + wait);
        let host = self.host_passes_at();
        let side = self.side_wakes_at();
        let offer = self.offers_next_at();
        let late = self.late_wakes_at();
        [
            absences, narrator, host, empty, deadline, speaks, side, late, offer,
        ]
        .into_iter()
        .flatten()
        .fold(now + LONGEST_SLEEP, Instant::min)
    }

    /// Whether someone may be privately awake. Who drops or returns then isn't shown until
    /// morning, because a wake could look like a disconnect.
    fn is_private(&self) -> bool {
        self.playing.as_ref().is_some_and(|p| p.night)
            || self.relayed.as_ref().is_some_and(Relayed::is_night)
    }

    /// Whether a game is being played: always, in a room that relays one.
    fn is_playing(&self) -> bool {
        self.playing.is_some() || self.relayed.is_some()
    }

    async fn handle(&mut self, message: ToTable) -> Result<Carry, TableError> {
        match message {
            ToTable::Join {
                intro,
                key,
                who,
                account,
                watches,
                reply,
            } => {
                let part = if watches { Part::Watcher } else { Part::Player };
                let joined = self.join(intro, key, who, account, part).await?;
                // They may have given up waiting.
                let _ = reply.send(joined);
            }
            ToTable::Connect {
                who,
                watches,
                have,
                outbox,
                reply,
            } => self.connect(&who, watches, have, outbox, reply).await?,
            ToTable::Said {
                connection,
                message,
            } => {
                if let Some(from) = self.connections.get(&connection).map(|c| c.person) {
                    return self.said(connection, from, message).await;
                }
            }
            ToTable::Gone { connection } => self.gone(connection)?,
            ToTable::GiveAccount {
                key,
                account,
                age,
                reply,
            } => {
                let given = self.give_account(&key, account, age).await?;
                let _ = reply.send(given);
            }
            ToTable::Restore { proof, key, reply } => {
                let restored = self.restore(&proof, key).await?;
                let _ = reply.send(restored);
            }
            ToTable::Refresh => {
                // Its pack may have been taken down.
                let changed = self.playing.is_none() && self.update_game().await?;
                self.refresh().await?;
                if changed {
                    self.tell_lobby()?;
                }
                self.turn_away_unvetted().await?;
            }
            ToTable::Deleted => return self.end(),
            // Everyone's connection drops, and their browsers find the room again.
            ToTable::Elsewhere => return Ok(Carry::Break(Stopped::Closed)),
        }
        Ok(Carry::Continue(()))
    }

    /// Tells everyone the room has been deleted, and stops.
    fn end(&mut self) -> Result<Carry, TableError> {
        self.send_all(&Outgoing::Room(RoomMessage::closed(Closed::Ended)))?;
        Ok(Carry::Break(Stopped::Closed))
    }

    /// Handles a message about the room and its people, which every room takes however its game is
    /// played. Any other message is returned.
    async fn said_of_room(
        &mut self,
        connection: u64,
        from: PersonId,
        message: Incoming,
    ) -> Result<Option<Incoming>, TableError> {
        match message {
            Incoming::Room(RoomRequest::Help {
                reference,
                person,
                helps,
            }) => {
                self.help(connection, reference, from, person, helps)
                    .await?;
            }
            Incoming::Room(RoomRequest::HandOver { reference, to }) => {
                self.hand_over(connection, reference, from, to).await?;
            }
            Incoming::Room(RoomRequest::PlayNarrator {
                reference,
                person,
                narrator,
            }) => {
                self.play_narrator(connection, reference, from, person, narrator)
                    .await?;
            }
            Incoming::Room(RoomRequest::AskPause {
                reference,
                paused,
                asks,
            }) => {
                self.ask_to_pause(connection, from, reference, paused, asks)
                    .await?;
            }
            Incoming::Room(RoomRequest::Report {
                reference,
                about,
                category,
                words,
                heard,
                captions,
            }) => {
                let told = report::FromApp { heard, captions };
                let report = self.reportable(from, about, category, words, &told)?;
                self.keep_report(connection, reference, report).await?;
            }
            Incoming::Room(RoomRequest::Block { reference, about }) => {
                self.block(connection, reference, from, about).await?;
            }
            Incoming::Room(RoomRequest::Thank {
                reference,
                about,
                kudos,
            }) => {
                self.thank(connection, reference, (from, about), kudos)
                    .await?;
            }
            Incoming::Room(RoomRequest::Seen { action }) => {
                self.seen(from, action).await?;
            }
            Incoming::Room(RoomRequest::Rename { reference, who }) => {
                self.rename(connection, reference, from, &who).await?;
            }
            Incoming::Room(RoomRequest::Lock { locked }) => {
                self.lock(from, locked).await?;
            }
            Incoming::Room(RoomRequest::Wish(wish)) => self.wish(from, wish).await?,
            Incoming::Room(RoomRequest::Watching(ask)) => self.watching(from, ask).await?,
            Incoming::Room(RoomRequest::Voice(ask)) => self.voice(connection, from, ask).await?,
            Incoming::Room(RoomRequest::Discord(ask)) => {
                self.on_discord(connection, from, ask).await?;
            }
            Incoming::Room(RoomRequest::Side(ask)) => self.side(from, ask).await?,
            Incoming::Room(RoomRequest::Talk { seats, on }) => self.talk(from, seats, on).await?,
            Incoming::Room(
                request @ (RoomRequest::Say { .. }
                | RoomRequest::Keep { .. }
                | RoomRequest::Unsay { .. }
                | RoomRequest::Edit { .. }
                | RoomRequest::React { .. }
                | RoomRequest::Earlier { .. }
                | RoomRequest::Mute { .. }
                | RoomRequest::SetChatRules(_)
                | RoomRequest::ReportMessage { .. }),
            ) => {
                self.chat(connection, from, request).await?;
            }
            other => return Ok(Some(other)),
        }
        Ok(None)
    }

    async fn said(
        &mut self,
        connection: u64,
        from: PersonId,
        message: Incoming,
    ) -> Result<Carry, TableError> {
        if self.is_watching(from) {
            self.watcher_said(connection, from, message).await?;
            return Ok(Carry::Continue(()));
        }
        let (narrator, lead) = (self.is_narrator(from), self.is_lead(from));
        let Some(message) = self.said_of_room(connection, from, message).await? else {
            return Ok(Carry::Continue(()));
        };
        if self.relayed.is_some() {
            return self.relay_said(connection, from, message).await;
        }
        match message {
            Incoming::Screen(FromScreen::Answer { reference, answer }) => {
                let by = self.viewer(from);
                let outcome = match &mut self.playing {
                    Some(playing) => playing.board.answer(by, &answer, unix_now())?,
                    None => not_now(),
                };
                self.settle(connection, from, reference, outcome).await?;
            }
            Incoming::Room(RoomRequest::Act { reference, action }) if self.by_rules() => {
                let outcome = self.host_acts(from, action)?;
                self.settle(connection, from, reference, outcome).await?;
            }
            Incoming::Room(RoomRequest::Act { reference, action }) => {
                let outcome = match &mut self.playing {
                    _ if !narrator => Outcome::Refused {
                        reason: name!("not-allowed"),
                    },
                    _ if action.goes_back() && !lead => Outcome::Refused {
                        reason: name!("not-the-lead"),
                    },
                    // Deadlines are the server's to end. A room's seats are its people's, so a seat
                    // joins only with someone in it, through `seat` (ADR 0035).
                    Some(playing)
                        if !matches!(action, Action::TimeUp { .. } | Action::Join { .. }) =>
                    {
                        playing.board.act(action, unix_now())?
                    }
                    _ => not_now(),
                };
                self.settle(connection, from, reference, outcome).await?;
            }
            Incoming::Room(RoomRequest::Seat {
                reference,
                person,
                after,
            }) => {
                let outcome = self.seat(narrator, person, after).await?;
                self.settle(connection, from, reference, outcome).await?;
            }
            Incoming::Room(RoomRequest::Replace {
                reference,
                person,
                seat,
            }) => {
                let outcome = self.replace(from, person, seat).await?;
                self.settle(connection, from, reference, outcome).await?;
            }
            Incoming::Room(RoomRequest::TakeSeat { reference, seat }) => {
                let outcome = self.take_offered(from, seat).await?;
                self.settle(connection, from, reference, outcome).await?;
            }
            Incoming::Room(RoomRequest::PutRight {
                reference,
                what,
                why,
            }) => {
                let outcome = self.put_right(from, what, &why).await?;
                self.settle(connection, from, reference, outcome).await?;
            }
            Incoming::Room(RoomRequest::SendOut { who }) if narrator && self.playing.is_some() => {
                self.send_out_of_game(from, who).await?;
            }
            Incoming::Room(RoomRequest::Close) if lead => {
                self.store.delete().await?;
                return self.end();
            }
            Incoming::Room(RoomRequest::Lobby) if lead => {
                // A host can end a game early. A Narrator closes the room instead.
                let over = |p: &Playing| p.ended || self.by_rules();
                if self.playing.as_ref().is_some_and(over) {
                    self.store.finish(&self.teams_played()?).await?;
                    self.playing = None;
                    self.voices.give_back();
                    self.rules.read().await?;
                    self.turn_away_barred().await?;
                    self.tell_lobby()?;
                }
            }
            Incoming::Room(request) if self.playing.is_none() => {
                self.arrange(from, lead, request).await?;
            }
            // Nothing a screen offers.
            Incoming::Room(_) | Incoming::Screen(FromScreen::Hello { .. }) => {}
        }
        Ok(Carry::Continue(()))
    }
}

fn not_now() -> Outcome {
    Outcome::Refused {
        reason: name!("not-now"),
    }
}

/// A random value for a new edition.
fn edition() -> Result<u32, getrandom::Error> {
    random().map(u32::from_le_bytes)
}

/// The time now, in seconds since 1970.
fn unix_now() -> u32 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| u32::try_from(d.as_secs()).unwrap_or(u32::MAX))
}

fn at(seconds: u32) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(u64::from(seconds))
}

/// How long until a time in seconds since 1970, or zero if it has passed.
fn until(end: u32) -> Duration {
    at(end)
        .duration_since(SystemTime::now())
        .unwrap_or_default()
}

/// How long since a time in seconds since 1970, or zero if it's still to come.
fn since(end: u32) -> Duration {
    SystemTime::now()
        .duration_since(at(end))
        .unwrap_or_default()
}

/// When each running timer ends, soonest first: a deadline that had run out while the server was
/// down ends when it was `moved` to, and one whose end was already acted on is left out.
fn ends(
    timers: &[Timer],
    moved: &BTreeMap<DeadlineId, (u32, u32)>,
    fired: &BTreeMap<DeadlineId, u32>,
) -> Vec<(DeadlineId, u32)> {
    let mut ends: Vec<(DeadlineId, u32)> = timers
        .iter()
        .filter_map(|timer| {
            let end = timer.ends_at?;
            let end = match moved.get(&timer.id) {
                Some((from, to)) if *from == end => *to,
                _ => end,
            };
            (fired.get(&timer.id) != Some(&end)).then(|| (timer.id.clone(), end))
        })
        .collect();
    ends.sort_by_key(|(_, end)| *end);
    ends
}

#[cfg(test)]
mod tests {
    use hushfire_engine::name;

    use super::*;

    const DAY: DeadlineId = DeadlineId(name!("day-timer"));
    const COUNT: DeadlineId = DeadlineId(name!("count"));

    fn timer(id: DeadlineId, ends_at: Option<u32>) -> Timer {
        Timer {
            id,
            left: 0,
            ends_at,
        }
    }

    #[test]
    fn every_running_deadline_is_timed_soonest_first() {
        let timers = [
            timer(COUNT, Some(500)),
            timer(DAY, Some(400)),
            timer(DeadlineId(name!("paused")), None),
        ];
        assert_eq!(
            ends(&timers, &BTreeMap::new(), &BTreeMap::new()),
            vec![(DAY, 400), (COUNT, 500)]
        );
    }

    #[test]
    fn a_deadline_missed_while_down_is_moved_and_none_is_acted_on_twice() {
        let timers = [timer(COUNT, Some(100)), timer(DAY, Some(400))];
        let moved = BTreeMap::from([(COUNT, (100, 1060))]);
        let fired = BTreeMap::from([(DAY, 400)]);
        assert_eq!(ends(&timers, &moved, &fired), vec![(COUNT, 1060)]);

        // Set again, a deadline gets a new end, which is neither moved nor acted on yet.
        let again = [timer(COUNT, Some(2000)), timer(DAY, Some(3000))];
        assert_eq!(
            ends(&again, &moved, &fired),
            vec![(COUNT, 2000), (DAY, 3000)]
        );
    }
}
