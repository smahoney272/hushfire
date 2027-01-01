//! Phrases: the sentences scenarios are written in, and what they mean.
//!
//! Every phrase ends up as one line of *core syntax*, which works for any game:
//!
//! | Actions                          | Meaning                                    |
//! | -------------------------------- | ------------------------------------------ |
//! | `Ana: token-search accuse Kofi`  | a command from a seat, `Narrator` or `Host` |
//! | `Narrator advances`              | the Narrator ends the phase by hand        |
//! | `Host advances`                  | the host ends the phase by hand            |
//! | `timer search-timer fires`       | a deadline passes                          |
//! | `Narrator rewinds to action 2`   | action 2 and everything after is replaced  |
//! | `Narrator seats Zed after Ana`   | someone new sits after Ana, called Zed     |
//! | `Narrator seats Zed first`       | someone new sits first, called Zed         |
//! | `Narrator gives Zed the drop-in role drifter on team seekers` | as the board does |
//!
//! | Statements                       | True when the viewer sees                  |
//! | -------------------------------- | ------------------------------------------ |
//! | `phase is search`                | the game in that phase                     |
//! | `game has ended`                 | the game over                              |
//! | `Theo holds-token is true`       | that fact about Theo with that value       |
//! | `Theo holds-token`               | that fact about Theo, with any value       |
//! | `game round is 2`                | a fact about the game as a whole           |
//! | `token-search: accused`          | a module's event, with any data            |
//! | `token-search: token-found Theo` | that event with exactly that data          |
//!
//! Each game adds a [`Vocabulary`] of readable phrases on top, such as `{by} accuses {target}`
//! for `{by}: token-search accuse {target}`, so scenarios read as plain sentences.
//!
//! Words that start with a capital letter are seats, `true` and `false` are booleans, whole
//! numbers are numbers, `text:` and a number, such as `text:1`, is a stored text, and anything
//! else is a [`Name`]. Words joined by `+`, such as `Ana+Kofi`, are a list, and `Ana+` is a list of one. Several values after a command or event are read as a map, in `key value` pairs.

use std::collections::BTreeMap;

use hushfire_engine::id::{
    DeadlineId, Fact, FreeTextRef, ModuleId, Name, NameError, PhaseId, SeatId,
};
use hushfire_engine::input::{Actor, Command, Edit, Input};
use hushfire_engine::layers::Subject;
use hushfire_engine::value::Value;
use hushfire_stdlib::setup::{DROP_IN_ROLE, ROLE, TEAM};
use serde::Deserialize;
use thiserror::Error;

/// The longest a seat's name may be, in characters.
pub const MAX_SEAT_NAME_LEN: usize = 32;

/// Words that mean someone other than a seat, so no seat may be called them.
const RESERVED: [&str; 2] = ["Narrator", "Host"];

/// Why a phrase or a vocabulary couldn't be understood.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PhraseError {
    /// Nothing in the vocabulary or the core syntax matches.
    #[error("\"{0}\" isn't a phrase this game knows or core syntax")]
    Unknown(String),
    /// More than one vocabulary phrase matches.
    #[error("\"{text}\" matches more than one phrase: {}", .patterns.join(", "))]
    Ambiguous {
        /// The phrase as written.
        text: String,
        /// The vocabulary phrases it matches.
        patterns: Vec<String>,
    },
    /// A vocabulary phrase matched, but what it stands for isn't valid.
    #[error("\"{text}\" expands to \"{means}\", which isn't valid: {error}")]
    Expansion {
        /// The phrase as written.
        text: String,
        /// The core syntax it expands to.
        means: String,
        /// What's wrong with it.
        error: Box<PhraseError>,
    },
    /// A capitalised word isn't one of the scenario's seats.
    #[error("{0} isn't a seat in this scenario")]
    UnknownSeat(String),
    /// A word that should be a name isn't one.
    #[error("\"{word}\" isn't a valid name: {error}")]
    BadName {
        /// The word.
        word: String,
        /// Why.
        error: NameError,
    },
    /// `text:` must be followed by a whole number.
    #[error("\"{0}\" isn't a stored text: write `text:` and a whole number, such as `text:1`")]
    BadText(String),
    /// Values after a command or event must be one value or `key value` pairs.
    #[error("\"{0}\" must be one value or `key value` pairs")]
    BadValues(String),
    /// A seat's name isn't allowed.
    #[error(
        "\"{0}\" can't be a seat's name: use one word that starts with a capital letter, at most \
         {MAX_SEAT_NAME_LEN} characters"
    )]
    BadSeatName(String),
    /// A seat's name is a word that means someone else.
    #[error("{0} can't be a seat's name, because it means someone else in phrases")]
    ReservedSeatName(String),
    /// Two seats have the same name.
    #[error("there are two seats called {0}")]
    DuplicateSeat(String),
    /// A vocabulary phrase uses a placeholder its meaning doesn't, or the other way round.
    #[error("the vocabulary phrase \"{say}\" doesn't fit its meaning \"{means}\": {problem}")]
    BadVocabulary {
        /// The phrase.
        say: String,
        /// Its meaning.
        means: String,
        /// What's wrong.
        problem: String,
    },
}

/// The seats in a scenario, by name, in table order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeatTable {
    names: Vec<String>,
}

impl SeatTable {
    /// Checks the names and numbers the seats from 0 in the order given.
    ///
    /// # Errors
    ///
    /// Returns a [`PhraseError`] if a name isn't allowed or is used twice.
    pub fn new<'a>(names: impl IntoIterator<Item = &'a str>) -> Result<Self, PhraseError> {
        let mut table = Self::default();
        for name in names {
            table.join(name)?;
        }
        Ok(table)
    }

    /// Seats someone new with the next number, as the game numbers a seat that joins mid-game.
    ///
    /// # Errors
    ///
    /// Returns a [`PhraseError`] if the name isn't allowed or is already a seat's.
    pub fn join(&mut self, name: &str) -> Result<SeatId, PhraseError> {
        if RESERVED.contains(&name) {
            return Err(PhraseError::ReservedSeatName(name.to_owned()));
        }
        if !is_seat_word(name) || name.chars().count() > MAX_SEAT_NAME_LEN {
            return Err(PhraseError::BadSeatName(name.to_owned()));
        }
        if self.names.iter().any(|n| n == name) {
            return Err(PhraseError::DuplicateSeat(name.to_owned()));
        }
        let seat = u16::try_from(self.names.len())
            .map_err(|_| PhraseError::BadSeatName(name.to_owned()))?;
        self.names.push(name.to_owned());
        Ok(SeatId(seat))
    }

    /// The number of seats.
    #[must_use]
    pub fn len(&self) -> usize {
        self.names.len()
    }

    /// Whether there are no seats.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// The seat called `name`.
    #[must_use]
    pub fn seat(&self, name: &str) -> Option<SeatId> {
        let position = self.names.iter().position(|n| n == name)?;
        u16::try_from(position).ok().map(SeatId)
    }

    /// Every seat, with its name.
    pub fn iter(&self) -> impl Iterator<Item = (SeatId, &str)> {
        (0_u16..)
            .zip(&self.names)
            .map(|(i, n)| (SeatId(i), n.as_str()))
    }
}

/// Whether a word is written like a seat's name: it starts with a capital letter, and is made of
/// letters, digits, hyphens and apostrophes.
fn is_seat_word(word: &str) -> bool {
    let mut chars = word.chars();
    chars.next().is_some_and(char::is_uppercase)
        && chars.all(|c| c.is_alphanumeric() || c == '-' || c == '\'')
}

/// A game's readable phrases, each standing for a line of core syntax.
///
/// In YAML, `actions` and `statements` each map a phrase to its meaning:
///
/// ```yaml
/// actions:
///   "{by} accuses {target}": "{by}: token-search accuse {target}"
/// statements:
///   "{seat} holds the token": "{seat} holds-token is true"
/// ```
///
/// A `{placeholder}` matches one word, and every other word must match exactly. When a phrase
/// matches more than one entry, the scenario is rejected as ambiguous, so the order entries are
/// written in never matters.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Vocabulary {
    /// Phrases for actions.
    #[serde(default)]
    pub actions: BTreeMap<String, String>,
    /// Phrases for statements in expectations and setup.
    #[serde(default)]
    pub statements: BTreeMap<String, String>,
}

impl Vocabulary {
    /// Reads a vocabulary from YAML and checks its placeholders.
    ///
    /// # Errors
    ///
    /// Returns a [`VocabularyError`] if the YAML doesn't fit, or a phrase and its meaning use
    /// different placeholders.
    pub fn from_yaml(text: &str) -> Result<Self, VocabularyError> {
        let vocabulary: Self = serde_saphyr::from_str(text)?;
        for (say, means) in vocabulary.actions.iter().chain(&vocabulary.statements) {
            check_entry(say, means)?;
        }
        Ok(vocabulary)
    }
}

/// A vocabulary couldn't be read.
#[derive(Debug, Error)]
pub enum VocabularyError {
    /// The YAML doesn't fit the format.
    #[error(transparent)]
    Yaml(#[from] serde_saphyr::Error),
    /// A phrase doesn't fit its meaning.
    #[error(transparent)]
    Phrase(#[from] PhraseError),
}

/// The placeholders in a phrase, which are whole words, sorted.
fn placeholders(say: &str) -> Vec<&str> {
    let mut found: Vec<&str> = say.split_whitespace().filter_map(slot).collect();
    found.sort_unstable();
    found
}

/// The placeholders in a meaning, which may sit inside a word, as in `{by}:`.
fn placeholders_within(means: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = means;
    while let Some((_, after)) = rest.split_once('{') {
        let Some((inside, tail)) = after.split_once('}') else {
            break;
        };
        found.push(inside);
        rest = tail;
    }
    found.sort_unstable();
    found.dedup();
    found
}

/// The placeholder's name, if `word` is a placeholder.
fn slot(word: &str) -> Option<&str> {
    word.strip_prefix('{')?.strip_suffix('}')
}

fn check_entry(say: &str, means: &str) -> Result<(), PhraseError> {
    let problem = |problem: &str| PhraseError::BadVocabulary {
        say: say.to_owned(),
        means: means.to_owned(),
        problem: problem.to_owned(),
    };
    let in_say = placeholders(say);
    if in_say.windows(2).any(|w| w.first() == w.get(1)) {
        return Err(problem("a placeholder appears twice in the phrase"));
    }
    let in_means = placeholders_within(means);
    if in_say.iter().any(|p| !in_means.contains(p)) {
        return Err(problem("the meaning doesn't use every placeholder"));
    }
    if in_means.iter().any(|p| !in_say.contains(p)) {
        return Err(problem(
            "the meaning uses a placeholder the phrase doesn't have",
        ));
    }
    Ok(())
}

/// Finds the one entry `text` matches and fills in its meaning, or returns `None` if none does.
fn expand(entries: &BTreeMap<String, String>, text: &str) -> Result<Option<String>, PhraseError> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut matches = entries.iter().filter_map(|(say, means)| {
        let pattern: Vec<&str> = say.split_whitespace().collect();
        if pattern.len() != words.len() {
            return None;
        }
        let mut filled = means.clone();
        for (p, w) in pattern.iter().zip(&words) {
            match slot(p) {
                Some(name) => filled = filled.replace(&format!("{{{name}}}"), w),
                None if p == w => {}
                None => return None,
            }
        }
        Some((say, filled))
    });
    let Some((first_say, first)) = matches.next() else {
        return Ok(None);
    };
    let others: Vec<(&String, String)> = matches.collect();
    if others.is_empty() {
        return Ok(Some(first));
    }
    Err(PhraseError::Ambiguous {
        text: text.to_owned(),
        patterns: std::iter::once(first_say)
            .chain(others.iter().map(|(say, _)| *say))
            .map(|say| format!("\"{say}\""))
            .collect(),
    })
}

/// Expands `text` through `entries` if one matches, then reads it with `core`.
fn understand<T>(
    entries: &BTreeMap<String, String>,
    text: &str,
    core: impl Fn(&[&str]) -> Result<Option<T>, PhraseError>,
) -> Result<T, PhraseError> {
    let Some(means) = expand(entries, text)? else {
        let words: Vec<&str> = text.split_whitespace().collect();
        return core(&words)?.ok_or_else(|| PhraseError::Unknown(text.to_owned()));
    };
    let words: Vec<&str> = means.split_whitespace().collect();
    match core(&words) {
        Ok(Some(meaning)) => Ok(meaning),
        Ok(None) => Err(PhraseError::Unknown(means.clone())),
        Err(error) => Err(error),
    }
    .map_err(|error| PhraseError::Expansion {
        text: text.to_owned(),
        means,
        error: Box::new(error),
    })
}

/// An action, as the runner plays it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// An input to submit as it is.
    Input(Input),
    /// Replace the given action, counted from 1 in the scenario, and everything after it.
    RewindTo(usize),
    /// Seat someone new, who is called `name` from then on.
    Seat {
        /// What the scenario calls them.
        name: String,
        /// The seat they sit after, going clockwise, or `None` to sit first.
        after: Option<SeatId>,
    },
    /// Inputs to submit one after another, as one action.
    Inputs(Vec<Input>),
}

/// Reads an action.
///
/// # Errors
///
/// Returns a [`PhraseError`] if the action can't be understood.
pub fn action(
    text: &str,
    vocabulary: &Vocabulary,
    seats: &SeatTable,
) -> Result<Action, PhraseError> {
    understand(&vocabulary.actions, text, |words| core_action(words, seats))
}

fn core_action(words: &[&str], seats: &SeatTable) -> Result<Option<Action>, PhraseError> {
    Ok(Some(match words {
        ["Narrator", "advances"] => Action::Input(Input::Advance {
            by: Actor::Facilitator,
        }),
        ["Host", "advances"] => Action::Input(Input::Advance { by: Actor::Host }),
        ["timer", deadline, "fires"] => Action::Input(Input::TimerFired {
            deadline: DeadlineId(name(deadline)?),
        }),
        ["Narrator", "rewinds", "to", "action", number] => match number.parse::<usize>() {
            Ok(n) if n > 0 => Action::RewindTo(n),
            _ => return Ok(None),
        },
        ["Narrator", "seats", newcomer, "first"] if is_seat_word(newcomer) => Action::Seat {
            name: (*newcomer).to_owned(),
            after: None,
        },
        ["Narrator", "seats", newcomer, "after", seat] if is_seat_word(newcomer) => Action::Seat {
            name: (*newcomer).to_owned(),
            after: Some(seat_named(seat, seats)?),
        },
        [
            "Narrator",
            "gives",
            seat,
            "the",
            "drop-in",
            "role",
            role,
            "on",
            "team",
            team,
        ] => Action::Inputs(drop_in(seat_named(seat, seats)?, name(role)?, name(team)?)),
        [actor, module, action, args @ ..] => {
            let Some(actor) = actor.strip_suffix(':') else {
                return Ok(None);
            };
            let actor = match actor {
                "Narrator" => Actor::Facilitator,
                "Host" => Actor::Host,
                seat => Actor::Seat(seat_named(seat, seats)?),
            };
            Action::Input(Input::Command(Command {
                actor,
                module: ModuleId(name(module)?),
                action: name(action)?,
                args: values(args, seats)?.unwrap_or(Value::Unit),
            }))
        }
        _ => return Ok(None),
    }))
}

/// Something that is or isn't true in what a viewer sees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Statement {
    /// The game is in this phase.
    Phase(PhaseId),
    /// The game has ended.
    Ended,
    /// A fact, with this value or, if `None`, any value.
    Fact {
        /// What it's about.
        about: Subject,
        /// Which fact.
        fact: Fact,
        /// The value it must have, if any particular one.
        value: Option<Value>,
    },
    /// A module's event, with this data or, if `None`, any data.
    Event {
        /// The module.
        module: ModuleId,
        /// The event.
        name: Name,
        /// The data it must carry, if any particular data.
        data: Option<Value>,
    },
}

/// Reads a statement.
///
/// # Errors
///
/// Returns a [`PhraseError`] if the statement can't be understood.
pub fn statement(
    text: &str,
    vocabulary: &Vocabulary,
    seats: &SeatTable,
) -> Result<Statement, PhraseError> {
    understand(&vocabulary.statements, text, |words| {
        core_statement(words, seats)
    })
}

fn core_statement(words: &[&str], seats: &SeatTable) -> Result<Option<Statement>, PhraseError> {
    let subject = |word: &str| -> Result<Subject, PhraseError> {
        if word == "game" {
            Ok(Subject::Game)
        } else {
            seat_named(word, seats).map(Subject::Seat)
        }
    };
    Ok(Some(match words {
        ["phase", "is", phase] => Statement::Phase(PhaseId(name(phase)?)),
        ["game", "has", "ended"] => Statement::Ended,
        [module, event, data @ ..] if module.ends_with(':') => Statement::Event {
            module: ModuleId(name(module.trim_end_matches(':'))?),
            name: name(event)?,
            data: values(data, seats)?,
        },
        [about, fact] if is_subject(about) => Statement::Fact {
            about: subject(about)?,
            fact: Fact(name(fact)?),
            value: None,
        },
        [about, fact, "is", value] if is_subject(about) => Statement::Fact {
            about: subject(about)?,
            fact: Fact(name(fact)?),
            value: Some(self::value(value, seats)?),
        },
        _ => return Ok(None),
    }))
}

fn is_subject(word: &str) -> bool {
    word == "game" || is_seat_word(word)
}

fn name(word: &str) -> Result<Name, PhraseError> {
    Name::new(word).map_err(|error| PhraseError::BadName {
        word: word.to_owned(),
        error,
    })
}

/// What the Narrator's board does when it gives a seat a drop-in role: the role and team become
/// true, the seat is told both, and the table is told the role
/// ([ADR 0034](../../../docs/adr/0034-drop-in-roles.md)).
fn drop_in(seat: SeatId, role: Name, team: Name) -> Vec<Input> {
    let edit = |edit| Input::Edit {
        by: Actor::Facilitator,
        edit,
        reason: None,
    };
    let about = Subject::Seat(seat);
    let facts = [(ROLE, Value::Name(role.clone())), (TEAM, Value::Name(team))];
    let truths = facts.clone().map(|(fact, value)| {
        edit(Edit::Truth {
            subject: about,
            fact,
            value,
        })
    });
    let told = facts.map(|(fact, value)| {
        edit(Edit::Tell {
            seat,
            about,
            fact,
            value,
        })
    });
    let announced = edit(Edit::Announce {
        about,
        fact: DROP_IN_ROLE,
        value: Value::Name(role),
    });
    truths.into_iter().chain(told).chain([announced]).collect()
}

fn seat_named(word: &str, seats: &SeatTable) -> Result<SeatId, PhraseError> {
    seats
        .seat(word)
        .ok_or_else(|| PhraseError::UnknownSeat(word.to_owned()))
}

/// Reads one value.
fn value(word: &str, seats: &SeatTable) -> Result<Value, PhraseError> {
    if word.contains('+') {
        // `Ana+` is a list of one.
        let items = word
            .strip_suffix('+')
            .unwrap_or(word)
            .split('+')
            .map(|item| value(item, seats));
        return items.collect::<Result<_, _>>().map(Value::List);
    }
    // Words someone wrote are kept outside the log, so a scenario names them by number only.
    if let Some(number) = word.strip_prefix("text:") {
        let number = number
            .parse()
            .map_err(|_| PhraseError::BadText(word.to_owned()))?;
        return Ok(Value::Text(FreeTextRef(number)));
    }
    Ok(match word {
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        _ if is_seat_word(word) => Value::Seat(seat_named(word, seats)?),
        _ => match word.parse::<i64>() {
            Ok(n) => Value::Int(n),
            Err(_) => Value::Name(name(word)?),
        },
    })
}

/// Reads the values after a command or event: nothing, one value, or `key value` pairs.
fn values(words: &[&str], seats: &SeatTable) -> Result<Option<Value>, PhraseError> {
    match words {
        [] => Ok(None),
        [one] => value(one, seats).map(Some),
        _ => {
            let (pairs, rest) = words.as_chunks::<2>();
            if !rest.is_empty() {
                return Err(PhraseError::BadValues(words.join(" ")));
            }
            let mut map = BTreeMap::new();
            for [key, item] in pairs {
                if map.insert(name(key)?, value(item, seats)?).is_some() {
                    return Err(PhraseError::BadValues(words.join(" ")));
                }
            }
            Ok(Some(Value::Map(map)))
        }
    }
}

#[cfg(test)]
mod tests {
    use hushfire_engine::name;

    use super::*;

    fn seats() -> SeatTable {
        SeatTable::new(["Ana", "Theo", "Kofi"]).unwrap()
    }

    fn vocabulary() -> Vocabulary {
        Vocabulary::from_yaml(
            "actions:\n  \"{by} accuses {target}\": \"{by}: search accuse {target}\"\n\
             statements:\n  \"{seat} holds the token\": \"{seat} holds-token is true\"\n  \
             \"{seat} holds the {thing}\": \"{seat} holds-thing is {thing}\"\n",
        )
        .unwrap()
    }

    fn command(actor: Actor, action: Name, args: Value) -> Action {
        Action::Input(Input::Command(Command {
            actor,
            module: ModuleId(name!("search")),
            action,
            args,
        }))
    }

    #[test]
    fn seats_are_numbered_in_table_order() {
        let seats = seats();
        assert_eq!(seats.seat("Ana"), Some(SeatId(0)));
        assert_eq!(seats.seat("Kofi"), Some(SeatId(2)));
        assert_eq!(seats.seat("Zed"), None);
        assert_eq!(seats.len(), 3);
    }

    #[test]
    fn seat_names_must_be_capitalised_single_words_used_once() {
        assert!(SeatTable::new(["Zoë", "Mary-Jo", "O'Neil", "R2"]).is_ok());
        for bad in ["ana", "Ana Smith", "", "Ana!", &"A".repeat(33)] {
            assert_eq!(
                SeatTable::new([bad]),
                Err(PhraseError::BadSeatName(bad.to_owned())),
                "{bad}"
            );
        }
        assert_eq!(
            SeatTable::new(["Host"]),
            Err(PhraseError::ReservedSeatName("Host".into()))
        );
        assert_eq!(
            SeatTable::new(["Ana", "Ana"]),
            Err(PhraseError::DuplicateSeat("Ana".into()))
        );
    }

    #[test]
    fn core_actions_need_no_vocabulary() {
        let (v, s) = (Vocabulary::default(), seats());
        assert_eq!(
            action("Theo: search accuse Ana", &v, &s),
            Ok(command(
                Actor::Seat(SeatId(1)),
                name!("accuse"),
                Value::Seat(SeatId(0))
            ))
        );
        assert_eq!(
            action("Narrator: search reveal", &v, &s),
            Ok(command(Actor::Facilitator, name!("reveal"), Value::Unit))
        );
        assert_eq!(
            action("Host advances", &v, &s),
            Ok(Action::Input(Input::Advance { by: Actor::Host }))
        );
        assert_eq!(
            action("timer day-timer fires", &v, &s),
            Ok(Action::Input(Input::TimerFired {
                deadline: DeadlineId(name!("day-timer"))
            }))
        );
        assert_eq!(
            action("Narrator rewinds to action 4", &v, &s),
            Ok(Action::RewindTo(4))
        );
        assert_eq!(
            action("Narrator rewinds to action 0", &v, &s),
            Err(PhraseError::Unknown("Narrator rewinds to action 0".into()))
        );
    }

    #[test]
    fn values_are_read_by_how_they_are_written() {
        let (v, s) = (Vocabulary::default(), seats());
        let Ok(Action::Input(Input::Command(c))) = action(
            "Ana: search pick who Kofi count 3 secret true team wolf",
            &v,
            &s,
        ) else {
            panic!("expected a command");
        };
        assert_eq!(
            c.args,
            Value::Map(BTreeMap::from([
                (name!("count"), Value::Int(3)),
                (name!("secret"), Value::Bool(true)),
                (name!("team"), Value::Name(name!("wolf"))),
                (name!("who"), Value::Seat(SeatId(2))),
            ]))
        );
        let Ok(Action::Input(Input::Command(c))) = action("Narrator: notes note text:4", &v, &s)
        else {
            panic!("expected a command");
        };
        assert_eq!(c.args, Value::Text(FreeTextRef(4)));
        for bad in ["text:", "text:four", "text:-1"] {
            assert_eq!(
                action(&format!("Narrator: notes note {bad}"), &v, &s),
                Err(PhraseError::BadText(bad.into()))
            );
        }
        let Ok(Action::Input(Input::Command(c))) = action("Ana: search pick Kofi+Ana+3", &v, &s)
        else {
            panic!("expected a command");
        };
        assert_eq!(
            c.args,
            Value::List(vec![
                Value::Seat(SeatId(2)),
                Value::Seat(SeatId(0)),
                Value::Int(3)
            ])
        );
        let Ok(Action::Input(Input::Command(c))) = action("Ana: search pick Kofi+", &v, &s) else {
            panic!("expected a command");
        };
        assert_eq!(c.args, Value::List(vec![Value::Seat(SeatId(2))]));
        assert_eq!(
            action("Ana: search pick who Kofi count", &v, &s),
            Err(PhraseError::BadValues("who Kofi count".into()))
        );
        assert_eq!(
            action("Ana: search pick who Kofi who Ana", &v, &s),
            Err(PhraseError::BadValues("who Kofi who Ana".into()))
        );
    }

    #[test]
    fn core_statements_cover_phases_facts_and_events() {
        let (v, s) = (Vocabulary::default(), seats());
        assert_eq!(
            statement("phase is night", &v, &s),
            Ok(Statement::Phase(PhaseId(name!("night"))))
        );
        assert_eq!(statement("game has ended", &v, &s), Ok(Statement::Ended));
        assert_eq!(
            statement("Kofi alive", &v, &s),
            Ok(Statement::Fact {
                about: Subject::Seat(SeatId(2)),
                fact: Fact(name!("alive")),
                value: None
            })
        );
        assert_eq!(
            statement("game round is 2", &v, &s),
            Ok(Statement::Fact {
                about: Subject::Game,
                fact: Fact(name!("round")),
                value: Some(Value::Int(2))
            })
        );
        assert_eq!(
            statement("search: found Theo", &v, &s),
            Ok(Statement::Event {
                module: ModuleId(name!("search")),
                name: name!("found"),
                data: Some(Value::Seat(SeatId(1)))
            })
        );
        assert_eq!(
            statement("search: found", &v, &s),
            Ok(Statement::Event {
                module: ModuleId(name!("search")),
                name: name!("found"),
                data: None
            })
        );
    }

    #[test]
    fn vocabulary_phrases_expand_to_core_syntax() {
        let (v, s) = (vocabulary(), seats());
        assert_eq!(
            action("Ana accuses Kofi", &v, &s),
            action("Ana: search accuse Kofi", &v, &s)
        );
        assert_eq!(
            statement("Theo holds the cup", &v, &s),
            statement("Theo holds-thing is cup", &v, &s)
        );
    }

    #[test]
    fn a_phrase_matching_two_entries_is_ambiguous() {
        let (v, s) = (vocabulary(), seats());
        let Err(PhraseError::Ambiguous { patterns, .. }) = statement("Ana holds the token", &v, &s)
        else {
            panic!("expected ambiguity");
        };
        assert_eq!(patterns.len(), 2);
        // No phrase matches this, so it's read as core syntax.
        assert!(statement("Ana holds-thing is 2", &v, &s).is_ok());
    }

    #[test]
    fn mistakes_name_the_word_that_is_wrong() {
        let (v, s) = (vocabulary(), seats());
        assert_eq!(
            action("Ana dances", &v, &s),
            Err(PhraseError::Unknown("Ana dances".into()))
        );
        assert_eq!(
            action("Zed: search accuse Ana", &v, &s),
            Err(PhraseError::UnknownSeat("Zed".into()))
        );
        assert!(matches!(
            action("Ana accuses Zed", &v, &s),
            Err(PhraseError::Expansion { error, .. }) if *error == PhraseError::UnknownSeat("Zed".into())
        ));
        assert!(matches!(
            statement("phase is Night_Time", &v, &s),
            Err(PhraseError::BadName { word, .. }) if word == "Night_Time"
        ));
    }

    #[test]
    fn vocabulary_placeholders_must_match_their_meaning() {
        for text in [
            "actions:\n  \"{a} pokes {b}\": \"{a}: m poke\"\n",
            "actions:\n  \"{a} pokes\": \"{a}: m poke {b}\"\n",
            "actions:\n  \"{a} pokes {a}\": \"{a}: m poke\"\n",
        ] {
            assert!(
                matches!(
                    Vocabulary::from_yaml(text),
                    Err(VocabularyError::Phrase(PhraseError::BadVocabulary { .. }))
                ),
                "{text}"
            );
        }
    }
}
