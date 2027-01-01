//! What abilities keep: marks, variables, and items in zones.

use crate::id::{Name, SeatId};
use crate::language::ast::{Face, Scope, Toggle, ZoneRef};
use crate::language::run::{Flow, Frame, Run};
use crate::language::{events, store};
use crate::layers::Subject;
use crate::name;
use crate::value::Value;
use crate::visibility::Visibility;

use super::toggle_name;

impl Run<'_> {
    pub(super) fn mark(
        &mut self,
        f: &Frame,
        subject: Subject,
        kind: &Name,
        op: Toggle,
        value: Value,
        until: Value,
    ) -> Flow {
        let decl = self.rules.marker(kind);
        let mut list = store::list(&self.state, subject, &store::MARKERS);
        let owner = store::seat_value(f.me);
        match op {
            Toggle::Remove => {
                list.retain(|m| store::field(m, &store::F_KIND).as_name() != Some(kind));
            }
            Toggle::Add => {
                let existing = list.iter_mut().find(|m| {
                    store::field(m, &store::F_KIND).as_name() == Some(kind)
                        && store::field(m, &store::F_OWNER) == &owner
                });
                let stacks = match &existing {
                    Some(m) if decl.stacks => store::field(m, &store::F_STACKS)
                        .as_int()
                        .unwrap_or(1)
                        .saturating_add(1),
                    _ => 1,
                };
                let rec = store::record([
                    (store::F_KIND, Value::Name(kind.clone())),
                    (store::F_OWNER, owner.clone()),
                    (store::F_VALUE, value),
                    (store::F_STACKS, Value::Int(stacks)),
                    (store::F_UNTIL, until),
                    (store::F_SCOPE, Run::scope_name(decl.scope)),
                    (store::F_ABILITY, Value::Name(f.ability.clone())),
                    (store::F_SOURCE, store::seat_value(f.src)),
                    (store::F_SITE, store::site_value(&f.site)),
                ]);
                match existing {
                    Some(m) => *m = rec,
                    None => list.push(rec),
                }
            }
        }
        self.write(subject, &store::MARKERS, Value::List(list))?;
        let data = store::record([
            (name!("on"), crate::language::run::subject_value(subject)),
            (store::F_KIND, Value::Name(kind.clone())),
            (name!("op"), Value::Name(toggle_name(op))),
            (store::F_OWNER, owner),
        ]);
        self.raise(events::MARKED, data, Visibility::TruthOnly)
    }

    pub(super) fn set_var(
        &mut self,
        f: &Frame,
        name: &Name,
        scope: &Scope,
        value: &Value,
        add: bool,
    ) -> Flow {
        let combine = |old: Option<&Value>| -> Value {
            if add {
                Value::Int(
                    old.and_then(Value::as_int)
                        .unwrap_or(0)
                        .saturating_add(value.as_int().unwrap_or(0)),
                )
            } else {
                value.clone()
            }
        };
        match scope {
            Scope::Ability => {
                let mut vars = self.ability_vars(f);
                let v = combine(vars.get(name));
                vars.insert(name.clone(), v);
                self.set_ability_vars(f, vars)
            }
            Scope::Role | Scope::Player => {
                let (seat, fact) = match scope {
                    Scope::Role => (f.holder.seat(), &store::ROLE_VARS),
                    _ => (f.me, &store::VARS),
                };
                let subject = seat.map_or(Subject::Game, Subject::Seat);
                let mut vars = store::map(&self.state, subject, fact);
                let v = combine(vars.get(name));
                vars.insert(name.clone(), v);
                self.write(subject, fact, Value::Map(vars))
            }
            Scope::Team(t) => {
                let Some(team) = self.eval(f, None, t)?.as_name().cloned() else {
                    return Ok(());
                };
                let mut all = store::map(&self.state, Subject::Game, &store::TEAM_VARS);
                let mut vars = all
                    .get(&team)
                    .and_then(Value::as_map)
                    .cloned()
                    .unwrap_or_default();
                let v = combine(vars.get(name));
                vars.insert(name.clone(), v);
                all.insert(team, Value::Map(vars));
                self.write(Subject::Game, &store::TEAM_VARS, Value::Map(all))
            }
            Scope::Game => {
                let mut vars = store::map(&self.state, Subject::Game, &store::VARS);
                let v = combine(vars.get(name));
                vars.insert(name.clone(), v);
                self.write(Subject::Game, &store::VARS, Value::Map(vars))
            }
        }
    }

    #[expect(clippy::too_many_arguments, reason = "one argument per move field")]
    pub(super) fn move_items(
        &mut self,
        f: &Frame,
        items: &[Value],
        from: &ZoneRef,
        to: &ZoneRef,
        top: bool,
        shuffle: bool,
        face: Face,
    ) -> Flow {
        let owner = |r: &ZoneRef| -> Flow<Option<SeatId>> {
            match &r.owner {
                Some(e) => Ok(self.eval(f, None, e)?.as_seat()),
                None => Ok(None),
            }
        };
        let (from_owner, to_owner) = (owner(from)?, owner(to)?);
        let mut source = self.zone(&from.zone, from_owner);
        let mut moved = Vec::new();
        for item in items {
            if let Some(i) = source.iter().position(|v| v == item) {
                moved.push(source.remove(i));
            }
        }
        self.put_zone(&from.zone, from_owner, source)?;
        let mut dest = self.zone(&to.zone, to_owner);
        if top {
            let mut front = moved.clone();
            front.extend(dest);
            dest = front;
        } else {
            dest.extend(moved.iter().cloned());
        }
        if shuffle {
            self.rng.shuffle(&mut dest);
        }
        self.put_zone(&to.zone, to_owner, dest)?;
        let data = store::record([
            (name!("from"), Value::Name(from.zone.clone())),
            (name!("from-owner"), store::seat_value(from_owner)),
            (name!("to"), Value::Name(to.zone.clone())),
            (name!("to-owner"), store::seat_value(to_owner)),
            (name!("items"), Value::List(moved)),
        ]);
        match face {
            Face::Up => self.raise(events::CARD_SHOWN, data, Visibility::Public),
            // Seats, as the event declares, and none of them.
            Face::Unseen => self.raise(events::CARD_MOVED, data, Visibility::Seats([].into())),
            Face::Down => {
                let seats = from_owner.into_iter().chain(to_owner).collect();
                self.raise(events::CARD_MOVED, data, Visibility::Seats(seats))
            }
        }
    }

    fn put_zone(&mut self, zone: &Name, owner: Option<SeatId>, items: Vec<Value>) -> Flow {
        let subject = owner.map_or(Subject::Game, Subject::Seat);
        let mut zones = store::map(&self.state, subject, &store::ZONES);
        zones.insert(zone.clone(), Value::List(items));
        self.write(subject, &store::ZONES, Value::Map(zones))
    }
}
