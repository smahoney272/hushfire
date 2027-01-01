//! Who wakes for a step, and for which of their abilities.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::language::run;
use hushfire_engine::language::run::Origin;
use hushfire_engine::language::store::stopped;
use hushfire_engine::layers::Subject;
use hushfire_engine::name;
use hushfire_engine::rng::DetRng;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::data::{int, map, set_timer};
use crate::night::record::Wake;
use crate::night::schedule::Slot;
use crate::night::settings::{Acts, Borrowed, Borrowers, Doubles, KilledEarlier, StepSpec};
use crate::night::{MODULE, NIGHT_TIMER, ROLE, SLOT_OPENED, WOKEN};
use crate::setup::BELIEVES;

use super::options::ask_value;
use super::{FIRST_NIGHTS_FACT, Night, TURN, module_event, role_turns};

impl Night<'_> {
    /// Opens slot `index`, or ends the night if there is none.
    pub(super) fn open(&mut self, index: usize, rng: &mut DetRng) {
        let Some(slot) = self.record.slots.get(index).cloned() else {
            self.dawn(rng);
            return;
        };
        self.record.slot = Some(index);
        self.record.woken.clear();
        self.record.choices.clear();
        self.record.asking = None;
        self.record.asked = None;
        self.record.decisions.clear();
        let dead = self.publicly_dead();
        let steps = match &slot {
            Slot::Planning => Vec::new(),
            Slot::Steps(steps) => steps.clone(),
        };
        let roles: Vec<Value> = steps
            .iter()
            .filter_map(|s| self.settings.steps.get(*s))
            .map(|s| Value::Name(s.role.clone()))
            .collect();
        self.events.push(module_event(
            SLOT_OPENED,
            map([
                (name!("night"), Value::Int(i64::from(self.record.night))),
                (name!("slot"), int(index)),
                (name!("slots"), int(self.record.slots.len())),
                (name!("roles"), Value::List(roles)),
                (name!("planning"), Value::Bool(slot == Slot::Planning)),
            ]),
            Visibility::Public,
        ));

        if let Some(seconds) = self.settings.seconds.filter(|_| slot != Slot::Planning) {
            self.publish(set_timer(MODULE, NIGHT_TIMER, seconds));
        }

        // Who wakes comes from the truth, but only the woken seat ever sees it.
        let living: Vec<SeatId> = self
            .state
            .seats
            .iter()
            .copied()
            .filter(|s| !dead.contains(s))
            .collect();
        for &step_index in &steps {
            let start = self.record.woken.len();
            let wakes = self.wakes(step_index, &living, &dead);
            self.record.woken.extend(wakes);
            for at in start..self.record.woken.len() {
                self.announce_wake(at, rng);
            }
        }
        if slot == Slot::Planning {
            self.prepare_questions(rng);
        }
        if self.settings.pad && slot != Slot::Planning {
            let awake: BTreeSet<SeatId> = self.record.woken.iter().map(|w| w.seat).collect();
            for seat in living.into_iter().filter(|s| !awake.contains(s)) {
                self.record.woken.push(Wake::of(seat, None));
                self.events.push(module_event(
                    WOKEN,
                    map([
                        (name!("role"), Value::Unit),
                        (name!("with"), Value::List(Vec::new())),
                        (name!("ask"), Value::Unit),
                    ]),
                    Visibility::seat(seat),
                ));
            }
        }
    }

    /// The turns a step has in the open slot: its role's holders, then borrowers of its
    /// abilities, then copies borrowed from other steps that wake with their holder's role here.
    /// A seat whose death is public wakes only for a step whose abilities work while dead
    /// (ADR 0040).
    pub(super) fn wakes(
        &self,
        step_index: usize,
        living: &[SeatId],
        dead: &BTreeSet<SeatId>,
    ) -> Vec<Wake> {
        let Some(step) = self.settings.steps.get(step_index) else {
            return Vec::new();
        };
        let everyone: Vec<SeatId>;
        let living = if self.works_dead(step) {
            everyone = self.state.seats.clone();
            everyone.as_slice()
        } else {
            living
        };
        // A first-night step on a later night wakes only seats owed a first night in it.
        let late = !step.nights.includes(self.record.night);
        let together = step.acts == Acts::Together;
        let mut wakes = Vec::new();
        let mut holders: Vec<SeatId> = living
            .iter()
            .copied()
            .filter(|s| self.holds_role(*s, &step.role))
            .filter(|s| !late || self.owed(*s, &step.role))
            .collect();
        // A group acts through the first to wake, so one whose abilities a state stops comes last.
        if together && let Some(rules) = self.rules {
            holders.sort_by_key(|seat| stopped(rules, &self.state, *seat));
        }
        for &seat in &holders {
            let first = self.owed(seat, &step.role);
            wakes.extend(self.turns(seat, step_index, None, together, first));
        }
        for &seat in living {
            if self.holds_role(seat, &step.role) || !self.borrows(seat, &step.role, late) {
                continue;
            }
            let here = match step.borrowed {
                Borrowed::Here => true,
                Borrowed::WithHolder => self.own_step(seat).is_none(),
            };
            if here {
                let group = together && step.borrowers == Borrowers::Join;
                wakes.extend(self.turns(seat, step_index, None, group, false));
            }
        }
        for &seat in &holders {
            if self.own_step(seat) != Some(step_index) {
                continue;
            }
            for (other_index, other) in self.settings.steps.iter().enumerate() {
                let tonight = self.scheduled().contains(&other_index);
                let late = !other.nights.includes(self.record.night);
                if other_index == step_index
                    || other.borrowed != Borrowed::WithHolder
                    || !tonight
                    || (dead.contains(&seat) && !self.works_dead(other))
                    || self.holds_role(seat, &other.role)
                    || !self.borrows(seat, &other.role, late)
                {
                    continue;
                }
                wakes.extend(self.turns(seat, step_index, Some(other_index), false, false));
            }
        }
        wakes
    }

    /// Whether a step's role has an ability for this phase that works while its holder is dead.
    fn works_dead(&self, step: &StepSpec) -> bool {
        self.rules.is_some_and(|rules| {
            role_turns(rules, &step.role, self.phase).any(|ability| ability.options.flags.dead_ok)
        })
    }

    /// Whether a seat's turn runs its abilities even though it's dead: only a seat killed earlier
    /// tonight, whose death isn't public, and only when the step says it acts. A seat whose death
    /// is public was woken for abilities that work while dead, and nothing else of its runs.
    pub(super) fn even_if_dead(&self, source: &StepSpec, seat: SeatId) -> bool {
        source.killed_earlier == KilledEarlier::Acts && !self.publicly_dead().contains(&seat)
    }

    /// A seat's turns in a step with one step's abilities: one, or one for each copy it holds
    /// when the step gives each copy its own choice.
    pub(super) fn turns(
        &self,
        seat: SeatId,
        step: usize,
        from: Option<usize>,
        group: bool,
        first: bool,
    ) -> Vec<Wake> {
        let wake = Wake {
            seat,
            step: Some(step),
            from,
            copy: None,
            group,
            first,
        };
        let Some(source) = self.settings.steps.get(from.unwrap_or(step)) else {
            return vec![wake];
        };
        let copies = self.rules.map_or(1, |rules| {
            role_turns(rules, &source.role, self.phase)
                .map(|ability| self.copies(rules, seat, &ability.id))
                .max()
                .unwrap_or(1)
        });
        if group || copies < 2 || source.doubles == Doubles::OneChoice {
            return vec![wake];
        }
        (0..copies)
            .map(|copy| Wake {
                copy: Some(copy),
                ..wake.clone()
            })
            .collect()
    }

    /// Tells a woken seat about its turn `at`: the role whose abilities it uses, its group, what
    /// it's asked, and which of its turns this is.
    fn announce_wake(&mut self, at: usize, rng: &DetRng) {
        let Some(wake) = self.record.woken.get(at).cloned() else {
            return;
        };
        let role = wake
            .source()
            .and_then(|s| self.settings.steps.get(s))
            .map_or(Value::Unit, |s| Value::Name(s.role.clone()));
        // Shown in seat order. The group acts through the first to wake, a holder of the role.
        let with = if wake.group {
            let seats: BTreeSet<SeatId> = self.record.group(at).into_iter().collect();
            seats.into_iter().map(Value::Seat).collect()
        } else {
            Vec::new()
        };
        let ask = ask_value(self.ask(at, rng).as_ref());
        let mut entries = BTreeMap::from([
            (name!("role"), role),
            (name!("with"), Value::List(with)),
            (name!("ask"), ask),
        ]);
        let turn = self.record.turn(at);
        if turn > 0 {
            entries.insert(TURN, int(turn));
        }
        self.events.push(module_event(
            WOKEN,
            Value::Map(entries),
            Visibility::seat(wake.seat),
        ));
    }

    /// Whether a seat holds a role, or believes it does.
    fn holds_role(&self, seat: SeatId, role: &Name) -> bool {
        let role = Value::Name(role.clone());
        let truth = &self.state.truth;
        truth.get(Subject::Seat(seat), &ROLE) == Some(&role)
            || truth.get(Subject::Seat(seat), &BELIEVES) == Some(&role)
    }

    /// Whether a seat is owed a first night as a role.
    pub(super) fn owed(&self, seat: SeatId, role: &Name) -> bool {
        let owed = self
            .state
            .truth
            .get(Subject::Seat(seat), &FIRST_NIGHTS_FACT);
        let owed = owed.and_then(Value::as_list).unwrap_or_default();
        owed.contains(&Value::Name(role.clone()))
    }

    /// Whether a seat holds a borrowed copy of an ability a role has turns with.
    /// With `owed`, only a copy owed a first night counts.
    fn borrows(&self, seat: SeatId, role: &Name, owed: bool) -> bool {
        !self.owed_copies(seat, role, owed).is_empty()
    }

    /// The abilities a role has turns with that a seat holds a borrowed copy of: any, or with
    /// `owed`, only those owed a first night.
    pub(super) fn owed_copies(&self, seat: SeatId, role: &Name, owed: bool) -> Vec<Name> {
        let Some(rules) = self.rules else {
            return Vec::new();
        };
        let held = run::held(rules, &self.state, seat);
        let borrowed = |h: &&run::Held| h.origin == Origin::Granted && (h.owed || !owed);
        let held: Vec<&run::Held> = held.iter().filter(borrowed).collect();
        role_turns(rules, role, self.phase)
            .filter(|ability| held.iter().any(|h| h.ability == ability.id))
            .map(|ability| ability.id.clone())
            .collect()
    }

    /// How many copies of an ability a seat holds, at least one.
    pub(super) fn copies(&self, rules: &Rules, seat: SeatId, ability: &Name) -> usize {
        let held = run::held(rules, &self.state, seat);
        held.iter().filter(|h| h.ability == *ability).count().max(1)
    }

    /// Every step with a slot tonight.
    fn scheduled(&self) -> BTreeSet<usize> {
        let slots = self.record.slots.iter();
        slots
            .flat_map(|slot| match slot {
                Slot::Planning => Vec::new(),
                Slot::Steps(steps) => steps.clone(),
            })
            .collect()
    }

    /// The first step tonight that wakes a seat for its own role, if any.
    fn own_step(&self, seat: SeatId) -> Option<usize> {
        let scheduled = self.scheduled();
        let order = self.record.slots.iter().flat_map(|slot| match slot {
            Slot::Planning => Vec::new(),
            Slot::Steps(steps) => steps.clone(),
        });
        order.into_iter().find(|index| {
            scheduled.contains(index)
                && self.settings.steps.get(*index).is_some_and(|step| {
                    self.holds_role(seat, &step.role)
                        && (step.nights.includes(self.record.night) || self.owed(seat, &step.role))
                })
        })
    }
}
