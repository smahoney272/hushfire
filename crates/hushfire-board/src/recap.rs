//! Looking back on a game that's over ([ADR 0152](../../../docs/adr/0152-recaps.md)).
//!
//! Visibility: it's the public view, once the game's reveal has shown everyone what was hidden. What the reveal leaves out,
//! such as a player's extra time and what the Narrator noted about them, isn't in it either.

use hushfire_engine::id::BatchIndex;
use hushfire_engine::screen::feed::Feeds;
use hushfire_engine::screen::message::ViewUpdate;
use hushfire_engine::screen::moments::{Begun, Moment, chapters};
use hushfire_engine::screen::reveal::When;
use hushfire_engine::visibility::Viewer;

use crate::board::{Board, BoardError};

/// Something to mark in a video of a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    /// The phase that began, or `None` for the reveal.
    pub when: Option<When>,
    /// When it did, in seconds since 1970.
    pub at: u32,
}

impl Board {
    /// The whole game as anyone may see it once its reveal has been shown, and `None` until then.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if the game can't be replayed.
    pub fn recap(&self) -> Result<Option<ViewUpdate>, BoardError> {
        let now = self.authority()?;
        if !now.state().revealed {
            return Ok(None);
        }
        Ok(Some(Feeds::new().join(&now, Viewer::Public, None, 0)))
    }

    /// The whole game a moment at a time, to step through it from any player's side once its reveal has been shown, and
    /// `None` until then ([ADR 0153](../../../docs/adr/0153-replays.md)).
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if the game can't be replayed.
    pub fn moments(&self) -> Result<Option<Vec<Moment>>, BoardError> {
        Ok(self.game.moments(&self.saved().log)?)
    }

    /// When each phase began and the reveal was shown, in seconds since 1970, once it has been, and `None` until then
    /// ([ADR 0167](../../../docs/adr/0167-more-for-a-show.md)).
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if the game can't be replayed.
    pub fn chapters(&self) -> Result<Option<Vec<Chapter>>, BoardError> {
        let saved = self.saved();
        let times: Vec<u32> = saved.batches().map(|(_, at)| at).collect();
        let at = |index: BatchIndex| {
            let index = usize::try_from(index.0).ok()?;
            times.get(index).copied()
        };
        let found = chapters(&saved.log)?.map(|all| {
            let all = all.into_iter();
            all.filter_map(|Begun { batch, when }| {
                Some(Chapter {
                    when,
                    at: at(batch)?,
                })
            })
            .collect()
        });
        Ok(found)
    }

    /// The game as text to look back on later, with nothing anyone wrote.
    ///
    /// # Errors
    ///
    /// Returns a [`BoardError`] if it can't be written.
    pub fn without_words(&self) -> Result<String, BoardError> {
        let mut wordless = self.saved().clone();
        wordless.texts.clear();
        Ok(serde_json::to_string(&wordless)?)
    }
}
