//! How long an answer takes to reach everyone's screens
//! ([testing.md](../../../docs/design/testing.md#load-tests)).
//!
//! Each simulated person notes when they sent an answer, when it was accepted, and when their screen
//! was updated. They all run in one process, so their clocks agree, and once a game is over an update
//! on one screen can be matched with an answer from another.

use std::collections::VecDeque;
use std::fmt;
use std::time::Duration;

use tokio::time::Instant;

/// The server answers a player and updates everyone at the same moment, so an update that comes further
/// than this from every reply was for something else, such as time running out.
const TOGETHER: Duration = Duration::from_millis(100);

/// An answer the server accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Answered {
    sent: Instant,
    accepted: Instant,
}

/// When one person's answers went out, and when their screen was updated.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Times {
    /// Sent, with no reply yet. The server replies in the order it was asked.
    waiting: VecDeque<Instant>,
    accepted: Vec<Answered>,
    updated: Vec<Instant>,
    /// When their connection went, and when the server was next heard from.
    gone: Vec<(Instant, Instant)>,
}

impl Times {
    /// They sent an answer.
    pub fn sent(&mut self, at: Instant) {
        self.waiting.push_back(at);
    }

    /// The server replied to their oldest answer without one.
    pub fn replied(&mut self, accepted: bool, at: Instant) {
        if let Some(sent) = self.waiting.pop_front()
            && accepted
        {
            self.accepted.push(Answered { sent, accepted: at });
        }
    }

    /// Their screen was updated.
    pub fn updated(&mut self, at: Instant) {
        self.updated.push(at);
    }

    /// The server was heard from again, after their connection went at `lost`.
    pub fn back(&mut self, lost: Instant, at: Instant) {
        self.gone.push((lost, at));
    }

    /// Their connection went, so what they were waiting for won't come.
    pub fn lost(&mut self) {
        self.waiting.clear();
    }
}

/// How quickly a game, or many, answered and updated.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Waits {
    /// From sending an answer to hearing it was accepted.
    pub replies: Vec<Duration>,
    /// From an answer being sent to each screen it changed being updated.
    pub updates: Vec<Duration>,
    /// Updates that came with no answer, such as when time ran out.
    pub unasked: u64,
    /// From a connection going to that person being back.
    pub returns: Vec<Duration>,
}

impl Waits {
    /// Works them out for one table.
    pub fn at_table<'a>(everyone: impl IntoIterator<Item = &'a Times> + Clone) -> Self {
        let mut answers: Vec<Answered> = everyone
            .clone()
            .into_iter()
            .flat_map(|times| times.accepted.iter().copied())
            .collect();
        answers.sort_unstable_by_key(|answer| answer.accepted);
        let mut waits = Self {
            replies: answers
                .iter()
                .map(|a| a.accepted.duration_since(a.sent))
                .collect(),
            ..Self::default()
        };
        waits.returns = everyone
            .clone()
            .into_iter()
            .flat_map(|times| &times.gone)
            .map(|(lost, back)| back.duration_since(*lost))
            .collect();
        for at in everyone.into_iter().flat_map(|times| &times.updated) {
            match behind(&answers, *at) {
                Some(answer) => waits.updates.push(at.duration_since(answer.sent)),
                None => waits.unasked += 1,
            }
        }
        waits
    }

    /// Adds another table's.
    pub fn add(&mut self, other: &Self) {
        self.replies.extend_from_slice(&other.replies);
        self.updates.extend_from_slice(&other.updates);
        self.unasked += other.unasked;
        self.returns.extend_from_slice(&other.returns);
    }
}

/// The answer that caused an update: the one whose reply came closest to it, if it was close enough.
fn behind(answers: &[Answered], at: Instant) -> Option<Answered> {
    let after = answers.partition_point(|answer| answer.accepted < at);
    let apart = |answer: &Answered| {
        let later = at.saturating_duration_since(answer.accepted);
        later.max(answer.accepted.saturating_duration_since(at))
    };
    [after.checked_sub(1), Some(after)]
        .into_iter()
        .flatten()
        .filter_map(|n| answers.get(n).copied())
        .filter(|answer| answer.sent <= at && apart(answer) <= TOGETHER)
        .min_by_key(apart)
}

/// The time that `percent` of `times` were within, or nothing if there are none.
#[must_use]
pub fn within(times: &[Duration], percent: usize) -> Option<Duration> {
    let mut times = times.to_vec();
    times.sort_unstable();
    let rank = (times.len() * percent.min(100)).div_ceil(100);
    times.get(rank.saturating_sub(1)).copied()
}

impl fmt::Display for Waits {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (what, times) in [
            ("replies", &self.replies),
            ("screens updated", &self.updates),
            ("people back", &self.returns),
        ] {
            if times.is_empty() {
                continue;
            }
            let at = |percent| within(times, percent).unwrap_or_default();
            writeln!(
                f,
                "{:>8} {what}: half within {:.1?}, 95% within {:.1?}, 99% within {:.1?}, all within {:.1?}",
                times.len(),
                at(50),
                at(95),
                at(99),
                at(100),
            )?;
        }
        writeln!(f, "{:>8} updates came with no answer", self.unasked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn an_update_is_timed_from_the_answer_that_caused_it_whoever_sent_it() {
        let began = Instant::now();
        let mut ana = Times::default();
        ana.sent(began);
        ana.replied(true, began + ms(40));
        ana.updated(began + ms(41));
        let mut ben = Times::default();
        // Sent before Ana's update reached Ben, and accepted much later.
        ben.sent(began + ms(30));
        ben.updated(began + ms(45));
        ben.replied(true, began + ms(900));
        ben.updated(began + ms(901));
        let waits = Waits::at_table([&ana, &ben]);
        assert_eq!(waits.replies, [ms(40), ms(870)]);
        assert_eq!(waits.updates, [ms(41), ms(45), ms(871)]);
        assert_eq!(waits.unasked, 0);
    }

    #[test]
    fn an_update_no_answer_caused_isnt_timed() {
        let began = Instant::now();
        let mut ana = Times::default();
        ana.sent(began);
        ana.replied(true, began + ms(5));
        // Time ran out.
        ana.updated(began + ms(3_000));
        let waits = Waits::at_table([&ana]);
        assert_eq!((waits.updates.len(), waits.unasked), (0, 1));
    }

    #[test]
    fn answers_refused_or_lost_with_the_connection_arent_timed() {
        let began = Instant::now();
        let mut ana = Times::default();
        ana.sent(began);
        ana.replied(false, began + ms(5));
        ana.sent(began + ms(10));
        ana.lost();
        ana.sent(began + ms(500));
        ana.replied(true, began + ms(507));
        assert_eq!(Waits::at_table([&ana]).replies, [ms(7)]);
    }

    #[test]
    fn a_share_of_the_times_is_within_the_one_at_its_place() {
        let times: Vec<Duration> = (1..=20).rev().map(ms).collect();
        assert_eq!(within(&times, 50), Some(ms(10)));
        assert_eq!(within(&times, 95), Some(ms(19)));
        assert_eq!(within(&times, 100), Some(ms(20)));
        assert_eq!(within(&[], 95), None);
    }
}
