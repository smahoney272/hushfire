//! A night's schedule of slots, built only from public facts
//! ([ADR 0013](../../../../docs/adr/0013-release-points.md)).
//!
//! [`Schedule::build`] takes [`PublicFacts`], which can only be made from what everyone has been
//! told, and what the pack itself allows. It never sees the truth layer, so the shape of a night,
//! and when its results are released, can't depend on hidden state. Every listed role gets its
//! slot, in play or not. A drop-in role the table was told a seat holds counts as listed, from the
//! next night on ([ADR 0034](../../../../docs/adr/0034-drop-in-roles.md)): it's as public as the
//! role list.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::layers::{Known, Subject};
use hushfire_engine::value::Value;

use super::settings::{NightSettings, Nights, Style};
use super::{ALIVE, ROLE_LIST};
use crate::setup::DROP_IN_ROLE;

/// What everyone knows that a night's shape may depend on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicFacts {
    /// The night, counting from 1.
    pub night: u32,
    /// The published role list, if there is one, with the drop-in roles the table was told seats
    /// hold. Steps for roles not on it are left out.
    pub role_list: Option<BTreeSet<Name>>,
    /// Seats whose death has been announced.
    pub dead: BTreeSet<SeatId>,
}

impl PublicFacts {
    /// Reads the facts from public announcements, latest first.
    #[must_use]
    pub fn from_public(night: u32, public: &[Known]) -> Self {
        let role_list = public
            .iter()
            .rev()
            .find(|k| k.about == Subject::Game && k.fact == ROLE_LIST)
            .and_then(|k| k.value.as_list())
            .map(|roles| roles.iter().filter_map(Value::as_name).cloned().collect());
        // Each seat's latest drop-in role, as the table was told it.
        let mut drop_ins: BTreeMap<SeatId, Name> = BTreeMap::new();
        for known in public.iter().filter(|k| k.fact == DROP_IN_ROLE) {
            if let (Subject::Seat(seat), Some(role)) = (known.about, known.value.as_name()) {
                drop_ins.insert(seat, role.clone());
            }
        }
        let role_list = role_list.map(|mut roles: BTreeSet<Name>| {
            roles.extend(drop_ins.into_values());
            roles
        });
        let mut dead = BTreeSet::new();
        for known in public.iter().filter(|k| k.fact == ALIVE) {
            if let Subject::Seat(seat) = known.about {
                if known.value == Value::Bool(false) {
                    dead.insert(seat);
                } else {
                    dead.remove(&seat);
                }
            }
        }
        Self {
            night,
            role_list,
            dead,
        }
    }
}

/// One slot of a night.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Slot {
    /// The Narrator prepares the night. Nobody wakes.
    Planning,
    /// These steps wake, by their index in the settings.
    Steps(Vec<usize>),
}

/// A night's slots, in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schedule {
    /// The slots.
    pub slots: Vec<Slot>,
}

impl Schedule {
    /// Builds tonight's schedule. `late` holds the first-night steps that keep a slot on later
    /// nights, for seats owed a first night as their role: those whose role the pack can give a
    /// seat mid-game.
    #[must_use]
    pub fn build(settings: &NightSettings, facts: &PublicFacts, late: &BTreeSet<usize>) -> Self {
        let mut slots = Vec::new();
        if settings.planning {
            slots.push(Slot::Planning);
        }
        let mut current: Vec<usize> = Vec::new();
        for (index, step) in settings.steps.iter().enumerate() {
            let listed = facts
                .role_list
                .as_ref()
                .is_none_or(|roles| roles.contains(&step.role));
            let tonight = step.nights.includes(facts.night)
                || step.nights == Nights::First && facts.night > 1 && late.contains(&index);
            if !listed || !tonight {
                continue;
            }
            let joins = match settings.style {
                Style::Simultaneous => true,
                Style::Ordered => step.with_previous,
            };
            if !joins && !current.is_empty() {
                slots.push(Slot::Steps(std::mem::take(&mut current)));
            }
            current.push(index);
        }
        if !current.is_empty() {
            slots.push(Slot::Steps(current));
        }
        Self { slots }
    }
}

#[cfg(test)]
mod tests {
    use hushfire_engine::id::BatchIndex;
    use hushfire_engine::name;

    use super::*;
    use crate::night::settings::{
        Acts, Borrowed, Borrowers, Doubles, Fallback, KilledEarlier, Newcomers, Nights, Release,
        StepSpec,
    };

    fn step(role: Name) -> StepSpec {
        StepSpec {
            role,
            nights: Nights::Every,
            acts: Acts::Each,
            priority: 0,
            release: Release::SlotEnd,
            with_previous: false,
            fallback: Fallback::None,
            killed_earlier: KilledEarlier::Acts,
            borrowed: Borrowed::Here,
            borrowers: Borrowers::Alone,
            doubles: Doubles::OneChoice,
            newcomers: Newcomers::Wake,
        }
    }

    fn settings(style: Style, steps: Vec<StepSpec>) -> NightSettings {
        NightSettings {
            narrator: super::super::settings::NarratorChoices::Defaults,
            style,
            planning: false,
            deaths: hushfire_engine::screen::view::DeathNews::Told,
            pad: true,
            reveal: None,
            steps,
            rules: Vec::new(),
            seconds: None,
            least_seconds: None,
            parallel: false,
        }
    }

    fn facts(night: u32) -> PublicFacts {
        PublicFacts {
            night,
            role_list: None,
            dead: BTreeSet::new(),
        }
    }

    #[test]
    fn an_ordered_night_gives_each_step_its_own_slot() {
        let s = settings(
            Style::Ordered,
            vec![step(name!("a")), step(name!("b")), step(name!("c"))],
        );
        assert_eq!(
            Schedule::build(&s, &facts(1), &BTreeSet::new()).slots,
            vec![
                Slot::Steps(vec![0]),
                Slot::Steps(vec![1]),
                Slot::Steps(vec![2])
            ]
        );
    }

    #[test]
    fn a_simultaneous_night_wakes_every_step_in_one_slot() {
        let s = settings(
            Style::Simultaneous,
            vec![step(name!("a")), step(name!("b"))],
        );
        assert_eq!(
            Schedule::build(&s, &facts(1), &BTreeSet::new()).slots,
            vec![Slot::Steps(vec![0, 1])]
        );
    }

    #[test]
    fn steps_can_wake_with_the_one_before_and_planning_comes_first() {
        let mut b = step(name!("b"));
        b.with_previous = true;
        let mut s = settings(Style::Ordered, vec![step(name!("a")), b, step(name!("c"))]);
        s.planning = true;
        assert_eq!(
            Schedule::build(&s, &facts(1), &BTreeSet::new()).slots,
            vec![
                Slot::Planning,
                Slot::Steps(vec![0, 1]),
                Slot::Steps(vec![2])
            ]
        );
    }

    #[test]
    fn the_first_night_can_differ_from_later_ones() {
        let mut first = step(name!("a"));
        first.nights = Nights::First;
        let mut later = step(name!("b"));
        later.nights = Nights::Later;
        let s = settings(Style::Ordered, vec![first, later]);
        assert_eq!(
            Schedule::build(&s, &facts(1), &BTreeSet::new()).slots,
            vec![Slot::Steps(vec![0])]
        );
        assert_eq!(
            Schedule::build(&s, &facts(2), &BTreeSet::new()).slots,
            vec![Slot::Steps(vec![1])]
        );
    }

    #[test]
    fn a_first_night_step_can_keep_a_later_slot_for_newcomers() {
        let mut first = step(name!("a"));
        first.nights = Nights::First;
        let s = settings(Style::Ordered, vec![first, step(name!("b"))]);
        let late = BTreeSet::from([0]);
        assert_eq!(
            Schedule::build(&s, &facts(2), &late).slots,
            vec![Slot::Steps(vec![0]), Slot::Steps(vec![1])]
        );
        assert_eq!(
            Schedule::build(&s, &facts(2), &BTreeSet::new()).slots,
            vec![Slot::Steps(vec![1])]
        );
    }

    #[test]
    fn roles_off_the_published_list_get_no_slot() {
        let s = settings(Style::Ordered, vec![step(name!("a")), step(name!("b"))]);
        let mut f = facts(1);
        f.role_list = Some(BTreeSet::from([name!("b")]));
        assert_eq!(
            Schedule::build(&s, &f, &BTreeSet::new()).slots,
            vec![Slot::Steps(vec![1])]
        );
    }

    #[test]
    fn public_facts_read_the_latest_role_list_and_announced_deaths() {
        let known = |about, fact: hushfire_engine::id::Fact, value| Known {
            about,
            fact,
            value,
            learned_at: BatchIndex(0),
        };
        let roles = |names: Vec<Name>| Value::List(names.into_iter().map(Value::Name).collect());
        let public = vec![
            known(Subject::Game, ROLE_LIST, roles(vec![name!("a")])),
            known(Subject::Game, ROLE_LIST, roles(vec![name!("b")])),
            known(Subject::Seat(SeatId(1)), ALIVE, Value::Bool(false)),
            known(Subject::Seat(SeatId(2)), ALIVE, Value::Bool(false)),
            known(Subject::Seat(SeatId(2)), ALIVE, Value::Bool(true)),
        ];
        let f = PublicFacts::from_public(3, &public);
        assert_eq!(f.night, 3);
        assert_eq!(f.role_list, Some(BTreeSet::from([name!("b")])));
        assert_eq!(f.dead, BTreeSet::from([SeatId(1)]));
    }
}
