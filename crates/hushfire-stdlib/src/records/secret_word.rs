//! A secret word or phrase, and a count of each time it's said.
//!
//! The Narrator writes the word or phrase (`secret-word`), which is the game's `secret-word`
//! truth fact, a stored text. Writing it again replaces it, and the count starts again. Once
//! there is one, the Narrator records who said it each time (`secret-word-said`). The game's
//! `secret-word-said` truth fact is `{day, count, seats}`: how many times it has been said today,
//! and by whom, in order, for abilities that act on the first to say it or on each time.
//!
//! All of it is the Narrator's alone. At a real table the Narrator tells whoever holds the word
//! in person. A player's screen is never sent it.
//!
//! # Commands
//!
//! The Narrator sends `set` with a stored text, and `said` with a seat.

use std::collections::BTreeMap;

use hushfire_engine::event::Event;
use hushfire_engine::id::{Fact, ModuleId, Name, PhaseId};
use hushfire_engine::input::Command;
use hushfire_engine::module::{EventDecl, Module, ModuleContext, Refusal};
use hushfire_engine::name;
use hushfire_engine::projection::PublicView;
use hushfire_engine::rng::DetRng;
use hushfire_engine::screen::describe::{NarratorParts, story};
use hushfire_engine::screen::prompt::{Answer, Args, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::{Visibility, VisibilityClass};

use crate::data::set_game;
use crate::day::game_fact;

use super::{SEAT, event, narrator_only, today};

/// The secret word module's identifier.
pub const SECRET_WORD: ModuleId = ModuleId(name!("secret-word"));

/// The Narrator set the word. Truth only. Data: `{words}`, a stored text.
pub const SECRET_WORD_SET: Name = name!("secret-word-set");
/// Someone said the word. Truth only. Data: `{seat, count}`, the times today.
pub const SECRET_WORD_SPOKEN: Name = name!("secret-word-spoken");

/// The word or phrase: a stored text. A game truth fact.
pub const WORD: Fact = Fact(name!("secret-word"));
/// How many times it has been said today, and by whom: `{day, count, seats}`. A game truth fact.
pub const SAID: Fact = Fact(name!("secret-word-said"));

/// The command that sets the word.
pub const SET: Name = name!("set");
/// The command that records someone saying it.
pub const SPOKEN: Name = name!("said");

const DAY: Name = name!("day");
const COUNT: Name = name!("count");
const SEATS: Name = name!("seats");

/// The most characters in the word or phrase.
const MOST: u32 = 100;

/// Keeps the secret word. See the [module docs](self).
#[derive(Debug, Clone, Copy, Default)]
pub struct SecretWord;

/// The times said today, and by whom.
fn said_today(state: &GameState) -> (i64, Vec<Value>) {
    let Value::Map(said) = game_fact(state, &SAID) else {
        return (0, Vec::new());
    };
    if said.get(&DAY).and_then(Value::as_int) != Some(today(state)) {
        return (0, Vec::new());
    }
    let count = said.get(&COUNT).and_then(Value::as_int).unwrap_or(0);
    let seats = said
        .get(&SEATS)
        .and_then(Value::as_list)
        .map_or_default(<[Value]>::to_vec);
    (count, seats)
}

impl Module for SecretWord {
    fn id(&self) -> ModuleId {
        SECRET_WORD
    }

    fn events(&self) -> Vec<EventDecl> {
        vec![
            EventDecl::new(SECRET_WORD_SET, VisibilityClass::TruthOnly),
            EventDecl::new(SECRET_WORD_SPOKEN, VisibilityClass::TruthOnly),
        ]
    }

    fn check_settings(&self, _phase: &PhaseId, settings: &Value) -> Result<(), String> {
        match settings {
            Value::Unit => Ok(()),
            _ => Err("the secret word module has no settings".to_owned()),
        }
    }

    fn handle(
        &self,
        ctx: &ModuleContext<'_>,
        command: &Command,
        _rng: &mut DetRng,
    ) -> Result<Vec<Event>, Refusal> {
        narrator_only(command)?;
        let state = ctx.state;
        match command.action.as_str() {
            "set" => {
                let words = command.args.as_text().ok_or(Refusal(name!("bad-answer")))?;
                Ok(vec![
                    event(
                        SECRET_WORD,
                        SECRET_WORD_SET,
                        vec![(name!("words"), Value::Text(words))],
                        Visibility::TruthOnly,
                    ),
                    set_game(WORD, Value::Text(words)),
                    set_game(SAID, Value::Unit),
                ])
            }
            "said" => {
                if game_fact(state, &WORD).as_text().is_none() {
                    return Err(Refusal(name!("no-secret-word")));
                }
                let seat = command
                    .args
                    .as_seat()
                    .filter(|seat| state.has_seat(*seat))
                    .ok_or(Refusal(name!("bad-target")))?;
                let (count, mut seats) = said_today(state);
                let count = count.saturating_add(1);
                seats.push(Value::Seat(seat));
                let said = BTreeMap::from([
                    (DAY, Value::Int(today(state))),
                    (COUNT, Value::Int(count)),
                    (SEATS, Value::List(seats)),
                ]);
                Ok(vec![
                    event(
                        SECRET_WORD,
                        SECRET_WORD_SPOKEN,
                        vec![(SEAT, Value::Seat(seat)), (COUNT, Value::Int(count))],
                        Visibility::TruthOnly,
                    ),
                    set_game(SAID, Value::Map(said)),
                ])
            }
            _ => Err(Refusal(name!("unknown-action"))),
        }
    }

    fn narrator(&self, state: &GameState, _view: &PublicView, _settings: &Value) -> NarratorParts {
        let word = game_fact(state, &WORD).as_text();
        let mut set = Prompt::offered(
            "secret-word",
            name!("secret-word"),
            PromptKind::Write { most: MOST },
            Text::new("secret-word"),
        );
        set.can_change = true;
        set.current = word.map(|words| Answer::Written(words.0.to_string()));
        let mut offers = vec![Offer {
            prompt: set,
            reply: Reply::new(SET, Args::Answer),
        }];
        if let Some(words) = word {
            let (count, _) = said_today(state);
            let wording = Text::new("secret-word-said")
                .with(name!("words"), &Value::Text(words))
                .with(COUNT, &Value::Int(count));
            // A new prompt each time, so the last seat picked doesn't stand as the answer.
            let prompt = Prompt::offered(
                format!("secret-word-said-{count}"),
                name!("secret-word-said"),
                PromptKind::ChooseSeats {
                    choices: state.seats.clone(),
                    least: 1,
                    most: 1,
                },
                wording,
            );
            offers.push(Offer {
                prompt,
                reply: Reply::new(SPOKEN, Args::Answer),
            });
        }
        NarratorParts {
            offers,
            ..NarratorParts::default()
        }
    }

    fn story(&self, name: &Name, data: &Value) -> Option<Text> {
        [SECRET_WORD_SET, SECRET_WORD_SPOKEN]
            .contains(name)
            .then(|| story(name, data))
    }
}
