//! Prompts: what a viewer can do now, and how they answer.
//!
//! There are five general kinds, each labelled with its mechanic. A screen may draw a label it
//! knows in a special way, and uses the general version of the kind for any other, so a new
//! mechanic is playable with no new screen code.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::text::Text;
use crate::id::{DeadlineId, FreeTextRef, Name, SeatId};
use crate::name;
use crate::value::Value;

/// A prompt's identifier, which its answer names.
///
/// It's built only from what the viewer can already see, such as the night and slot number, and
/// it differs each time something is asked, so a late answer can't count for a later prompt.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct PromptId(pub String);

/// Something a viewer can do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Prompt {
    /// Its identifier.
    pub id: PromptId,
    /// Its mechanic, such as `vote` or `last-shot`.
    pub label: Name,
    /// What it asks.
    pub wording: Text,
    /// Things to weigh up before answering. Only the Narrator's prompts have any, and they never
    /// stop an answer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Text>>", optional))]
    pub hints: Vec<Text>,
    /// What kind of answer it takes.
    pub kind: PromptKind,
    /// The wording for passing, if passing is allowed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub pass: Option<Text>,
    /// The answer as it stands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub current: Option<Answer>,
    /// Whether the answer can still be changed once given.
    pub can_change: bool,
    /// An answer filled in for the viewer, such as a random draw the Narrator may keep or change.
    /// It isn't given until they send it. A screen shows the current answer instead, if there's
    /// one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub suggested: Option<Answer>,
    /// Who chooses together, if this isn't one seat's own choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub together: Option<Together>,
    /// The deadline it's answered by, if it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub deadline: Option<DeadlineId>,
    /// Whether the game is waiting for it.
    pub standing: Standing,
}

/// The five kinds of prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum PromptKind {
    /// Pick seats.
    ChooseSeats {
        /// The seats to pick from.
        choices: Vec<SeatId>,
        /// The fewest to pick.
        least: u32,
        /// The most to pick.
        most: u32,
    },
    /// Pick from a list.
    ChooseOptions {
        /// The options to pick from.
        choices: Vec<Choice>,
        /// The fewest to pick.
        least: u32,
        /// The most to pick.
        most: u32,
    },
    /// Yes or no.
    YesNo,
    /// "Got it", or a button that does one thing.
    Acknowledge,
    /// Words of the viewer's own. Only the Narrator is asked for them
    /// ([ADR 0025](../../../../docs/adr/0025-free-text-in-prompts.md)).
    Write {
        /// The most characters.
        most: u32,
    },
}

/// One option in a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    /// What an answer calls it.
    pub id: Name,
    /// Its wording.
    pub wording: Text,
}

/// A choice several seats make together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Together {
    /// Everyone choosing, the viewer included.
    pub seats: Vec<SeatId>,
    /// Who made the choice as it stands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub by: Option<SeatId>,
}

/// Whether a prompt holds the game up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Standing {
    /// The game is waiting for it.
    Asked,
    /// It's available, such as nominating or ending the phase.
    Offered,
}

/// An answer to a prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Answer {
    /// These seats.
    Seats(Vec<SeatId>),
    /// These options.
    Options(Vec<Name>),
    /// Yes or no.
    YesNo(bool),
    /// "Got it".
    Acknowledge,
    /// Words written for a `write` prompt. Only a screen sends them: the authority keeps them
    /// outside the log, and the view shows them as [`Answer::Written`].
    Text(String),
    /// Words already kept outside the log, by their identifier in decimal. Their words come beside
    /// the view, in [`ViewUpdate::texts`](super::message::ViewUpdate::texts).
    Written(String),
    /// Pass.
    Pass,
}

impl PromptKind {
    /// Pick exactly one of `choices`.
    #[must_use]
    pub fn one_seat(choices: Vec<SeatId>) -> Self {
        Self::ChooseSeats {
            choices,
            least: 1,
            most: 1,
        }
    }
}

impl Prompt {
    /// A prompt the game is waiting for, with nothing answered yet.
    #[must_use]
    pub fn asked(id: impl Into<String>, label: Name, kind: PromptKind, wording: Text) -> Self {
        Self {
            id: PromptId(id.into()),
            label,
            wording,
            hints: Vec::new(),
            kind,
            pass: None,
            current: None,
            can_change: false,
            suggested: None,
            together: None,
            deadline: None,
            standing: Standing::Asked,
        }
    }

    /// A prompt that's available but holds nothing up.
    #[must_use]
    pub fn offered(id: impl Into<String>, label: Name, kind: PromptKind, wording: Text) -> Self {
        Self {
            standing: Standing::Offered,
            ..Self::asked(id, label, kind, wording)
        }
    }

    /// Whether `answer` is one this prompt offers.
    #[must_use]
    pub fn accepts(&self, answer: &Answer) -> bool {
        match (&self.kind, answer) {
            (_, Answer::Pass) => self.pass.is_some(),
            (
                PromptKind::ChooseSeats {
                    choices,
                    least,
                    most,
                },
                Answer::Seats(seats),
            ) => within(seats, *least, *most) && seats.iter().all(|s| choices.contains(s)),
            (
                PromptKind::ChooseOptions {
                    choices,
                    least,
                    most,
                },
                Answer::Options(ids),
            ) => {
                within(ids, *least, *most)
                    && ids.iter().all(|id| choices.iter().any(|c| c.id == *id))
            }
            (PromptKind::Write { most }, Answer::Text(words)) => fits(words, *most),
            (PromptKind::YesNo, Answer::YesNo(_))
            | (PromptKind::Acknowledge, Answer::Acknowledge) => true,
            _ => false,
        }
    }
}

/// Whether there are between `least` and `most` items, none of them twice.
fn within<T: Ord>(items: &[T], least: u32, most: u32) -> bool {
    let Ok(count) = u32::try_from(items.len()) else {
        return false;
    };
    (least..=most).contains(&count) && items.iter().collect::<BTreeSet<_>>().len() == items.len()
}

/// Whether words have something besides spaces in them, and at most `most` characters.
fn fits(words: &str, most: u32) -> bool {
    let count = words.chars().count();
    !words.trim().is_empty() && u32::try_from(count).is_ok_and(|count| count <= most)
}

/// A prompt, and the command its answer becomes. Only the authority has the second part.
///
/// What locates the choice inside the game goes in [`Reply::args`], not in the prompt's
/// identifier. A module that runs the [ability language](crate::language) gives its
/// [`ChoiceKey`](crate::language::run::ChoiceKey) there, beside the answer: the key names the
/// ability and counts how often it fired, which the player may not know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// What the viewer is shown.
    pub prompt: Prompt,
    /// What an answer does.
    pub reply: Reply,
}

/// How an answer becomes a module's command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// The action sent.
    pub action: Name,
    /// Its arguments.
    pub args: Args,
    /// The action and arguments sent for passing.
    pub pass: Option<(Name, Value)>,
    /// How the Narrator sends it for a seat.
    pub for_seat: ForSeat,
}

/// Where an answer goes in a command's arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Args {
    /// The answer isn't needed: these arguments are always sent.
    Fixed(Value),
    /// The answer is the arguments.
    Answer,
    /// The answer goes under a key, beside these fixed arguments.
    Under(Name, BTreeMap<Name, Value>),
    /// The answer is two seats, one under each key.
    Pair(Name, Name),
}

/// How the Narrator's command for a seat differs from the seat's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForSeat {
    /// It doesn't: the module already knows whose turn it is.
    Same,
    /// The arguments become a map with the seat and, under `answer` if it's given, what the seat
    /// would have sent.
    Keys {
        /// The key for the seat.
        seat: Name,
        /// The key for the seat's own arguments.
        answer: Option<Name>,
    },
}

impl Reply {
    /// A reply that sends `action` with these arguments.
    #[must_use]
    pub fn new(action: Name, args: Args) -> Self {
        Self {
            action,
            args,
            pass: None,
            for_seat: ForSeat::Same,
        }
    }

    /// Sets what passing sends.
    #[must_use]
    pub fn passing(mut self, action: Name, args: Value) -> Self {
        self.pass = Some((action, args));
        self
    }

    /// Sets the keys the Narrator's command for a seat uses.
    #[must_use]
    pub fn for_seat(mut self, seat: Name, answer: Option<Name>) -> Self {
        self.for_seat = ForSeat::Keys { seat, answer };
        self
    }

    /// The action and arguments for an answer, from the seat itself or, with `on_behalf`, from
    /// the Narrator for that seat. `None` if the answer doesn't fit.
    #[must_use]
    pub fn command(&self, answer: &Answer, on_behalf: Option<SeatId>) -> Option<(Name, Value)> {
        let (action, args) = if *answer == Answer::Pass {
            self.pass.clone()?
        } else {
            (self.action.clone(), self.arguments(answer)?)
        };
        let args = match (on_behalf, &self.for_seat) {
            (Some(seat), ForSeat::Keys { seat: key, answer }) => {
                let mut map = BTreeMap::from([(key.clone(), Value::Seat(seat))]);
                if let Some(answer) = answer {
                    map.insert(answer.clone(), args);
                }
                Value::Map(map)
            }
            _ => args,
        };
        Some((action, args))
    }

    fn arguments(&self, answer: &Answer) -> Option<Value> {
        match &self.args {
            Args::Fixed(value) => Some(value.clone()),
            Args::Answer => value_of(answer),
            Args::Under(key, beside) => {
                let mut map = beside.clone();
                map.insert(key.clone(), value_of(answer)?);
                Some(Value::Map(map))
            }
            Args::Pair(first, second) => {
                let Answer::Seats(seats) = answer else {
                    return None;
                };
                let [a, b] = seats.as_slice() else {
                    return None;
                };
                Some(Value::Map(BTreeMap::from([
                    (first.clone(), Value::Seat(*a)),
                    (second.clone(), Value::Seat(*b)),
                ])))
            }
        }
    }
}

/// An answer as a command's value: one pick alone, several as a list.
fn value_of(answer: &Answer) -> Option<Value> {
    match answer {
        Answer::Seats(seats) => Some(one_or_list(seats.iter().copied().map(Value::Seat))),
        Answer::Options(ids) => Some(one_or_list(ids.iter().cloned().map(Value::Name))),
        Answer::YesNo(yes) => Some(Value::Name(if *yes { name!("yes") } else { name!("no") })),
        Answer::Acknowledge => Some(Value::Unit),
        // Words become a command only once the authority has kept them and holds a reference.
        Answer::Written(id) => id.parse().ok().map(|id| Value::Text(FreeTextRef(id))),
        Answer::Text(_) | Answer::Pass => None,
    }
}

fn one_or_list(values: impl Iterator<Item = Value>) -> Value {
    let values: Vec<Value> = values.collect();
    match values.as_slice() {
        [only] => only.clone(),
        _ => Value::List(values),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::run::ChoiceKey;

    const A: SeatId = SeatId(0);
    const B: SeatId = SeatId(1);
    const C: SeatId = SeatId(2);

    fn choose(least: u32, most: u32) -> Prompt {
        Prompt::asked(
            "choose-1",
            name!("choose"),
            PromptKind::ChooseSeats {
                choices: vec![A, B],
                least,
                most,
            },
            Text::new("choose"),
        )
    }

    fn map<const N: usize>(entries: [(Name, Value); N]) -> Value {
        Value::Map(BTreeMap::from(entries))
    }

    #[test]
    fn an_answer_must_be_one_the_prompt_offers() {
        let prompt = choose(1, 1);
        assert!(prompt.accepts(&Answer::Seats(vec![A])));
        assert!(!prompt.accepts(&Answer::Seats(vec![C])), "not a choice");
        assert!(!prompt.accepts(&Answer::Seats(vec![])), "too few");
        assert!(!prompt.accepts(&Answer::Seats(vec![A, B])), "too many");
        assert!(!choose(2, 2).accepts(&Answer::Seats(vec![A, A])), "twice");
        assert!(!prompt.accepts(&Answer::YesNo(true)), "another kind");
        assert!(!prompt.accepts(&Answer::Pass), "passing isn't offered");
    }

    #[test]
    fn a_suggested_answer_is_sent_only_when_there_is_one() {
        let mut prompt = choose(1, 1);
        let sent = serde_json::to_value(&prompt).unwrap();
        assert_eq!(sent.get("suggested"), None);
        prompt.suggested = Some(Answer::Seats(vec![B]));
        let sent = serde_json::to_value(&prompt).unwrap();
        assert_eq!(sent["suggested"], serde_json::json!({ "seats": [1] }));
        let back: Prompt = serde_json::from_value(sent).unwrap();
        assert_eq!(back, prompt);
        assert_eq!(prompt.current, None, "suggested, not given");
    }

    fn write(most: u32) -> Prompt {
        Prompt::offered(
            "note-1",
            name!("note"),
            PromptKind::Write { most },
            Text::new("note"),
        )
    }

    fn text(words: &str) -> Answer {
        Answer::Text(words.to_owned())
    }

    #[test]
    fn written_words_must_be_there_and_fit() {
        let prompt = write(3);
        assert!(prompt.accepts(&text("abc")));
        assert!(prompt.accepts(&text("ééé")), "characters, not bytes");
        assert!(!prompt.accepts(&text("")), "nothing written");
        assert!(!prompt.accepts(&text("  \n")), "only spaces");
        assert!(!prompt.accepts(&text("abcd")), "too long");
        assert!(
            !prompt.accepts(&Answer::Written("1".to_owned())),
            "a stored text"
        );
        assert!(!prompt.accepts(&Answer::Acknowledge), "another kind");
        assert!(!choose(1, 1).accepts(&text("A")), "words for seats");
    }

    #[test]
    fn only_kept_words_become_a_command() {
        // The authority keeps the words outside the log first, so a command holds them only by
        // reference (ADR 0025).
        let reply = Reply::new(name!("note"), Args::Answer);
        assert_eq!(reply.command(&text("a note"), None), None);
        assert_eq!(
            reply.command(&Answer::Written("4".to_owned()), None),
            Some((name!("note"), Value::Text(FreeTextRef(4))))
        );
        assert_eq!(
            reply.command(&Answer::Written("four".to_owned()), None),
            None
        );
    }

    #[test]
    fn a_write_prompt_and_its_answers_have_a_fixed_shape() {
        let mut prompt = write(280);
        prompt.current = Some(Answer::Written("12".to_owned()));
        let sent = serde_json::to_value(&prompt).unwrap();
        assert_eq!(
            sent["kind"],
            serde_json::json!({ "write": { "most": 280 } })
        );
        assert_eq!(sent["current"], serde_json::json!({ "written": "12" }));
        assert_eq!(
            serde_json::to_value(text("hi")).unwrap(),
            serde_json::json!({ "text": "hi" })
        );
    }

    #[test]
    fn the_narrators_command_for_a_seat_names_the_seat() {
        let reply = Reply::new(name!("choose"), Args::Answer)
            .passing(name!("choose"), Value::Unit)
            .for_seat(name!("seat"), Some(name!("target")));
        let answer = Answer::Seats(vec![B]);
        assert_eq!(
            reply.command(&answer, None),
            Some((name!("choose"), Value::Seat(B)))
        );
        assert_eq!(
            reply.command(&answer, Some(A)),
            Some((
                name!("choose"),
                map([
                    (name!("seat"), Value::Seat(A)),
                    (name!("target"), Value::Seat(B)),
                ])
            ))
        );
        assert_eq!(
            reply.command(&Answer::Pass, Some(A)),
            Some((
                name!("choose"),
                map([
                    (name!("seat"), Value::Seat(A)),
                    (name!("target"), Value::Unit),
                ])
            ))
        );
    }

    #[test]
    fn two_seats_can_go_under_two_keys() {
        let reply = Reply::new(name!("swap"), Args::Pair(name!("seat"), name!("with")));
        assert_eq!(
            reply.command(&Answer::Seats(vec![A, C]), None),
            Some((
                name!("swap"),
                map([
                    (name!("seat"), Value::Seat(A)),
                    (name!("with"), Value::Seat(C)),
                ])
            ))
        );
        assert_eq!(reply.command(&Answer::Seats(vec![A]), None), None);
    }

    #[test]
    fn several_picks_are_sent_as_a_list() {
        let reply = Reply::new(name!("choose"), Args::Answer);
        assert_eq!(
            reply.command(&Answer::Seats(vec![A, B]), None),
            Some((
                name!("choose"),
                Value::List(vec![Value::Seat(A), Value::Seat(B)])
            ))
        );
    }

    #[test]
    fn an_ability_languages_choice_is_located_by_the_reply_and_never_sent() {
        // What a module running abilities keeps for a pick: where its answer goes.
        let key = ChoiceKey {
            ability: name!("double-kill"),
            holder: Some(C),
            fire: 3,
            site: vec![0, 1],
            member: None,
        };
        let located = Value::Map(BTreeMap::from([
            (name!("ability"), Value::Name(key.ability.clone())),
            (name!("holder"), Value::Seat(C)),
            (name!("fire"), Value::Int(i64::from(key.fire))),
            (
                name!("site"),
                Value::List(key.site.iter().map(|n| Value::Int(i64::from(*n))).collect()),
            ),
        ]));
        let offer = Offer {
            prompt: choose(2, 2),
            reply: Reply::new(
                name!("pick"),
                Args::Under(
                    name!("picked"),
                    BTreeMap::from([(name!("choice"), located.clone())]),
                ),
            ),
        };
        let sent = serde_json::to_string(&offer.prompt).unwrap();
        assert!(!sent.contains("double-kill"), "{sent}");
        let (action, args) = offer
            .reply
            .command(&Answer::Seats(vec![A, B]), None)
            .unwrap();
        assert_eq!(action, name!("pick"));
        assert_eq!(args.get(&name!("choice")), Some(&located));
        assert_eq!(
            args.get(&name!("picked")),
            Some(&Value::List(vec![Value::Seat(A), Value::Seat(B)]))
        );
    }
}
