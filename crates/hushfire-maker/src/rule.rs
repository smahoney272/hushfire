//! "When … if … then …": a rule put together from a fixed list of parts
//! ([ADR 0147](../../../docs/adr/0147-the-rule-builder.md)).
//!
//! Every combination that [`Rule::is_sound`] allows finishes. A rule about a death runs once for each, nobody dies
//! twice, and the others run once a night or once a game.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::pattern::{GUARDED, Turn, is_living, near_me};

/// The most conditions a rule can have.
const MOST_IFS: usize = 2;
/// The numbers of living players a rule can ask about.
const LIVING: std::ops::RangeInclusive<u8> = 2..=20;

/// The fact a role learns about how many of a team are living.
pub(crate) fn living(team: &str) -> String {
    format!("living-{team}")
}

/// Something that happens by itself.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// What sets it off.
    pub when: When,
    /// What has to be so as well: all of these, and at most two.
    pub only: Vec<Only>,
    /// What happens.
    pub then: Then,
    /// Whether it's once a game, and not every time.
    pub once: bool,
}

/// What sets a rule off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "is", rename_all = "kebab-case", deny_unknown_fields)]
pub enum When {
    /// Someone dies.
    Dies {
        /// Who.
        who: Who,
        /// How.
        how: How,
    },
    /// Night falls.
    Night,
    /// This many players are left, or fewer. It happens once.
    Left {
        /// How many: 2 to 20.
        living: u8,
    },
}

/// Whose death sets a rule off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Who {
    /// Whoever has the role.
    Me,
    /// Someone who sits next to them.
    Neighbour,
    /// Anyone else.
    Other,
}

/// How someone dies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum How {
    /// Any way.
    Any,
    /// They're voted out.
    VotedOut,
    /// Any way but being voted out.
    Killed,
}

/// Something that has to be so for a rule to do anything.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "is", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Only {
    /// Whoever died was on a team, as they seem.
    Side {
        /// The team.
        team: String,
    },
    /// At most this many players are living.
    AtMost {
        /// How many: 2 to 20.
        living: u8,
    },
    /// At least this many players are living.
    AtLeast {
        /// How many: 2 to 20.
        living: u8,
    },
}

/// What a rule does.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "is", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Then {
    /// Whoever has the role learns the role of the one who died. In a game that shows everyone the roles of the
    /// dead, that's nothing new.
    LearnRole,
    /// They learn which team another living player is on, drawn at random.
    Vision,
    /// They learn how many living players are on a team.
    Count {
        /// The team.
        team: String,
    },
    /// The nearest living players die, one each side.
    KillNeighbours,
    /// They survive being attacked until dawn.
    Guard,
    /// They change to a team.
    Join {
        /// The team.
        team: String,
    },
    /// Their team wins.
    Win,
    /// Their team loses.
    Lose,
}

impl Rule {
    /// Whether its parts go together, and its numbers are in range.
    pub(crate) fn is_sound(&self) -> bool {
        let other_dies = matches!(
            self.when,
            When::Dies {
                who: Who::Neighbour | Who::Other,
                ..
            }
        );
        let when = match self.when {
            When::Left { living } => LIVING.contains(&living),
            When::Dies { .. } | When::Night => true,
        };
        let only = self.only.iter().all(|only| match only {
            Only::Side { .. } => other_dies,
            Only::AtMost { living } | Only::AtLeast { living } => LIVING.contains(living),
        });
        let i_die = matches!(self.when, When::Dies { who: Who::Me, .. });
        let then = match self.then {
            Then::LearnRole => other_dies,
            // It's over by dawn, so it means nothing by day.
            Then::Guard => self.when == When::Night,
            // The dead learn nothing new, and don't change sides.
            Then::Vision | Then::Count { .. } | Then::Join { .. } => !i_die,
            Then::KillNeighbours | Then::Win | Then::Lose => true,
        };
        when && only && then && self.only.len() <= MOST_IFS
    }

    /// The teams it names.
    pub(crate) fn teams(&self) -> impl Iterator<Item = &String> {
        let then = match &self.then {
            Then::Count { team } | Then::Join { team } => Some(team),
            _ => None,
        };
        let only = self.only.iter().filter_map(|only| match only {
            Only::Side { team } => Some(team),
            Only::AtMost { .. } | Only::AtLeast { .. } => None,
        });
        only.chain(then)
    }

    /// The team it counts, if it counts one.
    pub(crate) const fn counts(&self) -> Option<&String> {
        match &self.then {
            Then::Count { team } => Some(team),
            _ => None,
        }
    }

    /// When it has a turn at night, if it has one.
    pub(crate) const fn turn(&self) -> Option<Turn> {
        match (&self.when, &self.then) {
            (When::Night, Then::Guard) => Some(Turn::First),
            (When::Night, Then::KillNeighbours) => Some(Turn::WithAttacks),
            (When::Night, _) => Some(Turn::Last),
            (When::Dies { .. } | When::Left { .. }, _) => None,
        }
    }

    /// It in the ability language, for a role with this id.
    pub(crate) fn ability(&self, role: &str) -> Value {
        let mut ability = json!({ "trigger": self.trigger(), "body": self.body(role) });
        if !self.only.is_empty() {
            let only: Vec<_> = self.only.iter().map(condition).collect();
            ability["guard"] = json!({ "and": only });
        }
        if matches!(self.when, When::Dies { who: Who::Me, .. }) {
            ability["options"] = json!({ "flags": { "dead-ok": true } });
        }
        ability
    }

    fn trigger(&self) -> Value {
        match self.when {
            When::Night => json!({ "phase": { "phase": "night" } }),
            When::Left { living } => json!({ "when": { "cond": count_living("le", living) } }),
            When::Dies { who, how } => {
                let victim = victim();
                let who = match who {
                    Who::Me => json!({ "cmp": [victim, "eq", "me"] }),
                    Who::Neighbour => {
                        json!({ "rel": { "a": "me", "b": victim, "relation": "adjacent" } })
                    }
                    Who::Other => json!({ "cmp": [victim, "ne", "me"] }),
                };
                let voted = |cmp: &str| {
                    let cause = json!({ "field": { "of": "event", "field": "cause" } });
                    json!({ "cmp": [cause, cmp, { "name": "execution" }] })
                };
                let filter = match how {
                    How::Any => who,
                    How::VotedOut => json!({ "and": [who, voted("eq")] }),
                    How::Killed => json!({ "and": [who, voted("ne")] }),
                };
                json!({ "event": { "event": "death", "filter": filter } })
            }
        }
    }

    fn body(&self, role: &str) -> Value {
        let learn = |about: Value, facet: &str| {
            let value = json!({ "attr": { "of": about, "facet": facet } });
            let me = json!({ "of": ["me"] });
            json!({ "tell": { "to": me, "about": about, "fact": facet, "value": value } })
        };
        match &self.then {
            Then::LearnRole => json!([learn(victim(), "role")]),
            Then::Vision => {
                let others = json!({ "and": [is_living(), { "cmp": ["it", "ne", "me"] }] });
                let from = json!({ "players": others });
                let drawn = json!({ "pick": { "var": "seen", "from": from, "by": "rand" } });
                json!([drawn, learn(json!({ "get": "seen" }), "team")])
            }
            Then::Count { team } => {
                let on_team =
                    json!({ "is": { "of": "it", "facet": "team", "value": { "name": team } } });
                let set = json!({ "players": { "and": [is_living(), on_team] } });
                let count = json!({ "agg": { "agg": "count", "set": set } });
                json!([{ "tell": { "to": { "of": ["me"] }, "fact": living(team), "value": count } }])
            }
            Then::KillNeighbours => {
                let kill = json!({ "kill": { "target": { "get": "near" }, "cause": role } });
                json!([{ "each": { "var": "near", "set": near_me(), "body": [kill] } }])
            }
            Then::Guard => {
                json!([{ "mark": { "on": "me", "kind": GUARDED, "until": "dawn" } }])
            }
            Then::Join { team } => {
                let set = json!({ "team": { "name": team } });
                json!([{ "become": { "target": "me", "set": set, "inform": true } }])
            }
            Then::Win => json!([{ "win": { "who": { "of": ["me"] }, "result": "win" } }]),
            Then::Lose => json!([{ "win": { "who": { "of": ["me"] }, "result": "lose" } }]),
        }
    }
}

/// Whoever died.
fn victim() -> Value {
    json!({ "field": { "of": "event", "field": "victim" } })
}

fn condition(only: &Only) -> Value {
    match only {
        Only::Side { team } => {
            json!({ "is": { "of": victim(), "facet": "team", "value": { "name": team } } })
        }
        Only::AtMost { living } => count_living("le", *living),
        Only::AtLeast { living } => count_living("ge", *living),
    }
}

fn count_living(cmp: &str, than: u8) -> Value {
    let living = json!({ "players": is_living() });
    json!({ "cmp": [{ "agg": { "agg": "count", "set": living } }, cmp, { "int": than }] })
}
