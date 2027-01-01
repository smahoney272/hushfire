//! After a correction: what players were told that no longer stands, for the Narrator to put right at the table
//! ([ADR 0178](../../../../docs/adr/0178-going-back-to-an-earlier-step.md)).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::text::Text;
use crate::engine::Game;
use crate::event::PlayerEvent;
use crate::id::{BatchIndex, SeatId};
use crate::log::{Batch, GameLog};
use crate::steps;
use crate::visibility::{Viewer, Visibility};

/// What the Narrator's corrections left to put right.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WentBack {
    /// Which correction was the last, so a screen can tell a new one.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at: BatchIndex,
    /// How many of the steps it undid could still be put back.
    pub again: u32,
    /// What was said that no longer stands, to the table and then to each seat. It gets shorter as the same things are said
    /// again.
    pub said: Vec<Withdrawn>,
}

/// Something said that no longer stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Withdrawn {
    /// Who was told. Missing when everyone was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub seat: Option<SeatId>,
    /// What, as they saw it.
    pub text: Text,
    /// The correction that undid it.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub by: BatchIndex,
}

impl Game {
    /// What the corrections in `log` left to put right, if there were any. It's for the Narrator alone.
    pub(super) fn went_back(&self, log: &GameLog) -> Option<WentBack> {
        let corrections = log.corrections();
        let at = corrections.last()?.0;
        let mut now: BTreeMap<Option<SeatId>, Vec<PlayerEvent>> = BTreeMap::new();
        for (seat, event) in log.effective().into_iter().flat_map(said) {
            now.entry(seat).or_default().push(event);
        }
        let mut gone: Vec<(Option<SeatId>, PlayerEvent, BatchIndex)> = Vec::new();
        for (by, batches) in corrections {
            for (seat, event) in batches.into_iter().flat_map(said) {
                let stands = now.get(&seat).is_some_and(|told| told.contains(&event));
                let counted = gone.iter_mut().find(|(s, e, _)| *s == seat && *e == event);
                match counted {
                    // Said twice and undone twice, it's put right once.
                    Some((_, _, last)) => *last = by,
                    None if !stands => gone.push((seat, event, by)),
                    None => {}
                }
            }
        }
        gone.sort_by_key(|(seat, _, _)| *seat);
        let said = gone.into_iter().filter_map(|(seat, event, by)| {
            let text = self.line(&event, seat)?;
            Some(Withdrawn { seat, text, by })
        });
        Some(WentBack {
            at,
            again: u32::try_from(steps::count(&steps::to_put_back(log))).unwrap_or(u32::MAX),
            said: said.collect(),
        })
    }
}

/// What a batch told each seat, and the table, that a player would remember.
fn said(batch: &Batch) -> Vec<(Option<SeatId>, PlayerEvent)> {
    let to = |event: &crate::event::Event| match event.visibility() {
        Visibility::Public => vec![None],
        Visibility::Seats(seats) => seats.into_iter().map(Some).collect(),
        Visibility::TruthOnly => Vec::new(),
    };
    let events = batch.outcomes.iter();
    let told = events.flat_map(|event| to(event).into_iter().map(move |seat| (seat, event)));
    told.filter_map(|(seat, event)| {
        let seen = event.project(seat.map_or(Viewer::Public, Viewer::Seat))?;
        let remembered = matches!(
            seen,
            PlayerEvent::Learned { .. } | PlayerEvent::Announced { .. } | PlayerEvent::GameEnded
        );
        remembered.then_some((seat, seen))
    })
    .collect()
}
