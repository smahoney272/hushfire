//! Reading: value expressions, conditions, sets, lenses and queries. Nothing here changes
//! state, so reads can't have effects.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::id::{Fact, Name, SeatId};
use crate::layers::{Chooser, Subject, look};
use crate::name;
use crate::value::Value;

use super::ast::{
    AggKind, CmpOp, Cond, Dir, Expr, Lens, Op, Quantifier, Scope, Set, Template, ViewKind, Window,
};
use super::events;
use super::run::{Flow, Frame, Holder, LangError, Run};
use super::store;

mod queries;
mod sets;

const HEALTHY: Name = name!("healthy");
const DEFENCE: Name = name!("defence");
const REGISTERS: Name = name!("registers");
const FACET: Name = name!("facet");

impl Run<'_> {
    /// Evaluates a value expression. `it` is the item a filter is testing.
    #[expect(clippy::too_many_lines, reason = "one arm per expression kind")]
    pub(crate) fn eval(&self, f: &Frame, it: Option<&Value>, e: &Expr) -> Flow<Value> {
        Ok(match e {
            Expr::Lit(v) => v.clone(),
            Expr::Name(n) => Value::Name(n.clone()),
            Expr::Int(n) => Value::Int(*n),
            Expr::Me => store::seat_value(f.me),
            Expr::Src => store::seat_value(f.src),
            Expr::Event => f.event.clone(),
            Expr::Arg => f.args.clone(),
            Expr::It => it.cloned().unwrap_or(Value::Unit),
            Expr::Get(n) => f
                .env
                .get(n)
                .cloned()
                .ok_or_else(|| LangError::Unbound(n.clone()))?,
            Expr::Param(n) => return Err(LangError::Unbound(n.clone()).into()),
            Expr::Field { of, field } => field_of(&self.eval(f, it, of)?, field),
            Expr::Test(c) => Value::Bool(self.test(f, it, c)?),
            Expr::Set(s) => Value::List(self.items(f, it, s)?),
            Expr::Query { query, args } => {
                let args = args
                    .iter()
                    .map(|a| self.eval(f, it, a))
                    .collect::<Flow<Vec<_>>>()?;
                self.query(query, &Value::List(args), f.cap)?
            }
            Expr::Attr { of, facet, lens } => {
                let of = self.eval(f, it, of)?;
                self.attr(f, &of, facet, *lens)?
            }
            Expr::Agg { agg, set, per } => {
                let items = self.items(f, it, set)?;
                let values = match per {
                    Some(p) => items
                        .iter()
                        .map(|i| self.eval(f, Some(i), p))
                        .collect::<Flow<Vec<_>>>()?,
                    None => items,
                };
                match agg {
                    AggKind::Count => {
                        let n = if per.is_some() {
                            values.iter().filter(|v| **v == Value::Bool(true)).count()
                        } else {
                            values.len()
                        };
                        Value::Int(i64::try_from(n).unwrap_or(i64::MAX))
                    }
                    AggKind::Sum => Value::Int(
                        values
                            .iter()
                            .filter_map(Value::as_int)
                            .fold(0_i64, i64::saturating_add),
                    ),
                    AggKind::Min => values.into_iter().min().unwrap_or(Value::Unit),
                    AggKind::Max => values.into_iter().max().unwrap_or(Value::Unit),
                    AggKind::List => Value::List(values),
                }
            }
            Expr::Dist {
                from,
                to,
                dir,
                skip,
            } => {
                let from = self.eval(f, it, from)?;
                let to = self.eval(f, it, to)?;
                let targets: Vec<SeatId> = match &to {
                    Value::List(l) => l.iter().filter_map(Value::as_seat).collect(),
                    v => v.as_seat().into_iter().collect(),
                };
                let Some(from) = from.as_seat() else {
                    return Ok(Value::Unit);
                };
                let mut best: Option<i64> = None;
                for t in targets {
                    if let Some(d) = self.distance(f, from, t, *dir, skip.as_deref())? {
                        best = Some(best.map_or(d, |b| b.min(d)));
                    }
                }
                best.map_or(Value::Unit, Value::Int)
            }
            Expr::Var { name, scope } => self.read_var(f, it, name, scope)?,
            Expr::Table { table, keys } => {
                let keys = keys
                    .iter()
                    .map(|k| self.eval(f, it, k))
                    .collect::<Flow<Vec<_>>>()?;
                let t = self
                    .rules
                    .decls
                    .tables
                    .get(table)
                    .ok_or_else(|| LangError::UnknownTable(table.clone()))?;
                t.rows
                    .iter()
                    .find(|r| r.keys == keys)
                    .map(|r| r.value.clone())
                    .or_else(|| t.otherwise.clone())
                    .unwrap_or(Value::Unit)
            }
            Expr::Script {
                script,
                with,
                otherwise,
            } => {
                let mut inputs = BTreeMap::new();
                for (name, e) in with {
                    inputs.insert(name.clone(), self.eval(f, it, e)?);
                }
                match self.script(script, &inputs) {
                    Some(answer) => answer,
                    None => match otherwise {
                        Some(e) => self.eval(f, it, e)?,
                        None => Value::Unit,
                    },
                }
            }
            Expr::Stmt { template, slots } => {
                let mut m =
                    BTreeMap::from([(name!("template"), Value::Name(template_name(*template)))]);
                for (k, v) in slots {
                    m.insert(k.clone(), self.eval(f, it, v)?);
                }
                Value::Map(m)
            }
            Expr::View { view, lens } => self.view(f, *view, *lens)?,
            Expr::Op(op) => self.op(f, it, op)?,
        })
    }

    fn op(&self, f: &Frame, it: Option<&Value>, op: &Op) -> Flow<Value> {
        let int = |e: &Expr| -> Flow<i64> {
            self.eval(f, it, e)?
                .as_int()
                .ok_or(LangError::Type("a number").into())
        };
        Ok(match op {
            Op::Add(a, b) => Value::Int(int(a)?.saturating_add(int(b)?)),
            Op::Sub(a, b) => Value::Int(int(a)?.saturating_sub(int(b)?)),
            Op::Mul(a, b) => Value::Int(int(a)?.saturating_mul(int(b)?)),
            Op::Min(list) | Op::Max(list) => {
                let values = list
                    .iter()
                    .map(|e| self.eval(f, it, e))
                    .collect::<Flow<Vec<_>>>()?;
                let pick = if matches!(op, Op::Min(_)) {
                    values.into_iter().min()
                } else {
                    values.into_iter().max()
                };
                pick.unwrap_or(Value::Unit)
            }
            Op::If(c, a, b) => {
                if self.test(f, it, c)? {
                    self.eval(f, it, a)?
                } else {
                    self.eval(f, it, b)?
                }
            }
            Op::SwapIn(list, a, b) => {
                let a = self.eval(f, it, a)?;
                let b = self.eval(f, it, b)?;
                let swap = |v: Value| {
                    if v == a {
                        b.clone()
                    } else if v == b {
                        a.clone()
                    } else {
                        v
                    }
                };
                match self.eval(f, it, list)? {
                    Value::List(l) => Value::List(l.into_iter().map(swap).collect()),
                    Value::Map(m) => Value::Map(m.into_iter().map(|(k, v)| (k, swap(v))).collect()),
                    v => swap(v),
                }
            }
        })
    }

    /// Tests a condition.
    pub(crate) fn test(&self, f: &Frame, it: Option<&Value>, c: &Cond) -> Flow<bool> {
        Ok(match c {
            Cond::True => true,
            Cond::Param(n) => return Err(LangError::Unbound(n.clone()).into()),
            Cond::Holds(e) => self.eval(f, it, e)? == Value::Bool(true),
            Cond::Is {
                of,
                facet,
                value,
                lens,
            } => {
                let of = self.eval(f, it, of)?;
                if of == Value::Unit {
                    return Ok(false);
                }
                self.attr(f, &of, facet, *lens)? == self.eval(f, it, value)?
            }
            Cond::Has {
                on,
                kind,
                owner,
                min,
            } => {
                let subject = match on {
                    Some(e) => match self.eval(f, it, e)?.as_seat() {
                        Some(s) => Subject::Seat(s),
                        None => return Ok(false),
                    },
                    None => Subject::Game,
                };
                let owner = owner.as_ref().map(|o| self.eval(f, it, o)).transpose()?;
                let min = match min {
                    Some(m) => self.eval(f, it, m)?.as_int().unwrap_or(1),
                    None => 1,
                };
                let stacks: i64 = store::list(&self.state, subject, &store::MARKERS)
                    .iter()
                    .filter(|m| store::field(m, &store::F_KIND).as_name() == Some(kind))
                    .filter(|m| {
                        owner
                            .as_ref()
                            .is_none_or(|o| store::field(m, &store::F_OWNER) == o)
                    })
                    .map(|m| store::field(m, &store::F_STACKS).as_int().unwrap_or(1))
                    .sum();
                stacks >= min
            }
            Cond::Rel { a, b, relation } => {
                let a = self.eval(f, it, a)?;
                let b = self.eval(f, it, b)?;
                self.related(f, &a, &b, relation)?
            }
            Cond::In(x, s) => {
                let x = self.eval(f, it, x)?;
                self.items(f, it, s)?.contains(&x)
            }
            Cond::Cmp(a, op, b) => {
                let a = self.eval(f, it, a)?;
                let b = self.eval(f, it, b)?;
                compare(&a, *op, &b)
            }
            Cond::Qnt { q, var, set, test } => {
                let items = self.items(f, it, set)?;
                let mut inner = f.clone();
                let mut result = *q == Quantifier::All;
                for item in items {
                    inner.env.insert(var.clone(), item);
                    let passed = self.test(&inner, it, test)?;
                    match q {
                        Quantifier::Any if passed => {
                            result = true;
                            break;
                        }
                        Quantifier::All if !passed => {
                            result = false;
                            break;
                        }
                        _ => {}
                    }
                }
                result
            }
            Cond::And(list) => {
                for c in list {
                    if !self.test(f, it, c)? {
                        return Ok(false);
                    }
                }
                true
            }
            Cond::Or(list) => {
                for c in list {
                    if self.test(f, it, c)? {
                        return Ok(true);
                    }
                }
                false
            }
            Cond::Not(c) => !self.test(f, it, c)?,
        })
    }

    fn related(&self, f: &Frame, left: &Value, right: &Value, relation: &Name) -> Flow<bool> {
        let (Some(sa), Some(sb)) = (left.as_seat(), right.as_seat()) else {
            return Ok(false);
        };
        if relation.as_str() == "adjacent" {
            return Ok(self.distance(f, sa, sb, Dir::Both, None)? == Some(1));
        }
        if let Some(rel) = self.rules.decls.relations.get(relation) {
            let x = self.attr(f, left, &rel.facet, Lens::Seen)?;
            let y = self.attr(f, right, &rel.facet, Lens::Seen)?;
            let (Some(x), Some(y)) = (x.as_name(), y.as_name()) else {
                return Ok(false);
            };
            return Ok((rel.reflexive && x == y)
                || rel.pairs.contains(&(x.clone(), y.clone()))
                || rel.pairs.contains(&(y.clone(), x.clone())));
        }
        // Otherwise the relation is a marker kind whose value links one seat to another.
        Ok(store::list(&self.state, Subject::Seat(sa), &store::MARKERS)
            .iter()
            .any(|m| {
                store::field(m, &store::F_KIND).as_name() == Some(relation)
                    && store::field(m, &store::F_VALUE) == right
            }))
    }

    fn read_var(&self, f: &Frame, it: Option<&Value>, name: &Name, scope: &Scope) -> Flow<Value> {
        let map = match scope {
            Scope::Ability => self.ability_vars(f),
            Scope::Role => match f.holder.seat() {
                Some(s) => store::map(&self.state, Subject::Seat(s), &store::ROLE_VARS),
                None => BTreeMap::new(),
            },
            Scope::Player => match f.me {
                Some(s) => store::map(&self.state, Subject::Seat(s), &store::VARS),
                None => BTreeMap::new(),
            },
            Scope::Team(t) => {
                let t = self.eval(f, it, t)?;
                let all = store::map(&self.state, Subject::Game, &store::TEAM_VARS);
                t.as_name()
                    .and_then(|t| all.get(t))
                    .and_then(Value::as_map)
                    .cloned()
                    .unwrap_or_default()
            }
            Scope::Game => {
                let vars = store::map(&self.state, Subject::Game, &store::VARS);
                if let Some(v) = vars.get(name) {
                    return Ok(v.clone());
                }
                if name.as_str() == "log-length" {
                    let n = self.host.history.len() + self.events.len();
                    return Ok(Value::Int(i64::try_from(n).unwrap_or(i64::MAX)));
                }
                return Ok(self
                    .host
                    .counters
                    .get(name)
                    .map_or(Value::Unit, |n| Value::Int(*n)));
            }
        };
        Ok(map.get(name).cloned().unwrap_or(Value::Unit))
    }

    /// The items in a zone.
    pub(crate) fn zone(&self, zone: &Name, owner: Option<SeatId>) -> Vec<Value> {
        let subject = owner.map_or(Subject::Game, Subject::Seat);
        store::zone(&self.state, subject, zone)
    }

    fn view(&self, f: &Frame, view: ViewKind, lens: Lens) -> Flow<Value> {
        let log = |event: &Name, window: Window| Set::Log {
            event: event.clone(),
            window,
            filter: None,
        };
        Ok(match view {
            ViewKind::Roster => {
                let mut rows = Vec::new();
                for seat in &self.state.seats {
                    let v = Value::Seat(*seat);
                    rows.push(store::record([
                        (name!("seat"), v.clone()),
                        (store::ROLE, self.attr(f, &v, &store::ROLE, lens)?),
                        (store::TEAM, self.attr(f, &v, &store::TEAM, lens)?),
                        (store::ALIVE, self.attr(f, &v, &store::ALIVE, lens)?),
                    ]));
                }
                Value::List(rows)
            }
            ViewKind::Activity => {
                Value::List(self.items(f, None, &log(&events::VISIT, Window::Phase))?)
            }
            ViewKind::Deaths => {
                Value::List(self.items(f, None, &log(&events::DEATH, Window::Game))?)
            }
        })
    }

    /// Reads a facet of a seat, a role or a record.
    pub(crate) fn attr(&self, f: &Frame, of: &Value, facet: &Name, lens: Lens) -> Flow<Value> {
        match of {
            Value::Seat(seat) => self.seat_facet(f, *seat, facet, lens),
            Value::Name(role) => {
                Ok(match facet.as_str() {
                    "name" => of.clone(),
                    "abilities" => Value::List(self.rules.roles.get(role).map_or_default(|r| {
                        r.abilities.iter().cloned().map(Value::Name).collect()
                    })),
                    _ => self
                        .rules
                        .roles
                        .get(role)
                        .and_then(|r| r.facets.get(facet))
                        .cloned()
                        .unwrap_or(Value::Unit),
                })
            }
            other => Ok(field_of(other, facet)),
        }
    }

    fn seat_facet(&self, f: &Frame, seat: SeatId, facet: &Name, lens: Lens) -> Flow<Value> {
        match facet.as_str() {
            "seat" => return Ok(Value::Int(i64::from(seat.0))),
            "abilities" => {
                return Ok(Value::List(
                    self.copies()
                        .into_iter()
                        .filter(|c| c.holder == Holder::Seat(seat) && !c.believed)
                        .map(|c| Value::Name(c.ability))
                        .collect(),
                ));
            }
            _ => {}
        }
        if f.me == Some(seat)
            && *facet == store::TEAM
            && let Some(team) = &f.team
        {
            return Ok(team.clone());
        }
        let lens = if f.force_true { Lens::True } else { lens };
        match lens {
            Lens::True => self.true_facet(f, seat, facet),
            Lens::Seen => self.seen(f, seat, facet).map(|(v, _)| v),
            Lens::Believed => {
                let own = self.presented(seat, facet, |to| to == &Value::Name(store::ITSELF));
                match own {
                    Some(v) => Ok(v),
                    None => self.true_facet(f, seat, facet),
                }
            }
        }
    }

    /// The true value of a facet: the truth layer, unless a static derives it.
    pub(crate) fn true_facet(&self, f: &Frame, seat: SeatId, facet: &Name) -> Flow<Value> {
        let derived = self.query(
            &FACET,
            &Value::List(vec![Value::Seat(seat), Value::Name(facet.clone())]),
            f.cap,
        )?;
        if derived != Value::Unit {
            return Ok(derived);
        }
        let v = store::fact(&self.state, Subject::Seat(seat), facet);
        Ok(if v == Value::Unit && *facet == store::ALIVE {
            Value::Bool(true)
        } else {
            v
        })
    }

    /// What a check by the frame's ability sees, and whether that differs from the truth
    /// because of how the seat appears.
    pub(crate) fn seen(&self, f: &Frame, seat: SeatId, facet: &Name) -> Flow<(Value, bool)> {
        let checker = store::seat_value(f.me);
        if let Some(v) = self.presented(seat, facet, |to| match to {
            Value::Name(n) => *n == store::CHECKS,
            Value::List(seats) => seats.contains(&checker),
            _ => false,
        }) {
            return Ok((v, true));
        }
        let registered = self.query(
            &REGISTERS,
            &Value::List(vec![Value::Seat(seat), Value::Name(facet.clone()), checker]),
            f.cap,
        )?;
        if registered != Value::Unit {
            return Ok((registered, true));
        }
        if let Some(l) = look(
            &self.state.truth,
            &self.state.appearance,
            Subject::Seat(seat),
            &Fact(facet.clone()),
        ) && l.chosen_by == Chooser::Appearance
        {
            return Ok((l.shown, true));
        }
        Ok((self.true_facet(f, seat, facet)?, false))
    }

    /// The highest-layer presentation of a facet whose audience passes `to`.
    pub(crate) fn presented(
        &self,
        seat: SeatId,
        facet: &Name,
        to: impl Fn(&Value) -> bool,
    ) -> Option<Value> {
        store::list(&self.state, Subject::Seat(seat), &store::PRESENTED)
            .into_iter()
            .filter(|p| store::field(p, &store::F_FACET).as_name() == Some(facet))
            .filter(|p| to(store::field(p, &store::F_TO)))
            .max_by_key(|p| store::field(p, &store::F_LAYER).as_int().unwrap_or(0))
            .map(|p| store::field(&p, &store::F_AS).clone())
    }
}

/// A field of a map, or an item of a list by its digits.
pub(crate) fn field_of(v: &Value, field: &Name) -> Value {
    match v {
        Value::Map(m) => m.get(field).cloned().unwrap_or(Value::Unit),
        Value::List(l) => field
            .as_str()
            .parse::<usize>()
            .ok()
            .and_then(|i| l.get(i).cloned())
            .unwrap_or(Value::Unit),
        _ => Value::Unit,
    }
}

/// A value as set members: a list's items, a map's values, or the value alone.
pub(crate) fn as_items(v: Value) -> Vec<Value> {
    match v {
        Value::List(l) => l,
        Value::Map(m) => m.into_values().collect(),
        Value::Unit => Vec::new(),
        v => vec![v],
    }
}

fn compare(a: &Value, op: CmpOp, b: &Value) -> bool {
    match op {
        CmpOp::Eq => a == b,
        CmpOp::Ne => a != b,
        CmpOp::Subset => {
            let a = as_items(a.clone());
            let b = as_items(b.clone());
            a.iter().all(|x| b.contains(x))
        }
        CmpOp::Lt | CmpOp::Le | CmpOp::Gt | CmpOp::Ge => {
            let (Some(x), Some(y)) = (a.as_int(), b.as_int()) else {
                return false;
            };
            let ord = x.cmp(&y);
            match op {
                CmpOp::Lt => ord == Ordering::Less,
                CmpOp::Le => ord != Ordering::Greater,
                CmpOp::Gt => ord == Ordering::Greater,
                _ => ord != Ordering::Less,
            }
        }
    }
}

pub(crate) fn template_name(t: Template) -> Name {
    match t {
        Template::Is => name!("is"),
        Template::OneOf => name!("one-of"),
        Template::OneIs => name!("one-is"),
        Template::None => name!("none"),
        Template::Count => name!("count"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_compare_and_nothing_else_does() {
        let (one, two) = (Value::Int(1), Value::Int(2));
        // Whether each holds of less, equal and greater.
        for (op, holds) in [
            (CmpOp::Lt, [true, false, false]),
            (CmpOp::Le, [true, true, false]),
            (CmpOp::Gt, [false, false, true]),
            (CmpOp::Ge, [false, true, true]),
            (CmpOp::Eq, [false, true, false]),
            (CmpOp::Ne, [true, false, true]),
        ] {
            let found = [(&one, &two), (&one, &one), (&two, &one)].map(|(a, b)| compare(a, op, b));
            assert_eq!(found, holds, "{op:?}");
        }
        for op in [CmpOp::Lt, CmpOp::Le, CmpOp::Gt, CmpOp::Ge] {
            assert!(!compare(&Value::Unit, op, &one) && !compare(&one, op, &Value::Bool(true)));
        }
    }

    #[test]
    fn one_list_is_in_another_whatever_their_order() {
        let list = |items: &[i64]| Value::List(items.iter().copied().map(Value::Int).collect());
        let within = |a: &Value, b: &Value| compare(a, CmpOp::Subset, b);
        assert!(within(&list(&[2, 1]), &list(&[1, 2, 3])));
        assert!(!within(&list(&[1, 4]), &list(&[1, 2, 3])));
        assert!(within(&list(&[]), &list(&[])) && within(&Value::Unit, &list(&[])));
        assert!(within(&Value::Int(1), &list(&[1])));
    }
}
