//! The open round, and the ability's choice the Narrator is asked for, as the truth records them.

use std::collections::BTreeMap;

use hushfire_engine::event::Event;
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::language::run::{Choices as LangChoices, Prompt as LangPrompt};
use hushfire_engine::name;
use hushfire_engine::screen::prompt::{Answer, Args, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::data::{seats, set_game};
use crate::day::{game_fact, seat_fact};
use crate::night::{
    Question, choices_value, offers_seats, option_choices, option_id, question_value, read_choices,
    read_question,
};

use super::{
    ANSWER, CHOICE, DECIDE, DECIDE_PROMPT, DECIDING, DEFAULT, GIVEN, KIND, OPEN, POLL, QUESTION,
    ROUND, SEATS,
};

/// A round that's open.
pub(super) struct Round {
    pub(super) number: i64,
    pub(super) kind: Name,
    pub(super) seats: Vec<SeatId>,
}

impl Round {
    pub(super) fn read(value: &Value) -> Option<Self> {
        Some(Self {
            number: value.get(&ROUND)?.as_int()?,
            kind: value.get(&KIND)?.as_name()?.clone(),
            seats: value
                .get(&SEATS)?
                .as_list()?
                .iter()
                .filter_map(Value::as_seat)
                .collect(),
        })
    }

    pub(super) fn value(&self) -> Value {
        Value::Map(BTreeMap::from([
            (ROUND, Value::Int(self.number)),
            (KIND, Value::Name(self.kind.clone())),
            (SEATS, seats(&self.seats)),
        ]))
    }

    /// Who is told of the round and of its closing: everyone, or for a poll its seats alone.
    pub(super) fn audience(&self) -> Visibility {
        if self.kind == POLL {
            Visibility::Seats(self.seats.iter().copied().collect())
        } else {
            Visibility::Public
        }
    }

    /// What `seat` answered this round, if it has.
    pub(super) fn answer<'s>(&self, state: &'s GameState, seat: SeatId) -> Option<&'s Value> {
        let answer = seat_fact(state, seat, &CHOICE);
        (answer.get(&ROUND)?.as_int()? == self.number).then(|| answer.get(&ANSWER))?
    }
}

pub(super) fn open(state: &GameState) -> Option<Round> {
    Round::read(game_fact(state, &OPEN))
}

/// An ability's choice the Narrator is asked for, after a round's result.
pub(super) struct Deciding {
    pub(super) round: i64,
    pub(super) question: Question,
    pub(super) given: LangChoices,
    pub(super) default: Value,
}

impl Deciding {
    pub(super) fn read(state: &GameState) -> Option<Self> {
        let v = game_fact(state, &DECIDING);
        Some(Self {
            round: v.get(&ROUND)?.as_int()?,
            question: read_question(v.get(&QUESTION)?)?,
            given: read_choices(v.get(&GIVEN)?)?,
            default: v.get(&DEFAULT)?.clone(),
        })
    }

    pub(super) fn asked(round: i64, prompt: &LangPrompt, given: LangChoices) -> Self {
        Self {
            round,
            question: Question {
                key: prompt.key.clone(),
                kind: prompt.kind,
                options: prompt.options.clone(),
                n: prompt.n,
                optional: prompt.optional,
                note: prompt.note,
                truth: prompt.truth.clone(),
                earlier: prompt.earlier.clone(),
            },
            given,
            default: prompt.default.clone(),
        }
    }

    pub(super) fn event(&self) -> Event {
        set_game(
            DECIDING,
            Value::Map(BTreeMap::from([
                (ROUND, Value::Int(self.round)),
                (QUESTION, question_value(&self.question)),
                (GIVEN, choices_value(&self.given)),
                (DEFAULT, self.default.clone()),
            ])),
        )
    }

    /// The Narrator's prompt, with the default suggested.
    pub(super) fn offer(&self) -> Offer {
        let q = &self.question;
        let least = if q.optional { 0 } else { q.n };
        let seats = offers_seats(&q.options);
        let kind = if seats {
            PromptKind::ChooseSeats {
                choices: q.options.iter().filter_map(Value::as_seat).collect(),
                least,
                most: q.n,
            }
        } else {
            PromptKind::ChooseOptions {
                choices: option_choices(&q.options),
                least,
                most: q.n,
            }
        };
        let defaults = match &self.default {
            Value::List(items) => items.clone(),
            Value::Unit => Vec::new(),
            one => vec![one.clone()],
        };
        let suggested = if defaults.is_empty() {
            None
        } else if seats {
            Some(Answer::Seats(
                defaults.iter().filter_map(Value::as_seat).collect(),
            ))
        } else {
            let id = |v: &Value| {
                let index = q.options.iter().position(|o| o == v)?;
                Some(option_id(index, v))
            };
            Some(Answer::Options(defaults.iter().filter_map(id).collect()))
        };
        let holder = q.key.holder.map_or(Value::Unit, Value::Seat);
        let mut prompt = Prompt::asked(
            format!("choice-decide-{}", self.round),
            DECIDE_PROMPT,
            kind,
            Text::new("choice-decide")
                .with(name!("ability"), &Value::Name(q.key.ability.clone()))
                .with(name!("holder"), &holder),
        );
        prompt.suggested = suggested;
        let mut reply = Reply::new(DECIDE, Args::Answer);
        if q.optional {
            prompt.pass = Some(Text::new("night-decide-nothing"));
            reply = reply.passing(DECIDE, Value::Unit);
        }
        Offer { prompt, reply }
    }
}
