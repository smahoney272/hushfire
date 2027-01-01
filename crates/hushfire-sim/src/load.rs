//! Many games at once, for the load check
//! ([testing.md](../../../docs/design/testing.md#load-tests)).
//!
//! Every table is seated first, then every game starts together, so for a while all of them are
//! being played at once. What's measured here doesn't depend on how fast the machine is: the
//! players answer at a pace of their own, and what they're sent depends only on the game.

use std::time::Duration;

use tokio::task::JoinSet;
use tokio::time::Instant;

use crate::SimError;
use crate::client::Server;
use crate::game::{Options, Report, Table};
use crate::player::{Style, Tally};
use crate::timing::Waits;

/// How many games, of what size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Load {
    /// How many games are played at once.
    pub games: u16,
    /// How many players each has, besides the Narrator.
    pub players: u16,
    /// Where every player's choices come from. Each game gets its own seed from it.
    pub seed: u64,
    /// How they play.
    pub style: Style,
    /// The longest a game may take.
    pub limit: Duration,
}

/// Where a load run has got to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Every table has its players, and nothing has started.
    Seated,
    /// Every game has started.
    Started,
    /// The first game has ended. Until now, every game was being played.
    FirstEnded,
    /// Every game has ended.
    Ended,
}

/// What a load run did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Measured {
    /// Games played.
    pub games: u16,
    /// Players in each, besides the Narrator.
    pub players: u16,
    /// What everyone did, the Narrators included.
    pub tally: Tally,
    /// What the players did, without the Narrators.
    pub seats: Tally,
    /// How quickly answers were accepted and screens updated.
    pub waits: Waits,
    /// Hours of play, added up over every player: how long each was in a game.
    pub player_hours: f64,
    /// How long the run took.
    pub took: Duration,
}

impl Measured {
    /// Answers the server accepted, from everyone.
    #[must_use]
    pub fn accepted(&self) -> u64 {
        let refused: u64 = self.tally.refused.values().sum();
        self.tally.answers.saturating_sub(refused)
    }

    /// What a player is sent in an hour of play, in bytes: game traffic per player-hour.
    #[must_use]
    pub fn bytes_per_player_hour(&self) -> f64 {
        if self.player_hours > 0.0 {
            as_f64(self.seats.received_bytes) / self.player_hours
        } else {
            0.0
        }
    }

    fn add(&mut self, report: &Report) {
        self.tally.add(&report.tally);
        self.seats.add(&report.seats);
        self.waits.add(&report.waits);
        self.player_hours += report.played.as_secs_f64() / 3600.0 * f64::from(self.players);
    }
}

/// A count as a float, for averages. Counts here are far below where precision is lost.
#[expect(
    clippy::cast_precision_loss,
    reason = "counts stay far below 2^52, where precision is lost"
)]
fn as_f64(count: u64) -> f64 {
    count as f64
}

/// Plays `load.games` games at once on `server`. `stage` hears where the run has got to, so a
/// caller can measure while every game is being played.
///
/// # Errors
///
/// Returns the first [`SimError`] from any game.
pub async fn run(
    server: &Server,
    load: &Load,
    mut stage: impl FnMut(Stage),
) -> Result<Measured, SimError> {
    let began = Instant::now();
    let mut tables = Vec::new();
    for game in 0..load.games {
        let options = Options {
            players: load.players,
            seed: load.seed.wrapping_add(u64::from(game)),
            style: load.style.clone(),
            limit: load.limit,
        };
        tables.push(Table::seat(&server.turn(game.into()), &options).await?);
    }
    stage(Stage::Seated);
    for table in &mut tables {
        table.start().await?;
    }
    stage(Stage::Started);
    let mut playing = JoinSet::new();
    for table in tables {
        playing.spawn(table.finish());
    }
    let mut measured = Measured {
        games: load.games,
        players: load.players,
        ..Measured::default()
    };
    let mut first = true;
    while let Some(ended) = playing.join_next().await {
        let report = ended.map_err(|e| SimError::Task(e.to_string()))??;
        if first {
            stage(Stage::FirstEnded);
            first = false;
        }
        measured.add(&report);
    }
    stage(Stage::Ended);
    measured.took = began.elapsed();
    Ok(measured)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traffic_is_counted_per_player_per_hour_of_play() {
        let mut measured = Measured {
            games: 2,
            players: 10,
            ..Measured::default()
        };
        let report = |bytes: u64, minutes: u64| Report {
            winner: None,
            tally: Tally::default(),
            seats: Tally {
                received_bytes: bytes,
                ..Tally::default()
            },
            waits: Waits::default(),
            took: Duration::from_mins(minutes),
            played: Duration::from_mins(minutes),
        };
        // Ten players for half an hour, and ten for an hour and a half: twenty player-hours.
        measured.add(&report(6_000_000, 30));
        measured.add(&report(14_000_000, 90));
        assert!((measured.player_hours - 20.0).abs() < 1e-9);
        assert!((measured.bytes_per_player_hour() - 1_000_000.0).abs() < 1e-3);
    }

    #[test]
    fn refused_answers_dont_count_as_actions() {
        let mut tally = Tally {
            answers: 10,
            ..Tally::default()
        };
        tally.refused.insert("not-now".to_owned(), 3);
        let measured = Measured {
            tally,
            ..Measured::default()
        };
        assert_eq!(measured.accepted(), 7);
    }
}
