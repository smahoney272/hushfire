//! One game and what the Narrator can do with it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::num::NonZeroU8;
use std::sync::OnceLock;

use hushfire_engine::deciding::Deciders;
use hushfire_engine::engine::{Authority, Fault, Game, Rejection, ReplayError};
use hushfire_engine::event::Event;
use hushfire_engine::id::{
    AuthorityEpoch, BatchIndex, DeadlineId, Fact, FreeTextRef, Name, PackFingerprint, SeatId,
};
use hushfire_engine::input::{Actor, Edit, Input};
use hushfire_engine::language::rules::{CameraUse, PrivateTalk, Rules};
use hushfire_engine::language::store::{HIDDEN_DEATH, hidden_death};
use hushfire_engine::layers::Subject;
use hushfire_engine::log::{Batch, GameLog, LogError};
use hushfire_engine::name;
use hushfire_engine::rng::{DetRng, Seed};
use hushfire_engine::screen::ALIVE;
use hushfire_engine::screen::build::AnswerError;
use hushfire_engine::screen::feed::Feeds;
use hushfire_engine::screen::message::{Outcome, PromptAnswer, ViewUpdate};
use hushfire_engine::screen::prompt::Answer;
use hushfire_engine::screen::view::DeathNews;
use hushfire_engine::state::PhaseStatus;
use hushfire_engine::steps;
use hushfire_engine::timing::Timings;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Viewer;
use hushfire_games::catalog::{self, Catalog, Entry, InstallError};
use hushfire_games::pack::{self, BuildError};
use hushfire_games::sheet::{SheetError, sheet};
use hushfire_games::words::{self, PackWords};
use hushfire_schema::canonical::CanonicalError;
use hushfire_schema::changes::SetupChanges;
use hushfire_schema::compile::Compiled;
use hushfire_schema::modifier::{Played, Wish};
use hushfire_schema::narrator::RunBy;
use hushfire_schema::pack::TeamId;
use hushfire_stdlib::channels::{self, Channel};
use hushfire_stdlib::day::clock::extend;
use hushfire_stdlib::night::{change_night, set_night, set_pace, untold_death};
use hushfire_stdlib::setup::{DROP_IN_ROLE, ROLE, TEAM};
use hushfire_stdlib::states;
use hushfire_stdlib::wills::{self, Wills};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::timers::{self, Timer};

/// The version of [`Board::save`]'s text. A change to it has to keep opening older games.
const SAVE_FORMAT: u32 = 1;

/// How many days written words are kept, like all free text
/// ([engine section 8](../../../docs/design/engine.md#8-storage-and-retention)).
pub const KEEP_TEXT_DAYS: u32 = 30;

/// [`KEEP_TEXT_DAYS`] in seconds.
const KEEP_TEXT_SECONDS: u32 = KEEP_TEXT_DAYS * 24 * 60 * 60;

/// How many seconds [`Action::MoreTime`] adds.
const MORE_TIME: u32 = 60;

/// Marks the random stream that numbers texts, apart from every batch's own. Batches never get
/// near this many.
const TEXT_STREAM: u64 = 1 << 62;

/// What changed in a game after some number of batches.
#[derive(Debug)]
pub struct Since<'s> {
    /// The batches after them, with when each was accepted in seconds since 1970.
    pub batches: Vec<(&'s Batch, u32)>,
    /// The texts those batches wrote.
    pub texts: Vec<(FreeTextRef, &'s Kept)>,
}

/// Words someone wrote, kept outside the log ([ADR 0025](../../../docs/adr/0025-free-text-in-prompts.md)).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// The words.
    pub words: String,
    /// When they were written, in seconds since 1970.
    pub at: u32,
    /// The batch that wrote them.
    pub batch: BatchIndex,
}

/// Why a board can't start, open or show a game.
#[derive(Debug, Error)]
pub enum BoardError {
    /// There's no game with this id.
    #[error("there's no game called {0}")]
    UnknownGame(String),
    /// A pack that comes with the app is broken.
    #[error(transparent)]
    BuiltIn(#[from] InstallError),
    /// The game's role sheet can't be made.
    #[error(transparent)]
    Sheet(#[from] SheetError),
    /// The game can't be built.
    #[error(transparent)]
    Build(#[from] BuildError),
    /// The setup has no size for this many players.
    #[error("the game can't be dealt to {0} players")]
    Players(u16),
    /// The engine refused to start the game.
    #[error("the game didn't start: {0}")]
    Start(#[from] Rejection),
    /// The saved text can't be read, or a game can't be written.
    #[error("the saved game can't be read: {0}")]
    Save(#[from] serde_json::Error),
    /// The saved game's pack can't be read.
    #[error("the saved game's pack can't be read: {0}")]
    Pack(#[from] CanonicalError),
    /// The saved game is from another version of the app.
    #[error("the saved game has format {0}, which this app doesn't know")]
    Format(u32),
    /// The saved game's log has a gap.
    #[error("the saved game's log can't be read: {0}")]
    Log(#[from] LogError),
    /// The saved log doesn't replay.
    #[error("the saved game doesn't replay: {0}")]
    Replay(#[from] ReplayError),
}

/// How many players a game takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PlayerLimits {
    /// The fewest.
    pub least: u16,
    /// The most.
    pub most: u16,
}

/// After how many minutes a gone player's seat is offered, unless the setup says.
const OFFERS_SEATS_AFTER: u8 = 2;

/// The longest reason for a correction, in characters.
pub const MOST_REASON: usize = 200;

/// Something the Narrator does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Action {
    /// Answers a prompt, for a seat or as the Narrator.
    Answer(PromptAnswer),
    /// Goes back over the last thing done.
    Undo,
    /// Goes back to before an earlier step
    /// ([ADR 0178](../../../docs/adr/0178-going-back-to-an-earlier-step.md)).
    UndoTo {
        /// Any batch of the step, as the Narrator's story names it.
        to: u64,
        /// Whether they've said that undoing a death or the end of the game is what they want.
        confirmed: bool,
    },
    /// Does again what the last correction undid, but for the step that was put right, if one was, and anything that doesn't
    /// fit any more.
    PlayAgain,
    /// Corrects something and says why, which only Narrators read.
    Because {
        /// The correction.
        action: Box<Action>,
        /// Why, in at most [`MOST_REASON`] characters.
        why: String,
    },
    /// Stops the game where it is, with every timer.
    Pause,
    /// Carries on from where it was paused.
    Resume,
    /// Corrects whether a seat is alive, and tells the table.
    SetAlive {
        /// The seat.
        seat: SeatId,
        /// Whether it's alive.
        alive: bool,
    },
    /// Puts a seat in one of the game's states, or takes it out, and tells the table
    /// ([ADR 0081](../../../docs/adr/0081-player-states.md)).
    SetState {
        /// The seat.
        seat: SeatId,
        /// The state.
        state: Name,
        /// Whether it's in it.
        on: bool,
    },
    /// Tells the table of a death it wasn't told of, which an ability hid. The first module in
    /// the phase that runs abilities announces it, and the player hears that they died
    /// ([ADR 0040](../../../docs/adr/0040-shown-alive-and-hidden-deaths.md),
    /// [ADR 0042](../../../docs/adr/0042-modules-hear-each-other.md)). Refused for a seat whose
    /// death isn't hidden.
    RevealDeath {
        /// The seat.
        seat: SeatId,
    },
    /// Corrects a seat's role, and the team that goes with it.
    SetRole {
        /// The seat.
        seat: SeatId,
        /// Its role.
        role: Name,
        /// Whether the player is told.
        tell: bool,
        /// The team they play for, if not the role's own, as for a newcomer given a drop-in
        /// role ([ADR 0034](../../../docs/adr/0034-drop-in-roles.md)).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        team: Option<Name>,
    },
    /// Tells a seat that someone has a role, true or not.
    TellRole {
        /// Who is told.
        seat: SeatId,
        /// Who it's about.
        about: SeatId,
        /// The role they're told.
        role: Name,
    },
    /// Seats someone new, such as a traveller, with the next seat number. Their name stays on
    /// the device, and the Narrator gives them a role with [`Action::SetRole`]
    /// ([ADR 0033](../../../docs/adr/0033-seats-join-leave-and-move.md)).
    Join {
        /// The seat they sit after, going clockwise, or `None` to sit first.
        after: Option<SeatId>,
    },
    /// Takes a seat out of the game.
    Leave {
        /// The seat.
        seat: SeatId,
    },
    /// Moves a seat to sit after another.
    Move {
        /// The seat.
        seat: SeatId,
        /// The seat it sits after, going clockwise, or `None` to sit first.
        after: Option<SeatId>,
    },
    /// Gives the day another minute.
    MoreTime,
    /// Changes how phases are timed, for the rest of the game.
    SetTimers {
        /// The phases that change.
        timers: Timings,
    },
    /// Changes who decides what abilities tell players, for the rest of the game. Only the
    /// Narrator sees it.
    SetDeciders {
        /// The abilities that change.
        deciders: Deciders,
    },
    /// Turns one of the game's channels on or off, for the rest of the game. Whoever was in it sees it
    /// come or go.
    SwitchChannel {
        /// Which.
        channel: Name,
        /// Whether it's on.
        on: bool,
    },
    /// Puts what's left of tonight in another order, or leaves some of it out.
    ChangeNight {
        /// The slot that's open, counting from 0.
        slot: u32,
        /// The slots still to come to keep, by their numbers now, in their new order.
        order: Vec<u32>,
    },
    /// Changes what the night does by itself and what it leaves to the Narrator. What's left out stays as it is.
    SetNight {
        /// Whether each night opens with a step to prepare it, from the next one on.
        #[serde(default)]
        plans: Option<bool>,
        /// How everyone learns who died in the night.
        #[serde(default)]
        deaths: Option<DeathNews>,
    },
    /// Says whether roles choose at the same time where they can, from the next night on.
    SetPace {
        /// Whether they do.
        parallel: bool,
    },
    /// Gives a player longer to answer, for the rest of the game. Only they're told.
    ExtraTime {
        /// The player.
        seat: SeatId,
        /// How much longer, in percent, or 0 for no longer than anyone.
        percent: u16,
    },
    /// A deadline's timer ran out.
    TimeUp {
        /// Which deadline.
        deadline: DeadlineId,
    },
}

impl Action {
    /// Whether it goes back over what was done, or puts it back.
    #[must_use]
    pub fn goes_back(&self) -> bool {
        matches!(self, Self::Undo | Self::UndoTo { .. } | Self::PlayAgain)
    }
}

/// What the Narrator's screen draws.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    /// The game's id in the [catalog](catalog::built_in), so the screen can word it.
    pub game: String,
    /// The view, and the whole story so far.
    pub update: ViewUpdate,
    /// The timer that ends first, or a paused one if none is running. When it fires, the next
    /// takes its place.
    pub timer: Option<Timer>,
    /// Whether there's anything to go back over.
    pub can_undo: bool,
    /// The setup's drop-in roles, for a newcomer
    /// ([ADR 0034](../../../docs/adr/0034-drop-in-roles.md)).
    pub drop_ins: Vec<DropIn>,
    /// Every team in the game's pack, in its order, for choosing a newcomer's.
    pub teams: Vec<Name>,
    /// The modifiers it's played with ([ADR 0080](../../../docs/adr/0080-game-modifiers.md)).
    pub modifiers: BTreeSet<Name>,
    /// What's changed of its setup ([ADR 0102](../../../docs/adr/0102-setups-of-your-own.md)).
    #[serde(skip_serializing_if = "SetupChanges::is_empty")]
    pub changes: SetupChanges,
}

/// A drop-in role, and the team it plays for unless the Narrator chooses another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DropIn {
    /// The role.
    pub role: Name,
    /// Its own team.
    pub team: Name,
}

/// The game saves from before games were chosen are: Folk Werewolf.
fn werewolf() -> String {
    catalog::DEFAULT.to_owned()
}

/// Everything kept about a game, secrets included.
///
/// The app keeps it as one text. A server keeps the log's batches one by one instead, as they're
/// accepted, and puts it back together with [`push`](Self::push).
#[derive(Clone, Serialize, Deserialize)]
pub struct Saved {
    format: u32,
    /// The game's id in the [catalog](catalog::built_in). Saves from before games could be chosen
    /// have none, and were Folk Werewolf.
    #[serde(default = "werewolf")]
    game: String,
    /// The pack the game is pinned to ([ADR 0011](../../../docs/adr/0011-pack-versioning.md)), so
    /// an update to the app never changes a game's rules part way through.
    pack: String,
    setup: String,
    /// Who runs it. Saves from before games could be played without a Narrator say nothing, and
    /// had one.
    #[serde(default)]
    run_by: RunBy,
    /// Its modifiers. Saves from before there were any have none.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    modifiers: BTreeSet<Name>,
    /// What's changed of its setup. Saves from before one could be changed have nothing.
    #[serde(default, skip_serializing_if = "SetupChanges::is_empty")]
    changes: SetupChanges,
    /// What its players would rather be dealt. Saves from before they could say have nothing.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    wishes: BTreeMap<SeatId, Wish>,
    /// The team each player was last on, if the table spreads teams around.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    last_teams: BTreeMap<SeatId, TeamId>,
    /// How many times the game has moved to another device, which its log records with everything accepted since
    /// ([ADR 0168](../../../docs/adr/0168-moving-a-game.md)).
    #[serde(default, skip_serializing_if = "is_zero")]
    authority: u32,
    seed: [u8; 32],
    pub(crate) log: GameLog,
    /// When each batch was accepted, in seconds since 1970.
    times: Vec<u32>,
    /// Written words the log names, by identifier. Kept apart from the log so they can be
    /// forgotten on schedule. Saves from before there were any have none.
    #[serde(default)]
    pub(crate) texts: BTreeMap<u64, Kept>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
const fn is_zero(number: &u32) -> bool {
    *number == 0
}

impl fmt::Debug for Saved {
    /// Leaves out the seed and the log, so a game's secrets can't reach a server's own logs.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Saved")
            .field("format", &self.format)
            .field("game", &self.game)
            .field("setup", &self.setup)
            .field("batches", &self.times.len())
            .finish_non_exhaustive()
    }
}

impl Saved {
    /// Reads what [`Board::save`] or [`without_batches`](Self::without_batches) gave.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if it can't be read.
    pub fn parse(text: &str) -> Result<Self, BoardError> {
        /// Read first, so a newer game says so instead of looking damaged.
        #[derive(Deserialize)]
        struct Format {
            format: u32,
        }
        let Format { format } = serde_json::from_str(text)?;
        if format != SAVE_FORMAT {
            return Err(BoardError::Format(format));
        }
        Ok(serde_json::from_str(text)?)
    }

    /// The part that never changes, as text: the pack, the setup and the seed.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if it can't be written.
    pub fn without_batches(&self) -> Result<String, BoardError> {
        Ok(serde_json::to_string(&self.before_it_all())?)
    }

    /// Every accepted batch, with when it was accepted in seconds since 1970.
    pub fn batches(&self) -> impl Iterator<Item = (&Batch, u32)> {
        self.log.batches().iter().zip(self.times.iter().copied())
    }

    /// The same game before anything was accepted.
    pub(crate) fn before_it_all(&self) -> Self {
        let header = &self.log.header;
        Self {
            log: GameLog::new(header.seat_count, header.pack.clone()),
            times: Vec::new(),
            texts: BTreeMap::new(),
            ..self.clone()
        }
    }

    /// The batches after the first `batches`, and the texts they wrote: what a server stores after
    /// each step.
    #[must_use]
    pub fn since(&self, batches: usize) -> Since<'_> {
        let first = u64::try_from(batches).unwrap_or(u64::MAX);
        let texts = self.texts().filter(|(_, kept)| kept.batch.0 >= first);
        Since {
            batches: self.batches().skip(batches).collect(),
            texts: texts.collect(),
        }
    }

    /// Every kept text, by identifier.
    pub fn texts(&self) -> impl Iterator<Item = (FreeTextRef, &Kept)> {
        self.texts.iter().map(|(id, kept)| (FreeTextRef(*id), kept))
    }

    /// Adds a kept text back.
    pub fn keep(&mut self, id: FreeTextRef, kept: Kept) {
        self.texts.insert(id.0, kept);
    }

    /// Adds the next batch back.
    ///
    /// # Errors
    ///
    /// Returns a [`LogError`] if it isn't the next one.
    pub fn push(&mut self, batch: Batch, time: u32) -> Result<(), LogError> {
        self.log.push(batch)?;
        self.times.push(time);
        Ok(())
    }
}

/// One game and the authority over it.
#[derive(Debug)]
pub struct Board {
    pub(crate) game: Game,
    compiled: Compiled,
    saved: Saved,
    /// The pack's rules, once they're asked for.
    rules: OnceLock<Option<Rules>>,
}

/// The game with this id.
fn entry(game: &str) -> Result<&'static Entry, BoardError> {
    catalog::built_in()?
        .find(game)
        .ok_or_else(|| BoardError::UnknownGame(game.to_owned()))
}

/// How many players a game can be dealt to.
///
/// # Errors
///
/// Returns a [`BoardError`] if its pack is broken.
pub fn player_limits(entry: &Entry) -> Result<PlayerLimits, BoardError> {
    changed_limits(entry, &SetupChanges::default())
}

/// How many players a game can be dealt to, with these changes to its setup.
///
/// # Errors
///
/// Returns a [`BoardError`] if its pack is broken, or it can't be changed that way.
pub fn changed_limits(entry: &Entry, changes: &SetupChanges) -> Result<PlayerLimits, BoardError> {
    limits(entry.compiled(), entry.setup(), changes)
}

/// How a game's players talk in private.
#[must_use]
pub fn private_talk(entry: &Entry) -> PrivateTalk {
    let setups = &entry.compiled().pack.setups;
    let found = setups.iter().find(|(id, _)| id.as_str() == entry.setup());
    found.map_or_default(|(_, s)| s.private_talk)
}

/// Where a game's players may have their cameras on online.
#[must_use]
pub fn cameras(entry: &Entry) -> CameraUse {
    let setups = &entry.compiled().pack.setups;
    let found = setups.iter().find(|(id, _)| id.as_str() == entry.setup());
    found.map_or_default(|(_, s)| s.cameras)
}

/// A game an instance offers, and how many it takes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OfferedGame {
    /// Its id in the [catalog](catalog::built_in).
    pub id: String,
    /// The fewest players.
    pub least: u16,
    /// The most players.
    pub most: u16,
}

/// The games of a catalog that an instance enabling these offers, as [`offered`](Catalog::offered)
/// decides.
///
/// # Errors
///
/// Returns a [`BoardError`] if a pack is broken.
pub fn offered_games<S: AsRef<str>>(
    catalog: &Catalog,
    enabled: &[S],
) -> Result<Vec<OfferedGame>, BoardError> {
    catalog
        .offered(enabled)
        .into_iter()
        .map(|game| {
            let PlayerLimits { least, most } = player_limits(game)?;
            Ok(OfferedGame {
                id: game.id().to_owned(),
                least,
                most,
            })
        })
        .collect()
}

fn limits(
    compiled: &Compiled,
    setup: &str,
    changes: &SetupChanges,
) -> Result<PlayerLimits, BoardError> {
    let config = pack::changed_config(&compiled.pack, setup, changes)?;
    let counts = config.counts.0;
    Ok(PlayerLimits {
        least: counts.keys().next().copied().unwrap_or(0),
        most: counts.keys().next_back().copied().unwrap_or(0),
    })
}

impl Board {
    /// Starts a game from the [catalog](catalog::built_in), such as `werewolf`. `now` is in
    /// seconds since 1970.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if there's no such game, or it can't be played with this many.
    pub fn start(game: &str, seats: u16, seed: [u8; 32], now: u32) -> Result<Self, BoardError> {
        Self::start_played(game, seats, seed, now, Played::default())
    }

    /// [`start`](Self::start), with a Narrator or without one, and with its modifiers
    /// ([ADR 0080](../../../docs/adr/0080-game-modifiers.md)). A game the rules run takes only
    /// what a host may do ([ADR 0070](../../../docs/adr/0070-games-without-a-narrator.md)).
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if there's no such game, or it can't be played with this many or
    /// this way.
    pub fn start_played(
        game: &str,
        seats: u16,
        seed: [u8; 32],
        now: u32,
        played: Played,
    ) -> Result<Self, BoardError> {
        Self::start_from(entry(game)?, seats, seed, now, played)
    }

    /// [`start_played`](Self::start_played), for a game of any [catalog](catalog::Catalog), such as one with
    /// stored packs in it ([ADR 0099](../../../docs/adr/0099-storing-packs.md)).
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if it can't be played with this many or this way.
    pub fn start_from(
        entry: &Entry,
        seats: u16,
        seed: [u8; 32],
        now: u32,
        played: Played,
    ) -> Result<Self, BoardError> {
        let compiled = entry.compiled().clone();
        let allowed = limits(&compiled, entry.setup(), &played.changes)?;
        if !(allowed.least..=allowed.most).contains(&seats) {
            return Err(BoardError::Players(seats));
        }
        let fingerprint = PackFingerprint(compiled.fingerprint.to_string());
        let mut board = Self {
            game: entry.build_played(seats, &played)?,
            saved: Saved {
                format: SAVE_FORMAT,
                game: entry.id().to_owned(),
                pack: compiled.json.clone(),
                setup: entry.setup().to_owned(),
                run_by: played.by,
                modifiers: played.modifiers,
                changes: played.changes,
                wishes: played.wishes,
                last_teams: played.last_teams,
                authority: 0,
                seed,
                log: GameLog::new(seats, Some(fingerprint)),
                times: Vec::new(),
                texts: BTreeMap::new(),
            },
            compiled,
            rules: OnceLock::new(),
        };
        board.submit(Input::Start, now)?;
        Ok(board)
    }

    /// Opens a game from what [`save`](Self::save) returned.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if it can't be read or doesn't replay.
    pub fn open(saved: &str) -> Result<Self, BoardError> {
        Self::resume(Saved::parse(saved)?)
    }

    /// Opens a game from its parts.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if it doesn't replay.
    pub fn resume(saved: Saved) -> Result<Self, BoardError> {
        let compiled = Compiled::from_json(&saved.pack)?;
        let seats = saved.log.header.seat_count;
        let played = Played {
            by: saved.run_by,
            modifiers: saved.modifiers.clone(),
            changes: saved.changes.clone(),
            wishes: saved.wishes.clone(),
            last_teams: saved.last_teams.clone(),
        };
        let board = Self {
            game: pack::build_played(&compiled.pack, &saved.setup, seats, &played)?,
            compiled,
            saved,
            rules: OnceLock::new(),
        };
        board.authority()?;
        Ok(board)
    }

    /// The whole game as text, secrets included.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if it can't be written.
    pub fn save(&self) -> Result<String, BoardError> {
        Ok(serde_json::to_string(&self.saved)?)
    }

    /// Takes a game over from the device that ran it until now. Its log won't take anything more from that one.
    pub fn take_over(&mut self) {
        self.saved.authority = self.saved.authority.saturating_add(1);
    }

    /// Everything there is to keep.
    #[must_use]
    pub fn saved(&self) -> &Saved {
        &self.saved
    }

    /// The game's id in the [catalog](catalog::built_in).
    #[must_use]
    pub fn game(&self) -> &str {
        &self.saved.game
    }

    /// Every deadline's timer, running or paused, in the order of the deadlines' names.
    #[must_use]
    pub fn timers(&self) -> Vec<Timer> {
        timers::timers(self.saved.batches())
    }

    /// The timer that ends first, or a paused one if none is running: what the screen shows.
    #[must_use]
    pub fn timer(&self) -> Option<Timer> {
        timers::next(&self.timers()).cloned()
    }

    /// What the Narrator's screen draws now.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if the log doesn't replay, which only a fault in the engine causes.
    pub fn show(&self) -> Result<Shown, BoardError> {
        let authority = self.authority()?;
        // The board is the only screen, and it's always sent everything.
        let mut update = Feeds::new().join(&authority, Viewer::Truth, None, 0);
        update.add_texts(|id| self.text(id).map(str::to_owned));
        Ok(Shown {
            game: self.saved.game.clone(),
            update,
            timer: self.timer(),
            can_undo: steps::last(&self.saved.log).is_some(),
            drop_ins: self.drop_ins(),
            teams: self
                .compiled
                .pack
                .teams
                .iter()
                .map(|t| t.0.clone())
                .collect(),
            modifiers: self.saved.modifiers.clone(),
            changes: self.saved.changes.clone(),
        })
    }

    /// Does something. It either all happens or nothing does. `now` is in seconds since 1970.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if the log doesn't replay. An action the rules refuse is an
    /// [`Outcome::Refused`].
    pub fn act(&mut self, action: Action, now: u32) -> Result<Outcome, BoardError> {
        if let Action::Answer(given) = action {
            return match self.saved.run_by {
                RunBy::Narrator => self.answer(Viewer::Truth, &given, now),
                RunBy::Rules => self.host_answers(&given, now),
            };
        }
        let _ = self.forget(now);
        match action {
            Action::PlayAgain if self.saved.run_by == RunBy::Narrator => {
                return Ok(self.play_again(now));
            }
            Action::Because { action, why } => return self.because(*action, &why, now),
            _ => {}
        }
        let before = self.saved.clone();
        let inputs = self.inputs(action)?;
        Ok(self.attempt(before, inputs, now))
    }

    /// Takes an answer from a player or the Narrator. `now` is in seconds since 1970.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if the log doesn't replay. An answer that can't be taken is an
    /// [`Outcome::Refused`].
    pub fn answer(
        &mut self,
        by: Viewer,
        given: &PromptAnswer,
        now: u32,
    ) -> Result<Outcome, BoardError> {
        if by == Viewer::Truth && self.saved.run_by == RunBy::Rules {
            return Ok(Outcome::Refused {
                reason: name!("not-allowed"),
            });
        }
        let _ = self.forget(now);
        let before = self.saved.clone();
        // Written words are kept first, so the command can name them. A refusal takes them back.
        let kept = match &given.answer {
            Answer::Text(words) => Some(self.keep(words, now)),
            _ => None,
        };
        match self.inputs_of(by, given, kept) {
            Ok(inputs) => Ok(self.attempt(before, inputs, now)),
            Err(e) => {
                self.saved = before;
                Err(e)
            }
        }
    }

    /// Takes a host's answer to one of the prompts everyone can see they have.
    fn host_answers(&mut self, given: &PromptAnswer, now: u32) -> Result<Outcome, BoardError> {
        let _ = self.forget(now);
        let inputs = {
            let authority = self.authority()?;
            let (log, state) = (&self.saved.log, authority.state());
            self.game.respond_as_host(log, state, given)
        };
        let inputs = inputs.map(|input| vec![input]).map_err(|e| e.reason());
        Ok(self.attempt(self.saved.clone(), inputs, now))
    }

    /// The words of a kept text, if they're still kept.
    #[must_use]
    pub fn text(&self, id: FreeTextRef) -> Option<&str> {
        self.saved.texts.get(&id.0).map(|kept| kept.words.as_str())
    }

    /// Forgets written words kept for longer than [`KEEP_TEXT_DAYS`] by `now`, in seconds since
    /// 1970. The log still names them, and screens say they're no longer kept. Says whether any
    /// were forgotten, and so whether the game needs saving again.
    pub fn forget(&mut self, now: u32) -> bool {
        let before = self.saved.texts.len();
        self.saved
            .texts
            .retain(|_, kept| now.saturating_sub(kept.at) <= KEEP_TEXT_SECONDS);
        self.saved.texts.len() != before
    }

    /// Keeps words for the next batch, and returns their identifier.
    ///
    /// The identifier comes from the game's secret seed, so a player shown it later learns
    /// nothing from it, such as how many hidden things have happened.
    fn keep(&mut self, words: &str, now: u32) -> FreeTextRef {
        let batch = self.saved.log.next_index();
        let seed = Seed::from_bytes(self.saved.seed);
        let mut rng = DetRng::for_batch(&seed, BatchIndex(batch.0 | TEXT_STREAM));
        // 53 bits, so the number is exact in JavaScript too.
        let id = std::iter::repeat_with(|| rng.next_u64() >> 11)
            .find(|id| *id != 0 && !self.saved.texts.contains_key(id))
            .unwrap_or_default();
        let kept = Kept {
            words: words.to_owned(),
            at: now,
            batch,
        };
        self.saved.texts.insert(id, kept);
        FreeTextRef(id)
    }

    /// Submits every input, or none of them. `before` is what to go back to if any is refused.
    pub(crate) fn attempt(
        &mut self,
        before: Saved,
        inputs: Result<Vec<Input>, Name>,
        now: u32,
    ) -> Outcome {
        let done = match inputs {
            Ok(inputs) => inputs
                .into_iter()
                .try_for_each(|input| self.submit(input, now))
                .and_then(|()| self.reveal(now))
                .map_err(|rejection| rejection.reason()),
            Err(reason) => Err(reason),
        };
        match done {
            Ok(()) => Outcome::Accepted,
            Err(reason) => {
                self.saved = before;
                Outcome::Refused { reason }
            }
        }
    }

    /// Shows everyone how a game the rules ran went, as soon as it's over. A Narrator does it when
    /// they're ready, as they may still go back over a mistake.
    fn reveal(&mut self, now: u32) -> Result<(), Rejection> {
        let authority = self.authority().map_err(|e| Fault::Apply(e.error))?;
        let state = authority.state();
        if self.saved.run_by == RunBy::Narrator
            || state.phase != PhaseStatus::Ended
            || state.revealed
        {
            return Ok(());
        }
        let by = Actor::Policy(name!("game-over"));
        self.submit(Input::Reveal { by }, now)
    }

    /// The input an answer stands for, or why it can't be taken.
    fn inputs_of(
        &self,
        by: Viewer,
        given: &PromptAnswer,
        kept: Option<FreeTextRef>,
    ) -> Result<Result<Vec<Input>, Name>, BoardError> {
        let authority = self.authority()?;
        Ok(self
            .game
            .respond_keeping(&self.saved.log, authority.state(), by, given, kept)
            .map(|input| vec![input])
            .map_err(|error: AnswerError| error.reason()))
    }

    /// The team each seat is on, for those dealt a role. Secret while the game is played.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if the game can't be replayed.
    pub fn teams(&self) -> Result<BTreeMap<SeatId, TeamId>, BoardError> {
        let now = self.authority()?;
        let state = now.state();
        let team = |seat: &SeatId| {
            let team = state.truth.get(Subject::Seat(*seat), &TEAM)?.as_name()?;
            Some((*seat, TeamId(team.clone())))
        };
        Ok(state.seats.iter().filter_map(team).collect())
    }

    /// What's changed of its setup.
    #[must_use]
    pub fn changes(&self) -> &SetupChanges {
        &self.saved.changes
    }

    /// After how many minutes the seat of a player who's gone is offered to whoever waits, where the rules run the game
    /// ([ADR 0179](../../../docs/adr/0179-when-a-game-without-a-narrator-goes-wrong.md)).
    #[must_use]
    pub fn offers_seats_after(&self) -> u8 {
        let mut setups = self.compiled.pack.setups.iter();
        let setup = setups.find(|(id, _)| id.as_str() == self.saved.setup);
        let after = setup.and_then(|(_, setup)| setup.offers_seats_after);
        after.map_or(OFFERS_SEATS_AFTER, NonZeroU8::get)
    }

    /// Its modifiers, by identifier.
    #[must_use]
    pub fn modifiers(&self) -> &BTreeSet<Name> {
        &self.saved.modifiers
    }

    /// Who runs the game.
    #[must_use]
    pub fn run_by(&self) -> RunBy {
        self.saved.run_by
    }

    /// The input a host's action stands for in a game the rules run, or why it can't be done. It
    /// needs nothing hidden, and everyone at the table sees it, but for extra time, which is told only
    /// to the player who has it.
    fn inputs_of_host(action: Action) -> Result<Vec<Input>, Name> {
        let by = Actor::Host;
        Ok(vec![match action {
            Action::Pause => Input::Pause { by },
            Action::Resume => Input::Resume { by },
            Action::MoreTime => extend(by, MORE_TIME),
            Action::Leave { seat } => Input::Edit {
                by,
                edit: Edit::Leave { seat },
                reason: None,
            },
            Action::ExtraTime { seat, percent } => Input::Edit {
                by,
                edit: Edit::ExtraTime { seat, percent },
                reason: None,
            },
            Action::TimeUp { deadline } => Input::TimerFired { deadline },
            _ => return Err(name!("not-allowed")),
        }])
    }

    /// The inputs that go back to before a step.
    pub(crate) fn inputs_back(&self, to: BatchIndex) -> Vec<Input> {
        let by = Actor::Facilitator;
        // Going back over a pause or its end leaves the game as it is now.
        let again = match (self.paused_by(Some(to)), self.paused_by(None)) {
            (None, Some(by)) => Some(Input::Pause { by }),
            (Some(_), None) => Some(Input::Resume { by: by.clone() }),
            _ => None,
        };
        let back = Input::Rewind { by, to };
        [back].into_iter().chain(again).collect()
    }

    /// Goes back to before the step that has the batch `to`, unless it undoes a death or the end of the game and that isn't
    /// confirmed.
    fn undo_to(&self, to: u64, confirmed: bool) -> Result<Result<Vec<Input>, Name>, BoardError> {
        let Some(to) = steps::beginning(&self.saved.log, BatchIndex(to)) else {
            return Ok(Err(name!("not-now")));
        };
        if !confirmed && !self.authority()?.hard_to_undo(to).is_empty() {
            return Ok(Err(name!("needs-confirmation")));
        }
        Ok(Ok(self.inputs_back(to)))
    }

    /// Does again what the last correction undid, but for what doesn't fit any more. Refused if none of it does.
    fn play_again(&mut self, now: u32) -> Outcome {
        let undone = steps::to_put_back(&self.saved.log).into_iter();
        let undone: Vec<Input> = undone.map(|batch| batch.input.clone()).collect();
        let mut done = false;
        for input in undone {
            done |= self.submit(input, now).is_ok();
        }
        if done {
            Outcome::Accepted
        } else {
            Outcome::Refused {
                reason: name!("not-now"),
            }
        }
    }

    /// Does something for a reason, which is kept outside the log as other words are.
    fn because(&mut self, action: Action, why: &str, now: u32) -> Result<Outcome, BoardError> {
        let refused = |reason| Ok(Outcome::Refused { reason });
        let corrects = matches!(
            action,
            Action::SetAlive { .. }
                | Action::SetState { .. }
                | Action::SetRole { .. }
                | Action::TellRole { .. }
        );
        if !corrects || self.saved.run_by == RunBy::Rules {
            return refused(name!("not-allowed"));
        }
        let why = why.trim();
        if why.is_empty() || why.chars().count() > MOST_REASON {
            return refused(name!("bad-answer"));
        }
        let before = self.saved.clone();
        let mut inputs = self.inputs(action)?;
        let kept = self.keep(why, now);
        // It's said once, after the last of what was changed.
        if let Ok(inputs) = &mut inputs
            && let Some(Input::Edit { reason, .. }) = inputs.last_mut()
        {
            *reason = Some(kept);
        }
        Ok(self.attempt(before, inputs, now))
    }

    /// The inputs an action stands for, or why it can't be done.
    fn inputs(&self, action: Action) -> Result<Result<Vec<Input>, Name>, BoardError> {
        if self.saved.run_by == RunBy::Rules {
            return Ok(Self::inputs_of_host(action));
        }
        let edit = |edit| Input::Edit {
            by: Actor::Facilitator,
            edit,
            reason: None,
        };
        let truth = |seat, fact, value| {
            edit(Edit::Truth {
                subject: Subject::Seat(seat),
                fact,
                value,
            })
        };
        let tell = |seat, about, fact, value| {
            edit(Edit::Tell {
                seat,
                about: Subject::Seat(about),
                fact,
                value,
            })
        };
        Ok(match action {
            // `act` sends answers to `answer`, which keeps any words first.
            Action::Answer(given) => self.inputs_of(Viewer::Truth, &given, None)?,
            Action::Undo => steps::last(&self.saved.log)
                .map(|to| self.inputs_back(to))
                .ok_or(name!("not-now")),
            Action::UndoTo { to, confirmed } => self.undo_to(to, confirmed)?,
            // `act` does these itself.
            Action::PlayAgain | Action::Because { .. } => Err(name!("not-now")),
            Action::Pause => Ok(vec![Input::Pause {
                by: Actor::Facilitator,
            }]),
            Action::Resume => Ok(vec![Input::Resume {
                by: Actor::Facilitator,
            }]),
            Action::SetAlive { seat, alive } => Ok(announced(seat, ALIVE, alive).into()),
            Action::SetState { seat, state, on } => match self.state_fact(&state) {
                Some(fact) => Ok(announced(seat, fact, on).into()),
                None => Err(name!("bad-answer")),
            },
            Action::RevealDeath { seat } => {
                let authority = self.authority()?;
                let state = authority.state();
                // One the Narrator kept for themself to tell is told in the same way.
                if hidden_death(state, seat).is_some() || untold_death(state, seat) {
                    Ok(vec![truth(seat, Fact(HIDDEN_DEATH), Value::Unit)])
                } else {
                    Err(name!("not-now"))
                }
            }
            Action::SetRole {
                seat,
                role,
                tell: told,
                team,
            } => match (self.facts_of(&role), team) {
                (Some(_), Some(team)) if !self.compiled.pack.teams.iter().any(|t| t.0 == team) => {
                    Err(name!("bad-answer"))
                }
                (Some(mut facts), team) => {
                    if let (Some(team), [_, (_, value)]) = (team, &mut facts) {
                        *value = Value::Name(team);
                    }
                    let changes = facts.clone().map(|(fact, value)| truth(seat, fact, value));
                    let news = facts
                        .map(|(fact, value)| tell(seat, seat, fact, value))
                        .into_iter()
                        .filter(|_| told);
                    // A drop-in role is told to the whole table, and its side isn't.
                    let traveller = self.drop_ins().into_iter().any(|d| d.role == role);
                    let announced = traveller.then(|| {
                        edit(Edit::Announce {
                            about: Subject::Seat(seat),
                            fact: DROP_IN_ROLE,
                            value: Value::Name(role.clone()),
                        })
                    });
                    Ok(changes.into_iter().chain(news).chain(announced).collect())
                }
                (None, _) => Err(name!("bad-answer")),
            },
            Action::TellRole { seat, about, role } => match self.facts_of(&role) {
                Some([(fact, value), _]) => Ok(vec![tell(seat, about, fact, value)]),
                None => Err(name!("bad-answer")),
            },
            Action::Join { after } => Ok(vec![edit(Edit::Join { after })]),
            Action::Leave { seat } => Ok(vec![edit(Edit::Leave { seat })]),
            Action::Move { seat, after } => Ok(vec![edit(Edit::Move { seat, after })]),
            Action::SetTimers { timers } => Ok(vec![edit(Edit::Timers(timers))]),
            Action::SetDeciders { deciders } => Ok(vec![edit(Edit::Deciders(deciders))]),
            Action::ExtraTime { seat, percent } => {
                Ok(vec![edit(Edit::ExtraTime { seat, percent })])
            }
            Action::SetPace { parallel } => Ok(vec![set_pace(parallel)]),
            Action::SetNight { plans, deaths } => Ok(vec![set_night(plans, deaths)]),
            Action::SwitchChannel { channel, on } => self.switch_channel(channel, on)?,
            Action::ChangeNight { slot, order } => Ok(vec![change_night(slot, &order)]),
            Action::MoreTime => Ok(vec![extend(Actor::Facilitator, MORE_TIME)]),
            Action::TimeUp { deadline } => Ok(vec![Input::TimerFired { deadline }]),
        })
    }

    /// Turns a channel on or off, if the game has it and it isn't players' lines to the Narrator.
    fn switch_channel(
        &self,
        channel: Name,
        on: bool,
    ) -> Result<Result<Vec<Input>, Name>, BoardError> {
        let mut known = self.channels()?.into_iter();
        if !known.any(|c| c.id == channel && !c.private) {
            return Ok(Err(name!("bad-answer")));
        }
        let authority = self.authority()?;
        let switched = channels::switch(authority.state(), channel, on);
        Ok(Ok(vec![switched]))
    }

    /// The game's setup's drop-in roles, each with its own team.
    fn drop_ins(&self) -> Vec<DropIn> {
        let pack = &self.compiled.pack;
        let setup = pack
            .setups
            .iter()
            .find(|(id, _)| id.as_str() == self.saved.setup);
        let listed = setup.map_or(&[][..], |(_, s)| s.drop_ins.as_slice());
        listed
            .iter()
            .filter_map(|role| {
                let found = pack.roles.get(role)?;
                Some(DropIn {
                    role: role.0.clone(),
                    team: found.team.0.clone(),
                })
            })
            .collect()
    }

    /// A role and its team, as the facts a seat with it has.
    fn facts_of(&self, role: &Name) -> Option<[(Fact, Value); 2]> {
        let (id, found) = self
            .compiled
            .pack
            .roles
            .iter()
            .find(|(id, _)| id.0 == *role)?;
        Some([
            (ROLE, Value::Name(id.0.clone())),
            (TEAM, Value::Name(found.team.0.clone())),
        ])
    }

    /// The game's rules. None only if they don't build, and rules that built this game do.
    fn rules(&self) -> Option<&Rules> {
        let build = || pack::rules_for(&self.compiled.pack, &self.saved.setup).ok();
        let rules = self.rules.get_or_init(build);
        rules.as_ref()
    }

    /// The fact for one of this game's states.
    fn state_fact(&self, state: &Name) -> Option<Fact> {
        let known = states::declared(self.rules()).contains_key(state);
        known.then(|| states::fact(state)).flatten()
    }

    /// Who paused the game, if it's paused, or was just before a batch.
    fn paused_by(&self, before: Option<BatchIndex>) -> Option<Actor> {
        let effective = self.saved.log.effective();
        let earlier = effective
            .iter()
            .rev()
            .filter(|batch| before.is_none_or(|b| batch.index < b));
        let mut changes = earlier.filter_map(|batch| match &batch.input {
            Input::Pause { by } => Some(Some(by.clone())),
            Input::Resume { .. } => Some(None),
            _ => None,
        });
        changes.next().flatten()
    }

    /// Pauses the game on its own account, for a reason such as `narrator-away`. `now` is in seconds since
    /// 1970. It's refused if the game is paused or isn't being played.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if the log doesn't replay.
    pub fn pause_because(&mut self, why: Name, now: u32) -> Result<Outcome, BoardError> {
        self.authority()?;
        let by = Actor::Policy(why);
        Ok(self.attempt(self.saved.clone(), Ok(vec![Input::Pause { by }]), now))
    }

    /// Carries on on the game's own account, for a reason such as `table-asked`. `now` is in seconds since 1970.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if the log doesn't replay.
    pub fn resume_because(&mut self, why: Name, now: u32) -> Result<Outcome, BoardError> {
        self.authority()?;
        let by = Actor::Policy(why);
        Ok(self.attempt(self.saved.clone(), Ok(vec![Input::Resume { by }]), now))
    }

    /// Every role this game could have, grouped as its role sheet has them, then those kept for players who
    /// come late.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if its pack is broken.
    pub fn roles(&self) -> Result<Vec<Name>, BoardError> {
        let sheet = sheet(self.game(), &self.compiled.pack, &self.saved.setup)?;
        let grouped = sheet.groups.into_iter().flat_map(|group| group.roles);
        Ok(grouped.chain(sheet.drop_ins).collect())
    }

    /// This game's pack's words, for a screen that has never fetched it, such as one that has restored the
    /// game: nothing if the pack comes with the app.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if its pack is broken.
    pub fn words(&self) -> Result<Option<(String, PackWords)>, BoardError> {
        let Some(fingerprint) = self.fetched_by() else {
            return Ok(None);
        };
        let words = PackWords::read(&fingerprint, &self.compiled.json)?;
        Ok(Some((fingerprint, words)))
    }

    /// The fingerprint an app fetches this game's pack by, unless it comes with the app.
    #[must_use]
    pub fn fetched_by(&self) -> Option<String> {
        words::fetched_by(&self.compiled)
    }

    /// How this game's players talk in private.
    #[must_use]
    pub fn private_talk(&self) -> PrivateTalk {
        self.rules().map_or_default(Rules::private_talk)
    }

    /// Where this game's players may have their cameras on online.
    #[must_use]
    pub fn cameras(&self) -> CameraUse {
        self.rules().map_or_default(Rules::cameras)
    }

    /// Every text channel that's open now, and who can read and write in it. It's the authority's to
    /// know: a player is told only of the channels they're in.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if the log doesn't replay, which only a fault in the engine causes.
    pub fn channels(&self) -> Result<Vec<Channel>, BoardError> {
        let Some(rules) = self.rules() else {
            return Ok(Vec::new());
        };
        let authority = self.authority()?;
        let batches = self.saved.log.effective();
        let history: Vec<Event> = batches.iter().flat_map(|b| &b.outcomes).cloned().collect();
        let after = batches.last().map_or(0, |b| b.index.0.saturating_add(1));
        let table = authority.view(Viewer::Public).table;
        let seen = channels::Now {
            night: table.night.is_some(),
            voting: table.vote.is_some_and(|vote| vote.open),
        };
        let mut open =
            channels::channels(rules, authority.state(), &history, BatchIndex(after), seen);
        if self.saved.run_by == RunBy::Rules {
            // Nobody is at the other end of a player's private line.
            open.retain(|channel| !channel.private);
        }
        Ok(open)
    }

    /// What players can leave to be read once they're dead, and what's been found with the dead so far. Nothing
    /// in a game without wills.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if the game can't be played from its log.
    pub fn wills(&self) -> Result<Option<Wills>, BoardError> {
        let Some(rules) = self.rules().filter(|rules| rules.decls().wills.is_some()) else {
            return Ok(None);
        };
        let authority = self.authority()?;
        let batches = self.saved.log.effective();
        let history = batches.iter().flat_map(|b| &b.outcomes);
        Ok(wills::wills(rules, authority.state(), history))
    }

    /// The authority over the game as it stands. It borrows the game, so it's made when needed
    /// instead of being kept. Replaying a whole game takes well under a frame.
    ///
    /// # Errors
    ///
    /// Returns a [`ReplayError`] if the log doesn't replay.
    pub fn authority(&self) -> Result<Authority<'_>, ReplayError> {
        let seed = Seed::from_bytes(self.saved.seed);
        let epoch = AuthorityEpoch(self.saved.authority);
        Authority::resume(&self.game, seed, epoch, self.saved.log.clone())
    }

    fn submit(&mut self, input: Input, now: u32) -> Result<(), Rejection> {
        let mut authority = self.authority().map_err(|e| Fault::Apply(e.error))?;
        authority.submit(input)?;
        self.saved.log = authority.log().clone();
        self.saved.times.push(now);
        Ok(())
    }
}

/// Corrects whether something is so of a seat, and tells the table.
pub(crate) fn announced(seat: SeatId, fact: Fact, so: bool) -> [Input; 2] {
    let (subject, value) = (Subject::Seat(seat), Value::Bool(so));
    let truth = Edit::Truth {
        subject,
        fact: fact.clone(),
        value: value.clone(),
    };
    let told = Edit::Announce {
        about: subject,
        fact,
        value,
    };
    [truth, told].map(|edit| Input::Edit {
        by: Actor::Facilitator,
        edit,
        reason: None,
    })
}
