//! Projections: exactly what a viewer may know (invariant 1 in `AGENTS.md`).
//!
//! A seat's projection is built only from public facts, its own [`Knowledge`](crate::layers::Knowledge)
//! and the events its visibility allows. It never contains the truth layer, the appearance layer,
//! anyone else's knowledge or the seed.
//!
//! Nothing in a projection may depend on what the viewer can't see. So what a viewer knows is
//! placed by [`ViewStep`], counted over the batches that viewer saw, never by
//! [`BatchIndex`]: a gap in batch numbers would tell a player how many
//! hidden actions happened in between.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::event::PlayerEvent;
use crate::id::{BatchIndex, Fact, SeatId, ViewStep};
use crate::layers::{Known, Subject};
use crate::log::{Batch, GameLog};
use crate::state::{GameState, PhaseStatus};
use crate::value::Value;
use crate::visibility::Viewer;

/// What one viewer may see.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Projection {
    /// A player's view.
    Seat(SeatView),
    /// The public view.
    Public(PublicView),
    /// The whole truth.
    Truth(Box<TruthView>),
}

/// A player's view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatView {
    /// Whose view this is.
    pub seat: SeatId,
    /// Where the game is. Phases are public.
    pub phase: PhaseStatus,
    /// The seats in the game.
    pub seats: Vec<SeatId>,
    /// What this seat knows: public announcements and what it was told.
    pub known: Vec<SeenKnown>,
    /// The events this seat may see, as it sees them.
    pub events: Vec<PlayerEvent>,
}

/// The public view, for spectators and anyone unseated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicView {
    /// Where the game is.
    pub phase: PhaseStatus,
    /// The seats in the game.
    pub seats: Vec<SeatId>,
    /// What was announced to everyone.
    pub known: Vec<SeenKnown>,
    /// The public events.
    pub events: Vec<PlayerEvent>,
}

/// One thing a viewer knows, placed on that viewer's own timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenKnown {
    /// What it's about.
    pub about: Subject,
    /// Which fact.
    pub fact: Fact,
    /// The value they were given, which may not be true.
    pub value: Value,
    /// When they learned it, counted over the batches they could see.
    pub step: ViewStep,
}

/// The whole truth, for the Narrator and live-truth spectators.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TruthView {
    /// The whole state.
    pub state: GameState,
    /// The effective history, inputs and outcomes.
    pub batches: Vec<Batch>,
}

/// Builds `viewer`'s projection of a game. A seat that isn't in the game gets the public view.
#[must_use]
pub fn project(log: &GameLog, state: &GameState, viewer: Viewer) -> Projection {
    let effective = log.effective();
    let events = |viewer: Viewer| -> Vec<PlayerEvent> {
        effective
            .iter()
            .flat_map(|b| b.outcomes.iter())
            .filter_map(|e| e.project(viewer))
            .collect()
    };
    match viewer {
        Viewer::Truth => Projection::Truth(Box::new(TruthView {
            state: state.clone(),
            batches: effective.into_iter().cloned().collect(),
        })),
        // A seat that left keeps its own view of what it learned.
        Viewer::Seat(seat) if state.had_seat(seat) => Projection::Seat(SeatView {
            seat,
            phase: state.phase.clone(),
            seats: state.seats.clone(),
            known: place(state.knowledge.for_seat(seat), &steps(&effective, viewer)),
            events: events(viewer),
        }),
        Viewer::Seat(_) | Viewer::Public => Projection::Public(PublicView {
            phase: state.phase.clone(),
            seats: state.seats.clone(),
            known: place(
                state.knowledge.public.clone(),
                &steps(&effective, Viewer::Public),
            ),
            events: events(Viewer::Public),
        }),
    }
}

/// Numbers the batches holding something `viewer` can see, skipping the rest.
fn steps(effective: &[&Batch], viewer: Viewer) -> BTreeMap<BatchIndex, ViewStep> {
    let mut next = ViewStep(0);
    let mut steps = BTreeMap::new();
    for batch in effective {
        if batch.outcomes.iter().any(|e| e.project(viewer).is_some()) {
            steps.insert(batch.index, next);
            next = ViewStep(next.0.saturating_add(1));
        }
    }
    steps
}

/// Places what a viewer knows on their timeline. Something is always learned in a batch the
/// viewer saw; were it not, it would take the step after the last visible batch before it, which
/// still says nothing about hidden batches.
fn place(known: Vec<Known>, steps: &BTreeMap<BatchIndex, ViewStep>) -> Vec<SeenKnown> {
    known
        .into_iter()
        .map(|k| {
            let step = match steps.get(&k.learned_at) {
                Some(step) => *step,
                None => steps
                    .range(..k.learned_at)
                    .next_back()
                    .map_or(ViewStep(0), |(_, s)| ViewStep(s.0.saturating_add(1))),
            };
            SeenKnown {
                about: k.about,
                fact: k.fact,
                value: k.value,
                step,
            }
        })
        .collect()
}
