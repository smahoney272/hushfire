//! A finished game a moment at a time, to step through it from any player's side
//! ([ADR 0153](../../../../docs/adr/0153-replays.md)).
//!
//! Like the [reveal](super::reveal), it's built from the truth and exists only once [`Event::Revealed`] is in the log. It
//! holds nothing the reveal and the public story don't: it only says when. What a player could do, how long they had and
//! why the game was paused aren't in it, as those can say who had longer to answer. What was undone isn't in it either.

use serde::{Deserialize, Serialize};

use super::ALIVE;
use super::build::told_truth;
use super::reveal::{When, look_has_words, timed};
use super::text::Text;
use super::view::{FactValue, Line, Table, ToldTruth};
use crate::engine::{Game, ReplayError};
use crate::event::Event;
use crate::id::{BatchIndex, Fact, SeatId};
use crate::input::Input;
use crate::language::store::{ROLE, TEAM};
use crate::log::GameLog;
use crate::state::GameState;
use crate::value::Value;
use crate::visibility::Viewer;

/// Something that happened, and what it changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Moment {
    /// When it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub when: Option<When>,
    /// The table as everyone then saw it, if it had changed. It has no deadlines or pauses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub table: Option<Table>,
    /// What everyone was told.
    pub lines: Vec<Line>,
    /// What players were told privately, beside the truth.
    pub told: Vec<ToldSeat>,
    /// What players did in secret.
    pub did: Vec<DidSeat>,
    /// How every seat really was, if that had changed. Missing until every role has been given out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub truth: Option<Vec<TrueSeat>>,
}

/// Something one player was told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ToldSeat {
    /// Who was told.
    pub seat: SeatId,
    /// What, beside the truth.
    pub what: ToldTruth,
}

/// Something one player did in secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DidSeat {
    /// Who did it.
    pub seat: SeatId,
    /// What, in the module's words.
    pub what: Text,
}

/// How a seat really was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TrueSeat {
    /// The seat.
    pub seat: SeatId,
    /// Whether it was alive, whatever the table had been told.
    pub alive: bool,
    /// Its role and side.
    pub facts: Vec<FactValue>,
}

impl Game {
    /// The whole game a moment at a time, or nothing until the log says that it's revealed.
    ///
    /// # Errors
    ///
    /// Returns a [`ReplayError`] if the log doesn't replay.
    pub fn moments(&self, log: &GameLog) -> Result<Option<Vec<Moment>>, ReplayError> {
        let whole = crate::engine::replay(log)?;
        if !whole.revealed {
            return Ok(None);
        }
        let mut times = timed(log).into_iter().map(|(when, _)| when);
        let mut dealt = None;
        let mut so_far = GameLog::new(log.header.seat_count, log.header.pack.clone());
        let mut state = GameState::new(log.header.seat_count);
        let mut shown = Shown::default();
        let mut moments = Vec::new();
        for batch in log.effective() {
            let when = times.by_ref().take(batch.outcomes.len()).last().flatten();
            // It has nothing of its own to show, and what it undid isn't here.
            if matches!(batch.input, Input::Rewind { .. }) {
                continue;
            }
            crate::engine::apply_outcomes(&mut state, batch)?;
            so_far.follow(batch.clone());
            // Roles are still being given out in the first phase.
            if dealt.is_none() {
                dealt.clone_from(&when);
            }
            let dealing = dealt == when;
            let mut moment = self.moment(&so_far, &state, &batch.outcomes, &mut shown, dealing);
            moment.when = when;
            if moment.has_something() {
                moments.push(moment);
            }
        }
        Ok(Some(moments))
    }

    /// What this last batch changed for anyone.
    fn moment(
        &self,
        log: &GameLog,
        state: &GameState,
        events: &[Event],
        shown: &mut Shown,
        dealing: bool,
    ) -> Moment {
        let table = Table {
            deadlines: Vec::new(),
            paused: None,
            ..self.view(log, state, Viewer::Public).table
        };
        let story = self.story(log, state, Viewer::Public);
        let lines = story.get(shown.lines..).unwrap_or_default().to_vec();
        shown.lines = story.len();
        let truth =
            (!dealing).then(|| state.seats.iter().map(|seat| truly(state, *seat)).collect());
        Moment {
            when: None,
            table: news(&mut shown.table, Some(table)),
            lines,
            told: events.iter().filter_map(told).collect(),
            did: events.iter().flat_map(|event| self.did(event)).collect(),
            truth: news(&mut shown.truth, truth),
        }
    }

    fn did(&self, event: &Event) -> Vec<DidSeat> {
        let Event::Module {
            module, name, data, ..
        } = event
        else {
            return Vec::new();
        };
        let deeds = self.modules().get(module).map(|m| m.deeds(name, data));
        let deeds = deeds.unwrap_or_default().into_iter();
        deeds.map(|(seat, what)| DidSeat { seat, what }).collect()
    }
}

/// Where something everyone saw begins in a log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Begun {
    /// The batch that began it.
    pub batch: BatchIndex,
    /// The phase, or `None` for the reveal.
    pub when: Option<When>,
}

/// The batch that began each phase so far, which everyone saw. Which batch it was is secret while the game is played, as it
/// counts what happened unseen.
#[must_use]
pub fn begun(log: &GameLog) -> Vec<Begun> {
    beginnings(log)
        .into_iter()
        .filter(|begun| begun.when.is_some())
        .collect()
}

/// The batch that began each phase, and the one that showed the reveal, which is no phase. Nothing until the log says that
/// it's revealed. A phase that picks up after another interrupted it isn't a new one.
///
/// Everyone in the game saw these happen. How long any one player had isn't in it.
///
/// # Errors
///
/// Returns a [`ReplayError`] if the log doesn't replay.
pub fn chapters(log: &GameLog) -> Result<Option<Vec<Begun>>, ReplayError> {
    if !crate::engine::replay(log)?.revealed {
        return Ok(None);
    }
    Ok(Some(beginnings(log)))
}

fn beginnings(log: &GameLog) -> Vec<Begun> {
    let mut times = timed(log).into_iter();
    let mut chapters: Vec<Begun> = Vec::new();
    for batch in log.effective() {
        for (when, event) in times.by_ref().take(batch.outcomes.len()) {
            let chapter = if matches!(event, Event::Revealed) {
                None
            } else if when.is_some() {
                when
            } else {
                continue;
            };
            if chapters.iter().all(|had| had.when != chapter) {
                chapters.push(Begun {
                    batch: batch.index,
                    when: chapter,
                });
            }
        }
    }
    chapters
}

/// What the last moment left everyone with.
#[derive(Default)]
struct Shown {
    table: Option<Table>,
    truth: Option<Vec<TrueSeat>>,
    lines: usize,
}

impl Moment {
    fn has_something(&self) -> bool {
        self.table.is_some()
            || self.truth.is_some()
            || !(self.lines.is_empty() && self.told.is_empty() && self.did.is_empty())
    }
}

/// `now` if it isn't what was there before, which it replaces.
fn news<T: Clone + PartialEq>(before: &mut Option<T>, now: Option<T>) -> Option<T> {
    if now.is_none() || *before == now {
        return None;
    }
    before.clone_from(&now);
    now
}

fn told(event: &Event) -> Option<ToldSeat> {
    let Event::Told { seat, look, .. } = event else {
        return None;
    };
    if look_has_words(look) {
        return None;
    }
    let what = told_truth(event)?;
    Some(ToldSeat { seat: *seat, what })
}

fn truly(state: &GameState, seat: SeatId) -> TrueSeat {
    let known = state.truth.seats.get(&seat);
    let fact = |fact: Fact| {
        let value = known?.get(&fact)?.into();
        Some(FactValue { fact, value })
    };
    TrueSeat {
        seat,
        alive: known.and_then(|facts| facts.get(&ALIVE)) != Some(&Value::Bool(false)),
        facts: [ROLE, TEAM]
            .into_iter()
            .map(Fact)
            .filter_map(fact)
            .collect(),
    }
}
