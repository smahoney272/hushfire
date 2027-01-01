//! How the game really went, which everyone sees once it's over
//! ([ADR 0079](../../../../docs/adr/0079-the-end-of-game-reveal.md)).
//!
//! This is the one part of a player's view that's built from the truth, so it exists only once
//! [`Event::Revealed`] is in the log. It holds each seat's role and side, when they changed, when
//! the seat died, what it was told beside the truth, and what its player did in secret, then what was put right by hand. Everything else in the log stays out:
//! words anyone wrote, who had longer to answer and what the Narrator noted about a player.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::ALIVE;
use super::build::{fact_text, told_truth};
use super::text::Text;
use super::view::{FactValue, ToldTruth};
use crate::event::{Event, PhaseEntry};
use crate::id::{Fact, ModuleId, Name, PhaseId, SeatId};
use crate::input::Input;
use crate::language::events::{ABILITIES, CHAIN_STOPPED};
use crate::language::store::{ROLE, TEAM};
use crate::layers::{Look, Subject};
use crate::log::GameLog;
use crate::state::GameState;
use crate::value::Value;

/// How the game really went. The same for every viewer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Reveal {
    /// Every seat the game had: those at the table in its order, then those that left.
    pub seats: Vec<RevealedSeat>,
    /// What was put right by hand, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Vec<PutRight>>"))]
    pub put_right: Vec<PutRight>,
}

/// Something that didn't come from the rules alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PutRight {
    /// When. Missing before the first phase.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub when: Option<When>,
    /// What.
    pub what: Text,
}

/// One seat's part in the game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RevealedSeat {
    /// The seat.
    pub seat: SeatId,
    /// Its role and side at the end.
    pub facts: Vec<FactValue>,
    /// What happened to it, in order.
    pub story: Vec<Happened>,
    /// What its player did in secret, in order, such as harming a mission.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Vec<Deed>>"))]
    pub did: Vec<Deed>,
}

/// Something a player did in secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Deed {
    /// When.
    pub when: When,
    /// What, in the module's words.
    pub what: Text,
}

/// Something that happened to a seat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Happened {
    /// When.
    pub when: When,
    /// What.
    pub what: What,
}

/// A point in the game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct When {
    /// The phase.
    pub phase: PhaseId,
    /// Which one it was, from 1. Missing if the game only had one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub number: Option<u32>,
}

/// What happened to a seat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum What {
    /// It was told something, which may not have been true.
    Told(ToldTruth),
    /// Its role or side changed.
    Became(FactValue),
    /// It died.
    #[serde(rename_all = "camelCase")]
    Died {
        /// When the table was told. Missing if it never was.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        announced: Option<When>,
    },
    /// It came back to life.
    Returned,
}

/// What players did in secret, which a module's event says.
type Deeds<'a> = dyn Fn(&ModuleId, &Name, &Value) -> Vec<(SeatId, Text)> + 'a;

/// What everyone is told about one of a module's events once the game is revealed.
type Aside<'a> = dyn Fn(&ModuleId, &Name, &Value) -> Option<Text> + 'a;

/// What was put right by hand, from what stands: going back, the Narrator's edits, chains of effects that were stopped, and
/// what a module says. What was undone isn't told, and neither is why, which are the Narrator's own words.
fn put_right(log: &GameLog, events: &[(Option<When>, &Event)], aside: &Aside<'_>) -> Vec<PutRight> {
    let edited = log.effective().into_iter().flat_map(|batch| {
        let edited = matches!(batch.input, Input::Edit { .. });
        batch.outcomes.iter().map(move |_| edited)
    });
    let said = events
        .iter()
        .zip(edited)
        .filter_map(|((when, event), edited)| {
            let what = match event {
                Event::Rewound { .. } => Text::new("went-back"),
                Event::ChainStopped => Text::new("chain-was-stopped"),
                Event::Module { module, name, .. }
                    if *module == ABILITIES && *name == CHAIN_STOPPED =>
                {
                    Text::new("chain-was-stopped")
                }
                Event::Module {
                    module, name, data, ..
                } => aside(module, name, data)?,
                Event::TruthSet {
                    subject,
                    fact,
                    value,
                } if edited && [&ALIVE.0, &ROLE, &TEAM].contains(&&fact.0) => {
                    fact_text("changed", *subject, fact, value)
                }
                _ => return None,
            };
            let when = when.clone();
            Some(PutRight { when, what })
        });
    said.collect()
}

/// Builds the reveal, or nothing until the log says the game is revealed.
pub(super) fn reveal(
    log: &GameLog,
    state: &GameState,
    deeds: &Deeds<'_>,
    aside: &Aside<'_>,
) -> Option<Reveal> {
    if !state.revealed {
        return None;
    }
    let events = timed(log);
    let mut did: BTreeMap<SeatId, Vec<Deed>> = BTreeMap::new();
    for (when, event) in &events {
        let (
            Some(when),
            Event::Module {
                module, name, data, ..
            },
        ) = (when, event)
        else {
            continue;
        };
        for (seat, what) in deeds(module, name, data) {
            let when = when.clone();
            did.entry(seat).or_default().push(Deed { when, what });
        }
    }
    let seats = state.seats.iter().chain(&state.gone);
    Some(Reveal {
        seats: seats
            .map(|seat| RevealedSeat {
                did: did.remove(seat).unwrap_or_default(),
                ..revealed(&events, state, *seat)
            })
            .collect(),
        put_right: put_right(log, &events, aside),
    })
}

fn revealed(events: &[(Option<When>, &Event)], state: &GameState, seat: SeatId) -> RevealedSeat {
    let facts = state.truth.seats.get(&seat);
    let facts = [ROLE, TEAM].into_iter().map(Fact).filter_map(|fact| {
        let value = facts?.get(&fact)?.into();
        Some(FactValue { fact, value })
    });
    let mut was: BTreeMap<Fact, Value> = BTreeMap::new();
    let mut story = Vec::new();
    for (at, (when, event)) in events.iter().enumerate() {
        let Some(when) = when else { continue };
        let what = match event {
            Event::Told { seat: to, look, .. } if *to == seat && !look_has_words(look) => {
                told_truth(event).map(What::Told)
            }
            Event::TruthSet {
                subject: Subject::Seat(about),
                fact,
                value,
            } if *about == seat => {
                let before = was.insert(fact.clone(), value.clone());
                // Roles are still being given out in the first phase.
                let dealing = events
                    .first()
                    .is_some_and(|(first, _)| first.as_ref() == Some(when));
                if *fact == ALIVE {
                    lived(before.as_ref(), value, || {
                        told_at(events.iter().skip(at), seat)
                    })
                } else if dealing || before.is_none_or(|b| b == *value) {
                    None
                } else if fact.0 == ROLE || fact.0 == TEAM {
                    Some(What::Became(FactValue {
                        fact: fact.clone(),
                        value: value.into(),
                    }))
                } else {
                    None
                }
            }
            _ => None,
        };
        story.extend(what.map(|what| Happened {
            when: when.clone(),
            what,
        }));
    }
    RevealedSeat {
        seat,
        facts: facts.collect(),
        story,
        did: Vec::new(),
    }
}

/// Whether what was told, or the truth, holds words someone wrote. Those were for whoever was
/// told, and may have been forgotten since.
pub(super) fn look_has_words(look: &Look) -> bool {
    fn has_words(value: &Value) -> bool {
        match value {
            Value::Text(_) => true,
            Value::List(values) => values.iter().any(has_words),
            Value::Map(values) => values.values().any(has_words),
            Value::Unit | Value::Bool(_) | Value::Int(_) | Value::Name(_) | Value::Seat(_) => false,
        }
    }
    has_words(&look.truth) || has_words(&look.shown)
}

/// A death or a return, if `value` changes whether the seat is alive.
fn lived(
    before: Option<&Value>,
    value: &Value,
    announced: impl FnOnce() -> Option<When>,
) -> Option<What> {
    let dead = |value: &Value| *value == Value::Bool(false);
    match (before.is_some_and(dead), dead(value)) {
        (false, true) => Some(What::Died {
            announced: announced(),
        }),
        (true, false) => Some(What::Returned),
        _ => None,
    }
}

/// When the table was first told that `seat` is dead in these events, unless it came back first.
fn told_at<'a>(
    mut events: impl Iterator<Item = &'a (Option<When>, &'a Event)>,
    seat: SeatId,
) -> Option<When> {
    let about_life = |event: &Event| match event {
        Event::Announced { about, fact, value } if *about == Subject::Seat(seat) => {
            (*fact == ALIVE && *value == Value::Bool(false)).then_some(true)
        }
        Event::TruthSet {
            subject: Subject::Seat(about),
            fact,
            value,
        } if *about == seat && *fact == ALIVE && *value == Value::Bool(true) => Some(false),
        _ => None,
    };
    let (when, told) = events.find_map(|(when, event)| Some((when, about_life(event)?)))?;
    when.clone().filter(|_| told)
}

/// Everything that stands, in order, with when it happened. A phase that picks up after another
/// interrupted it is still the same one.
pub(super) fn timed(log: &GameLog) -> Vec<(Option<When>, &Event)> {
    let mut entered: BTreeMap<&PhaseId, u32> = BTreeMap::new();
    let mut now: Option<(&PhaseId, u32)> = None;
    let mut timed = Vec::new();
    for event in log.effective().into_iter().flat_map(|b| &b.outcomes) {
        if let Event::PhaseEntered { phase, entry } = event {
            let count = entered.entry(phase).or_default();
            if *entry != PhaseEntry::Resume {
                *count = count.saturating_add(1);
            }
            now = Some((phase, *count));
        }
        timed.push((now, event));
    }
    let at = |(phase, count): (&PhaseId, u32)| When {
        phase: phase.clone(),
        number: (entered.get(phase) > Some(&1)).then_some(count),
    };
    timed
        .into_iter()
        .map(|(now, event)| (now.map(at), event))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::{AuthorityEpoch, EngineVersion, FreeTextRef};
    use crate::input::Actor;
    use crate::layers::Chooser;
    use crate::log::Batch;
    use crate::name;
    use crate::screen::text::Detail;

    const ANA: SeatId = SeatId(0);
    const BEN: SeatId = SeatId(1);

    fn enter(phase: Name) -> Event {
        Event::PhaseEntered {
            phase: PhaseId(phase),
            entry: PhaseEntry::Next,
        }
    }

    fn is(seat: SeatId, fact: Name, value: Value) -> Event {
        Event::TruthSet {
            subject: Subject::Seat(seat),
            fact: Fact(fact),
            value,
        }
    }

    fn alive(seat: SeatId, alive: bool) -> Event {
        is(seat, name!("alive"), Value::Bool(alive))
    }

    fn table_told(seat: SeatId, alive: bool) -> Event {
        Event::Announced {
            about: Subject::Seat(seat),
            fact: ALIVE,
            value: Value::Bool(alive),
        }
    }

    fn told(truth: Value, shown: Value) -> Event {
        Event::Told {
            seat: ANA,
            about: Subject::Seat(BEN),
            fact: Fact(name!("team")),
            look: Look {
                truth,
                shown,
                chosen_by: Chooser::Facilitator,
            },
        }
    }

    /// The reveal of a game where these things happened, ended and opened up.
    fn after(events: Vec<Event>) -> Reveal {
        let (log, state) = game(
            events
                .into_iter()
                .chain([Event::GameEnded, Event::Revealed]),
        );
        reveal(&log, &state, &|_, _, _| Vec::new(), &|_, _, _| None).unwrap()
    }

    fn game(events: impl IntoIterator<Item = Event>) -> (GameLog, GameState) {
        let mut log = GameLog::new(2, None);
        let mut state = GameState::new(2);
        for event in events {
            let index = log.next_index();
            state.apply(&event, index).unwrap();
            log.push(Batch {
                index,
                authority: AuthorityEpoch(0),
                engine: EngineVersion("test".into()),
                input: Input::Advance {
                    by: Actor::Facilitator,
                },
                outcomes: vec![event],
            })
            .unwrap();
        }
        (log, state)
    }

    fn when(phase: Name, number: Option<u32>) -> When {
        When {
            phase: PhaseId(phase),
            number,
        }
    }

    fn story(reveal: &Reveal, seat: SeatId) -> Vec<Happened> {
        reveal
            .seats
            .iter()
            .find(|s| s.seat == seat)
            .unwrap()
            .story
            .clone()
    }

    #[test]
    fn theres_nothing_until_the_game_is_opened_up() {
        let events = [
            enter(name!("night")),
            is(BEN, ROLE, Value::Name(name!("wolf"))),
            Event::GameEnded,
        ];
        let (log, state) = game(events);
        assert_eq!(
            reveal(&log, &state, &|_, _, _| Vec::new(), &|_, _, _| None),
            None
        );
    }

    #[test]
    fn a_role_that_changed_says_when_and_dealing_isnt_a_change() {
        let role = |role| is(BEN, ROLE, Value::Name(role));
        let reveal = after(vec![
            enter(name!("setup")),
            role(name!("guard")),
            role(name!("seer")),
            enter(name!("night")),
            role(name!("seer")),
            role(name!("wolf")),
            is(BEN, name!("claims"), Value::Name(name!("guard"))),
            is(BEN, name!("claims"), Value::Name(name!("seer"))),
        ]);
        let wolf = FactValue {
            fact: Fact(ROLE),
            value: Detail::Name(name!("wolf")),
        };
        assert_eq!(
            reveal.seats[1],
            RevealedSeat {
                seat: BEN,
                facts: vec![wolf.clone()],
                story: vec![Happened {
                    when: when(name!("night"), None),
                    what: What::Became(wolf),
                }],
                did: Vec::new(),
            }
        );
    }

    #[test]
    fn a_death_says_when_it_happened_and_when_the_table_was_told() {
        let night = || enter(name!("night"));
        let day = || enter(name!("day"));
        let reveal = after(vec![
            night(),
            alive(ANA, false),
            alive(BEN, false),
            day(),
            table_told(BEN, false),
            night(),
            alive(BEN, true),
            table_told(BEN, true),
            alive(BEN, false),
            day(),
        ]);
        let died = |night, announced| Happened {
            when: when(name!("night"), Some(night)),
            what: What::Died { announced },
        };
        assert_eq!(story(&reveal, ANA), [died(1, None)]);
        assert_eq!(
            story(&reveal, BEN),
            [
                died(1, Some(when(name!("day"), Some(1)))),
                Happened {
                    when: when(name!("night"), Some(2)),
                    what: What::Returned,
                },
                died(2, None),
            ]
        );
    }

    #[test]
    fn a_phase_picked_up_after_an_interruption_is_still_the_same_one() {
        let resumed = Event::PhaseEntered {
            phase: PhaseId(name!("day")),
            entry: PhaseEntry::Resume,
        };
        let interrupted = Event::PhaseEntered {
            phase: PhaseId(name!("trial")),
            entry: PhaseEntry::Interrupt,
        };
        let reveal = after(vec![
            enter(name!("day")),
            interrupted,
            resumed,
            alive(BEN, false),
        ]);
        assert_eq!(story(&reveal, BEN)[0].when, when(name!("day"), None));
    }

    #[test]
    fn a_death_the_table_never_heard_of_isnt_confused_with_a_later_one() {
        let reveal = after(vec![
            enter(name!("night")),
            alive(BEN, false),
            alive(BEN, true),
            alive(BEN, false),
            table_told(BEN, false),
        ]);
        let told = story(&reveal, BEN).into_iter().map(|h| match h.what {
            What::Died { announced } => Some(announced.is_some()),
            _ => None,
        });
        assert_eq!(told.collect::<Vec<_>>(), [Some(false), None, Some(true)]);
    }

    #[test]
    fn what_a_player_was_told_stands_beside_the_truth_and_who_chose_it() {
        let name = |name| Value::Name(name);
        let reveal = after(vec![
            enter(name!("night")),
            told(name(name!("wolves")), name(name!("village"))),
        ]);
        let [
            Happened {
                what: What::Told(told),
                ..
            },
        ] = &story(&reveal, ANA)[..]
        else {
            panic!("told once: {reveal:?}");
        };
        assert_eq!(told.told.value, Detail::Name(name!("village")));
        assert_eq!(told.truth, Detail::Name(name!("wolves")));
        assert_eq!(told.chosen_by, name!("facilitator"));
        assert!(!told.correct);
        assert_eq!(story(&reveal, BEN), []);
    }

    #[test]
    fn written_words_and_extra_time_stay_out_of_it() {
        let words = || Value::List(vec![Value::Text(FreeTextRef(7))]);
        let reveal = after(vec![
            enter(name!("night")),
            told(words(), Value::Unit),
            told(Value::Unit, words()),
            Event::ExtraTimeSet {
                seat: ANA,
                percent: 100,
            },
        ]);
        assert_eq!(story(&reveal, ANA), []);
    }

    #[test]
    fn someone_who_left_is_still_in_it() {
        let reveal = after(vec![
            enter(name!("night")),
            is(ANA, ROLE, Value::Name(name!("seer"))),
            Event::SeatLeft { seat: ANA },
        ]);
        let seats: Vec<SeatId> = reveal.seats.iter().map(|s| s.seat).collect();
        assert_eq!(seats, [BEN, ANA]);
        assert_ne!(reveal.seats[1].facts, []);
    }
}
