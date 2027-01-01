//! Updates: when a viewer is sent something, and how it's numbered.
//!
//! A viewer is sent a view only when something changed for them. A message with nothing new would
//! say that something hidden had happened, and so would a gap in a count shared by everyone. So
//! each viewer has a [`Feed`] with a count of their own.
//!
//! When a correction changes lines a viewer already had, they get a new edition with every line.
//! A viewer whose view and lines are unchanged is sent nothing, so a correction isn't given away.

use std::collections::BTreeMap;

use super::SCREEN_FORMAT;
use super::message::{Place, ViewUpdate};
use super::view::{Line, View};
use crate::engine::Authority;
use crate::visibility::Viewer;

/// One viewer's updates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feed {
    place: Place,
    view: View,
    lines: Vec<Line>,
    /// How many lines the viewer had after each step of this edition, from step `first`.
    lines_at: Vec<usize>,
    /// The first step `lines_at` counts. The authority's own feeds start at 0. A copy that
    /// [`follow`](Self::follow)s one from part way through starts later.
    first: u32,
}

/// Why an update can't follow on from a copy of a feed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FollowError {
    /// It carries on from a step the copy doesn't have, so something was missed. The copy needs
    /// the whole story again.
    #[error("the update carries on from step {got} of a story at step {had}")]
    Gap {
        /// The copy's step.
        had: u32,
        /// The update's step.
        got: u32,
    },
    /// It carries on a story with other lines than the copy has.
    #[error("the update starts after line {before} of a story with {had} lines")]
    Lines {
        /// How many lines the copy has.
        had: usize,
        /// How many lines the update says come before its own.
        before: u32,
    },
}

impl Feed {
    /// Starts a viewer's feed. `edition` is a random value from the authority.
    #[must_use]
    pub fn new(edition: u32, view: View, lines: Vec<Line>) -> Self {
        Self {
            place: Place { edition, step: 0 },
            view,
            lines_at: vec![lines.len()],
            lines,
            first: 0,
        }
    }

    /// Starts a copy of someone else's feed from an update that has the whole story, such as a
    /// relay keeps for a screen it passes updates on to. A copy can catch screens up as the feed
    /// itself would, from the step it started at.
    ///
    /// # Errors
    ///
    /// Returns a [`FollowError`] if the update doesn't have the whole story.
    pub fn copy(update: &ViewUpdate) -> Result<Self, FollowError> {
        if update.lines_before != 0 {
            return Err(FollowError::Lines {
                had: 0,
                before: update.lines_before,
            });
        }
        Ok(Self {
            place: update.place,
            view: update.view.clone(),
            lines_at: vec![update.lines.len()],
            lines: update.lines.clone(),
            first: update.place.step,
        })
    }

    /// Takes the next update the feed this is a copy of sent. One that starts a new edition
    /// replaces the copy.
    ///
    /// # Errors
    ///
    /// Returns a [`FollowError`], and leaves the copy as it was, if the update doesn't follow on
    /// from it. The copy then needs an update with the whole story.
    pub fn follow(&mut self, update: &ViewUpdate) -> Result<(), FollowError> {
        if update.place.edition != self.place.edition {
            *self = Self::copy(update)?;
            return Ok(());
        }
        let had = self.place.step;
        if update.place.step != had.saturating_add(1) {
            return Err(FollowError::Gap {
                had,
                got: update.place.step,
            });
        }
        let before = usize::try_from(update.lines_before).unwrap_or(usize::MAX);
        if before != self.lines.len() {
            return Err(FollowError::Lines {
                had: self.lines.len(),
                before: update.lines_before,
            });
        }
        self.place = update.place;
        self.view = update.view.clone();
        self.lines.extend(update.lines.iter().cloned());
        self.lines_at.push(self.lines.len());
        Ok(())
    }

    /// Where the viewer is.
    #[must_use]
    pub fn place(&self) -> Place {
        self.place
    }

    /// Takes the viewer's view and whole story as they now stand, and returns what to send, or
    /// `None` if nothing changed for them.
    ///
    /// `edition` is a fresh random value from the authority, used only if lines the viewer
    /// already had have changed.
    pub fn update(&mut self, edition: u32, view: View, lines: Vec<Line>) -> Option<ViewUpdate> {
        if !lines.starts_with(&self.lines) {
            // A new edition has to differ from the old one, or a reconnecting screen would keep
            // lines that were replaced.
            let edition = if edition == self.place.edition {
                edition.wrapping_add(1)
            } else {
                edition
            };
            *self = Self::new(edition, view, lines);
            return Some(self.after(0));
        }
        if view == self.view && lines.len() == self.lines.len() {
            return None;
        }
        let before = self.lines.len();
        self.place.step = self.place.step.saturating_add(1);
        self.view = view;
        self.lines = lines;
        self.lines_at.push(self.lines.len());
        Some(self.after(before))
    }

    /// What a screen that has `have` needs to catch up: the whole view and the lines it missed.
    /// A screen with nothing, or with another edition, gets every line.
    #[must_use]
    pub fn catch_up(&self, have: Option<Place>) -> ViewUpdate {
        let before = have
            .filter(|h| h.edition == self.place.edition)
            .and_then(|h| h.step.checked_sub(self.first))
            .and_then(|step| usize::try_from(step).ok())
            .and_then(|step| self.lines_at.get(step))
            .copied()
            .unwrap_or(0);
        self.after(before)
    }

    /// The view, with the story after its first `before` lines.
    fn after(&self, before: usize) -> ViewUpdate {
        ViewUpdate {
            format: SCREEN_FORMAT,
            place: self.place,
            view: self.view.clone(),
            lines_before: u32::try_from(before).unwrap_or(u32::MAX),
            lines: self.lines.get(before..).unwrap_or_default().to_vec(),
            texts: BTreeMap::new(),
        }
    }
}

/// The feeds of everyone watching one game.
///
/// The authority keeps one beside its game, and sends what [`update`](Self::update) returns after
/// each input. It isn't saved: after a restart every viewer gets a new edition.
#[derive(Debug, Clone, Default)]
pub struct Feeds(BTreeMap<Viewer, Feed>);

impl Feeds {
    /// Nobody watching yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a viewer, or takes one back who already has `have`, and returns what to send them.
    /// `edition` is a random value, used if they're new.
    pub fn join(
        &mut self,
        authority: &Authority<'_>,
        viewer: Viewer,
        have: Option<Place>,
        edition: u32,
    ) -> ViewUpdate {
        self.join_as(viewer, have, edition, |viewer| {
            (authority.view(viewer), authority.story(viewer))
        })
    }

    /// Adds a viewer as [`join`](Self::join) does, where `sees` gives a viewer's view and story.
    pub fn join_as(
        &mut self,
        viewer: Viewer,
        have: Option<Place>,
        edition: u32,
        sees: impl FnOnce(Viewer) -> (View, Vec<Line>),
    ) -> ViewUpdate {
        let feed = self.0.entry(viewer).or_insert_with(|| {
            let (view, story) = sees(viewer);
            Feed::new(edition, view, story)
        });
        feed.catch_up(have)
    }

    /// What to send to whom now. Viewers for whom nothing changed aren't in the list.
    ///
    /// `edition` gives a random value each time it's called.
    pub fn update(
        &mut self,
        authority: &Authority<'_>,
        edition: impl FnMut() -> u32,
    ) -> Vec<(Viewer, ViewUpdate)> {
        self.update_as(edition, |viewer| {
            (authority.view(viewer), authority.story(viewer))
        })
    }

    /// What to send as [`update`](Self::update) does, where `sees` gives a viewer's view and story.
    pub fn update_as(
        &mut self,
        mut edition: impl FnMut() -> u32,
        sees: impl Fn(Viewer) -> (View, Vec<Line>),
    ) -> Vec<(Viewer, ViewUpdate)> {
        self.0
            .iter_mut()
            .filter_map(|(viewer, feed)| {
                let (view, story) = sees(*viewer);
                Some((*viewer, feed.update(edition(), view, story)?))
            })
            .collect()
    }
}
