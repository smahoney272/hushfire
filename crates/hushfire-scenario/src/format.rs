//! The scenario file format, as it's written.
//!
//! This module only reads the YAML. The phrases inside it are understood by
//! [`phrase`](crate::phrase) and played by [`run`](crate::run). The format is described for pack
//! authors in `docs/pack-authors/scenarios.md`.
//!
//! ```yaml
//! name: accusing the holder ends the game
//! game: toy
//! seats:
//!   Ana:
//!   Theo: holds the token
//! steps:
//!   - Ana accuses Theo
//!   - refused: Theo accuses Theo
//!     because: ended
//! expect:
//!   everyone: [the game is over]
//!   Ana: { not-sees: [whether Ana holds the token] }
//! ```

use std::collections::BTreeMap;
use std::fmt;

use serde::Deserialize;
use serde::de::value::MapAccessDeserializer;
use serde::de::{self, Deserializer, MapAccess, SeqAccess, Visitor};
use thiserror::Error;

/// A scenario file could not be read.
#[derive(Debug, Error)]
#[error("{0}")]
pub struct FormatError(#[from] serde_saphyr::Error);

/// One scenario: who sits where, what they do, and what each person should and shouldn't see.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Scenario {
    /// What the scenario shows, as a sentence.
    pub name: String,
    /// The game it plays, such as `toy`.
    pub game: String,
    /// The seed to deal with. Without one, the runner uses the first seed that deals the setup.
    #[serde(default)]
    pub seed: Option<u64>,
    /// The seats in table order, each with what must be true of it once the game starts.
    pub seats: Seats,
    /// What happens, in order.
    #[serde(default)]
    pub steps: Vec<Step>,
    /// What each viewer should and shouldn't see at the end.
    #[serde(default)]
    pub expect: Expect,
}

impl Scenario {
    /// Reads a scenario from YAML.
    ///
    /// # Errors
    ///
    /// Returns a [`FormatError`], with the line it's on, if the YAML is malformed or doesn't fit
    /// the format.
    pub fn from_yaml(text: &str) -> Result<Self, FormatError> {
        Ok(serde_saphyr::from_str(text)?)
    }
}

/// The seats, in table order.
///
/// Written as a list of names, or as a map from each name to what must be true of that seat:
/// `Theo: holds the token`, or a list of such phrases. The map keeps the order it's written in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seats(pub Vec<SeatEntry>);

/// One seat and its setup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatEntry {
    /// The seat's name in this scenario. It never reaches the game, which knows only seat numbers.
    pub name: String,
    /// Phrases about this seat, each read with the seat's name in front.
    pub setup: Vec<String>,
}

impl<'de> Deserialize<'de> for Seats {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct SeatsVisitor;

        impl<'de> Visitor<'de> for SeatsVisitor {
            type Value = Seats;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a list of seat names, or a map from seat names to their setup")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Seats, A::Error> {
                let mut seats = Vec::new();
                while let Some(name) = seq.next_element::<String>()? {
                    seats.push(SeatEntry {
                        name,
                        setup: Vec::new(),
                    });
                }
                Ok(Seats(seats))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Seats, A::Error> {
                let mut seats = Vec::new();
                while let Some((name, setup)) = map.next_entry::<String, Option<OneOrMany>>()? {
                    seats.push(SeatEntry {
                        name,
                        setup: setup.map_or_default(|s| s.0),
                    });
                }
                Ok(Seats(seats))
            }
        }

        deserializer.deserialize_any(SeatsVisitor)
    }
}

/// One step: actions, or an action that must be refused, and what to check afterwards.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Step {
    /// What happens in this step, in order.
    pub acts: Vec<Act>,
    /// What each viewer should and shouldn't see after it.
    pub expect: Expect,
}

/// One action in a step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    /// An action that must be accepted.
    Do(String),
    /// An action that must be refused, for the given reason if there is one.
    Refused {
        /// The action.
        action: String,
        /// The reason it must be refused for, such as `bad-target`.
        because: Option<String>,
    },
}

impl Act {
    /// The action as written.
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Self::Do(text) | Self::Refused { action: text, .. } => text,
        }
    }
}

/// A step written as a map.
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct StepMap {
    #[serde(default, rename = "do")]
    actions: Option<OneOrMany>,
    #[serde(default)]
    refused: Option<String>,
    #[serde(default)]
    because: Option<String>,
    #[serde(default)]
    expect: Expect,
}

impl<'de> Deserialize<'de> for Step {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct StepVisitor;

        impl<'de> Visitor<'de> for StepVisitor {
            type Value = Step;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an action, or a map with `do`, `refused` or `expect`")
            }

            fn visit_str<E: de::Error>(self, action: &str) -> Result<Step, E> {
                Ok(Step {
                    acts: vec![Act::Do(action.to_owned())],
                    expect: Expect::default(),
                })
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Step, A::Error> {
                let step = StepMap::deserialize(MapAccessDeserializer::new(map))?;
                let acts = match (step.actions, step.refused, step.because) {
                    (Some(_), Some(_), _) => {
                        return Err(de::Error::custom(
                            "a step has `do` or `refused`, not both: split it into two steps",
                        ));
                    }
                    (_, None, Some(_)) => {
                        return Err(de::Error::custom("`because` goes with `refused`"));
                    }
                    (Some(actions), None, None) => actions.0.into_iter().map(Act::Do).collect(),
                    (None, Some(action), because) => vec![Act::Refused { action, because }],
                    (None, None, None) => Vec::new(),
                };
                if acts.is_empty() && step.expect.0.is_empty() {
                    return Err(de::Error::custom(
                        "a step needs `do`, `refused` or `expect`",
                    ));
                }
                Ok(Step {
                    acts,
                    expect: step.expect,
                })
            }
        }

        deserializer.deserialize_any(StepVisitor)
    }
}

/// What viewers should and shouldn't see, by viewer: a seat's name, `everyone` (every seat and
/// the public view), `public` or `Narrator` (the whole truth).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct Expect(pub BTreeMap<String, ViewerExpect>);

/// What one viewer should and shouldn't see.
///
/// Written as a list of phrases they must see, or as a map with `sees` and `not-sees`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ViewerExpect {
    /// Phrases that must be true in what they see.
    pub sees: Vec<String>,
    /// Phrases that must not be true in what they see.
    pub not_sees: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct ViewerMap {
    #[serde(default)]
    sees: Option<OneOrMany>,
    #[serde(default)]
    not_sees: Option<OneOrMany>,
}

impl<'de> Deserialize<'de> for ViewerExpect {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ViewerVisitor;

        impl<'de> Visitor<'de> for ViewerVisitor {
            type Value = ViewerExpect;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a list of phrases, or a map with `sees` and `not-sees`")
            }

            fn visit_str<E: de::Error>(self, phrase: &str) -> Result<ViewerExpect, E> {
                Ok(ViewerExpect {
                    sees: vec![phrase.to_owned()],
                    not_sees: Vec::new(),
                })
            }

            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<ViewerExpect, A::Error> {
                Ok(ViewerExpect {
                    sees: OneOrMany::from_seq(seq)?.0,
                    not_sees: Vec::new(),
                })
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<ViewerExpect, A::Error> {
                let view = ViewerMap::deserialize(MapAccessDeserializer::new(map))?;
                Ok(ViewerExpect {
                    sees: view.sees.map_or_default(|s| s.0),
                    not_sees: view.not_sees.map_or_default(|s| s.0),
                })
            }
        }

        deserializer.deserialize_any(ViewerVisitor)
    }
}

/// One phrase or a list of them.
struct OneOrMany(Vec<String>);

impl OneOrMany {
    fn from_seq<'de, A: SeqAccess<'de>>(mut seq: A) -> Result<Self, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element::<String>()? {
            items.push(item);
        }
        Ok(Self(items))
    }
}

impl<'de> Deserialize<'de> for OneOrMany {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct OneOrManyVisitor;

        impl<'de> Visitor<'de> for OneOrManyVisitor {
            type Value = OneOrMany;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a phrase or a list of phrases")
            }

            fn visit_str<E: de::Error>(self, item: &str) -> Result<OneOrMany, E> {
                Ok(OneOrMany(vec![item.to_owned()]))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<OneOrMany, A::Error> {
                OneOrMany::from_seq(seq)
            }
        }

        deserializer.deserialize_any(OneOrManyVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Scenario {
        Scenario::from_yaml(text).unwrap()
    }

    #[test]
    fn seats_keep_the_order_they_are_written_in() {
        let s = read("name: n\ngame: toy\nseats:\n  Zoe:\n  Ana: holds the token\n  Mo: [a, b]\n");
        let seats: Vec<(&str, Vec<String>)> = s
            .seats
            .0
            .iter()
            .map(|e| (e.name.as_str(), e.setup.clone()))
            .collect();
        assert_eq!(
            seats,
            vec![
                ("Zoe", vec![]),
                ("Ana", vec!["holds the token".to_owned()]),
                ("Mo", vec!["a".to_owned(), "b".to_owned()]),
            ]
        );
        let listed = read("name: n\ngame: toy\nseats: [Zoe, Ana]\n");
        assert_eq!(listed.seats.0.len(), 2);
    }

    #[test]
    fn a_step_can_be_one_action_several_actions_or_a_refusal() {
        let s = read(
            "name: n\ngame: toy\nseats: [A]\nsteps:\n  - x\n  - do: [y, z]\n    expect: { A: [p] }\n  - refused: w\n    because: r\n  - expect: { A: { not-sees: q } }\n",
        );
        assert_eq!(s.steps[0].acts, vec![Act::Do("x".into())]);
        assert_eq!(
            s.steps[1].acts,
            vec![Act::Do("y".into()), Act::Do("z".into())]
        );
        assert_eq!(s.steps[1].expect.0["A"].sees, vec!["p".to_owned()]);
        assert_eq!(
            s.steps[2].acts,
            vec![Act::Refused {
                action: "w".into(),
                because: Some("r".into())
            }]
        );
        assert_eq!(s.steps[3].acts, Vec::<Act>::new());
        assert_eq!(s.steps[3].expect.0["A"].not_sees, vec!["q".to_owned()]);
    }

    #[test]
    fn mistakes_in_the_shape_are_reported() {
        for (text, message) in [
            (
                "name: n\ngame: toy\nseats: [A]\ncolour: red\n",
                "unknown field `colour`",
            ),
            ("name: n\nseats: [A]\n", "missing field `game`"),
            (
                "name: n\ngame: toy\nseats: [A]\nsteps:\n  - do: x\n    refused: y\n",
                "not both",
            ),
            (
                "name: n\ngame: toy\nseats: [A]\nsteps:\n  - do: x\n    because: y\n",
                "`because` goes with `refused`",
            ),
            (
                "name: n\ngame: toy\nseats: [A]\nsteps:\n  - {}\n",
                "a step needs",
            ),
            (
                "name: n\ngame: toy\nseats: [A]\nexpect: { A: { sess: [x] } }\n",
                "unknown field `sess`",
            ),
        ] {
            let error = Scenario::from_yaml(text).unwrap_err().to_string();
            assert!(error.contains(message), "{text}\n{error}");
        }
    }

    #[test]
    fn errors_say_which_line_is_wrong() {
        let error = Scenario::from_yaml("name: n\ngame: toy\nseats: [A]\n\nsteps: 5\n")
            .unwrap_err()
            .to_string();
        assert!(error.contains("line 5"), "{error}");
    }
}
