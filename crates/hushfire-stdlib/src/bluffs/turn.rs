//! A turn as the module's own events tell it.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::value::Value;

use super::coins::{COINS_COUNTED, counted};
use super::{ACTION, BY, CHALLENGE_ASKED, CLAIM, SEAT, SEATS, TARGET, TURN_OPENED};
use crate::data::read_seats;

/// What the turn waits for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Stage {
    /// An action, or a target for the one picked.
    Choosing(Option<Name>),
    /// Whether anyone challenges the last claim: the block's if there is one, or the action's.
    Challenge,
    /// Whether anyone blocks the action.
    Block,
}

/// An action as it was taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Taken {
    pub(super) action: Name,
    pub(super) target: Option<SeatId>,
    pub(super) claim: Option<Name>,
}

/// A turn that hasn't ended, as far as whoever reads the events can tell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Turn {
    pub(super) by: SeatId,
    pub(super) stage: Stage,
    pub(super) taken: Option<Taken>,
    /// Who blocked it, and what they claimed.
    pub(super) block: Option<(SeatId, Name)>,
    /// Who can answer now.
    pub(super) asked: Vec<SeatId>,
    /// Which of them have let it pass.
    pub(super) passes: BTreeSet<SeatId>,
    /// How many coins each player has, as the table was told.
    pub(super) coins: BTreeMap<SeatId, i64>,
}

impl Turn {
    /// Reads the turn from the module's own events. `None` if there's none open.
    pub(super) fn read<'e>(events: impl Iterator<Item = (&'e Name, &'e Value)>) -> Option<Self> {
        events.fold(None, |turn, (name, data)| {
            let seat = |key: &Name| data.get(key).and_then(Value::as_seat);
            let word = |key: &Name| data.get(key).and_then(Value::as_name).cloned();
            if *name == TURN_OPENED {
                return Some(Self {
                    by: seat(&BY)?,
                    stage: Stage::Choosing(None),
                    taken: None,
                    block: None,
                    asked: Vec::new(),
                    passes: BTreeSet::new(),
                    coins: BTreeMap::new(),
                });
            }
            let mut turn: Self = turn?;
            if *name == COINS_COUNTED {
                turn.coins = counted(data);
            }
            match name.as_str() {
                "action-picked" => turn.stage = Stage::Choosing(word(&ACTION)),
                "action-taken" => {
                    turn.taken = Some(Taken {
                        action: word(&ACTION)?,
                        target: seat(&TARGET),
                        claim: word(&CLAIM),
                    });
                }
                "challenge-asked" | "block-asked" => {
                    let challenge = *name == CHALLENGE_ASKED;
                    turn.stage = if challenge {
                        Stage::Challenge
                    } else {
                        Stage::Block
                    };
                    turn.asked = read_seats(data.get(&SEATS));
                    turn.passes.clear();
                }
                "let-pass" => turn.passes.extend(seat(&SEAT)),
                "action-blocked" => turn.block = Some((seat(&BY)?, word(&CLAIM)?)),
                "action-stood" | "action-stopped" | "turn-passed" => return None,
                _ => {}
            }
            Some(turn)
        })
    }

    /// Leaves out whoever isn't playing any more.
    pub(super) fn among(mut self, playing: &[SeatId]) -> Self {
        self.asked.retain(|seat| playing.contains(seat));
        self
    }

    /// The claim that can be challenged, and who made it.
    pub(super) fn claimed(&self) -> Option<(SeatId, Name)> {
        self.block
            .clone()
            .or_else(|| Some((self.by, self.taken.as_ref()?.claim.clone()?)))
    }

    pub(super) fn coins_of(&self, seat: SeatId) -> i64 {
        self.coins.get(&seat).copied().unwrap_or(0)
    }

    pub(super) fn all_passed(&self) -> bool {
        self.asked.iter().all(|seat| self.passes.contains(seat))
    }
}
