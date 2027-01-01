//! Player states: what someone at the table can't do for now, such as a silenced player
//! ([ADR 0081](../../../docs/adr/0081-player-states.md)).
//!
//! A pack declares its states and what each withholds. One that declares none has the
//! [standard](standard) ones, so a Narrator can always use those.
//!
//! Whether a seat is in a state is a fact about it, [`fact`], announced to everyone. Abilities or
//! the Narrator set it.
//!
//! Visibility: a state is always public. What a state withholds is decided from what the table was
//! told, never from the truth, so a refusal can't tell anyone something they don't know.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::event::PlayerEvent;
use hushfire_engine::id::{Fact, Name, SeatId};
use hushfire_engine::language::rules::{Capability, Rules, StateDecl};
use hushfire_engine::language::store::player_state;
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;

/// Can't write in the game's channels.
pub const SILENCED: Name = name!("silenced");

/// Can't vote, or nominate anyone.
pub const VOTELESS: Name = name!("voteless");

/// The states the standard library words itself. A pack words any others.
pub const WORDED: [Name; 2] = [SILENCED, VOTELESS];

/// The states of a pack that declares none.
#[must_use]
pub fn standard() -> BTreeMap<Name, StateDecl> {
    let withholds = |what: &[Capability]| StateDecl {
        withholds: what.iter().copied().collect(),
    };
    BTreeMap::from([
        (SILENCED, withholds(&[Capability::Write])),
        (
            VOTELESS,
            withholds(&[Capability::Vote, Capability::Nominate]),
        ),
    ])
}

/// The states a game has: its rules' own, or the [standard](standard) ones.
#[must_use]
pub fn declared(rules: Option<&Rules>) -> BTreeMap<Name, StateDecl> {
    match rules.map(|rules| &rules.decls().states) {
        Some(own) if !own.is_empty() => own.clone(),
        _ => standard(),
    }
}

/// The seat fact that says whether a seat is in a state, `state-<id>`: `Bool`. None if the state's
/// name is too long for one.
#[must_use]
pub fn fact(state: &Name) -> Option<Fact> {
    player_state(state)
}

/// What the seats at the table can't do now, by the states the table was told they're in.
#[derive(Debug, Clone, Default)]
pub struct Withheld(BTreeMap<SeatId, BTreeSet<Capability>>);

impl Withheld {
    /// From everything the table has been told.
    #[must_use]
    pub fn of(rules: Option<&Rules>, state: &GameState) -> Self {
        let told = state.knowledge.public.iter();
        Self::told(rules, told.map(|k| (k.about, &k.fact, &k.value)))
    }

    /// From the events a screen has seen.
    #[must_use]
    pub fn seen(rules: Option<&Rules>, events: &[PlayerEvent]) -> Self {
        let told = events.iter().filter_map(|event| match event {
            PlayerEvent::Announced { about, fact, value } => Some((*about, fact, value)),
            _ => None,
        });
        Self::told(rules, told)
    }

    /// From what was announced, in order. The last word on each state counts.
    fn told<'a>(
        rules: Option<&Rules>,
        told: impl Iterator<Item = (Subject, &'a Fact, &'a Value)>,
    ) -> Self {
        let states: BTreeMap<Fact, StateDecl> = declared(rules)
            .into_iter()
            .filter_map(|(id, state)| Some((fact(&id)?, state)))
            .collect();
        let mut now: BTreeMap<(SeatId, &Fact), bool> = BTreeMap::new();
        for (about, fact, value) in told {
            if let Subject::Seat(seat) = about
                && states.contains_key(fact)
            {
                now.insert((seat, fact), *value == Value::Bool(true));
            }
        }
        let mut withheld: BTreeMap<SeatId, BTreeSet<Capability>> = BTreeMap::new();
        for ((seat, fact), _) in now.into_iter().filter(|(_, on)| *on) {
            let from = withheld.entry(seat).or_default();
            from.extend(states.get(fact).into_iter().flat_map(|s| &s.withholds));
        }
        Self(withheld)
    }

    /// Whether `seat` can still do this.
    #[must_use]
    pub fn leaves(&self, seat: SeatId, what: Capability) -> bool {
        self.0.get(&seat).is_none_or(|kept| !kept.contains(&what))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANA: SeatId = SeatId(0);
    const CAI: SeatId = SeatId(1);

    fn told(seat: SeatId, state: &Name, on: bool) -> PlayerEvent {
        PlayerEvent::Announced {
            about: Subject::Seat(seat),
            fact: fact(state).unwrap(),
            value: Value::Bool(on),
        }
    }

    #[test]
    fn a_state_takes_away_what_it_says_from_that_seat_until_its_lifted() {
        let mut events = vec![told(ANA, &VOTELESS, true)];
        let now = Withheld::seen(None, &events);
        assert!(!now.leaves(ANA, Capability::Vote));
        assert!(!now.leaves(ANA, Capability::Nominate));
        assert!(now.leaves(ANA, Capability::Write));
        assert!(now.leaves(CAI, Capability::Vote));
        events.push(told(ANA, &SILENCED, true));
        events.push(told(ANA, &VOTELESS, false));
        let now = Withheld::seen(None, &events);
        assert!(now.leaves(ANA, Capability::Vote));
        assert!(!now.leaves(ANA, Capability::Write));
    }

    #[test]
    fn a_state_the_game_doesnt_have_does_nothing() {
        let events = [told(ANA, &name!("jinxed"), true)];
        let now = Withheld::seen(None, &events);
        assert!(now.leaves(ANA, Capability::Write) && now.leaves(ANA, Capability::Vote));
    }
}
