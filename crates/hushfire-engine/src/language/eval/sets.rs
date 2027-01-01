//! Working out sets: seats, roles and other lists that abilities choose from and count.

use std::collections::BTreeMap;

use crate::id::{Name, SeatId};
use crate::language::ast::{Cond, Dir, RoleScope, Set, Window};
use crate::language::run::{Flow, Frame, LangError, Run, event_name};
use crate::language::store;
use crate::layers::Subject;
use crate::name;
use crate::value::Value;

use super::{as_items, field_of};

impl Run<'_> {
    /// The members of a set, sorted and without repeats.
    #[expect(clippy::too_many_lines, reason = "one arm per set kind")]
    pub(crate) fn items(&self, f: &Frame, it: Option<&Value>, s: &Set) -> Flow<Vec<Value>> {
        let mut out = match s {
            Set::Players(filter) => {
                let mut out = Vec::new();
                for seat in &self.state.seats {
                    let v = Value::Seat(*seat);
                    if filter
                        .as_ref()
                        .map_or(Ok(true), |c| self.test(f, Some(&v), c))?
                    {
                        out.push(v);
                    }
                }
                out
            }
            Set::Ring { from, dir, k, skip } => {
                let Some(origin) = self.eval(f, it, from)?.as_seat() else {
                    return Ok(Vec::new());
                };
                let k = usize::try_from(self.eval(f, it, k)?.as_int().unwrap_or(0)).unwrap_or(0);
                let mut out = Vec::new();
                let dirs: &[bool] = match dir {
                    Dir::Cw => &[true],
                    Dir::Ccw => &[false],
                    Dir::Both => &[true, false],
                };
                for &cw in dirs {
                    out.extend(self.walk_ring(f, origin, cw, k, skip.as_ref())?);
                }
                out.into_iter().map(Value::Seat).collect()
            }
            Set::Roles { among, filter } => {
                let in_play: Vec<Name> = self
                    .state
                    .seats
                    .iter()
                    .filter_map(|s| {
                        store::fact(&self.state, Subject::Seat(*s), &store::ROLE)
                            .as_name()
                            .cloned()
                    })
                    .collect();
                // With a setup's role list, only its roles count, in play or out of it.
                let listed = store::role_list(&self.state);
                let mut out = Vec::new();
                for role in self.rules.roles.keys() {
                    if !listed.is_empty() && !listed.contains(&Value::Name(role.clone())) {
                        continue;
                    }
                    let keep = match among {
                        RoleScope::All => true,
                        RoleScope::InPlay => in_play.contains(role),
                        RoleScope::NotInPlay => !in_play.contains(role),
                    };
                    let v = Value::Name(role.clone());
                    if keep
                        && filter
                            .as_ref()
                            .map_or(Ok(true), |c| self.test(f, Some(&v), c))?
                    {
                        out.push(v);
                    }
                }
                out
            }
            Set::Log {
                event,
                window,
                filter,
            } => {
                let all: Vec<&crate::event::Event> =
                    self.host.history.iter().chain(self.events.iter()).collect();
                let start = self.window_start(f, it, &all, window)?;
                let mut out = Vec::new();
                for (i, e) in all.iter().enumerate().skip(start) {
                    let Some((name, data)) = event_name(e) else {
                        continue;
                    };
                    if &name != event {
                        continue;
                    }
                    let mut data = match data {
                        Value::Map(m) => m,
                        other => BTreeMap::from([(store::F_VALUE, other)]),
                    };
                    data.insert(
                        name!("index"),
                        Value::Int(i64::try_from(i).unwrap_or(i64::MAX)),
                    );
                    let v = Value::Map(data);
                    if filter
                        .as_ref()
                        .map_or(Ok(true), |c| self.test(f, Some(&v), c))?
                    {
                        out.push(v);
                    }
                }
                out
            }
            Set::Zone { zone, owner, top } => {
                let owner = owner.as_ref().map(|o| self.eval(f, it, o)).transpose()?;
                let mut list = self.zone(zone, owner.as_ref().and_then(Value::as_seat));
                if let Some(top) = top {
                    let k =
                        usize::try_from(self.eval(f, it, top)?.as_int().unwrap_or(0)).unwrap_or(0);
                    list.truncate(k);
                }
                list
            }
            Set::Marks {
                kind,
                holder,
                owner,
            } => {
                let holder = holder.as_ref().map(|h| self.eval(f, it, h)).transpose()?;
                let owner = owner.as_ref().map(|o| self.eval(f, it, o)).transpose()?;
                let mut subjects = vec![Subject::Game];
                subjects.extend(self.state.seats.iter().map(|s| Subject::Seat(*s)));
                let mut out = Vec::new();
                for subject in subjects {
                    let here = crate::language::run::subject_value(subject);
                    if holder.as_ref().is_some_and(|h| *h != here) {
                        continue;
                    }
                    for m in store::list(&self.state, subject, &store::MARKERS) {
                        if kind
                            .as_ref()
                            .is_some_and(|k| store::field(&m, &store::F_KIND).as_name() != Some(k))
                        {
                            continue;
                        }
                        if owner
                            .as_ref()
                            .is_some_and(|o| store::field(&m, &store::F_OWNER) != o)
                        {
                            continue;
                        }
                        let mut m = m.as_map().cloned().unwrap_or_default();
                        m.insert(store::F_HOLDER, here.clone());
                        out.push(Value::Map(m));
                    }
                }
                out
            }
            Set::Of(items) => items
                .iter()
                .map(|e| self.eval(f, it, e))
                .collect::<Flow<Vec<_>>>()?,
            Set::Value(e) => as_items(self.eval(f, it, e)?),
            Set::Param(n) => return Err(LangError::Unbound(n.clone()).into()),
            Set::Where(inner, c) => {
                let mut out = Vec::new();
                for v in self.items(f, it, inner)? {
                    if self.test(f, Some(&v), c)? {
                        out.push(v);
                    }
                }
                out
            }
            Set::Union(list) => {
                let mut out = Vec::new();
                for s in list {
                    out.extend(self.items(f, it, s)?);
                }
                out
            }
            Set::Inter(list) => {
                let mut sets = list.iter().map(|s| self.items(f, it, s));
                let mut out = match sets.next() {
                    Some(first) => first?,
                    None => Vec::new(),
                };
                for s in sets {
                    let s = s?;
                    out.retain(|v| s.contains(v));
                }
                out
            }
            Set::Minus(a, b) => {
                let b = self.items(f, it, b)?;
                let mut a = self.items(f, it, a)?;
                a.retain(|v| !b.contains(v));
                a
            }
            Set::Take { n, set, by } => {
                let n = usize::try_from(self.eval(f, it, n)?.as_int().unwrap_or(0)).unwrap_or(0);
                let mut keyed = Vec::new();
                for v in self.items(f, it, set)? {
                    let key = match by {
                        Some(b) => self.eval(f, Some(&v), b)?,
                        None => Value::Unit,
                    };
                    keyed.push((key, v));
                }
                keyed.sort();
                keyed.into_iter().take(n).map(|(_, v)| v).collect()
            }
            Set::Project(inner, fieldname) => self
                .items(f, it, inner)?
                .iter()
                .map(|v| field_of(v, fieldname))
                .filter(|v| *v != Value::Unit)
                .collect(),
            Set::Product(a, b) => {
                let b = self.items(f, it, b)?;
                let mut out = Vec::new();
                for x in self.items(f, it, a)? {
                    for y in &b {
                        out.push(Value::List(vec![x.clone(), y.clone()]));
                    }
                }
                out
            }
        };
        out.sort();
        out.dedup();
        Ok(out)
    }

    fn window_start(
        &self,
        f: &Frame,
        it: Option<&Value>,
        all: &[&crate::event::Event],
        window: &Window,
    ) -> Flow<usize> {
        let phase_starts: Vec<usize> = all
            .iter()
            .enumerate()
            .filter(|(_, e)| matches!(e, crate::event::Event::PhaseEntered { .. }))
            .map(|(i, _)| i)
            .collect();
        Ok(match window {
            Window::Game => 0,
            Window::Phase => phase_starts.last().copied().unwrap_or(0),
            Window::Phases(k) => {
                let k = usize::try_from(*k).unwrap_or(1).max(1);
                phase_starts
                    .len()
                    .checked_sub(k)
                    .and_then(|i| phase_starts.get(i).copied())
                    .unwrap_or(0)
            }
            Window::Since(e) => {
                usize::try_from(self.eval(f, it, e)?.as_int().unwrap_or(0)).unwrap_or(0)
            }
        })
    }

    /// Seats from `origin` going one way, passing over skipped seats, up to `k` of them.
    fn walk_ring(
        &self,
        f: &Frame,
        origin: SeatId,
        cw: bool,
        count: usize,
        skip: Option<&Cond>,
    ) -> Flow<Vec<SeatId>> {
        let seats = &self.state.seats;
        let Some(start) = seats.iter().position(|s| *s == origin) else {
            return Ok(Vec::new());
        };
        let n = seats.len();
        let mut out = Vec::new();
        for step in 1..n {
            if out.len() >= count {
                break;
            }
            let i = if cw {
                (start + step) % n
            } else {
                (start + n - step) % n
            };
            let Some(seat) = seats.get(i) else { continue };
            let v = Value::Seat(*seat);
            if skip.map_or(Ok(false), |c| self.test(f, Some(&v), c))? {
                continue;
            }
            out.push(*seat);
        }
        Ok(out)
    }

    /// Seats from one to another, counting only seats not skipped.
    pub(super) fn distance(
        &self,
        f: &Frame,
        from: SeatId,
        to: SeatId,
        dir: Dir,
        skip: Option<&Cond>,
    ) -> Flow<Option<i64>> {
        if from == to {
            return Ok(Some(0));
        }
        let n = self.state.seats.len();
        let mut best = None;
        for cw in match dir {
            Dir::Cw => &[true][..],
            Dir::Ccw => &[false][..],
            Dir::Both => &[true, false][..],
        } {
            let path = self.walk_ring(f, from, *cw, n, skip)?;
            if let Some(i) = path.iter().position(|s| *s == to) {
                let d = i64::try_from(i + 1).unwrap_or(i64::MAX);
                best = Some(best.map_or(d, |b: i64| b.min(d)));
            }
        }
        Ok(best)
    }
}
