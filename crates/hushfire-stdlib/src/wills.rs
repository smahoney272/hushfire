//! Wills and notes: words of players' own that everyone reads once the table is told of a death
//! ([ADR 0186](../../../docs/adr/0186-wills-and-deafening.md)). The words never reach the engine, as with
//! [channels](crate::channels). This says who can write what, and whose is found with whom.
//!
//! Visibility: what's here is the authority's. A seat is told only what it can write itself, and everyone is told
//! only what words were found. That they're forged is for the Narrator, until the game is over.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::event::Event;
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::language::events::{ABILITIES, DEATH};
use hushfire_engine::language::rules::{Rules, Who};
use hushfire_engine::language::store::marked_by;
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::screen::ALIVE;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;

use crate::channels::{among, unknown};
use crate::day::shown_alive;

/// The marker on a player whose will won't be found.
pub const LOST: Name = name!("will-lost");

/// The marker on a player with whom the will its owner wrote is found, in place of their own.
pub const FORGED: Name = name!("will-forged");

/// Something a player can write to be read after a death.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Page {
    /// Their own will.
    Will,
    /// A note left on whoever they kill.
    Note,
    /// A will to be found in place of another's.
    Forgery,
}

/// Whose words are found as someone's will.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// Their own.
    Own,
    /// Nobody's: it's lost.
    Lost,
    /// What this seat wrote in its place.
    Forged(SeatId),
}

/// What's found with someone, once the table is told they're dead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    /// Who died.
    pub victim: SeatId,
    /// Which of their deaths this is, from 1. Someone who comes back can die again.
    pub nth: u32,
    /// Whose words are found as their will.
    pub will: Shown,
    /// Who left a note on them, if they were killed by someone who can.
    pub note: Option<SeatId>,
}

/// The wills of a game as they stand.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wills {
    /// Who can write each page now: only the living, as the table sees them.
    pub writers: BTreeMap<Page, BTreeSet<SeatId>>,
    /// What's been found so far, in the order the table was told of the deaths.
    pub found: Vec<Found>,
}

/// The wills of a game as it stands, or nothing if it has none. `history` is every event so far.
#[must_use]
pub fn wills<'a>(
    rules: &Rules,
    state: &GameState,
    history: impl Iterator<Item = &'a Event>,
) -> Option<Wills> {
    let decl = rules.decls().wills.as_ref()?;
    let living = |who: &[Who]| {
        let seats = state.seats.iter().copied();
        seats
            .filter(|s| shown_alive(state, *s) && among(who, state, *s))
            .collect()
    };
    let mut writers: BTreeMap<Page, BTreeSet<SeatId>> = BTreeMap::from([
        (Page::Will, living(&decl.who)),
        (Page::Note, living(&decl.notes)),
        (Page::Forgery, living(&decl.forgeries)),
    ]);
    writers.retain(|_, who| !who.is_empty());
    let mut found: Vec<Found> = Vec::new();
    let mut killers: BTreeMap<SeatId, SeatId> = BTreeMap::new();
    let mut dead: BTreeSet<SeatId> = BTreeSet::new();
    for event in history {
        match event {
            Event::Module {
                module, name, data, ..
            } if *module == ABILITIES && *name == DEATH => {
                let seat = |field: &Name| data.get(field).and_then(Value::as_seat);
                let Some(victim) = seat(&name!("victim")) else {
                    continue;
                };
                match seat(&name!("attacker")) {
                    Some(killer) if killer != victim => killers.insert(victim, killer),
                    _ => killers.remove(&victim),
                };
            }
            Event::Announced {
                about: Subject::Seat(victim),
                fact,
                value: Value::Bool(alive),
            } if *fact == ALIVE => {
                if *alive {
                    dead.remove(victim);
                    killers.remove(victim);
                } else if dead.insert(*victim) {
                    let killer = killers.get(victim).copied();
                    let before = found.iter().filter(|f| f.victim == *victim).count();
                    found.push(Found {
                        victim: *victim,
                        nth: u32::try_from(before).unwrap_or(u32::MAX).saturating_add(1),
                        will: shown(state, *victim),
                        note: killer.filter(|killer| among(&decl.notes, state, *killer)),
                    });
                }
            }
            _ => {}
        }
    }
    Some(Wills { writers, found })
}

/// Whose words are found as this seat's will, by the markers on it now. One that's lost stays lost, whoever forged it.
fn shown(state: &GameState, victim: SeatId) -> Shown {
    let on = Subject::Seat(victim);
    if marked_by(state, on, &LOST).is_some() {
        return Shown::Lost;
    }
    let forger = marked_by(state, on, &FORGED).flatten();
    forger.map_or(Shown::Own, Shown::Forged)
}

/// What's wrong with the wills these rules declare.
#[must_use]
pub fn problems(
    declared: &Rules,
    teams: &BTreeSet<Name>,
    roles: &BTreeSet<Name>,
) -> Vec<(Name, String)> {
    let Some(decl) = &declared.decls().wills else {
        return Vec::new();
    };
    let who = decl.who.iter().chain(&decl.notes).chain(&decl.forgeries);
    unknown(who, teams, roles)
        .map(|problem| (name!("wills"), problem))
        .collect()
}

#[cfg(test)]
mod tests {
    use hushfire_engine::id::BatchIndex;
    use hushfire_engine::language::rules::{RulesDef, WillsDecl};
    use hushfire_engine::language::store::place_marker;
    use hushfire_engine::layers::{Chooser, Look};
    use hushfire_engine::visibility::Visibility;

    use super::*;
    use crate::setup::TEAM;

    const ANA: SeatId = SeatId(0);
    const BEN: SeatId = SeatId(1);
    const CAI: SeatId = SeatId(2);
    const NOW: BatchIndex = BatchIndex(0);

    fn rules() -> Rules {
        let mut def = RulesDef::default();
        def.decls.wills = Some(WillsDecl {
            who: vec![Who::Everyone],
            notes: vec![Who::Team(name!("crooks"))],
            forgeries: Vec::new(),
        });
        Rules::compile(def).unwrap()
    }

    fn dies(victim: SeatId, attacker: Value) -> Event {
        let data = [
            (name!("victim"), Value::Seat(victim)),
            (name!("attacker"), attacker),
        ];
        Event::Module {
            module: ABILITIES,
            name: DEATH,
            data: Value::Map(data.into()),
            visibility: Visibility::TruthOnly,
        }
    }

    fn announced(seat: SeatId, alive: bool) -> Event {
        Event::Announced {
            about: Subject::Seat(seat),
            fact: ALIVE,
            value: Value::Bool(alive),
        }
    }

    /// Three players, where Ana is one of the crooks and has been told so.
    fn game() -> GameState {
        let mut state = GameState::new(3);
        let crook = Value::Name(name!("crooks"));
        let about = Subject::Seat(ANA);
        for event in [
            Event::TruthSet {
                subject: about,
                fact: TEAM,
                value: crook.clone(),
            },
            Event::Told {
                seat: ANA,
                about,
                fact: TEAM,
                look: Look {
                    truth: crook.clone(),
                    shown: crook,
                    chosen_by: Chooser::Truth,
                },
            },
        ] {
            state.apply(&event, NOW).unwrap();
        }
        state
    }

    fn found(state: &GameState, history: &[Event]) -> Vec<Found> {
        wills(&rules(), state, history.iter()).unwrap().found
    }

    #[test]
    fn a_will_is_found_once_the_table_is_told_and_a_note_only_from_who_may_leave_one() {
        let state = game();
        let killed = dies(CAI, Value::Seat(ANA));
        assert_eq!(found(&state, std::slice::from_ref(&killed)), []);
        let with = |will, note| Found {
            victim: CAI,
            nth: 1,
            will,
            note,
        };
        let told = [killed, announced(CAI, false)];
        assert_eq!(found(&state, &told), [with(Shown::Own, Some(ANA))]);
        // Ben isn't one of the crooks, and nobody killed someone the table put to death.
        for attacker in [Value::Seat(BEN), Value::Unit] {
            let told = [dies(CAI, attacker), announced(CAI, false)];
            assert_eq!(found(&state, &told), [with(Shown::Own, None)]);
        }
        // Someone who comes back can die again.
        let twice = [
            told[0].clone(),
            announced(CAI, false),
            announced(CAI, true),
            dies(CAI, Value::Unit),
            announced(CAI, false),
        ];
        let again = found(&state, &twice);
        assert_eq!((again[1].nth, again[1].note), (2, None));
    }

    #[test]
    fn a_will_can_be_lost_or_forged_and_a_lost_one_stays_lost() {
        let mut state = game();
        let told = [announced(CAI, false)];
        let marker = place_marker(&state, CAI, &FORGED, BEN);
        state.apply(&marker, NOW).unwrap();
        assert_eq!(found(&state, &told)[0].will, Shown::Forged(BEN));
        let marker = place_marker(&state, CAI, &LOST, ANA);
        state.apply(&marker, NOW).unwrap();
        assert_eq!(found(&state, &told)[0].will, Shown::Lost);
    }

    #[test]
    fn only_the_living_write_and_a_team_only_what_it_may() {
        let mut state = game();
        let writers = |state: &GameState| wills(&rules(), state, [].iter()).unwrap().writers;
        let all = [ANA, BEN, CAI].into();
        assert_eq!(
            writers(&state),
            BTreeMap::from([(Page::Will, all), (Page::Note, [ANA].into())])
        );
        state.apply(&announced(ANA, false), NOW).unwrap();
        assert_eq!(
            writers(&state),
            BTreeMap::from([(Page::Will, [BEN, CAI].into())])
        );
    }

    #[test]
    fn a_game_without_wills_has_none() {
        let rules = Rules::compile(RulesDef::default()).unwrap();
        assert_eq!(wills(&rules, &game(), [].iter()), None);
    }
}
