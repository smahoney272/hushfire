//! The Narrator's records: what people say and do at the table that the app can't hear, kept so
//! the Narrator can judge it and abilities can act on it.
//!
//! - [`claims`]: who claimed which role, and a history of it everyone can read.
//! - [`madness`]: a ledger of who must keep up what, and whether they broke it each day.
//! - [`statements`]: whether a player's statement was true.
//! - [`secret_word`]: a secret word or phrase, and a count of each time it's said.
//!
//! Every game has them in every phase, beside the [notes](crate::notes). Only the Narrator
//! records anything: at a real table and online alike, people say these things aloud. Where a
//! record needs a seat, the Narrator picks the seat first and then answers about it, so the
//! Narrator's screen holds one question at a time. Words the Narrator makes up, such as what a
//! player must keep up or the secret word, are kept outside the log
//! ([ADR 0025](../../../../docs/adr/0025-free-text-in-prompts.md)).
//!
//! Each record is also a truth fact, so a pack's abilities can read it with the facts they
//! already read: a seat's `claimed` roles, its `mad-about` and `madness-verdict`, its
//! `statement-verdict`, and the game's `secret-word` and `secret-word-said`. Punishments stay
//! the Narrator's: an execution for madness is the vote's own `execute`, which counts as the
//! day's execution.

pub mod claims;
pub mod madness;
pub mod secret_word;
pub mod statements;

use std::collections::BTreeMap;

use hushfire_engine::event::Event;
use hushfire_engine::id::{Fact, ModuleId, Name, SeatId};
use hushfire_engine::input::{Actor, Command};
use hushfire_engine::layers::Subject;
use hushfire_engine::module::Refusal;
use hushfire_engine::name;
use hushfire_engine::screen::prompt::{Answer, Args, Choice, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::data::map;
use crate::day::clock::DAY_NUMBER;
use crate::day::game_fact;
use crate::setup::ROLE_LIST;

/// The labels of every prompt the records offer. Each is the Narrator's to answer when they
/// choose, never something the game waits for.
pub const PROMPTS: [Name; 9] = [
    name!("claim-who"),
    name!("claim-role"),
    name!("mad-who"),
    name!("mad-about"),
    name!("madness-verdict"),
    name!("statement-who"),
    name!("statement-true"),
    name!("secret-word"),
    name!("secret-word-said"),
];

/// The command that picks the seat a record is about.
pub const PICK: Name = name!("pick");
/// The command that drops the seat picked, recording nothing.
pub const CANCEL: Name = name!("cancel");

/// The key for a seat in events.
const SEAT: Name = name!("seat");
/// The key for the day in records.
const DAY: Name = name!("day");

/// Refuses anyone but the Narrator.
pub(crate) fn narrator_only(command: &Command) -> Result<(), Refusal> {
    if command.actor == Actor::Facilitator {
        Ok(())
    } else {
        Err(Refusal(name!("not-allowed")))
    }
}

/// The day, from the day clock, or 0 before the first.
fn today(state: &GameState) -> i64 {
    game_fact(state, &DAY_NUMBER).as_int().unwrap_or(0)
}

/// The seat picked for the next record, kept in `fact`.
fn picked(state: &GameState, fact: &Fact) -> Option<SeatId> {
    game_fact(state, fact).as_seat()
}

/// Picks `seat`, or drops the pick with `None`.
fn pick(fact: Fact, seat: Option<SeatId>) -> Event {
    Event::TruthSet {
        subject: Subject::Game,
        fact,
        value: seat.map_or(Value::Unit, Value::Seat),
    }
}

/// Handles `pick` and `cancel`. `None` for any other command.
fn picking(
    state: &GameState,
    command: &Command,
    fact: &Fact,
) -> Option<Result<Vec<Event>, Refusal>> {
    if command.action == PICK {
        let seat = command
            .args
            .as_seat()
            .filter(|seat| state.has_seat(*seat))
            .ok_or(Refusal(name!("bad-target")));
        return Some(seat.map(|seat| vec![pick(fact.clone(), Some(seat))]));
    }
    if command.action == CANCEL {
        return Some(Ok(vec![pick(fact.clone(), None)]));
    }
    None
}

/// The seat a record is about, which must have been picked.
fn about(state: &GameState, fact: &Fact) -> Result<SeatId, Refusal> {
    picked(state, fact).ok_or(Refusal(name!("nobody-picked")))
}

/// Sets a truth fact about a seat.
fn set_seat(seat: SeatId, fact: Fact, value: Value) -> Event {
    Event::TruthSet {
        subject: Subject::Seat(seat),
        fact,
        value,
    }
}

/// One of a module's own events.
pub(crate) fn event(
    module: ModuleId,
    name: Name,
    data: Vec<(Name, Value)>,
    visibility: Visibility,
) -> Event {
    crate::data::event(module, name, map(data), visibility)
}

/// The Narrator's prompt to pick which seat the next record is about, showing the pick.
fn who(id: &str, label: &Name, state: &GameState, fact: &Fact) -> Offer {
    let mut prompt = Prompt::offered(
        id,
        label.clone(),
        PromptKind::ChooseSeats {
            choices: state.seats.clone(),
            least: 1,
            most: 1,
        },
        Text::new(label.as_str()),
    );
    prompt.can_change = true;
    prompt.current = picked(state, fact).map(|seat| Answer::Seats(vec![seat]));
    Offer {
        prompt,
        reply: Reply::new(PICK, Args::Answer),
    }
}

/// The question about the picked seat, which the Narrator answers or passes on to pick nobody.
fn then(id: &str, label: Name, kind: PromptKind, reply: Reply, seat: SeatId) -> Offer {
    let wording = Text::new(label.as_str()).with(SEAT, &Value::Seat(seat));
    let mut prompt = Prompt::offered(id, label, kind, wording);
    prompt.pass = Some(Text::new("record-cancel"));
    Offer {
        prompt,
        reply: reply.passing(CANCEL, Value::Unit),
    }
}

/// The roles everyone was told are in the game, in the order they were listed.
fn roles(state: &GameState) -> Vec<Name> {
    state
        .knowledge
        .public
        .iter()
        .rev()
        .find(|known| known.about == Subject::Game && known.fact == ROLE_LIST)
        .and_then(|known| known.value.as_list())
        .map_or_default(|roles| roles.iter().filter_map(Value::as_name).cloned().collect())
}

/// The roles as choices, worded as the pack words them.
fn role_choices(roles: &[Name]) -> Vec<Choice> {
    roles
        .iter()
        .map(|role| Choice {
            id: role.clone(),
            wording: Text::new(format!("role-{role}")),
        })
        .collect()
}

/// A verdict for today: `{day, <key>}`.
fn verdict(state: &GameState, key: Name, value: bool) -> Value {
    Value::Map(BTreeMap::from([
        (DAY, Value::Int(today(state))),
        (key, Value::Bool(value)),
    ]))
}

/// Today's verdict under `key` in a `{day, <key>}` record, if there is one.
fn todays(state: &GameState, record: &Value, key: &Name) -> Option<bool> {
    let Value::Map(entries) = record else {
        return None;
    };
    let day = entries.get(&DAY)?.as_int()?;
    (day == today(state))
        .then(|| entries.get(key)?.as_bool())
        .flatten()
}
