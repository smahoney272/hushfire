//! Day actions on players' and the Narrator's screens.

use std::collections::BTreeMap;

use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::language::ast::Note;
use hushfire_engine::projection::SeatView;
use hushfire_engine::screen::prompt::{Args, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::value::Value;

use crate::abilities::NOTE_MOST;
use crate::data::map;
use crate::night::{hints, kind_name, offers_seats, option_choices, with_truth};

use super::waiting::Waiting;
use super::{
    ABILITY, ANSWER, ASK, BY, CHOICE, CLAIM, DAY_ANSWERED, DAY_ANSWERED_SECRET, DAY_ASKED, DECIDE,
    N, OPTIONAL, OPTIONS, SEAT, USE,
};

/// The question waiting for this seat, from the events it saw: the last it was asked, if it
/// hasn't answered since.
pub(super) fn asked_of<'e>(events: &[(&'e Name, &'e Value)], seat: SeatId) -> Option<&'e Value> {
    let at = events.iter().rposition(|(name, _)| **name == DAY_ASKED)?;
    let answered = events.iter().skip(at).any(|(name, data)| {
        (**name == DAY_ANSWERED || **name == DAY_ANSWERED_SECRET)
            && data.get(&SEAT).and_then(Value::as_seat) == Some(seat)
    });
    let (_, data) = events.get(at)?;
    (!answered).then_some(*data)
}

/// The prompt kind for an ask, with seats from the public table.
fn kind_of(ask: &Value, alive: Vec<SeatId>) -> PromptKind {
    let n = ask
        .get(&N)
        .and_then(Value::as_int)
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(1);
    let optional = ask.get(&OPTIONAL).and_then(Value::as_bool).unwrap_or(false);
    let least = if optional { 0 } else { n };
    match ask.get(&OPTIONS).and_then(Value::as_list) {
        Some(values) => PromptKind::ChooseOptions {
            choices: option_choices(values),
            least,
            most: n,
        },
        None => PromptKind::ChooseSeats {
            choices: alive,
            least,
            most: n,
        },
    }
}

/// The prompt for what an action asks this seat.
pub(super) fn ask_offer(view: &SeatView, data: &Value) -> Offer {
    let get = |key: &Name| data.get(key).unwrap_or(&Value::Unit);
    let ask = get(&ASK);
    let ability = get(&ABILITY);
    let wording = Text::new(format!(
        "day-answer-{}",
        ability.as_name().map_or("", Name::as_str)
    ))
    .or("day-answer")
    .with(ABILITY, ability)
    .with(BY, get(&BY));
    let mut prompt = Prompt::asked(
        format!("day-answer-{}", view.events.len()),
        DAY_ASKED,
        kind_of(ask, view.alive()),
        wording,
    );
    if ask.get(&OPTIONAL).and_then(Value::as_bool) == Some(true) {
        prompt.pass = Some(Text::new("day-pass"));
    }
    Offer {
        prompt,
        reply: Reply::new(ANSWER, Args::Answer)
            .passing(ANSWER, Value::Unit)
            .for_seat(SEAT, Some(ANSWER)),
    }
}

/// The prompt for using an action this seat is offered.
pub(super) fn use_offer(view: &SeatView, offer: &Value) -> Option<Offer> {
    let ability = offer.get(&ABILITY)?.as_name()?;
    let ask = offer.get(&ASK).unwrap_or(&Value::Unit);
    let claim = offer.get(&CLAIM).unwrap_or(&Value::Unit);
    let general = if *claim == Value::Unit {
        "day-use"
    } else {
        "day-claim"
    };
    let wording = Text::new(format!("day-use-{ability}"))
        .or(general)
        .with(ABILITY, &Value::Name(ability.clone()))
        .with(CLAIM, claim);
    let kind = match ask {
        Value::Unit => PromptKind::Acknowledge,
        ask => kind_of(ask, view.alive()),
    };
    let mut prompt = Prompt::offered(
        format!("day-use-{ability}-{}", view.phases_entered()),
        USE,
        kind,
        wording,
    );
    let beside = BTreeMap::from([(ABILITY, Value::Name(ability.clone()))]);
    let reply = Reply::new(USE, Args::Under(CHOICE, beside)).for_seat(SEAT, Some(USE));
    if ask.get(&OPTIONAL).and_then(Value::as_bool) == Some(true) {
        prompt.pass = Some(Text::new("day-pass"));
    }
    Some(Offer {
        prompt,
        reply: reply.passing(
            USE,
            map([
                (ABILITY, Value::Name(ability.clone())),
                (CHOICE, Value::Unit),
            ]),
        ),
    })
}

/// The Narrator's prompt for what a waiting action leaves to them.
pub(super) fn decision(waiting: &Waiting) -> Offer {
    let q = &waiting.question;
    let least = if q.optional { 0 } else { q.n };
    let kind = if q.note.is_some() {
        // A judged ability: the Narrator says when they've done what it says, with a note.
        PromptKind::Write { most: NOTE_MOST }
    } else if q.options == [Value::Unit] {
        PromptKind::Acknowledge
    } else if offers_seats(&q.options) {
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
    let wording = Text::new(format!("day-decide-{}", kind_name(q.kind)))
        .or("day-decide")
        .with(ABILITY, &Value::Name(waiting.action.ability.clone()))
        .with(BY, &Value::Seat(waiting.action.by));
    let wording = with_truth(wording, q);
    let mut prompt = Prompt::asked(
        format!(
            "day-decide-{}-{}",
            waiting.action.by.0, waiting.action.ability
        ),
        DECIDE,
        kind,
        wording,
    );
    prompt.hints = hints(q);
    if q.optional {
        prompt.pass = Some(Text::new("day-pass"));
    }
    if q.note == Some(Note::Optional) {
        // Done without a note.
        prompt.pass = Some(Text::new("judge-done"));
    }
    let by = BTreeMap::from([(BY, Value::Seat(waiting.action.by))]);
    Offer {
        prompt,
        reply: Reply::new(DECIDE, Args::Under(ANSWER, by.clone())).passing(DECIDE, Value::Map(by)),
    }
}
