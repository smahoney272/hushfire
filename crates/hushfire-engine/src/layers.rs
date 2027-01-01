//! The three layers: truth, appearance and knowledge
//! ([ADR 0010](../../../docs/adr/0010-three-layers.md)).
//!
//! - [`Truth`] is what is really so. Only the engine and truth viewers see it.
//! - [`Appearance`] is the one step every look at a seat passes through, via [`look`].
//! - [`Knowledge`] is what each seat has been told. A player's projection is built only from it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::{BatchIndex, Fact, Name, SeatId};
use crate::value::Value;

/// What a fact is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Subject {
    /// The game as a whole.
    Game,
    /// One seat.
    Seat(SeatId),
}

/// Who or what chose the value a player was shown. Logged with every [`Look`] so the reveal can
/// show the chain behind each piece of information.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Chooser {
    /// Nobody: the shown value is the true one.
    Truth,
    /// An appearance rule on the subject, such as "registers as".
    Appearance,
    /// The Narrator.
    Facilitator,
    /// A named automation policy.
    Policy(Name),
    /// The game's seeded random source.
    Random,
}

/// One look at a fact: the true answer, the answer shown and who chose it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Look {
    /// The true value.
    pub truth: Value,
    /// The value shown.
    pub shown: Value,
    /// Who or what chose the shown value.
    pub chosen_by: Chooser,
}

impl Look {
    /// Replaces the shown value, for example because the acting ability is malfunctioning. The
    /// true value is kept for the log.
    #[must_use]
    pub fn replaced(self, shown: Value, chosen_by: Chooser) -> Self {
        Self {
            truth: self.truth,
            shown,
            chosen_by,
        }
    }
}

/// The truth layer: every fact about the game and each seat.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Truth {
    /// Facts about the game as a whole.
    pub game: BTreeMap<Fact, Value>,
    /// Facts about each seat.
    pub seats: BTreeMap<SeatId, BTreeMap<Fact, Value>>,
}

impl Truth {
    /// The true value of a fact, if it's set.
    #[must_use]
    pub fn get(&self, subject: Subject, fact: &Fact) -> Option<&Value> {
        match subject {
            Subject::Game => self.game.get(fact),
            Subject::Seat(seat) => self.seats.get(&seat)?.get(fact),
        }
    }
}

/// The appearance layer: how seats appear to abilities, where that differs from the truth.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Appearance {
    /// What each seat appears as, per fact.
    pub seats: BTreeMap<SeatId, BTreeMap<Fact, Value>>,
}

/// Looks at a fact through the appearance step. Inside an ability, every read goes through
/// here; rules that run the game, such as end checks, read [`Truth`] directly.
///
/// Returns `None` if the fact isn't set.
#[must_use]
pub fn look(truth: &Truth, appearance: &Appearance, subject: Subject, fact: &Fact) -> Option<Look> {
    let true_value = truth.get(subject, fact)?.clone();
    let override_value = match subject {
        Subject::Seat(seat) => appearance.seats.get(&seat).and_then(|f| f.get(fact)),
        Subject::Game => None,
    };
    Some(match override_value {
        Some(shown) => Look {
            truth: true_value,
            shown: shown.clone(),
            chosen_by: Chooser::Appearance,
        },
        None => Look {
            shown: true_value.clone(),
            truth: true_value,
            chosen_by: Chooser::Truth,
        },
    })
}

/// One thing someone knows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Known {
    /// What it's about.
    pub about: Subject,
    /// Which fact.
    pub fact: Fact,
    /// The value they were given, which may not be true.
    pub value: Value,
    /// The batch they learned it in.
    pub learned_at: BatchIndex,
}

/// The knowledge layer: what everyone has been told.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Knowledge {
    /// What was announced to everyone.
    pub public: Vec<Known>,
    /// What each seat was told privately.
    pub seats: BTreeMap<SeatId, Vec<Known>>,
}

impl Knowledge {
    /// Everything a seat knows: public announcements, then what it was told, in order.
    #[must_use]
    pub fn for_seat(&self, seat: SeatId) -> Vec<Known> {
        let mut known = self.public.clone();
        if let Some(own) = self.seats.get(&seat) {
            known.extend(own.iter().cloned());
        }
        known.sort_by_key(|k| k.learned_at);
        known
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::name;

    fn team() -> Fact {
        Fact(name!("team"))
    }

    fn v(s: &str) -> Value {
        Value::Name(Name::new(s).unwrap())
    }

    #[test]
    fn a_look_without_an_appearance_rule_shows_the_truth() {
        let mut truth = Truth::default();
        truth
            .seats
            .entry(SeatId(1))
            .or_default()
            .insert(team(), v("hidden"));
        let got = look(
            &truth,
            &Appearance::default(),
            Subject::Seat(SeatId(1)),
            &team(),
        )
        .unwrap();
        assert_eq!(got.shown, v("hidden"));
        assert_eq!(got.truth, v("hidden"));
        assert_eq!(got.chosen_by, Chooser::Truth);
    }

    #[test]
    fn an_appearance_rule_changes_the_shown_value_and_keeps_the_truth() {
        let mut truth = Truth::default();
        truth
            .seats
            .entry(SeatId(1))
            .or_default()
            .insert(team(), v("hidden"));
        let mut appearance = Appearance::default();
        appearance
            .seats
            .entry(SeatId(1))
            .or_default()
            .insert(team(), v("open"));
        let got = look(&truth, &appearance, Subject::Seat(SeatId(1)), &team()).unwrap();
        assert_eq!(got.shown, v("open"));
        assert_eq!(got.truth, v("hidden"));
        assert_eq!(got.chosen_by, Chooser::Appearance);

        let replaced = got.replaced(v("other"), Chooser::Facilitator);
        assert_eq!(replaced.truth, v("hidden"));
        assert_eq!(replaced.shown, v("other"));
    }

    #[test]
    fn looking_at_an_unset_fact_gives_nothing() {
        assert_eq!(
            look(
                &Truth::default(),
                &Appearance::default(),
                Subject::Game,
                &team()
            ),
            None
        );
    }

    #[test]
    fn a_seat_knows_public_facts_and_its_own_but_not_others() {
        let known = |at| Known {
            about: Subject::Game,
            fact: team(),
            value: Value::Int(at),
            learned_at: BatchIndex(at.unsigned_abs()),
        };
        let mut k = Knowledge::default();
        k.public.push(known(2));
        k.seats.entry(SeatId(0)).or_default().push(known(1));
        k.seats.entry(SeatId(1)).or_default().push(known(3));
        let values: Vec<_> = k.for_seat(SeatId(0)).into_iter().map(|k| k.value).collect();
        assert_eq!(values, vec![Value::Int(1), Value::Int(2)]);
    }
}
