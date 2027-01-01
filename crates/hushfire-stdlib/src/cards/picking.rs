//! Who's picking cards, read back from the module's own events.

use std::collections::BTreeMap;

use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::value::Value;

use super::{CARDS_ASKED, CARDS_KEY, COUNT, SEAT, SEATS, STEP};
use crate::data::read_seats;

/// Players picking cards.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Open {
    pub(super) step: usize,
    pub(super) seats: Vec<SeatId>,
    /// What each picks from and how many, as far as the events read say.
    pub(super) offered: BTreeMap<SeatId, (Vec<Name>, usize)>,
    /// The places of the cards each picked, from 0.
    pub(super) picked: BTreeMap<SeatId, Vec<usize>>,
}

impl Open {
    /// Reads who's picking from the module's own events. `None` if nobody is.
    pub(super) fn read<'e>(events: impl Iterator<Item = (&'e Name, &'e Value)>) -> Option<Self> {
        events.fold(None, |open, (name, data)| {
            if *name == CARDS_ASKED {
                let step = data.get(&STEP).and_then(Value::as_int)?;
                return Some(Self {
                    step: usize::try_from(step).ok()?,
                    seats: read_seats(data.get(&SEATS)),
                    ..Self::default()
                });
            }
            let mut open: Self = open?;
            let seat = data.get(&SEAT).and_then(Value::as_seat);
            let list = data.get(&CARDS_KEY).and_then(Value::as_list);
            let (seat, list) = (seat, list.unwrap_or_default());
            match (name.as_str(), seat) {
                ("cards-offered", Some(seat)) => {
                    let cards = list.iter().filter_map(|c| c.as_name().cloned()).collect();
                    let count = data.get(&COUNT).and_then(Value::as_int).unwrap_or(0);
                    let count = usize::try_from(count).unwrap_or(0);
                    open.offered.insert(seat, (cards, count));
                }
                ("cards-picked", Some(seat)) => {
                    let places = list.iter().filter_map(place).collect();
                    open.picked.insert(seat, places);
                }
                // Anything that ends the step.
                ("card-played" | "cards-put" | "cards-done", _) => return None,
                _ => {}
            }
            Some(open)
        })
    }

    pub(super) fn all_picked(&self, playing: &[SeatId]) -> bool {
        let mut waits = self.seats.iter().filter(|seat| playing.contains(seat));
        waits.all(|seat| self.picked.contains_key(seat))
    }
}

/// What a prompt calls the card at a place in a hand, so that two alike can be told apart.
pub(super) fn place_name(place: usize) -> Option<Name> {
    Name::new(format!("card-{}", place + 1)).ok()
}

pub(super) fn place(name: &Value) -> Option<usize> {
    let place = name.as_name()?.as_str().strip_prefix("card-")?;
    place.parse::<usize>().ok()?.checked_sub(1)
}
