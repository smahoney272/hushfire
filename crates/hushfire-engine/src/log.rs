//! The game log: the record of a game ([ADR 0006](../../../docs/adr/0006-game-log.md)).
//!
//! The log is a list of [`Batch`]es. Each holds one accepted [`Input`] and the outcome events the
//! engine produced from it, with the engine version and authority that produced them. Entries are
//! only ever added. A correction appends an [`Input::Rewind`], which marks earlier batches as
//! replaced without removing them.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::event::Event;
use crate::id::{AuthorityEpoch, BatchIndex, EngineVersion, PackFingerprint};
use crate::input::Input;

/// The current log format version.
pub const LOG_FORMAT: u32 = 1;

/// What a log is about. It holds no seed: that stays with the authority until the game ends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogHeader {
    /// The log format version, [`LOG_FORMAT`] for logs this engine writes.
    pub format: u32,
    /// How many seats the game has.
    pub seat_count: u16,
    /// The compiled pack the game is pinned to, once packs exist.
    pub pack: Option<PackFingerprint>,
}

/// One accepted input and the outcomes it produced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Batch {
    /// Its position in the log.
    pub index: BatchIndex,
    /// The authority that accepted it.
    pub authority: AuthorityEpoch,
    /// The engine version that produced the outcomes.
    pub engine: EngineVersion,
    /// What was accepted.
    pub input: Input,
    /// The events the engine produced from it.
    pub outcomes: Vec<Event>,
}

/// Why a batch can't be appended.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LogError {
    /// The batch's index isn't the next one.
    #[error("expected batch {expected:?}, got {got:?}")]
    OutOfOrder {
        /// The next index.
        expected: BatchIndex,
        /// The index given.
        got: BatchIndex,
    },
    /// The batch comes from an authority older than one already in the log. A replaced device is
    /// read-only ([ADR 0012](../../../docs/adr/0012-game-authority.md)).
    #[error("authority {got:?} has been replaced by {current:?}")]
    StaleAuthority {
        /// The newest authority in the log.
        current: AuthorityEpoch,
        /// The authority given.
        got: AuthorityEpoch,
    },
    /// A rewind names a batch that doesn't exist, is already replaced, or is itself a rewind.
    #[error("can't rewind to batch {0:?}")]
    BadRewind(BatchIndex),
}

/// The append-only record of a game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameLog {
    /// What the log is about.
    pub header: LogHeader,
    batches: Vec<Batch>,
}

impl GameLog {
    /// An empty log for a game with `seat_count` seats.
    #[must_use]
    pub fn new(seat_count: u16, pack: Option<PackFingerprint>) -> Self {
        Self {
            header: LogHeader {
                format: LOG_FORMAT,
                seat_count,
                pack,
            },
            batches: Vec::new(),
        }
    }

    /// Every batch, replaced ones included, in order.
    #[must_use]
    pub fn batches(&self) -> &[Batch] {
        &self.batches
    }

    /// The index the next batch must have.
    #[must_use]
    pub fn next_index(&self) -> BatchIndex {
        BatchIndex(self.batches.len() as u64)
    }

    /// The newest authority in the log, if any batch has been written.
    #[must_use]
    pub fn authority(&self) -> Option<AuthorityEpoch> {
        self.batches.last().map(|b| b.authority)
    }

    /// Appends a batch.
    ///
    /// # Errors
    ///
    /// Returns a [`LogError`] if the batch is out of order, from a replaced authority, or rewinds
    /// to a batch that can't be rewound to. The log is unchanged.
    pub fn push(&mut self, batch: Batch) -> Result<(), LogError> {
        let expected = self.next_index();
        if batch.index != expected {
            return Err(LogError::OutOfOrder {
                expected,
                got: batch.index,
            });
        }
        if let Some(current) = self.authority()
            && batch.authority < current
        {
            return Err(LogError::StaleAuthority {
                current,
                got: batch.authority,
            });
        }
        if let Input::Rewind { to, .. } = batch.input
            && !self.can_rewind_to(to)
        {
            return Err(LogError::BadRewind(to));
        }
        self.batches.push(batch);
        Ok(())
    }

    /// Adds a batch that already stood in another log of the same game, whatever its index, to build up the game as it
    /// went without what was undone.
    pub(crate) fn follow(&mut self, batch: Batch) {
        self.batches.push(batch);
    }

    /// Whether a rewind may name `to`: a batch in the effective history that isn't itself a
    /// rewind. Undoing a correction is done by correcting again, not by rewinding to it.
    #[must_use]
    pub fn can_rewind_to(&self, to: BatchIndex) -> bool {
        let Ok(position) = usize::try_from(to.0) else {
            return false;
        };
        match self.batches.get(position) {
            Some(batch) => {
                !matches!(batch.input, Input::Rewind { .. }) && !self.replaced().contains(&to)
            }
            None => false,
        }
    }

    /// The indexes of every batch a later rewind replaced.
    #[must_use]
    pub fn replaced(&self) -> BTreeSet<BatchIndex> {
        Self::replaced_in(&self.batches)
    }

    fn replaced_in(batches: &[Batch]) -> BTreeSet<BatchIndex> {
        let mut replaced = BTreeSet::new();
        for batch in batches {
            if let Input::Rewind { to, .. } = batch.input
                && !replaced.contains(&batch.index)
            {
                replaced.extend((to.0..batch.index.0).map(BatchIndex));
            }
        }
        replaced
    }

    /// Those of the first `batches` of a log that no other of them replaced.
    pub(crate) fn standing(batches: &[Batch]) -> Vec<&Batch> {
        let replaced = Self::replaced_in(batches);
        batches
            .iter()
            .filter(|batch| !replaced.contains(&batch.index))
            .collect()
    }

    /// Every rewind, with the batches that stood until it, oldest first.
    pub(crate) fn corrections(&self) -> Vec<(BatchIndex, Vec<&Batch>)> {
        let mut gone = BTreeSet::new();
        let mut corrections = Vec::new();
        for (at, batch) in self.batches.iter().enumerate() {
            let Input::Rewind { to, .. } = batch.input else {
                continue;
            };
            let before = self.batches.get(..at).unwrap_or_default().iter();
            let undone = before.filter(|b| b.index >= to && !gone.contains(&b.index));
            let undone: Vec<&Batch> = undone.collect();
            gone.extend(undone.iter().map(|b| b.index));
            corrections.push((batch.index, undone));
        }
        corrections
    }

    /// Every event of the effective history, oldest first.
    #[must_use]
    pub fn history(&self) -> Vec<Event> {
        self.effective()
            .into_iter()
            .flat_map(|batch| batch.outcomes.iter().cloned())
            .collect()
    }

    /// The batches that make up the game as it now stands: every batch not replaced by a rewind,
    /// in order. Rewind batches themselves are included, so the correction stays on record.
    #[must_use]
    pub fn effective(&self) -> Vec<&Batch> {
        Self::standing(&self.batches)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Actor;

    fn rewind(to: BatchIndex) -> Input {
        Input::Rewind {
            by: Actor::Facilitator,
            to,
        }
    }

    fn batch(index: u64, input: Input) -> Batch {
        Batch {
            index: BatchIndex(index),
            authority: AuthorityEpoch(0),
            engine: EngineVersion::current(),
            input,
            outcomes: vec![],
        }
    }

    fn indexes(log: &GameLog) -> Vec<u64> {
        log.effective().iter().map(|b| b.index.0).collect()
    }

    #[test]
    fn batches_must_come_in_order() {
        let mut log = GameLog::new(3, None);
        log.push(batch(0, Input::Start)).unwrap();
        assert_eq!(
            log.push(batch(2, Input::Start)),
            Err(LogError::OutOfOrder {
                expected: BatchIndex(1),
                got: BatchIndex(2)
            })
        );
        assert_eq!(log.batches().len(), 1);
    }

    #[test]
    fn a_replaced_authority_cannot_write() {
        let mut log = GameLog::new(3, None);
        let mut first = batch(0, Input::Start);
        first.authority = AuthorityEpoch(2);
        log.push(first).unwrap();
        assert_eq!(
            log.push(batch(1, Input::Start)),
            Err(LogError::StaleAuthority {
                current: AuthorityEpoch(2),
                got: AuthorityEpoch(0)
            })
        );
    }

    #[test]
    fn a_rewind_marks_batches_replaced_and_keeps_them() {
        let mut log = GameLog::new(3, None);
        for i in 0..4 {
            log.push(batch(i, Input::Start)).unwrap();
        }
        log.push(batch(4, rewind(BatchIndex(2)))).unwrap();
        log.push(batch(5, Input::Start)).unwrap();
        assert_eq!(log.batches().len(), 6, "nothing is deleted");
        assert_eq!(indexes(&log), vec![0, 1, 4, 5]);

        // A second rewind reaching back past the first replaces the first rewind too.
        log.push(batch(6, rewind(BatchIndex(1)))).unwrap();
        assert_eq!(indexes(&log), vec![0, 6]);
    }

    #[test]
    fn rewinds_must_name_an_existing_effective_batch() {
        let mut log = GameLog::new(3, None);
        for i in 0..3 {
            log.push(batch(i, Input::Start)).unwrap();
        }
        assert_eq!(
            log.push(batch(3, rewind(BatchIndex(3)))),
            Err(LogError::BadRewind(BatchIndex(3)))
        );
        log.push(batch(3, rewind(BatchIndex(1)))).unwrap();
        assert_eq!(
            log.push(batch(4, rewind(BatchIndex(2)))),
            Err(LogError::BadRewind(BatchIndex(2))),
            "already replaced"
        );
        assert_eq!(
            log.push(batch(4, rewind(BatchIndex(3)))),
            Err(LogError::BadRewind(BatchIndex(3))),
            "a rewind itself"
        );
    }
}
