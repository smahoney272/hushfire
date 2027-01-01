//! How quickly simulated players answer.
//!
//! People take a few seconds to answer, and some are slower than others, so load from simulated
//! players looks like a real evening and not a burst. Tests play at once.

use std::time::Duration;

use crate::random::Dice;

/// How long players take to answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pace {
    /// The quickest an average player answers.
    pub least: Duration,
    /// The slowest an average player answers.
    pub most: Duration,
    /// How much slower than average the slowest players are, and how much quicker the quickest,
    /// as a factor from 1.
    pub spread: u32,
}

impl Pace {
    /// No waiting, for tests.
    pub const INSTANT: Self = Self {
        least: Duration::ZERO,
        most: Duration::ZERO,
        spread: 1,
    };

    /// Like people at a table: two to eight seconds, with some players twice as quick or twice as
    /// slow as others.
    pub const HUMAN: Self = Self {
        least: Duration::from_secs(2),
        most: Duration::from_secs(8),
        spread: 2,
    };

    /// Quicker than people, for filling seats while developing: one to three seconds, so a game
    /// moves on but the person testing it can follow.
    pub const QUICK: Self = Self {
        least: Duration::from_secs(1),
        most: Duration::from_secs(3),
        spread: 2,
    };

    /// How long someone waits before trying to connect again after `tries` tries that got
    /// nothing: the web app's waits of half a second, then one, two, five and ten seconds, each
    /// spread a quarter either way so a restarted server isn't met by everyone at once.
    pub fn retry(tries: usize, dice: &mut Dice) -> Duration {
        let wait = RETRIES[tries.min(RETRIES.len() - 1)];
        dice.between(wait * 3 / 4, wait * 5 / 4)
    }

    /// One player's own speed, in thousandths of the average time: from `1000 / spread` to
    /// `1000 * spread`.
    pub fn speed(&self, dice: &mut Dice) -> u32 {
        let spread = self.spread.max(1);
        let quickest = 1000 / spread;
        let slowest = 1000_u32.saturating_mul(spread);
        let range = u64::from(slowest - quickest);
        quickest.saturating_add(u32::try_from(dice.below(range + 1)).unwrap_or(0))
    }

    /// How long a player with `speed` takes over their next answer.
    pub fn think(&self, speed: u32, dice: &mut Dice) -> Duration {
        dice.between(self.least, self.most) * speed / 1000
    }
}

/// The web app's waits between tries at connecting again (`apps/web/src/room/connection.ts`).
const RETRIES: [Duration; 5] = [
    Duration::from_millis(500),
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(10),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coming_back_waits_longer_after_each_try_like_the_web_app() {
        let mut dice = Dice::new(1, 1);
        for (tries, least, most) in [
            (0, 375, 625),
            (1, 750, 1250),
            (3, 3750, 6250),
            (9, 7500, 12_500),
        ] {
            let wait = Pace::retry(tries, &mut dice);
            let range = Duration::from_millis(least)..=Duration::from_millis(most);
            assert!(range.contains(&wait), "try {tries}: {wait:?}");
        }
    }

    #[test]
    fn instant_players_never_wait() {
        let mut dice = Dice::new(1, 1);
        let speed = Pace::INSTANT.speed(&mut dice);
        assert_eq!(Pace::INSTANT.think(speed, &mut dice), Duration::ZERO);
    }

    #[test]
    fn human_players_take_seconds_and_differ() {
        let mut dice = Dice::new(1, 1);
        let speeds: Vec<u32> = (0..50).map(|_| Pace::HUMAN.speed(&mut dice)).collect();
        assert!(speeds.iter().all(|s| (500..=2000).contains(s)));
        assert!(speeds.iter().any(|s| *s < 900) && speeds.iter().any(|s| *s > 1100));
        for speed in speeds {
            let think = Pace::HUMAN.think(speed, &mut dice);
            assert!(think >= Duration::from_secs(1) && think <= Duration::from_secs(16));
        }
    }
}
