//! Trouble on purpose: what goes wrong with real connections, so the paths for it are exercised
//! constantly ([engine.md section 7](../../../docs/design/engine.md#7-disconnects-pauses-and-handover)).

use std::time::Duration;

use crate::random::Dice;

/// Something that goes wrong with a player's connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mishap {
    /// The connection drops, and comes straight back with what the screen had.
    Drop,
    /// The page reloads: it comes back with nothing.
    Reload,
    /// The player opens the room in a second tab, looks, and closes it.
    SecondTab,
    /// The connection is lost for a while, then comes back with what the screen had.
    Outage,
    /// A tab still running an older version of the app connects, and is told to update.
    OldVersion,
}

impl Mishap {
    /// Every kind.
    pub const ALL: [Self; 5] = [
        Self::Drop,
        Self::Reload,
        Self::SecondTab,
        Self::Outage,
        Self::OldVersion,
    ];
}

/// How often things go wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trouble {
    /// The chance, in a thousand, that something goes wrong before each answer.
    pub per_mille: u16,
    /// What can go wrong.
    pub mishaps: Vec<Mishap>,
    /// How long an outage lasts.
    pub outage: Duration,
}

impl Trouble {
    /// Nothing goes wrong.
    #[must_use]
    pub fn none() -> Self {
        Self {
            per_mille: 0,
            mishaps: Vec::new(),
            outage: Duration::ZERO,
        }
    }

    /// Anything can go wrong, before one answer in `every`.
    #[must_use]
    pub fn often(every: u16) -> Self {
        Self {
            per_mille: 1000 / every.max(1),
            mishaps: Mishap::ALL.to_vec(),
            outage: Duration::from_millis(300),
        }
    }

    /// What goes wrong before the next answer, if anything.
    pub fn roll(&self, dice: &mut Dice) -> Option<Mishap> {
        if !dice.chance(self.per_mille) {
            return None;
        }
        dice.choose(&self.mishaps).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_trouble_means_nothing_goes_wrong() {
        let mut dice = Dice::new(1, 1);
        assert!((0..100).all(|_| Trouble::none().roll(&mut dice).is_none()));
    }

    #[test]
    fn frequent_trouble_brings_every_mishap() {
        let mut dice = Dice::new(1, 1);
        let trouble = Trouble::often(1);
        let seen: std::collections::BTreeSet<Mishap> =
            (0..200).filter_map(|_| trouble.roll(&mut dice)).collect();
        assert_eq!(seen.len(), Mishap::ALL.len());
    }
}
