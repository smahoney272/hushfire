//! Actions waiting for an answer, from another seat or the Narrator.

use std::collections::BTreeSet;

use hushfire_engine::event::Event;
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::language::run::{Choices, Prompt as LangPrompt};
use hushfire_engine::layers::Subject;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::data::{map, set_game};
use crate::night::{
    Question, ask_value, choices_value, fits, offers_seats, option_value, question_value,
    read_choices, read_question,
};

use super::{
    ABILITY, ANSWERS, ASK, ASKED, BY, CHOICE, DAY_ASKED, PENDING, PUBLIC, QUESTION, SEAT, TOLD,
    module_event,
};

/// An action under way: who used it, with what, and the answers it has had from others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Pending {
    pub(super) by: SeatId,
    pub(super) ability: Name,
    pub(super) choice: Value,
    pub(super) public: bool,
    /// What other seats and the Narrator have answered so far.
    pub(super) answers: Choices,
}

/// An action waiting for an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Waiting {
    pub(super) action: Pending,
    /// Who it's waiting for: a seat, or `None` for the Narrator.
    pub(super) asked: Option<SeatId>,
    pub(super) question: Question,
    /// What it asks, as [`DAY_ASKED`] carries it.
    pub(super) ask: Value,
    /// Whether the seat asked has been asked yet. A seat is asked one thing at a time.
    pub(super) told: bool,
}

impl Waiting {
    fn to_value(&self) -> Value {
        let a = &self.action;
        map([
            (BY, Value::Seat(a.by)),
            (ABILITY, Value::Name(a.ability.clone())),
            (CHOICE, a.choice.clone()),
            (PUBLIC, Value::Bool(a.public)),
            (ANSWERS, choices_value(&a.answers)),
            (ASKED, self.asked.map_or(Value::Unit, Value::Seat)),
            (QUESTION, question_value(&self.question)),
            (ASK, self.ask.clone()),
            (TOLD, Value::Bool(self.told)),
        ])
    }

    fn from_value(v: &Value) -> Option<Self> {
        Some(Self {
            action: Pending {
                by: v.get(&BY)?.as_seat()?,
                ability: v.get(&ABILITY)?.as_name()?.clone(),
                choice: v.get(&CHOICE)?.clone(),
                public: v.get(&PUBLIC)?.as_bool()?,
                answers: read_choices(v.get(&ANSWERS)?)?,
            },
            asked: v.get(&ASKED)?.as_seat(),
            question: read_question(v.get(&QUESTION)?)?,
            ask: v.get(&ASK)?.clone(),
            told: v.get(&TOLD)?.as_bool()?,
        })
    }
}

/// The actions waiting for answers, in the order they began to wait.
pub(super) fn waiting(state: &GameState) -> Vec<Waiting> {
    state
        .truth
        .get(Subject::Game, &PENDING)
        .and_then(Value::as_list)
        .map_or_else(Vec::new, |list| {
            list.iter().filter_map(Waiting::from_value).collect()
        })
}

/// Asks each seat the first thing waiting for it, if it hasn't been asked yet, then records
/// what's waiting.
pub(super) fn settle(mut queue: Vec<Waiting>, events: &mut Vec<Event>) {
    let mut seen = BTreeSet::new();
    for w in &mut queue {
        let Some(seat) = w.asked else {
            continue;
        };
        // Only the first thing waiting for a seat is asked; the rest wait their turn.
        if seen.insert(seat) && !w.told {
            w.told = true;
            events.push(module_event(
                DAY_ASKED,
                map([
                    (BY, Value::Seat(w.action.by)),
                    (SEAT, Value::Seat(seat)),
                    (ABILITY, Value::Name(w.action.ability.clone())),
                    (ASK, w.ask.clone()),
                ]),
                Visibility::seat(seat),
            ));
        }
    }
    let list = queue.iter().map(Waiting::to_value).collect();
    events.push(set_game(PENDING, Value::List(list)));
}

/// A question as the language asked it.
pub(super) fn question(prompt: &LangPrompt) -> Question {
    Question {
        key: prompt.key.clone(),
        kind: prompt.kind,
        options: prompt.options.clone(),
        n: prompt.n,
        optional: prompt.optional,
        note: prompt.note,
        truth: prompt.truth.clone(),
        earlier: prompt.earlier.clone(),
    }
}

/// An action waiting for this prompt's answer, not yet asked.
pub(super) fn wait(action: Pending, asked: Option<SeatId>, prompt: &LangPrompt) -> Waiting {
    Waiting {
        action,
        asked,
        question: question(prompt),
        ask: ask_value(Some(prompt)),
        told: false,
    }
}

/// Whether an answer fits a question. Seats are checked against the table only.
pub(super) fn answer_fits(
    state: &GameState,
    options: &[Value],
    n: u32,
    optional: bool,
    answer: &Value,
) -> bool {
    if *answer == Value::Unit {
        // A judged ability's one answer is unit: the Narrator has done what it says.
        return optional || options == [Value::Unit];
    }
    if !offers_seats(options) {
        return fits(options, n, optional, answer);
    }
    let in_game = |v: &Value| v.as_seat().is_some_and(|s| state.has_seat(s));
    if n == 1 {
        return in_game(answer);
    }
    answer.as_list().is_some_and(|items| {
        let distinct: BTreeSet<&Value> = items.iter().collect();
        u32::try_from(items.len()).ok() == Some(n)
            && distinct.len() == items.len()
            && items.iter().all(in_game)
    })
}

/// An answer as the command gave it, with option names turned into the options.
pub(super) fn read_answer(options: &[Value], answer: &Value) -> Value {
    if offers_seats(options) {
        answer.clone()
    } else {
        option_value(options, answer).unwrap_or_else(|| answer.clone())
    }
}
