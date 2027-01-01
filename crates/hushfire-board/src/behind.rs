//! A game as it stood a while ago, for people who watch on a delay
//! ([ADR 0166](../../../docs/adr/0166-seeing-more-than-the-table.md)).
//!
//! It's read from the log up to then, and never from the game as it is now with a timer on top, so nothing newer can
//! be in it.

use crate::board::{Board, BoardError, Saved};

impl Saved {
    /// How many batches had been accepted by a time, in seconds since 1970. If the clock ever went back, whatever came
    /// after a later one waits for it.
    #[must_use]
    pub fn batches_by(&self, then: u32) -> usize {
        self.batches().take_while(|(_, at)| *at <= then).count()
    }

    /// When the batch after the first `batches` was accepted, if there is one.
    #[must_use]
    pub fn next_at(&self, batches: usize) -> Option<u32> {
        self.batches().nth(batches).map(|(_, at)| at)
    }
}

impl Board {
    /// The game as it stood after its first `batches`, or `None` if it hadn't begun by then.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if the log doesn't replay, which only a fault in the engine causes.
    pub fn after(&self, batches: usize) -> Result<Option<Self>, BoardError> {
        if batches == 0 {
            return Ok(None);
        }
        let saved = self.saved();
        let mut then = saved.before_it_all();
        for (batch, at) in saved.batches().take(batches) {
            then.push(batch.clone(), at)?;
        }
        let first = u64::try_from(batches).unwrap_or(u64::MAX);
        for (id, kept) in saved.texts().filter(|(_, kept)| kept.batch.0 < first) {
            then.keep(id, kept.clone());
        }
        Self::resume(then).map(Some)
    }
}
