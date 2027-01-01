//! Voice in a room ([ADR 0106](../../../../../docs/adr/0106-two-tracks-each.md)): [where everyone is](places), what
//! each person's app does about it, and the [voice server](livekit).
//!
//! Everyone in voice has two tracks: one the square hears, and one for private talk. A [`Route`] is what one
//! person's app is told: which track their microphone goes to, whom to let have each, and whom to listen to.
//! LiveKit refuses a track to anyone its speaker's app hasn't named.
//!
//! A camera ([ADR 0157](../../../../../docs/adr/0157-cameras.md)) is a third track. It's for the square, or
//! for those in a side room with its owner, which everyone can see they're in.
//!
//! Visibility: a private talk changes the routes of those in it and nobody else's. Whom the square's track is for
//! doesn't turn on where anyone is, so it can't show that someone has gone.

pub mod heard;
pub mod livekit;
pub mod places;

use std::collections::{BTreeMap, BTreeSet};

use super::protocol::PersonId;
use super::protocol::voice::{Film, Mic};

/// Where someone's voice goes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Speaks {
    /// Nobody hears them.
    #[default]
    Nowhere,
    /// Everyone does.
    Square,
    /// Only these people do.
    Private(BTreeSet<PersonId>),
}

/// Someone in voice.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Place {
    /// Where their own voice goes.
    pub speaks: Speaks,
    /// Whether they can talk in the square now, as far as everyone knows. Nobody's app plays the square's track of
    /// anyone who can't, whatever their own app sends.
    pub in_square: bool,
    /// Who sees their camera, if it's on and awake.
    pub camera: Option<Film>,
}

impl Place {
    /// Who sees them. The square does only where it could hear them, as far as everyone knows, and those they're with only
    /// while they can hear them.
    fn seen(&self) -> Option<Film> {
        self.camera.filter(|film| match film {
            Film::Square => self.in_square,
            Film::Private => matches!(self.speaks, Speaks::Private(_)),
        })
    }
}

/// What one person's app does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    /// Where their microphone goes.
    pub mic: Mic,
    /// Who may have their track for the square.
    pub square: BTreeSet<PersonId>,
    /// Who may have their private track.
    pub private: BTreeSet<PersonId>,
    /// Whose tracks for the square they listen to.
    pub from_square: BTreeSet<PersonId>,
    /// Whose private tracks they listen to.
    pub from_private: BTreeSet<PersonId>,
    /// Who may have their camera's picture, if it sends.
    pub camera: Option<Film>,
    /// Whose cameras they see.
    pub from_cameras: BTreeSet<PersonId>,
}

/// Everyone's route. `may_hear` says whether the first person may hear the second at all, which a block stops.
#[must_use]
pub fn routes(
    here: &BTreeMap<PersonId, Place>,
    may_hear: impl Fn(PersonId, PersonId) -> bool,
) -> BTreeMap<PersonId, Route> {
    let may_hear = &may_hear;
    let others = |id: PersonId| here.iter().filter(move |(other, _)| **other != id);
    let to = |speaks: &Speaks, listener: PersonId| match speaks {
        Speaks::Private(with) => with.contains(&listener),
        Speaks::Nowhere | Speaks::Square => false,
    };
    let route = |id: PersonId, place: &Place| {
        let listeners = || others(id).filter(move |(o, _)| may_hear(**o, id));
        let speakers = || others(id).filter(move |(o, _)| may_hear(id, **o));
        Route {
            mic: match place.speaks {
                Speaks::Nowhere => Mic::Off,
                Speaks::Square => Mic::Square,
                Speaks::Private(_) => Mic::Private,
            },
            square: listeners().map(|(o, _)| *o).collect(),
            private: listeners()
                .filter(|(o, _)| to(&place.speaks, **o))
                .map(|(o, _)| *o)
                .collect(),
            from_square: speakers()
                .filter(|(_, speaker)| speaker.in_square)
                .map(|(o, _)| *o)
                .collect(),
            from_private: speakers()
                .filter(|(_, speaker)| to(&speaker.speaks, id))
                .map(|(o, _)| *o)
                .collect(),
            camera: place.seen(),
            from_cameras: speakers()
                .filter(|(_, speaker)| match speaker.seen() {
                    Some(Film::Square) => true,
                    Some(Film::Private) => to(&speaker.speaks, id),
                    None => false,
                })
                .map(|(o, _)| *o)
                .collect(),
        }
    };
    let all = here.iter();
    all.map(|(id, place)| (*id, route(*id, place))).collect()
}

#[cfg(test)]
mod tests {
    use proptest::collection::{btree_map, btree_set};
    use proptest::prelude::*;

    use super::*;

    fn person() -> impl Strategy<Value = PersonId> {
        (1_u16..8).prop_map(PersonId)
    }

    fn speaks() -> impl Strategy<Value = Speaks> {
        prop_oneof![
            Just(Speaks::Nowhere),
            Just(Speaks::Square),
            btree_set(person(), 0..5).prop_map(Speaks::Private),
        ]
    }

    fn everyone() -> impl Strategy<Value = BTreeMap<PersonId, Place>> {
        let film = prop_oneof![
            Just(None),
            Just(Some(Film::Square)),
            Just(Some(Film::Private))
        ];
        let place = (speaks(), any::<bool>(), film).prop_map(|(speaks, in_square, camera)| Place {
            speaks,
            in_square,
            camera,
        });
        btree_map(person(), place, 1..8)
    }

    type Blocks = BTreeSet<(PersonId, PersonId)>;

    fn blocks() -> impl Strategy<Value = Blocks> {
        btree_set((person(), person()), 0..4)
    }

    fn unblocked(blocks: &Blocks) -> impl Fn(PersonId, PersonId) -> bool + '_ {
        |a, b| !blocks.contains(&(a, b)) && !blocks.contains(&(b, a))
    }

    /// Those who hear someone in private.
    fn company(speaks: &Speaks) -> BTreeSet<PersonId> {
        match speaks {
            Speaks::Private(with) => with.clone(),
            Speaks::Nowhere | Speaks::Square => BTreeSet::new(),
        }
    }

    proptest! {
        #[test]
        fn going_somewhere_changes_nothing_for_anyone_outside(
            here in everyone(), mover in person(), to in speaks(), blocks in blocks(),
        ) {
            let before = routes(&here, unblocked(&blocks));
            let mut moved = here.clone();
            let Some(place) = moved.get_mut(&mover) else { return Ok(()) };
            let mut told = company(&place.speaks);
            told.extend(company(&to));
            told.insert(mover);
            place.speaks = to;
            let after = routes(&moved, unblocked(&blocks));
            for (id, route) in &before {
                if !told.contains(id) {
                    prop_assert_eq!(route, &after[id]);
                }
                // Nobody's square changes either, the mover's among them.
                prop_assert_eq!(&route.square, &after[id].square);
                prop_assert_eq!(&route.from_square, &after[id].from_square);
                // Nor does whom anyone sees, but for a camera that goes with its owner.
                if here[&mover].camera != Some(Film::Private) {
                    prop_assert_eq!(route.camera, after[id].camera);
                    prop_assert_eq!(&route.from_cameras, &after[id].from_cameras);
                }
            }
        }

        #[test]
        fn a_voice_goes_only_to_those_its_for(here in everyone(), blocks in blocks()) {
            let may = unblocked(&blocks);
            let all = routes(&here, &may);
            for (id, route) in &all {
                let meant = company(&here[id].speaks);
                for listener in &route.private {
                    prop_assert!(meant.contains(listener) && may(*listener, *id));
                    prop_assert!(all[listener].from_private.contains(id));
                }
                for speaker in &route.from_private {
                    prop_assert!(all[speaker].private.contains(id));
                }
                for speaker in &route.from_square {
                    prop_assert!(here[speaker].in_square && all[speaker].square.contains(id));
                }
                // A camera is seen only by those who could hear them, in the square or where they are.
                for other in &route.from_cameras {
                    let heard = match all[other].camera {
                        Some(Film::Square) => &route.from_square,
                        Some(Film::Private) => &route.from_private,
                        None => return Err(TestCaseError::fail("a camera that's off is seen")),
                    };
                    prop_assert!(heard.contains(other));
                }
                prop_assert!(route.square.iter().all(|other| may(*other, *id)));
                prop_assert!(!route.square.contains(id) && !route.private.contains(id));
                let private = matches!(here[id].speaks, Speaks::Private(_));
                prop_assert_eq!(route.mic == Mic::Private, private);
            }
        }
    }
}
