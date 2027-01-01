//! A whole game of simulated players: one opens a room as its Narrator, the others join, and they
//! play at random until the game is over.

use std::time::Duration;

use hushfire_engine::id::Name;
use tokio::task::JoinSet;
use tokio::time::{Instant, timeout};

use crate::SimError;
use crate::client::Server;
use crate::player::{Player, Style, Tally};
use crate::random::Dice;
use crate::screen::{Role, Screen, agree};
use crate::timing::Waits;
use crate::wire::{RoomRequest, Sent};

/// Names for simulated players, in the order they join.
pub const NAMES: [&str; 20] = [
    "Ash", "Bea", "Cy", "Dot", "Eve", "Fox", "Gil", "Hal", "Ivy", "Jo", "Kit", "Lux", "Max", "Ned",
    "Oak", "Pia", "Quin", "Rue", "Sol", "Tam",
];

/// How a random game is played.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// How many players, besides the Narrator.
    pub players: u16,
    /// The seed every player's choices come from. The same seed makes the same choices, though
    /// the order answers reach the server in can still differ.
    pub seed: u64,
    /// How the players and the Narrator behave.
    pub style: Style,
    /// The longest the game may take.
    pub limit: Duration,
}

/// What happened in a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The team that won.
    pub winner: Option<Name>,
    /// What everyone did, added up.
    pub tally: Tally,
    /// What the players did, without the Narrator.
    pub seats: Tally,
    /// How quickly answers were accepted and screens updated.
    pub waits: Waits,
    /// How long the game took, from the first player joining to the last screen ending.
    pub took: Duration,
    /// How long it was played for, from the start to the last screen ending.
    pub played: Duration,
}

/// Plays one game at random on `server`, and checks that every screen agrees at the end.
///
/// # Errors
///
/// Returns the first [`SimError`]: a problem with a message, a refusal to join, or the game not
/// ending in time.
pub async fn play(server: &Server, options: &Options) -> Result<Report, SimError> {
    // Boxed, so that whoever plays one doesn't have to hold a whole table.
    Box::pin(async {
        let mut table = Table::seat(server, options).await?;
        table.start().await?;
        table.finish().await
    })
    .await
}

/// A room whose players have all joined, ready to play a game.
#[derive(Debug)]
pub struct Table {
    narrator: Player,
    players: Vec<Player>,
    limit: Duration,
    began: Instant,
    started: Option<Instant>,
}

impl Table {
    /// Opens a room, and waits until every player has joined and is connected.
    ///
    /// # Errors
    ///
    /// Returns a [`SimError`] if anyone is refused, a message has a problem, or it takes longer
    /// than the game's limit.
    pub async fn seat(server: &Server, options: &Options) -> Result<Self, SimError> {
        let began = Instant::now();
        let names = NAMES
            .iter()
            .copied()
            .chain((NAMES.len()..).map(|_| ""))
            .take(usize::from(options.players));
        let names: Vec<String> = names
            .enumerate()
            .map(|(n, name)| match name {
                "" => format!("Player {}", n + 1),
                name => name.to_owned(),
            })
            .collect();
        let opened = server.open("Narrator").await?;
        let room = opened.room.clone();
        let dice = |who: usize| Dice::new(options.seed, who as u64);
        let style = &options.style;
        let narrator = Player::connect(server, opened, Role::Narrator, dice(0), style.clone());
        let mut narrator = narrator.await?;
        let mut players = Vec::new();
        for (n, name) in names.iter().enumerate() {
            let server = &server.turn(n + 1);
            let admission = server.join(&room, name).await?;
            let role = Role::Player(name.clone());
            let player = Player::connect(server, admission, role, dice(n + 1), style.clone());
            players.push(player.await?);
        }
        let everyone_here = |screen: &Screen| {
            screen.lobby().is_some_and(|lobby| {
                lobby.players.len() == names.len() && lobby.players.iter().all(|p| p.connected)
            })
        };
        narrator.wait_until(everyone_here, options.limit).await?;
        Ok(Self {
            narrator,
            players,
            limit: options.limit,
            began,
            started: None,
        })
    }

    /// The Narrator starts the game.
    ///
    /// # Errors
    ///
    /// Returns a [`SimError`] if the Narrator's connection has gone.
    pub async fn start(&mut self) -> Result<(), SimError> {
        self.started = Some(Instant::now());
        self.narrator.send(&Sent::Room(RoomRequest::Start)).await
    }

    /// Everyone plays at random until the game is over. Then every screen must agree, and the
    /// Narrator closes the room.
    ///
    /// # Errors
    ///
    /// Returns the first [`SimError`]: a problem with a message, or the game not ending in time.
    pub async fn finish(self) -> Result<Report, SimError> {
        let Self {
            narrator,
            players,
            limit,
            began,
            started,
        } = self;
        let started = started.unwrap_or_else(Instant::now);
        let playing = async {
            let mut table = JoinSet::new();
            for mut player in players.into_iter().chain([narrator]) {
                table.spawn(async move {
                    let outcome = player.play().await;
                    (player, outcome)
                });
            }
            let mut done = Vec::new();
            while let Some(joined) = table.join_next().await {
                let (player, outcome) = joined.map_err(|e| SimError::Task(e.to_string()))?;
                outcome?;
                done.push(player);
            }
            Ok::<_, SimError>(done)
        };
        let done = timeout(limit, playing)
            .await
            .map_err(|_| SimError::Timeout("the game".to_owned()))??;
        let played = started.elapsed();
        let waits = Waits::at_table(done.iter().map(Player::times));

        let mut seats = Tally::default();
        let mut screens = Vec::new();
        let mut narrator = None;
        for player in done {
            if *player.screen().role() == Role::Narrator {
                narrator = Some(player);
                continue;
            }
            let (screen, theirs) = player.leave().await;
            seats.add(&theirs);
            screens.push(screen);
        }
        let mut narrator =
            narrator.ok_or(SimError::Task("the Narrator went missing".to_owned()))?;
        let seated: Vec<&Screen> = screens.iter().collect();
        agree(narrator.screen(), &seated).map_err(|problem| SimError::Problem {
            who: "everyone".to_owned(),
            problem,
        })?;
        let winner = narrator
            .screen()
            .view()
            .and_then(|v| v.table.winner.clone());
        narrator.send(&Sent::Room(RoomRequest::Close)).await?;
        let (_, theirs) = narrator.leave().await;
        let mut tally = seats.clone();
        tally.add(&theirs);
        Ok(Report {
            winner,
            tally,
            seats,
            waits,
            took: began.elapsed(),
            played,
        })
    }
}
