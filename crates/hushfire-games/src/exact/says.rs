//! The parts within a line: values, players and other sets, and conditions.

use hushfire_engine::id::Name;
use hushfire_engine::language::ast::{
    AggKind, CmpOp, Cond, Dir, Expr, Lens, Op, Quantifier, RoleScope, Scope, Set, Template, Until,
    ViewKind, Window, ZoneRef,
};
use hushfire_engine::value::Value;

use super::{Said, Saying, say};

/// Something the pack names.
pub(super) fn named(kind: &'static str, name: &Name) -> Said {
    Said::Name(kind, name.clone())
}

fn value(value: &Value) -> Said {
    match value {
        Value::Unit => say!("nothing"),
        Value::Bool(true) => say!("yes"),
        Value::Bool(false) => say!("no"),
        Value::Int(n) => Said::Number(*n),
        Value::Name(name) => named("value", name),
        Value::Seat(_) => say!("a-seat"),
        Value::Text(_) => say!("written"),
        Value::List(items) => Said::And(items.iter().map(self::value).collect()),
        Value::Map(fields) => Said::And(
            fields
                .iter()
                .map(|(field, held)| {
                    say!("entry", "name": named("facet", field), "value": self::value(held))
                })
                .collect(),
        ),
    }
}

/// Whether a condition only says a player is alive, or that they aren't.
fn living(cond: &Cond) -> Option<bool> {
    match cond {
        Cond::Is {
            of: Expr::It,
            facet,
            value: Expr::Lit(Value::Bool(alive)),
            ..
        } if facet.as_str() == "alive" => Some(*alive),
        Cond::Not(not) => living(not).map(|alive| !alive),
        _ => None,
    }
}

/// Whether a condition only says it's anyone but the ability's holder.
const fn someone_else(cond: &Cond) -> bool {
    matches!(
        cond,
        Cond::Cmp(Expr::It, CmpOp::Ne, Expr::Me) | Cond::Cmp(Expr::Me, CmpOp::Ne, Expr::It)
    )
}

impl Saying {
    pub(super) fn stored(&mut self, name: &Name, scope: &Scope) -> Said {
        let name = named("var", name);
        match scope {
            Scope::Ability => say!("var-ability", "name": name),
            Scope::Role => say!("var-role", "name": name),
            Scope::Player => say!("var-player", "name": name),
            Scope::Team(team) => say!("var-team", "name": name, "team": self.expr(team)),
            Scope::Game => say!("var-game", "name": name),
        }
    }

    pub(super) fn until(&mut self, until: &Until) -> Said {
        match until {
            Until::Game => say!("until-game"),
            Until::Dawn => say!("until-dawn"),
            Until::Dusk => say!("until-dusk"),
            Until::PhaseEnd => say!("until-phase-end"),
            Until::Next(phase) => say!("until-next", "phase": named("phase", &phase.0)),
            Until::SourceDead => say!("until-source-dead"),
            Until::HolderDead => say!("until-holder-dead"),
            Until::SourceLosesAbility => say!("until-source-loses"),
            Until::Cond(cond) => say!("until-cond", "cond": self.cond(cond)),
        }
    }

    #[expect(clippy::too_many_lines, reason = "one arm for each kind of expression")]
    pub(super) fn expr(&mut self, expr: &Expr) -> Said {
        match expr {
            Expr::Lit(literal) => value(literal),
            Expr::Name(name) => named("value", name),
            Expr::Int(n) => Said::Number(*n),
            Expr::Me => say!("you"),
            Expr::Src => say!("source"),
            Expr::Event => say!("this-event"),
            Expr::Arg => say!("the-question"),
            Expr::It => say!("it"),
            Expr::Get(var) => self.letter(var),
            Expr::Param(name) => say!("param", "name": named("param", name)),
            Expr::Field { of, field } => match (&**of, field.as_str().parse::<i64>()) {
                (Expr::Event, _) if field.as_str() == "by" => say!("event-by"),
                (Expr::Event, _) => say!("event-field", "field": named("field", field)),
                (Expr::Arg, Ok(at)) => say!("asked-about", "n": Said::Number(at.saturating_add(1))),
                (_, Ok(at)) => {
                    say!("item", "of": self.expr(of), "n": Said::Number(at.saturating_add(1)))
                }
                _ => say!("field-of", "of": self.expr(of), "field": named("field", field)),
            },
            Expr::Test(cond) => say!("whether", "cond": self.cond(cond)),
            Expr::Set(set) => self.set(set),
            Expr::Query { query, args } => {
                let query = named("query", query);
                let args: Vec<Said> = args.iter().map(|arg| self.expr(arg)).collect();
                if args.is_empty() {
                    say!("query", "query": query)
                } else {
                    say!("query-for", "query": query, "args": Said::And(args))
                }
            }
            Expr::Attr { of, facet, lens } => {
                let facet = layered(*lens, named("facet", facet));
                match **of {
                    Expr::Me => say!("your", "facet": facet),
                    _ => say!("attr", "of": self.expr(of), "facet": facet),
                }
            }
            Expr::Agg { agg, set, per } => {
                let set = self.set(set);
                let Some(per) = per else {
                    return match agg {
                        AggKind::Count => say!("count-of", "set": set),
                        AggKind::Sum => say!("sum-of", "set": set),
                        AggKind::Min => say!("least-of", "set": set),
                        AggKind::Max => say!("most-of", "set": set),
                        AggKind::List => set,
                    };
                };
                if let (AggKind::Count, Expr::Test(test)) = (agg, &**per) {
                    return say!("count-where", "set": set, "cond": self.cond(test));
                }
                let per = self.expr(per);
                match agg {
                    AggKind::Count => say!("count-per", "set": set, "per": per),
                    AggKind::Sum => say!("sum-per", "set": set, "per": per),
                    AggKind::Min => say!("least-per", "set": set, "per": per),
                    AggKind::Max => say!("most-per", "set": set, "per": per),
                    AggKind::List => say!("list-per", "set": set, "per": per),
                }
            }
            Expr::Dist {
                from,
                to,
                dir,
                skip,
            } => {
                let (from, to) = (self.expr(from), self.expr(to));
                let said = match dir {
                    Dir::Cw => say!("dist-cw", "from": from, "to": to),
                    Dir::Ccw => say!("dist-ccw", "from": from, "to": to),
                    Dir::Both => say!("dist", "from": from, "to": to),
                };
                self.skipping(said, skip.as_deref())
            }
            Expr::Var { name, scope } => self.stored(name, scope),
            Expr::Table { table, keys } => {
                let keys = keys.iter().map(|key| self.expr(key)).collect();
                say!("table", "table": named("table", table), "keys": Said::And(keys))
            }
            Expr::Script {
                script,
                with,
                otherwise,
            } => {
                let given = with.values().map(|value| self.expr(value)).collect();
                let script = named("script", script);
                match otherwise {
                    None => say!("script", "script": script, "given": Said::And(given)),
                    Some(otherwise) => {
                        let otherwise = self.expr(otherwise);
                        say!(
                            "script-or",
                            "script": script, "given": Said::And(given), "otherwise": otherwise
                        )
                    }
                }
            }
            Expr::Stmt { template, slots } => {
                let mut slot = |name: &str| {
                    let found = slots.iter().find(|(slot, _)| slot.as_str() == name);
                    found.map_or_else(|| say!("someone"), |(_, value)| self.expr(value))
                };
                match template {
                    Template::Is => say!("stmt-is", "who": slot("who"), "what": slot("what")),
                    Template::OneOf => {
                        say!("stmt-one-of", "who": slot("who"), "options": slot("options"))
                    }
                    Template::OneIs => {
                        say!("stmt-one-is", "seats": slot("seats"), "what": slot("what"))
                    }
                    Template::None => say!("stmt-none", "what": slot("what")),
                    Template::Count => {
                        say!("stmt-count", "number": slot("count"), "what": slot("what"))
                    }
                }
            }
            Expr::View { view, lens } => lensed(
                *lens,
                match view {
                    ViewKind::Roster => say!("view-roster"),
                    ViewKind::Activity => say!("view-activity"),
                    ViewKind::Deaths => say!("view-deaths"),
                },
            ),
            Expr::Op(op) => self.op(op),
        }
    }

    fn op(&mut self, op: &Op) -> Said {
        match op {
            Op::Add(a, b) => say!("add", "a": self.expr(a), "b": self.expr(b)),
            Op::Sub(a, b) => say!("subtract", "a": self.expr(a), "b": self.expr(b)),
            Op::Mul(a, b) => say!("times", "a": self.expr(a), "b": self.expr(b)),
            Op::Min(of) => {
                say!("least-of", "set": Said::And(of.iter().map(|e| self.expr(e)).collect()))
            }
            Op::Max(of) => {
                say!("most-of", "set": Said::And(of.iter().map(|e| self.expr(e)).collect()))
            }
            Op::If(cond, a, b) => {
                say!("either", "cond": self.cond(cond), "a": self.expr(a), "b": self.expr(b))
            }
            Op::SwapIn(list, a, b) => {
                say!("swapped", "list": self.expr(list), "a": self.expr(a), "b": self.expr(b))
            }
        }
    }

    fn skipping(&mut self, said: Said, skip: Option<&Cond>) -> Said {
        match skip {
            None => said,
            Some(cond) if living(cond) == Some(false) => say!("skipping-dead", "what": said),
            Some(cond) => say!("skipping", "what": said, "cond": self.cond(cond)),
        }
    }

    /// Players, with who's living and whether it's anyone but you said as part of the noun.
    fn players(&mut self, filter: Option<&Cond>) -> Said {
        let mut conds: Vec<&Cond> = match filter {
            None | Some(Cond::True) => Vec::new(),
            Some(Cond::And(conds)) => conds.iter().collect(),
            Some(cond) => vec![cond],
        };
        let alive = conds.iter().find_map(|cond| living(cond));
        let other = conds.iter().any(|cond| someone_else(cond));
        conds.retain(|cond| living(cond) != alive.or(Some(true)) && !someone_else(cond));
        let players = match (alive, other) {
            (None, false) => say!("players"),
            (None, true) => say!("players-other"),
            (Some(true), false) => say!("players-living"),
            (Some(true), true) => say!("players-living-other"),
            (Some(false), false) => say!("players-dead"),
            (Some(false), true) => say!("players-dead-other"),
        };
        if conds.is_empty() {
            return players;
        }
        let conds = conds.into_iter().map(|cond| self.cond(cond)).collect();
        say!("where", "set": players, "cond": Said::And(conds))
    }

    fn only(&mut self, set: Said, filter: Option<&Cond>) -> Said {
        match filter {
            Some(cond) => say!("where", "set": set, "cond": self.cond(cond)),
            None => set,
        }
    }

    pub(super) fn set(&mut self, set: &Set) -> Said {
        match set {
            Set::Players(filter) => self.players(filter.as_ref()),
            Set::Ring { from, dir, k, skip } => {
                let (from, k) = (self.expr(from), self.expr(k));
                let said = match dir {
                    Dir::Cw => say!("ring-cw", "from": from, "k": k),
                    Dir::Ccw => say!("ring-ccw", "from": from, "k": k),
                    Dir::Both => say!("ring", "from": from, "k": k),
                };
                self.skipping(said, skip.as_ref())
            }
            Set::Roles { among, filter } => {
                let roles = match among {
                    RoleScope::All => say!("roles"),
                    RoleScope::InPlay => say!("roles-in-play"),
                    RoleScope::NotInPlay => say!("roles-not-in-play"),
                };
                self.only(roles, filter.as_ref())
            }
            Set::Log {
                event,
                window,
                filter,
            } => {
                let event = named("event", event);
                let events = match window {
                    Window::Game => say!("log-game", "event": event),
                    Window::Phase => say!("log-phase", "event": event),
                    Window::Phases(k) => {
                        say!("log-phases", "event": event, "count": Said::Number(*k))
                    }
                    Window::Since(since) => {
                        say!("log-since", "event": event, "since": self.expr(since))
                    }
                };
                self.only(events, filter.as_ref())
            }
            Set::Zone { zone, owner, top } => {
                let zone = self.place(&ZoneRef {
                    zone: zone.clone(),
                    owner: owner.clone(),
                });
                match top {
                    Some(top) => say!("zone-top", "zone": zone, "n": self.expr(top)),
                    None => say!("zone-all", "zone": zone),
                }
            }
            Set::Marks {
                kind,
                holder,
                owner,
            } => {
                let mut said = match kind {
                    Some(kind) => say!("marks-of", "kind": named("marker", kind)),
                    None => say!("marks"),
                };
                if let Some(holder) = holder {
                    said = say!("marks-on", "marks": said, "on": self.expr(holder));
                }
                match owner {
                    Some(owner) => say!("marks-by", "marks": said, "by": self.expr(owner)),
                    None => said,
                }
            }
            Set::Of(items) => Said::And(items.iter().map(|item| self.expr(item)).collect()),
            Set::Value(value) => self.expr(value),
            Set::Param(name) => say!("param", "name": named("param", name)),
            Set::Where(set, cond) => {
                let set = self.set(set);
                self.only(set, Some(cond))
            }
            Set::Union(sets) => Said::And(sets.iter().map(|set| self.set(set)).collect()),
            Set::Inter(sets) => {
                let sets = sets.iter().map(|set| self.set(set)).collect();
                say!("in-all", "sets": Said::And(sets))
            }
            Set::Minus(set, without) => {
                say!("minus", "set": self.set(set), "without": self.set(without))
            }
            Set::Take { n, set, by } => {
                let (n, set) = (self.expr(n), self.set(set));
                match by {
                    Some(by) => say!("take-by", "n": n, "set": set, "by": self.expr(by)),
                    None => say!("take", "n": n, "set": set),
                }
            }
            Set::Project(set, field) => {
                say!("project", "set": self.set(set), "field": named("field", field))
            }
            Set::Product(a, b) => say!("pairs", "a": self.set(a), "b": self.set(b)),
        }
    }

    pub(super) fn cond(&mut self, cond: &Cond) -> Said {
        match cond {
            Cond::True => say!("always"),
            Cond::Param(name) => say!("param", "name": named("param", name)),
            Cond::Holds(value) => say!("holds", "value": self.expr(value)),
            Cond::Is {
                of,
                facet,
                value,
                lens,
            } => {
                let alive = facet.as_str() == "alive";
                let facet = layered(*lens, named("facet", facet));
                match (value, of) {
                    (Expr::Lit(Value::Bool(true)), Expr::Me) if alive => say!("you-alive"),
                    (Expr::Lit(Value::Bool(false)), Expr::Me) if alive => say!("you-dead"),
                    (Expr::Lit(Value::Bool(true)), of) if alive => {
                        say!("alive", "of": self.expr(of))
                    }
                    (Expr::Lit(Value::Bool(false)), of) if alive => {
                        say!("dead", "of": self.expr(of))
                    }
                    (Expr::Lit(Value::Bool(true)), of) => {
                        say!("is-so", "of": self.expr(of), "facet": facet)
                    }
                    (Expr::Lit(Value::Bool(false)), of) => {
                        say!("is-not-so", "of": self.expr(of), "facet": facet)
                    }
                    (value, Expr::Me) => {
                        say!("your-is", "facet": facet, "value": self.expr(value))
                    }
                    (value, of) => {
                        let (of, value) = (self.expr(of), self.expr(value));
                        say!("is", "of": of, "facet": facet, "value": value)
                    }
                }
            }
            Cond::Has {
                on,
                kind,
                owner,
                min,
            } => {
                let on = match on {
                    Some(on) => self.expr(on),
                    None => say!("the-game"),
                };
                let kind = named("marker", kind);
                let kind = match owner {
                    Some(owner) => say!("marker-by", "kind": kind, "by": self.expr(owner)),
                    None => say!("marker", "kind": kind),
                };
                match min {
                    Some(min) => {
                        say!("has-at-least", "on": on, "kind": kind, "n": self.expr(min))
                    }
                    None => say!("has", "on": on, "kind": kind),
                }
            }
            Cond::Rel { a, b, relation } => {
                let (a, b) = (self.expr(a), self.expr(b));
                say!("rel", "a": a, "b": b, "relation": named("relation", relation))
            }
            Cond::In(item, set) => say!("in", "item": self.expr(item), "set": self.set(set)),
            Cond::Cmp(a, op, b) => {
                let (a, b) = (self.expr(a), self.expr(b));
                match op {
                    CmpOp::Eq => say!("eq", "a": a, "b": b),
                    CmpOp::Ne => say!("ne", "a": a, "b": b),
                    CmpOp::Lt => say!("lt", "a": a, "b": b),
                    CmpOp::Le => say!("le", "a": a, "b": b),
                    CmpOp::Gt => say!("gt", "a": a, "b": b),
                    CmpOp::Ge => say!("ge", "a": a, "b": b),
                    CmpOp::Subset => say!("subset", "a": a, "b": b),
                }
            }
            Cond::Qnt { q, var, set, test } => {
                let set = self.set(set);
                let (letter, cond) = (self.letter(var), self.cond(test));
                match q {
                    Quantifier::Any => say!("any", "set": set, "letter": letter, "cond": cond),
                    Quantifier::All => say!("all", "set": set, "letter": letter, "cond": cond),
                }
            }
            Cond::And(conds) => Said::And(conds.iter().map(|cond| self.cond(cond)).collect()),
            Cond::Or(conds) => Said::Or(conds.iter().map(|cond| self.cond(cond)).collect()),
            Cond::Not(cond) => match &**cond {
                Cond::Cmp(a, CmpOp::Eq, b) => say!("ne", "a": self.expr(a), "b": self.expr(b)),
                cond => say!("not", "cond": self.cond(cond)),
            },
        }
    }
}

fn lensed(lens: Lens, said: Said) -> Said {
    match lens {
        Lens::Seen => said,
        Lens::True => say!("really", "what": said),
        Lens::Believed => say!("believes", "what": said),
    }
}

/// A facet, with which layer of it is meant if it isn't what a check gets.
fn layered(lens: Lens, facet: Said) -> Said {
    match lens {
        Lens::Seen => facet,
        Lens::True => say!("real", "facet": facet),
        Lens::Believed => say!("believed", "facet": facet),
    }
}
