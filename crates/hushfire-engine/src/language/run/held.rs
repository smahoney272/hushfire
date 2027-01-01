//! Which abilities a seat or the game holds, and where each came from.

use std::collections::BTreeSet;

use crate::id::{Name, SeatId};
use crate::language::ast::{Borrowed, OnDouble};
use crate::language::rules::Rules;
use crate::language::store;
use crate::layers::Subject;
use crate::state::GameState;
use crate::value::Value;

use super::{Copy, Holder};

/// How a seat holds an ability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    /// Its role has it.
    Role,
    /// The role it believes it holds has it. It always malfunctions.
    Believed,
    /// It was granted, copied or taken, and is held on top of the role.
    Granted,
}

/// One ability a seat holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// The ability.
    pub ability: Name,
    /// How the seat holds it.
    pub origin: Origin,
    /// A granted copy owed a first night: at its next turn, it acts as on the first night.
    pub owed: bool,
}

/// What a seat holds now, in the order a [`Fire::Turn`]'s `copy` counts: its role's abilities, the
/// believed role's, then granted copies. An ability appears more than once only when its copies
/// each run.
#[must_use]
pub fn held(rules: &Rules, state: &GameState, seat: SeatId) -> Vec<Held> {
    copies(rules, state)
        .into_iter()
        .filter(|c| c.holder == Holder::Seat(seat))
        .map(|c| Held {
            origin: if c.believed {
                Origin::Believed
            } else if c.granted {
                Origin::Granted
            } else {
                Origin::Role
            },
            ability: c.ability,
            owed: c.owed,
        })
        .collect()
}

/// Every ability copy held now: the game's, then each seat's role abilities, the abilities of the
/// role it believes it holds, and granted copies, in seat order.
pub(super) fn copies(rules: &Rules, state: &GameState) -> Vec<Copy> {
    let mut out: Vec<Copy> = rules
        .game_abilities
        .iter()
        .map(|a| Copy {
            ability: a.clone(),
            holder: Holder::Game,
            source: None,
            team: None,
            borrowed: None,
            believed: false,
            granted: false,
            owed: false,
        })
        .collect();
    for &seat in &state.seats {
        let mut held: Vec<Copy> = Vec::new();
        let role = store::fact(state, Subject::Seat(seat), &store::ROLE);
        if let Some(role) = role.as_name().and_then(|r| rules.roles.get(r)) {
            held.extend(role.abilities.iter().map(|a| Copy {
                ability: a.clone(),
                holder: Holder::Seat(seat),
                source: Some(seat),
                team: None,
                borrowed: None,
                believed: false,
                granted: false,
                owed: false,
            }));
        }
        let believed = store::fact(state, Subject::Seat(seat), &store::BELIEVES);
        if let Some(role) = believed.as_name().and_then(|r| rules.roles.get(r)) {
            held.extend(role.abilities.iter().map(|a| Copy {
                ability: a.clone(),
                holder: Holder::Seat(seat),
                source: Some(seat),
                team: None,
                borrowed: None,
                believed: true,
                granted: false,
                owed: false,
            }));
        }
        for g in store::list(state, Subject::Seat(seat), &store::GRANTED) {
            let Some(ability) = store::field(&g, &store::F_ABILITY).as_name() else {
                continue;
            };
            held.push(Copy {
                ability: ability.clone(),
                holder: Holder::Seat(seat),
                source: store::field(&g, &store::F_SOURCE).as_seat(),
                team: Some(store::field(&g, &store::F_TEAM).clone()).filter(|t| *t != Value::Unit),
                borrowed: match store::field(&g, &store::F_BORROWED) {
                    Value::Name(n) if n.as_str() == "as-source" => Some(Borrowed::AsSource),
                    _ => None,
                },
                believed: false,
                granted: true,
                owed: store::field(&g, &store::F_FIRST_NIGHT) == &Value::Bool(true),
            });
        }
        let mut seen = BTreeSet::new();
        held.retain(|c| {
            let once = rules
                .abilities
                .get(&c.ability)
                .is_none_or(|a| a.signature.on_double == OnDouble::Once);
            seen.insert(c.ability.clone()) || !once
        });
        out.extend(held);
    }
    out
}
