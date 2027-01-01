//! What a new role can do, as patterns with settings, and the ability language each stands for.
//!
//! They're the ones in the pack authors' [pattern library](../../../docs/pack-authors/patterns.md).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::rule::Rule;

/// The mark a player keeps until dawn while a new role protects them.
pub(crate) const GUARDED: &str = "guarded";
/// The fact a role learns about its neighbours, for a team.
pub(crate) fn near(team: &str) -> String {
    format!("near-{team}")
}

/// One thing a role can do.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "is", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Pattern {
    /// At night, picks another player and learns their team.
    LearnTeam {
        /// Whether it's once a game, and not every night.
        once: bool,
    },
    /// At night, picks another player and learns their role.
    LearnRole {
        /// Whether it's once a game, and not every night.
        once: bool,
    },
    /// Every night, learns how many of the nearest living players, one each side, are on a team.
    CountNeighbours {
        /// The team.
        team: String,
    },
    /// At night, picks another player to kill.
    Kill {
        /// Whether it's once a game, and not every night.
        once: bool,
    },
    /// At night, picks another player, who survives being attacked that night.
    Protect {
        /// Whether it's once a game, and not every night.
        once: bool,
    },
    /// At night, does what its card says, which the Narrator carries out.
    Judged {
        /// Whether it's once a game, and not every night.
        once: bool,
    },
    /// Survives being attacked.
    Tough {
        /// Whether only the first time.
        once: bool,
    },
    /// Seems to be on a team to anyone who learns its team.
    Seems {
        /// The team.
        team: String,
    },
    /// Its vote counts for this many: 0, 2 or 3.
    Votes {
        /// How many.
        count: Votes,
    },
    /// If it's voted out, its team loses.
    Missed,
    /// Something of its own: when this happens, if that's so, then this. A role can have several.
    Rule(Rule),
}

/// How many votes one counts for, when it isn't one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Votes {
    /// It isn't counted.
    None,
    /// It counts twice.
    Two,
    /// It counts three times.
    Three,
}

/// Where a role comes in the night, among those already there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Turn {
    /// Before anyone attacks.
    First,
    /// Along with the attacks, so that whoever they kill still has their turn.
    WithAttacks,
    /// Once the rest is settled.
    Last,
}

impl Pattern {
    /// The id of the ability it makes, which no other pattern has.
    pub(crate) const fn id(&self) -> &'static str {
        match self {
            Self::LearnTeam { .. } => "learn-team",
            Self::LearnRole { .. } => "learn-role",
            Self::CountNeighbours { .. } => "count-neighbours",
            Self::Kill { .. } => "strike",
            Self::Protect { .. } => "guard",
            Self::Judged { .. } => "judged",
            Self::Tough { .. } => "tough",
            Self::Seems { .. } => "seems",
            Self::Votes { .. } => "votes",
            Self::Missed => "missed",
            Self::Rule(_) => "rule",
        }
    }

    /// The teams it names.
    pub(crate) fn teams(&self) -> impl Iterator<Item = &String> {
        let own = match self {
            Self::CountNeighbours { team } | Self::Seems { team } => Some(team),
            _ => None,
        };
        let rule = match self {
            Self::Rule(rule) => Some(rule.teams()),
            _ => None,
        };
        own.into_iter().chain(rule.into_iter().flatten())
    }

    /// When it has a turn at night, if it has one.
    pub(crate) const fn turn(&self) -> Option<Turn> {
        match self {
            Self::Protect { .. } => Some(Turn::First),
            Self::Kill { .. } => Some(Turn::WithAttacks),
            Self::LearnTeam { .. }
            | Self::LearnRole { .. }
            | Self::CountNeighbours { .. }
            | Self::Judged { .. } => Some(Turn::Last),
            Self::Rule(rule) => rule.turn(),
            Self::Tough { .. } | Self::Seems { .. } | Self::Votes { .. } | Self::Missed => None,
        }
    }

    /// Whether its holder is asked something at night.
    pub(crate) const fn acts_at_night(&self) -> bool {
        self.turn().is_some() && !matches!(self, Self::CountNeighbours { .. } | Self::Rule(_))
    }

    /// It in the ability language, for a role to have as one of its abilities, counted from 0.
    pub(crate) fn ability(&self, role: &str, at: usize) -> Value {
        let mut ability = self.rule(role);
        // Ids are the pack's, so two roles with the same pattern need their own.
        ability["id"] = match self {
            Self::Rule(_) => json!(format!("{}-{}", self.id_for(role), at.saturating_add(1))),
            _ => json!(self.id_for(role)),
        };
        if self.is_once() {
            ability["options"]["limit"] = json!({ "uses": 1 });
        }
        json!({ "ability": ability })
    }

    /// The id of the ability a role has from it.
    pub(crate) fn id_for(&self, role: &str) -> String {
        format!("{role}-{}", self.id())
    }

    const fn is_once(&self) -> bool {
        match self {
            Self::LearnTeam { once }
            | Self::LearnRole { once }
            | Self::Kill { once }
            | Self::Protect { once }
            | Self::Judged { once }
            | Self::Tough { once }
            | Self::Rule(Rule { once, .. }) => *once,
            _ => false,
        }
    }

    fn rule(&self, role: &str) -> Value {
        let at_night = json!({ "act": { "window": "night" } });
        let pick = |visits: bool| {
            let others = json!({ "players": { "cmp": ["it", "ne", "me"] } });
            json!({ "pick": { "var": "player", "from": others, "visit": visits } })
        };
        let learn = |facet: &str| {
            let value = json!({ "attr": { "of": { "get": "player" }, "facet": facet } });
            let tell = json!({
                "to": { "of": ["me"] }, "about": { "get": "player" }, "fact": facet, "value": value,
            });
            json!({ "trigger": at_night, "body": [pick(false), { "tell": tell }] })
        };
        match self {
            Self::LearnTeam { .. } => learn("team"),
            Self::LearnRole { .. } => learn("role"),
            Self::CountNeighbours { team } => count_neighbours(team),
            Self::Kill { .. } => {
                let kill = json!({ "target": { "get": "player" }, "cause": role });
                json!({ "trigger": at_night, "body": [pick(true), { "kill": kill }] })
            }
            Self::Protect { .. } => {
                let mark = json!({ "on": { "get": "player" }, "kind": GUARDED, "until": "dawn" });
                json!({ "trigger": at_night, "body": [pick(true), { "mark": mark }] })
            }
            Self::Judged { .. } => {
                let pick = json!({ "var": "asking", "from": { "of": [{ "name": "ask" }] } });
                json!({
                    "trigger": at_night,
                    "body": [{ "pick": pick }, { "judge": { "note": "required" } }],
                })
            }
            Self::Tough { .. } => {
                let of = |field: &str| json!({ "field": { "of": "event", "field": field } });
                let filter = json!({ "and": [
                    { "cmp": [of("target"), "eq", "me"] },
                    { "cmp": [of("cause"), "ne", { "name": "execution" }] },
                ] });
                let trigger = json!({ "intercept": { "event": "kill-attempt", "filter": filter } });
                json!({ "trigger": trigger, "body": ["cancel"] })
            }
            Self::Seems { team } => {
                let filter = json!({ "and": [
                    { "cmp": [arg("0"), "eq", "me"] },
                    { "cmp": [arg("1"), "eq", { "name": "team" }] },
                ] });
                always("registers", &filter, &json!({ "name": team }))
            }
            Self::Votes { count } => {
                let count = match count {
                    Votes::None => 0,
                    Votes::Two => 2,
                    Votes::Three => 3,
                };
                let mine = json!({ "cmp": [arg("0"), "eq", "me"] });
                always("vote-weight", &mine, &json!({ "int": count }))
            }
            Self::Rule(own) => own.ability(role),
            Self::Missed => {
                let of = |field: &str| json!({ "field": { "of": "event", "field": field } });
                let filter = json!({ "and": [
                    { "cmp": [of("victim"), "eq", "me"] },
                    { "cmp": [of("cause"), "eq", { "name": "execution" }] },
                ] });
                json!({
                    "trigger": { "event": { "event": "death", "filter": filter } },
                    "options": { "flags": { "dead-ok": true } },
                    "body": [{ "win": { "who": { "of": ["me"] }, "result": "lose" } }],
                })
            }
        }
    }
}

/// What an ability is asked about: the player, then the kind of fact.
fn arg(field: &str) -> Value {
    json!({ "field": { "of": "arg", "field": field } })
}

/// An ability that answers a question the rules ask, for as long as it's in play.
fn always(query: &str, filter: &Value, value: &Value) -> Value {
    json!({ "trigger": { "static": { "query": query, "filter": filter, "value": value } } })
}

/// Whether the player being looked at is living.
pub(crate) fn is_living() -> Value {
    json!({ "is": { "of": "it", "facet": "alive", "value": { "lit": { "bool": true } } } })
}

/// The living players nearest whoever has the role, one each side.
pub(crate) fn near_me() -> Value {
    json!({ "ring": { "from": "me", "k": { "int": 1 }, "skip": { "not": is_living() } } })
}

fn count_neighbours(team: &str) -> Value {
    // As they seem, like anything else that's learned.
    let on_team = json!({ "is": { "of": "it", "facet": "team", "value": { "name": team } } });
    let among = json!({ "where": [{ "value": { "get": "near" } }, on_team] });
    json!({
        "trigger": { "phase": { "phase": "night" } },
        "body": [
            { "let": { "var": "near", "value": { "set": near_me() } } },
            { "let": { "var": "count", "value": { "agg": { "agg": "count", "set": among } } } },
            { "tell": { "to": { "of": ["me"] }, "fact": near(team), "value": { "get": "count" } } },
        ],
    })
}
