//! Who may see what.
//!
//! Every event declares a [`Visibility`], and every projection is built for a [`Viewer`]
//! (invariant 1 in `AGENTS.md`). [`Visibility::allows`] is the single check between them.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::id::SeatId;

/// Someone a projection is built for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Viewer {
    /// A player, by seat. A host sees exactly what their seat sees, or the public view if they
    /// aren't seated.
    Seat(SeatId),
    /// Anyone without a seat: spectators on the public view, an unseated host.
    Public,
    /// The whole truth: the Narrator, co-Narrators and live-truth spectators.
    Truth,
}

/// Who may see an event.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Visibility {
    /// Everyone, including spectators on the public view.
    Public,
    /// These seats, and truth viewers.
    Seats(BTreeSet<SeatId>),
    /// Truth viewers only.
    TruthOnly,
}

impl Visibility {
    /// Visible to one seat (and truth viewers).
    #[must_use]
    pub fn seat(seat: SeatId) -> Self {
        Self::Seats(BTreeSet::from([seat]))
    }

    /// Whether `viewer` may see an event with this visibility.
    #[must_use]
    pub fn allows(&self, viewer: Viewer) -> bool {
        match (self, viewer) {
            (_, Viewer::Truth) | (Self::Public, _) => true,
            (Self::Seats(seats), Viewer::Seat(seat)) => seats.contains(&seat),
            (Self::Seats(_) | Self::TruthOnly, _) => false,
        }
    }

    /// The broad class of this visibility, as modules declare it for their events.
    #[must_use]
    pub fn class(&self) -> VisibilityClass {
        match self {
            Self::Public => VisibilityClass::Public,
            Self::Seats(_) => VisibilityClass::Seats,
            Self::TruthOnly => VisibilityClass::TruthOnly,
        }
    }
}

/// The class of visibility a module declares for an event type. The engine rejects a module
/// event whose actual visibility doesn't match its declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum VisibilityClass {
    /// Always public.
    Public,
    /// Visible to particular seats, chosen per event.
    Seats,
    /// Truth viewers only.
    TruthOnly,
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: SeatId = SeatId(0);
    const B: SeatId = SeatId(1);

    #[test]
    fn public_is_seen_by_everyone() {
        for viewer in [Viewer::Seat(A), Viewer::Public, Viewer::Truth] {
            assert!(Visibility::Public.allows(viewer));
        }
    }

    #[test]
    fn seat_events_are_seen_only_by_those_seats_and_truth() {
        let v = Visibility::seat(A);
        assert!(v.allows(Viewer::Seat(A)));
        assert!(v.allows(Viewer::Truth));
        assert!(!v.allows(Viewer::Seat(B)));
        assert!(!v.allows(Viewer::Public));
    }

    #[test]
    fn truth_only_is_seen_only_by_truth() {
        assert!(Visibility::TruthOnly.allows(Viewer::Truth));
        assert!(!Visibility::TruthOnly.allows(Viewer::Seat(A)));
        assert!(!Visibility::TruthOnly.allows(Viewer::Public));
    }
}
