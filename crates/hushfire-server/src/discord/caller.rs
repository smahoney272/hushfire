//! What moves one room's people between its channels on Discord.
//!
//! Each open room has a caller of its own, so the room never waits for Discord. It's told what the table wants, does
//! what it can, and says how it went. When the room closes it lets everyone speak again and stops.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use futures_util::future::join_all;
use tokio::sync::{Mutex, mpsc, watch};

use super::api::{Bot, BotError, DiscordServer, Kind, Snowflake};
use super::store::{Channels, Rooms, Tables};
use crate::room::identity::RoomId;
use crate::room::protocol::PersonId;

/// How often the bot looks for people who've come into voice since everyone was last moved.
const LOOKS_AGAIN: Duration = Duration::from_secs(20);

/// How many asks can wait for a caller.
const QUEUE: usize = 32;

/// What the bot calls a room's channels.
const CATEGORY: &str = "Game";
const SQUARE: &str = "Table";
const NIGHT: &str = "Night";

/// What it calls the role that lets people see them.
const ROLE: &str = "Playing";

/// Where a room wants its people. Everyone at the table knows all of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wanted {
    /// Those who talk on Discord, by seat, so the order they're moved in says nothing.
    pub people: Vec<Person>,
    /// How far the game is, as the bot says it in the square.
    pub phase: Phase,
}

/// How far a room's game is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Phase {
    /// There's none, or it's over.
    #[default]
    None,
    /// The square is open.
    Day,
    /// The square is closed.
    Night,
}

/// Someone who talks on Discord.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    /// Who they are there.
    pub member: Snowflake,
    /// The side room they talk aloud in, if they're in one. It has at least one other in it.
    pub room: Option<u16>,
    /// Whether they're kept from speaking in the square.
    pub silent: bool,
}

impl Wanted {
    /// Everyone back in the square and free to speak, as when a room closes.
    fn at_ease(&self) -> Self {
        let mut people = self.people.clone();
        for person in &mut people {
            (person.room, person.silent) = (None, false);
        }
        Self {
            people,
            phase: Phase::None,
        }
    }

    fn is_night(&self) -> bool {
        self.phase == Phase::Night
    }

    /// The side rooms that people talk in.
    fn rooms(&self) -> BTreeSet<u16> {
        self.people.iter().filter_map(|p| p.room).collect()
    }

    /// Whether everyone may be in the square and speak, so that whoever comes into voice can be left alone.
    fn is_plain(&self) -> bool {
        !self.is_night() && !self.people.iter().any(|p| p.silent || p.room.is_some())
    }
}

/// Something for a caller to do.
#[derive(Debug, Clone)]
pub enum Ask {
    /// To say which servers someone could use.
    Servers {
        /// Who asks.
        who: PersonId,
        /// Who they are on Discord.
        member: Snowflake,
    },
    /// To use a server, if whoever asks manages it.
    Use {
        /// Who asks.
        who: PersonId,
        /// Who they are on Discord.
        member: Snowflake,
        /// The server.
        guild: Snowflake,
        /// Whether only those who play can see the channels.
        players_only: bool,
    },
    /// To stop using Discord, and delete the room's channels.
    Stop,
}

/// What a caller tells its room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// The servers someone could use, or nothing if Discord doesn't say.
    Servers {
        /// Who asked.
        who: PersonId,
        /// The servers.
        servers: Option<Vec<DiscordServer>>,
    },
    /// Which server the room uses now, if it does.
    Using(Option<Using>),
    /// Whether the last thing it did worked.
    Works(bool),
}

/// Where a room talks on Discord.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Using {
    /// The server.
    pub server: DiscordServer,
    /// Where the square opens.
    pub square: String,
    /// Where the night's channel opens.
    pub night: String,
}

/// A room's side of its caller. Dropping it stops the caller.
#[derive(Debug)]
pub struct Caller {
    asks: mpsc::Sender<Ask>,
    wanted: watch::Sender<Wanted>,
    told: mpsc::Receiver<Told>,
}

impl Caller {
    /// Starts one for a room.
    #[must_use]
    pub fn start(bot: Bot, tables: Tables, room: RoomId) -> Self {
        let (asks, asked) = mpsc::channel(QUEUE);
        let (wanted, wants) = watch::channel(Wanted::default());
        let (tell, told) = mpsc::channel(QUEUE);
        let calling = Calling {
            bot,
            tables,
            room,
            tell,
            wants,
            using: None,
            muted: Mutex::default(),
            hushed: Mutex::default(),
            shown: Mutex::default(),
            phase: None,
            above: Mutex::default(),
            works: true,
        };
        tokio::spawn(calling.run(asked));
        Self { asks, wanted, told }
    }

    /// Asks it to do something. One that's too busy to be asked is left alone.
    pub fn ask(&self, ask: Ask) {
        if self.asks.try_send(ask).is_err() {
            tracing::warn!("a room asked too much of Discord at once");
        }
    }

    /// Says where everyone should be.
    pub fn want(&self, wanted: Wanted) {
        self.wanted.send_if_modified(|now| {
            let changed = *now != wanted;
            *now = wanted;
            changed
        });
    }

    /// The next thing it has to tell the room.
    pub async fn next(&mut self) -> Option<Told> {
        self.told.recv().await
    }
}

/// Why a caller couldn't do something.
#[derive(Debug, thiserror::Error)]
enum CallError {
    #[error(transparent)]
    Bot(#[from] BotError),
    #[error("database error: {0}")]
    Db(#[from] sqlx::Error),
}

/// Channels that have all been made.
#[derive(Debug, Clone)]
struct Ready {
    guild: Snowflake,
    square: Snowflake,
    night: Snowflake,
    rooms: Rooms,
    role: Option<Snowflake>,
}

struct Calling {
    bot: Bot,
    tables: Tables,
    room: RoomId,
    tell: mpsc::Sender<Told>,
    wants: watch::Receiver<Wanted>,
    using: Option<Channels>,
    /// Whom the bot has muted for this room.
    muted: Mutex<BTreeSet<Snowflake>>,
    /// Whom the square's permissions keep from speaking.
    hushed: Mutex<BTreeSet<Snowflake>>,
    /// Who has been given the role that shows the channels.
    shown: Mutex<BTreeSet<Snowflake>>,
    /// How far the game was when that was last said.
    phase: Option<Phase>,
    /// Whether a channel's permissions don't hold each person, as far as it's been asked.
    above: Mutex<BTreeMap<Snowflake, bool>>,
    works: bool,
}

impl Calling {
    async fn run(mut self, mut asks: mpsc::Receiver<Ask>) {
        self.take_up().await;
        loop {
            let wanted = self.wants.borrow_and_update().clone();
            if self.using.is_some() {
                self.settle(&wanted).await;
            }
            self.announce(wanted.phase).await;
            tokio::select! {
                ask = asks.recv() => match ask {
                    Some(ask) => self.does(ask).await,
                    None => break,
                },
                changed = self.wants.changed() => if changed.is_err() {
                    break;
                },
                // People come and go in voice without telling us.
                () = tokio::time::sleep(LOOKS_AGAIN), if self.using.is_some() && !wanted.is_plain() => {}
            }
        }
        // Nobody stays muted because everyone left.
        self.ease().await;
    }

    /// Goes on with the channels the room had, or clears up any that weren't all made.
    async fn take_up(&mut self) {
        let muted = self.tables.muted_for(&self.room).await;
        let found = self.tables.of(&self.room).await;
        match (muted, found) {
            (Ok(muted), Ok(found)) => {
                *self.muted.get_mut() = muted;
                self.using = found;
            }
            (Err(error), _) | (_, Err(error)) => {
                tracing::error!(%error, "a room's channels on Discord can't be read");
                return;
            }
        }
        if self.using.is_some() && self.ready().is_none() {
            self.clear().await;
        }
        if let Some(ready) = self.ready() {
            match self.bot.hushed(&ready.square).await {
                Ok(hushed) => *self.hushed.get_mut() = hushed,
                Err(error) => tracing::warn!(%error, "a room's channel on Discord can't be read"),
            }
            self.say_using().await;
        }
    }

    /// Says in the square's chat that the game has moved on. Whoever isn't moved by the bot sees where the others went.
    async fn announce(&mut self, phase: Phase) {
        let before = self.phase.replace(phase);
        let words = match (before, phase) {
            // It has only just come, so nothing has changed that it knows of.
            (None, _) => return,
            (Some(before), now) if before == now => return,
            (_, Phase::Night) => "Night falls, and nobody talks until morning. Look in the app.",
            (Some(Phase::Night), Phase::Day) => "It's day, and everyone can talk again.",
            (_, Phase::None) => "The game is over.",
            (_, Phase::Day) => "The game has begun.",
        };
        if let Some(ready) = self.ready()
            && let Err(error) = self.bot.write(&ready.square, words).await
        {
            // It can do without, so nobody is told.
            tracing::debug!(%error, "the bot can't write in a room's channel on Discord");
        }
    }

    /// Unmutes everyone, and has them back in the square.
    async fn ease(&mut self) {
        // What a channel keeps them from goes with it, or is read again once the room is back.
        self.hushed.get_mut().clear();
        let wanted = self.wants.borrow().at_ease();
        self.settle(&wanted).await;
    }

    fn ready(&self) -> Option<Ready> {
        let using = self.using.as_ref()?;
        Some(Ready {
            guild: using.server.id.clone(),
            square: using.square.clone()?,
            night: using.night.clone()?,
            rooms: using.rooms.clone(),
            role: using.role.clone(),
        })
    }

    async fn say(&self, told: Told) {
        // The room may have closed.
        let _ = self.tell.send(told).await;
    }

    async fn say_using(&self) {
        let using = self.using.as_ref().zip(self.ready());
        let using = using.map(|(channels, ready)| Using {
            server: channels.server.clone(),
            square: self.bot.link(&ready.guild, &ready.square),
            night: self.bot.link(&ready.guild, &ready.night),
        });
        self.say(Told::Using(using)).await;
    }

    async fn does(&mut self, ask: Ask) {
        match ask {
            Ask::Servers { who, member } => {
                let servers = self.bot.servers_of(&member).await;
                let servers = servers
                    .inspect_err(|error| tracing::warn!(%error, "Discord didn't list its servers"))
                    .ok();
                self.say(Told::Servers { who, servers }).await;
            }
            Ask::Use {
                who,
                member,
                guild,
                players_only,
            } => self.take(who, &member, &guild, players_only).await,
            Ask::Stop => {
                self.clear().await;
                self.say_using().await;
            }
        }
    }

    /// Makes the room's channels on a server, if whoever asks manages it.
    async fn take(
        &mut self,
        who: PersonId,
        member: &Snowflake,
        guild: &Snowflake,
        players_only: bool,
    ) {
        let Ok(servers) = self.bot.servers_of(member).await else {
            self.say(Told::Servers { who, servers: None }).await;
            return;
        };
        let Some(server) = servers.iter().find(|s| s.id == *guild).cloned() else {
            // They don't manage it, or the bot isn't there any more.
            let servers = Some(servers);
            self.say(Told::Servers { who, servers }).await;
            return;
        };
        self.clear().await;
        if let Err(error) = self.make(server, players_only).await {
            tracing::warn!(%error, "a room's channels on Discord couldn't be made");
            self.clear().await;
            self.works = false;
            self.say(Told::Works(false)).await;
        } else {
            self.above.get_mut().clear();
            self.hushed.get_mut().clear();
            self.shown.get_mut().clear();
            self.worked(true).await;
        }
        self.say_using().await;
    }

    /// Makes the channels, keeping each as it's made so that none is forgotten.
    async fn make(&mut self, server: DiscordServer, players_only: bool) -> Result<(), CallError> {
        let guild = server.id.clone();
        let category = self.bot.make_category(&guild, CATEGORY).await?;
        let mut channels = Channels {
            server,
            category: category.clone(),
            square: None,
            night: None,
            rooms: Rooms::new(),
            role: None,
        };
        self.using = Some(channels.clone());
        self.tables.keep(&self.room, &channels).await?;
        if players_only {
            channels.role = Some(self.bot.make_role(&guild, ROLE).await?);
            self.using = Some(channels.clone());
            self.tables.keep(&self.room, &channels).await?;
        }
        let role = channels.role.clone();
        let square = self
            .bot
            .make_channel(&guild, &category, SQUARE, Kind::Square, role.as_ref());
        channels.square = Some(square.await?);
        self.using = Some(channels.clone());
        self.tables.keep(&self.room, &channels).await?;
        let night = self
            .bot
            .make_channel(&guild, &category, NIGHT, Kind::Night, role.as_ref());
        channels.night = Some(night.await?);
        self.using = Some(channels.clone());
        self.tables.keep(&self.room, &channels).await?;
        Ok(())
    }

    /// Lets everyone speak again, and deletes the room's channels.
    async fn clear(&mut self) {
        self.ease().await;
        let Some(channels) = self.using.take() else {
            return;
        };
        match delete(&self.bot, &channels).await {
            Ok(()) => {
                if let Err(error) = self.tables.forget(self.room.as_str()).await {
                    tracing::error!(%error, "a room's channels on Discord can't be forgotten");
                }
            }
            Err(error) => tracing::warn!(%error, "a room's channels on Discord stay for now"),
        }
    }

    async fn worked(&mut self, works: bool) {
        if works != self.works {
            self.works = works;
            self.say(Told::Works(works)).await;
        }
    }

    /// Puts everyone where they should be: at night where nobody can speak, and by day in their side room or the square.
    async fn settle(&mut self, wanted: &Wanted) {
        let rooms = self.make_rooms(wanted).await;
        let Some(ready) = self.ready() else {
            return;
        };
        let mut people = wanted.people.clone();
        // Someone who has stopped talking here since they were muted or kept from speaking has to be let speak too.
        let held = self
            .muted
            .get_mut()
            .iter()
            .chain(self.hushed.get_mut().iter())
            .chain(self.shown.get_mut().iter());
        let gone = held.filter(|m| !people.iter().any(|p| p.member == **m));
        let gone: BTreeSet<Snowflake> = gone.cloned().collect();
        let stays = people.len();
        people.extend(gone.into_iter().map(|member| Person {
            member,
            room: None,
            silent: false,
        }));
        let this = &*self;
        let ready = &ready;
        let placed = people.iter().enumerate().map(|(i, who)| async move {
            let done = this.show(ready, &who.member, i < stays).await;
            let placed = this.place(ready, who, wanted.is_night() && i < stays).await;
            let done = done.and(placed);
            if let Err(error) = &done {
                tracing::warn!(%error, "someone couldn't be moved on Discord");
            }
            done
        });
        let mut done = join_all(placed).await;
        if let Err(error) = &rooms {
            tracing::warn!(%error, "a side room's channel on Discord couldn't be made");
        }
        done.push(rooms);
        // One person who has left the server is nobody's problem.
        let fails = |error: &CallError| !matches!(error, CallError::Bot(bot) if bot.is_gone());
        let mut works = !done.iter().filter_map(|d| d.as_ref().err()).any(fails);
        // Deleting a channel puts whoever is in it out of voice, so it waits until they've all been moved.
        if works && let Err(error) = self.delete_rooms(wanted).await {
            tracing::warn!(%error, "a side room's channel on Discord stays for now");
            works = false;
        }
        self.worked(works).await;
    }

    /// Makes a channel for each side room that people talk in, keeping each as it's made.
    async fn make_rooms(&mut self, wanted: &Wanted) -> Result<(), CallError> {
        if self.ready().is_none() {
            return Ok(());
        }
        for number in wanted.rooms() {
            let Some(channels) = self.using.as_mut() else {
                break;
            };
            if channels.rooms.contains_key(&number) {
                continue;
            }
            let name = format!("Room {number}");
            let (guild, category) = (&channels.server.id, &channels.category);
            let role = channels.role.as_ref();
            let made = self
                .bot
                .make_channel(guild, category, &name, Kind::Room, role)
                .await?;
            channels.rooms.insert(number, made);
            self.tables.keep(&self.room, channels).await?;
        }
        Ok(())
    }

    /// Deletes the channels of side rooms that nobody talks in any more.
    async fn delete_rooms(&mut self, wanted: &Wanted) -> Result<(), CallError> {
        let Some(channels) = self.using.as_mut() else {
            return Ok(());
        };
        let used = wanted.rooms();
        let over = channels.rooms.keys().filter(|n| !used.contains(n));
        for number in over.copied().collect::<Vec<_>>() {
            self.bot.delete_channel(&channels.rooms[&number]).await?;
            channels.rooms.remove(&number);
            self.tables.keep(&self.room, channels).await?;
        }
        Ok(())
    }

    /// Whether a channel's permissions don't hold someone.
    async fn is_above(&self, guild: &Snowflake, who: &Snowflake) -> Result<bool, BotError> {
        if let Some(known) = self.above.lock().await.get(who) {
            return Ok(*known);
        }
        let above = self.bot.is_above(guild, who).await?;
        self.above.lock().await.insert(who.clone(), above);
        Ok(above)
    }

    /// Lets someone see the room's channels, or not any more, where they're kept to those who play.
    async fn show(&self, at: &Ready, who: &Snowflake, on: bool) -> Result<(), CallError> {
        let Some(role) = &at.role else {
            return Ok(());
        };
        if self.shown.lock().await.contains(who) == on {
            return Ok(());
        }
        self.bot.give_role(&at.guild, who, role, on).await?;
        let mut shown = self.shown.lock().await;
        if on {
            shown.insert(who.clone());
        } else {
            shown.remove(who);
        }
        Ok(())
    }

    /// Puts one person where they should be, if they're in one of the room's channels. Anyone elsewhere is left there.
    async fn place(&self, at: &Ready, person: &Person, night: bool) -> Result<(), CallError> {
        let Person {
            member: who,
            room,
            silent,
        } = person;
        let room = room.and_then(|number| at.rooms.get(&number));
        let to = if night {
            &at.night
        } else {
            room.unwrap_or(&at.square)
        };
        let hushed = self.hushed.lock().await.contains(who);
        // Permissions don't hold everyone, so those they don't are muted instead.
        let above = (night || *silent) && self.is_above(&at.guild, who).await?;
        let hush = *silent && (hushed || !above);
        if hush != hushed {
            self.bot.hush(&at.square, who, hush).await?;
        }
        let now = self.bot.in_voice(&at.guild, who).await?;
        if let Some(now) = now {
            // What someone may do in a channel changes only as they come into it.
            let again = hush != hushed && now.channel == at.square && *to == at.square;
            if again {
                self.bot.put(&at.guild, who, Some(&at.night), None).await?;
            }
            let ours = [&at.square, &at.night].contains(&&now.channel)
                || at.rooms.values().any(|c| *c == now.channel);
            let mute = ours && above && (night || *to == at.square);
            let muted = self.muted.lock().await.contains(who);
            let mute = if mute && !now.mute {
                Some(true)
            } else if !mute && muted {
                Some(false)
            } else {
                None
            };
            let to = Some(to).filter(|to| ours && (again || **to != now.channel));
            if to.is_some() || mute.is_some() {
                self.put(at, who, to, mute).await?;
            }
        }
        // Only now, so that it's all done again if any of it failed.
        let mut all = self.hushed.lock().await;
        if hush {
            all.insert(who.clone());
        } else {
            all.remove(who);
        }
        Ok(())
    }

    /// Moves someone, noting whom the bot has muted before it does it.
    async fn put(
        &self,
        at: &Ready,
        who: &Snowflake,
        to: Option<&Snowflake>,
        mute: Option<bool>,
    ) -> Result<(), CallError> {
        if mute == Some(true) {
            self.tables.muting(&self.room, &at.guild, who).await?;
            self.muted.lock().await.insert(who.clone());
        }
        let there = self.bot.put(&at.guild, who, to, mute).await?;
        if there && mute == Some(false) {
            self.tables.unmuted(&at.guild, who).await?;
            self.muted.lock().await.remove(who);
        }
        Ok(())
    }
}

/// Deletes the channels the bot made for a room, and nothing else.
async fn delete(bot: &Bot, channels: &Channels) -> Result<(), BotError> {
    let main = [&channels.square, &channels.night].into_iter().flatten();
    for channel in main.chain(channels.rooms.values()) {
        bot.delete_channel(channel).await?;
    }
    if let Some(role) = &channels.role {
        bot.delete_role(&channels.server.id, role).await?;
    }
    bot.delete_channel(&channels.category).await
}

/// Clears up after rooms that aren't open: lets those who were left muted speak again, and deletes channels nobody
/// uses. `is_open` says whether a room is open, since its own caller sees to it then.
///
/// # Errors
///
/// Returns an error if the database can't be used. What Discord can't do now is tried again the next time, unless the
/// server, the person or the bot is gone.
pub async fn tidy<Asked: Future<Output = bool> + Send>(
    bot: &Bot,
    tables: &Tables,
    is_open: impl Fn(String) -> Asked + Send + Sync,
) -> Result<(), sqlx::Error> {
    for muted in tables.muted().await? {
        if is_open(muted.room.clone()).await {
            continue;
        }
        let (guild, who) = (&muted.guild, &muted.member);
        match bot.put(guild, who, None, Some(false)).await {
            Ok(true) => tables.unmuted(guild, who).await?,
            // Discord can't do it until they're back in voice.
            Ok(false) => {}
            // They've left the server, or the bot has.
            Err(error) if error.is_gone() || error.is_forbidden() => {
                tables.unmuted(guild, who).await?;
            }
            Err(error) => tracing::warn!(%error, "someone is still muted on Discord"),
        }
    }
    for (room, channels) in tables.left_over().await? {
        if is_open(room.clone()).await {
            continue;
        }
        match delete(bot, &channels).await {
            Ok(()) => tables.forget(&room).await?,
            Err(error) if error.is_forbidden() => tables.forget(&room).await?,
            Err(error) => tracing::warn!(%error, "a room's channels on Discord stay for now"),
        }
    }
    Ok(())
}
