//! Changing what a seat is and holds: becoming a role, swapping, and granting abilities.

use std::collections::BTreeMap;

use crate::event::Event;
use crate::id::{Fact, Name, SeatId};
use crate::language::ast::{
    Borrowed, Chooser, Default, Occurrence, OnEnter, Pick, PromptKind, Toggle, Trigger,
};
use crate::language::run::{Copy, Flow, Frame, Holder, Run};
use crate::language::{events, store};
use crate::layers::{Chooser as LookChooser, Look, Subject};
use crate::name;
use crate::value::Value;
use crate::visibility::Visibility;

use super::{GrantCopy, toggle_name};

impl Run<'_> {
    pub(super) fn become_(
        &mut self,
        f: &mut Frame,
        target: SeatId,
        mut values: BTreeMap<Name, Value>,
        inform: bool,
        on_enter: OnEnter,
    ) -> Flow {
        let subject = Subject::Seat(target);
        let change = store::record([
            (name!("seat"), Value::Seat(target)),
            (store::F_FACETS, Value::Map(values.clone())),
        ]);
        let Some(change) = self.intercept(f, &events::ROLE_CHANGED, change)? else {
            return Ok(());
        };
        if let Some(m) = change.get(&store::F_FACETS).and_then(Value::as_map) {
            values.clone_from(m);
        }
        let was_alive = store::alive(&self.state, target);
        let new_role = values.get(&store::ROLE).cloned();
        let role_changed = new_role
            .as_ref()
            .is_some_and(|role| *role != store::fact(&self.state, subject, &store::ROLE));
        if let Some(role) = new_role.as_ref().filter(|_| role_changed) {
            // The old role leaves, taking its state with it.
            self.put_role_state(target, (Vec::new(), Value::Unit, Value::Unit))?;
            if let Some(r) = role.as_name().and_then(|r| self.rules.roles.get(r)) {
                for (facet, v) in &r.facets {
                    if !values.contains_key(facet) {
                        self.write(subject, facet, v.clone())?;
                    }
                }
            }
        }
        for (facet, v) in &values {
            if *facet == store::ALIVE && v.as_bool() == Some(false) && was_alive {
                let death = store::record([
                    (name!("victim"), Value::Seat(target)),
                    (name!("attacker"), store::seat_value(f.me)),
                    (name!("cause"), Value::Name(name!("become"))),
                ]);
                self.die(f, death)?;
                continue;
            }
            self.write(subject, facet, v.clone())?;
        }
        self.raise(events::ROLE_CHANGED, change, Visibility::TruthOnly)?;
        if values.get(&store::ALIVE) == Some(&Value::Bool(true)) && !was_alive {
            let data = store::record([(name!("seat"), Value::Seat(target))]);
            self.raise(events::REVIVED, data, Visibility::TruthOnly)?;
        }
        if inform {
            for (facet, v) in &values {
                self.commit(Event::Told {
                    seat: target,
                    about: subject,
                    fact: Fact(facet.clone()),
                    look: Look {
                        truth: v.clone(),
                        shown: v.clone(),
                        chosen_by: LookChooser::Truth,
                    },
                })?;
            }
        }
        if let Some(role) = new_role.as_ref().and_then(Value::as_name) {
            self.enter_role(f, target, role, on_enter, role_changed)?;
        }
        Ok(())
    }

    /// Runs a new role's setup and first-night abilities, or owes the seat a first night as it,
    /// if its policy says so. A seat that already held the role is owed nothing.
    fn enter_role(
        &mut self,
        f: &Frame,
        seat: SeatId,
        role: &Name,
        on_enter: OnEnter,
        changed: bool,
    ) -> Flow {
        if on_enter == OnEnter::Night {
            let subject = Subject::Seat(seat);
            let mut owed = store::list(&self.state, subject, &store::FIRST_NIGHTS);
            let entry = Value::Name(role.clone());
            if changed && !owed.contains(&entry) {
                owed.push(entry);
                self.write(subject, &store::FIRST_NIGHTS, Value::List(owed))?;
            }
            return Ok(());
        }
        if !self.enters_now(f, on_enter)? {
            return Ok(());
        }
        let abilities = self
            .rules
            .roles
            .get(role)
            .map_or_default(|r| r.abilities.clone());
        for a in abilities {
            if self.first_night_only(&a) {
                let copy = Copy {
                    ability: a,
                    holder: Holder::Seat(seat),
                    source: Some(seat),
                    team: None,
                    borrowed: None,
                    believed: false,
                    granted: false,
                    owed: false,
                };
                self.fire_copy(&copy, Value::Unit)?;
            }
        }
        Ok(())
    }

    /// Whether an ability acts only on the first night.
    fn first_night_only(&self, ability: &Name) -> bool {
        self.rules.abilities.get(ability).is_some_and(|ab| {
            matches!(
                &ab.trigger,
                Trigger::Phase {
                    n: Occurrence::First,
                    ..
                }
            )
        })
    }

    /// Whether the phase an ability acts in has begun, so a copy granted now has missed its
    /// first night there. A host may run it on the first night only, whatever its trigger says.
    fn past_first_night(&self, ability: &Name) -> bool {
        self.rules
            .abilities
            .get(ability)
            .is_some_and(|ab| match &ab.trigger {
                Trigger::Phase { phase, .. } => self.counter(phase.as_str()) >= 1,
                Trigger::Act { window, .. } if window.as_str() != "any" => {
                    self.counter(window.as_str()) >= 1
                }
                _ => false,
            })
    }

    /// Whether first-night abilities run now under `on_enter`: `apply` says yes, `fac` asks the
    /// Narrator, and `skip` and `night` say no.
    fn enters_now(&mut self, f: &Frame, on_enter: OnEnter) -> Flow<bool> {
        let run = match on_enter {
            OnEnter::Night | OnEnter::Skip => false,
            OnEnter::Apply => true,
            OnEnter::Fac => {
                let pick = Pick {
                    var: name!("enter"),
                    from: crate::language::ast::Set::Of(vec![
                        crate::language::ast::Expr::Lit(Value::Bool(false)),
                        crate::language::ast::Expr::Lit(Value::Bool(true)),
                    ]),
                    by: Chooser::Fac,
                    n: 1,
                    constraint: None,
                    optional: false,
                    default: Default::Value(crate::language::ast::Expr::Lit(Value::Bool(false))),
                    kind: PromptKind::Might,
                    fac_may_override: false,
                    visit: false,
                    memo: None,
                };
                self.pick(f, &pick)? == Value::Bool(true)
            }
        };
        Ok(run)
    }

    /// Exchanges facets. Each seat whose role changes enters its new one under `on_enter`.
    pub(super) fn swap(
        &mut self,
        f: &Frame,
        a: SeatId,
        b: SeatId,
        facets: &[Name],
        on_enter: OnEnter,
    ) -> Flow {
        let role = |s: &Self, seat| store::fact(&s.state, Subject::Seat(seat), &store::ROLE);
        let before = (role(self, a), role(self, b));
        for facet in facets {
            let va = store::fact(&self.state, Subject::Seat(a), facet);
            let vb = store::fact(&self.state, Subject::Seat(b), facet);
            self.write(Subject::Seat(a), facet, vb)?;
            self.write(Subject::Seat(b), facet, va)?;
        }
        if facets.contains(&store::ROLE) {
            // State scoped to the role moves with it.
            let sa = self.role_state(a);
            let sb = self.role_state(b);
            self.put_role_state(a, sb)?;
            self.put_role_state(b, sa)?;
        }
        for (seat, other) in [(a, b), (b, a)] {
            let data = store::record([
                (name!("seat"), Value::Seat(seat)),
                (name!("with"), Value::Seat(other)),
                (
                    store::F_FACETS,
                    Value::List(facets.iter().cloned().map(Value::Name).collect()),
                ),
            ]);
            self.raise(events::ROLE_CHANGED, data, Visibility::TruthOnly)?;
        }
        if facets.contains(&store::ROLE) {
            for (seat, was) in [(a, before.0), (b, before.1)] {
                let now = role(self, seat);
                if let Some(name) = now.as_name().filter(|_| now != was) {
                    self.enter_role(f, seat, name, on_enter, true)?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn grant(
        &mut self,
        f: &Frame,
        target: SeatId,
        abilities: &[Value],
        op: Toggle,
        copy: &GrantCopy,
    ) -> Flow {
        let subject = Subject::Seat(target);
        let mut list = store::list(&self.state, subject, &store::GRANTED);
        let mut now = Vec::new();
        for ability in abilities {
            match op {
                Toggle::Remove => {
                    list.retain(|g| store::field(g, &store::F_ABILITY) != ability);
                }
                Toggle::Add => {
                    // A copy granted once its phase has begun is owed a first night there.
                    let first = ability.as_name().filter(|a| self.past_first_night(a));
                    let mut record = store::record([
                        (store::F_ABILITY, ability.clone()),
                        (store::F_SOURCE, store::seat_value(f.me)),
                        (store::F_UNTIL, copy.until.clone()),
                        (store::F_TEAM, copy.team.clone()),
                        (
                            store::F_BORROWED,
                            Value::Name(match copy.borrowed {
                                Borrowed::AsHolder => name!("as-holder"),
                                Borrowed::AsSource => name!("as-source"),
                            }),
                        ),
                        (store::F_SITE, store::site_value(&f.site)),
                    ]);
                    match (first, copy.on_enter) {
                        (Some(_), OnEnter::Night) => {
                            if let Value::Map(fields) = &mut record {
                                fields.insert(store::F_FIRST_NIGHT, Value::Bool(true));
                            }
                        }
                        (Some(a), OnEnter::Apply | OnEnter::Fac) if self.first_night_only(a) => {
                            now.push(a.clone());
                        }
                        _ => {}
                    }
                    list.push(record);
                }
            }
        }
        self.write(subject, &store::GRANTED, Value::List(list))?;
        let data = store::record([
            (name!("seat"), Value::Seat(target)),
            (name!("abilities"), Value::List(abilities.to_vec())),
            (name!("op"), Value::Name(toggle_name(op))),
        ]);
        self.raise(events::GRANTED, data, Visibility::TruthOnly)?;
        if now.is_empty() || !self.enters_now(f, copy.on_enter)? {
            return Ok(());
        }
        for ability in now {
            let copy = Copy {
                ability,
                holder: Holder::Seat(target),
                source: f.me,
                team: Some(copy.team.clone()).filter(|t| *t != Value::Unit),
                borrowed: (copy.borrowed == Borrowed::AsSource).then_some(Borrowed::AsSource),
                believed: false,
                granted: true,
                owed: false,
            };
            self.fire_copy(&copy, Value::Unit)?;
        }
        Ok(())
    }
}
