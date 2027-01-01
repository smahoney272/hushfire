//! One simulated person: a player, or the Narrator, on their own connection.
//!
//! A player acts only on what its own screen has been sent. It can't see the game's state, so it
//! can't cheat, and every game it plays tests what the server sends.

use std::collections::BTreeMap;
use std::time::Duration;

use hushfire_engine::screen::SCREEN_FORMAT;
use hushfire_engine::screen::message::{Outcome, PromptAnswer, Side};
use hushfire_engine::screen::prompt::{PromptId, Standing};
use tokio::time::{Instant, sleep_until, timeout};

use crate::SimError;
use crate::client::{Connection, Server};
use crate::pace::Pace;
use crate::random::{Dice, volunteers};
use crate::screen::{Problem, Role, Screen};
use crate::timing::Times;
use crate::traffic::Traffic;
use crate::trouble::{Mishap, Trouble};
use crate::wire::{Admission, Closed, Sent};

/// How long a side connection, such as a second tab, waits for what it expects.
const SIDE_WAIT: Duration = Duration::from_secs(10);

/// How long someone whose connection dropped keeps trying to come back before giving up.
const GIVE_UP: Duration = Duration::from_mins(3);

/// How a simulated player behaves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Style {
    /// How quickly they answer.
    pub pace: Pace,
    /// How long nothing has to happen before they do something nobody is waiting for, such as
    /// ending the discussion. It keeps the Narrator from closing a step before anyone has chosen.
    pub patience: Duration,
    /// What goes wrong with their connection.
    pub trouble: Trouble,
}

impl Style {
    /// Answers at once, with nothing going wrong, for tests.
    #[must_use]
    pub fn instant() -> Self {
        Self {
            pace: Pace::INSTANT,
            patience: Duration::from_millis(50),
            trouble: Trouble::none(),
        }
    }

    /// Like people at a table, with nothing going wrong.
    #[must_use]
    pub fn human() -> Self {
        Self {
            pace: Pace::HUMAN,
            patience: Duration::from_secs(20),
            trouble: Trouble::none(),
        }
    }

    /// For seats filled while developing: quicker than people, with nothing going wrong.
    #[must_use]
    pub fn quick() -> Self {
        Self {
            pace: Pace::QUICK,
            patience: Duration::from_secs(5),
            trouble: Trouble::none(),
        }
    }
}

/// What one simulated person did, and what it cost.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tally {
    /// Answers sent.
    pub answers: u64,
    /// Answers refused, by the reason given. A random player's answer can be overtaken by
    /// someone else's, so some refusals are expected.
    pub refused: BTreeMap<String, u64>,
    /// Messages received.
    pub messages: u64,
    /// Bytes of message text sent.
    pub sent_bytes: u64,
    /// Bytes of message text received.
    pub received_bytes: u64,
    /// The messages received on their own connection, by kind. Side connections aren't counted here.
    pub traffic: Traffic,
    /// Connections opened, side connections included.
    pub connections: u64,
    /// Mishaps that happened, by kind.
    pub mishaps: BTreeMap<String, u64>,
}

impl Tally {
    /// Adds another tally to this one.
    pub fn add(&mut self, other: &Self) {
        self.answers += other.answers;
        self.messages += other.messages;
        self.sent_bytes += other.sent_bytes;
        self.received_bytes += other.received_bytes;
        self.traffic.add(&other.traffic);
        self.connections += other.connections;
        for (reason, count) in &other.refused {
            *self.refused.entry(reason.clone()).or_default() += count;
        }
        for (mishap, count) in &other.mishaps {
            *self.mishaps.entry(mishap.clone()).or_default() += count;
        }
    }
}

/// One simulated person, connected to a room.
#[derive(Debug)]
pub struct Player {
    server: Server,
    admission: Admission,
    screen: Screen,
    connection: Option<Connection>,
    dice: Dice,
    speed: u32,
    style: Style,
    tally: Tally,
    times: Times,
    replies_seen: usize,
    /// Tries at connecting again since the server last sent anything.
    tries: usize,
    /// When their connection dropped, while they're trying to come back.
    lost_since: Option<Instant>,
}

impl Player {
    /// Connects to the room `admission` lets them into.
    ///
    /// # Errors
    ///
    /// Returns a [`SimError`] if the server can't be reached.
    pub async fn connect(
        server: &Server,
        admission: Admission,
        role: Role,
        mut dice: Dice,
        style: Style,
    ) -> Result<Self, SimError> {
        let speed = style.pace.speed(&mut dice);
        let mut player = Self {
            server: server.clone(),
            admission,
            screen: Screen::new(role),
            connection: None,
            dice,
            speed,
            style,
            tally: Tally::default(),
            times: Times::default(),
            replies_seen: 0,
            tries: 0,
            lost_since: None,
        };
        player.reconnect(false).await?;
        Ok(player)
    }

    /// What their screen has been sent.
    #[must_use]
    pub fn screen(&self) -> &Screen {
        &self.screen
    }

    /// When their answers went out and their screen was updated.
    #[must_use]
    pub fn times(&self) -> &Times {
        &self.times
    }

    /// Who they are, for messages.
    fn who(&self) -> String {
        match self.screen.role() {
            Role::Narrator => "the Narrator".to_owned(),
            Role::Player(name) => name.clone(),
        }
    }

    fn problem(&self, problem: Problem) -> SimError {
        SimError::Problem {
            who: self.who(),
            problem,
        }
    }

    /// Sends a message on their connection.
    ///
    /// # Errors
    ///
    /// Returns a [`SimError`] if they aren't connected or the connection has gone.
    pub async fn send(&mut self, message: &Sent) -> Result<(), SimError> {
        let connection = self.connection.as_mut().ok_or(SimError::NotConnected)?;
        connection.send(message).await
    }

    /// Answers a prompt on their screen.
    ///
    /// # Errors
    ///
    /// Returns a [`SimError`] if the connection has gone.
    pub async fn answer(&mut self, answer: PromptAnswer) -> Result<(), SimError> {
        let message = self.screen.answer(answer);
        self.tally.answers += 1;
        self.times.sent(Instant::now());
        self.send(&message).await
    }

    /// Waits for the next message and takes it. `false` if the connection ended.
    async fn next(&mut self) -> Result<bool, SimError> {
        let connection = self.connection.as_mut().ok_or(SimError::NotConnected)?;
        let received = match connection.receive().await {
            Err(error) if error.is_dropped() => None,
            received => received?,
        };
        let Some(text) = received else {
            self.disconnect().await;
            return Ok(false);
        };
        self.tries = 0;
        if let Some(lost) = self.lost_since.take() {
            self.times.back(lost, Instant::now());
        }
        self.tally.messages += 1;
        self.tally.traffic.count(&text);
        let (now, views) = (Instant::now(), self.screen.views());
        self.screen.take(&text).map_err(|p| self.problem(p))?;
        if self.screen.views() > views {
            self.times.updated(now);
        }
        for outcome in self
            .screen
            .replies()
            .get(self.replies_seen..)
            .unwrap_or_default()
        {
            self.times.replied(*outcome == Outcome::Accepted, now);
            if let Outcome::Refused { reason } = outcome {
                *self.tally.refused.entry(reason.to_string()).or_default() += 1;
            }
        }
        self.replies_seen = self.screen.replies().len();
        Ok(true)
    }

    /// Takes messages until `done` holds for their screen.
    ///
    /// # Errors
    ///
    /// Returns a [`SimError`] if a message has a problem, the connection ends, or `limit` passes
    /// first.
    pub async fn wait_until(
        &mut self,
        done: impl Fn(&Screen) -> bool,
        limit: Duration,
    ) -> Result<(), SimError> {
        let waiting = async {
            while !done(&self.screen) {
                if !self.next().await? {
                    return Err(SimError::Ended(self.who()));
                }
            }
            Ok(())
        };
        timeout(limit, waiting)
            .await
            .map_err(|_| SimError::Timeout(format!("{} waiting", self.who())))?
    }

    /// Takes messages until none has come for `quiet`.
    ///
    /// # Errors
    ///
    /// Returns a [`SimError`] if a message has a problem or the connection ends.
    pub async fn drain(&mut self, quiet: Duration) -> Result<(), SimError> {
        while let Ok(got) = timeout(quiet, self.next()).await {
            if !got? {
                return Err(SimError::Ended(self.who()));
            }
        }
        Ok(())
    }

    /// Plays at random until the game on their screen is over: any valid answer to whatever is
    /// asked, after a while, with mishaps on the way as their style says.
    ///
    /// # Errors
    ///
    /// Returns a [`SimError`] if a message has a problem, or they're closed out of the room.
    pub async fn play(&mut self) -> Result<(), SimError> {
        let mut quiet_since = Instant::now();
        let mut due: Option<(Vec<PromptId>, Instant)> = None;
        loop {
            if self.screen.ended() {
                return Ok(());
            }
            if let Some(reason) = self.screen.closed() {
                return Err(SimError::Closed(self.who(), reason));
            }
            let prompts = self.screen.prompts();
            let ids: Vec<PromptId> = prompts.iter().map(|p| p.id.clone()).collect();
            let asked = prompts
                .iter()
                .any(|p| p.standing == Standing::Asked && p.current.is_none());
            let offered = prompts
                .iter()
                .any(|p| p.standing == Standing::Offered && volunteers(p));
            let idle = self.screen.waiting() || !(asked || offered);
            if due.as_ref().is_none_or(|(had, _)| *had != ids) {
                let think = self.style.pace.think(self.speed, &mut self.dice);
                due = Some((ids, Instant::now() + think));
            }
            let mut when = due.as_ref().map_or_else(Instant::now, |(_, at)| *at);
            if !asked {
                when = when.max(quiet_since + self.style.patience);
            }
            tokio::select! {
                biased;
                got = self.next() => {
                    quiet_since = Instant::now();
                    if !got? {
                        self.come_back().await?;
                    }
                }
                () = sleep_until(when), if !idle => {
                    due = None;
                    match self.style.trouble.roll(&mut self.dice) {
                        Some(mishap) => self.suffer(mishap).await?,
                        None => {
                            if let Some(answer) = self.dice.answer(self.screen.prompts(), !asked) {
                                self.answer(answer).await?;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Keeps their seat: plays every game the Narrator starts, and waits in the lobby between
    /// games, until they're taken out of the room or it closes. Returns why they're out.
    ///
    /// # Errors
    ///
    /// Returns a [`SimError`] if a message has a problem, or the server can't be reached.
    pub async fn stay(&mut self) -> Result<Closed, SimError> {
        loop {
            while self.screen.view().is_none() || self.screen.ended() {
                if let Some(reason) = self.screen.closed() {
                    return Ok(reason);
                }
                if !self.next().await? {
                    self.come_back().await?;
                }
            }
            match self.play().await {
                Ok(()) => {}
                Err(SimError::Closed(_, reason)) => return Ok(reason),
                Err(error) => return Err(error),
            }
        }
    }

    /// Something goes wrong with their connection.
    async fn suffer(&mut self, mishap: Mishap) -> Result<(), SimError> {
        *self.tally.mishaps.entry(format!("{mishap:?}")).or_default() += 1;
        match mishap {
            Mishap::Drop => {
                self.disconnect().await;
                self.reconnect(true).await
            }
            Mishap::Reload => {
                self.disconnect().await;
                self.reconnect(false).await
            }
            Mishap::Outage => {
                self.disconnect().await;
                tokio::time::sleep(self.style.trouble.outage).await;
                self.reconnect(true).await
            }
            Mishap::SecondTab => self.second_tab().await,
            Mishap::OldVersion => self.old_version().await,
        }
    }

    async fn disconnect(&mut self) {
        if let Some(connection) = self.connection.take() {
            let (sent, received) = connection.traffic();
            self.tally.sent_bytes += sent;
            self.tally.received_bytes += received;
            self.times.lost();
            connection.close().await;
        }
    }

    /// Their connection dropped, so they come back as the web app does: after a moment, and a
    /// little longer after each try the server sends nothing on. They give up after [`GIVE_UP`].
    async fn come_back(&mut self) -> Result<(), SimError> {
        let since = *self.lost_since.get_or_insert_with(Instant::now);
        loop {
            let wait = Pace::retry(self.tries, &mut self.dice);
            self.tries += 1;
            if since.elapsed() + wait > GIVE_UP {
                return Err(SimError::Timeout(format!("{} coming back", self.who())));
            }
            tokio::time::sleep(wait).await;
            match self.reconnect(true).await {
                Err(error) if error.is_dropped() => {}
                connected => return connected,
            }
        }
    }

    /// Connects again. With `kept`, the screen keeps what it had and says so.
    async fn reconnect(&mut self, kept: bool) -> Result<(), SimError> {
        self.disconnect().await;
        let have = self.screen.place().filter(|_| kept);
        self.screen.reconnect(kept);
        self.replies_seen = 0;
        let connection = Connection::open(&self.server, &self.admission, SCREEN_FORMAT, have);
        self.connection = Some(connection.await?);
        self.tally.connections += 1;
        Ok(())
    }

    /// Opens the room in a second tab, waits until it shows the room, and closes it. Its messages
    /// are checked like the first tab's.
    async fn second_tab(&mut self) -> Result<(), SimError> {
        let mut tab = Connection::open(&self.server, &self.admission, SCREEN_FORMAT, None).await?;
        self.tally.connections += 1;
        let mut screen = Screen::new(self.screen.role().clone());
        let shown = async {
            while screen.view().is_none() && screen.lobby().is_none() {
                let Some(text) = tab.receive().await? else {
                    return Err(SimError::Ended(format!("{}'s second tab", self.who())));
                };
                screen.take(&text).map_err(|p| self.problem(p))?;
            }
            Ok(())
        };
        let shown = timeout(SIDE_WAIT, shown).await;
        let (sent, received) = tab.traffic();
        self.tally.sent_bytes += sent;
        self.tally.received_bytes += received;
        tab.close().await;
        shown.map_err(|_| SimError::Timeout(format!("{}'s second tab", self.who())))?
    }

    /// Connects as an older version of the app, which must be told to update and nothing else.
    async fn old_version(&mut self) -> Result<(), SimError> {
        let older = SCREEN_FORMAT.saturating_sub(1);
        let mut tab = Connection::open(&self.server, &self.admission, older, None).await?;
        self.tally.connections += 1;
        let mut screen = Screen::new(self.screen.role().clone());
        let told = async {
            while let Some(text) = tab.receive().await? {
                screen.take(&text).map_err(|p| self.problem(p))?;
                if screen.view().is_some() || screen.lobby().is_some() {
                    return Err(SimError::OldVersionPlayed(self.who()));
                }
            }
            Ok(())
        };
        let told = timeout(SIDE_WAIT, told).await;
        let (sent, received) = tab.traffic();
        self.tally.sent_bytes += sent;
        self.tally.received_bytes += received;
        told.map_err(|_| SimError::Timeout(format!("{}'s old app", self.who())))??;
        if screen.must_update() == Some(Side::Screen) {
            Ok(())
        } else {
            Err(SimError::OldVersionPlayed(self.who()))
        }
    }

    /// Leaves: closes the connection, and returns what they did.
    pub async fn leave(mut self) -> (Screen, Tally) {
        self.disconnect().await;
        (self.screen, self.tally)
    }
}
