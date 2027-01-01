//! Walking ability trees, for preset expansion and load-time checks.
//!
//! A [`Visitor`] sees every node before its children, and may change it. Bodies are visited as
//! whole lists first, so a visitor can splice steps in.

use super::ast::{
    Ability, Chooser, Cond, Default, Expr, GrantContext, Occurrence, Op, Pick, PresentTo, Scope,
    Set, Step, Trigger, Until, Window,
};

/// Sees, and may change, every node of an ability.
pub(crate) trait Visitor {
    fn expr(&mut self, _: &mut Expr) {}
    fn set(&mut self, _: &mut Set) {}
    fn cond(&mut self, _: &mut Cond) {}
    fn steps(&mut self, _: &mut Vec<Step>) {}
    fn step(&mut self, _: &mut Step) {}
}

pub(crate) fn ability<V: Visitor>(v: &mut V, a: &mut Ability) {
    trigger(v, &mut a.trigger);
    if let Some(g) = &mut a.guard {
        cond(v, g);
    }
    steps(v, &mut a.body);
    for p in &mut a.signature.targets {
        pick(v, p);
    }
}

fn trigger<V: Visitor>(v: &mut V, t: &mut Trigger) {
    match t {
        Trigger::Phase { n, .. } => {
            if let Occurrence::Is(e) = n {
                expr(v, e);
            }
        }
        Trigger::Event { filter, .. } | Trigger::Intercept { filter, .. } => {
            if let Some(c) = filter {
                cond(v, c);
            }
        }
        Trigger::Act { .. } => {}
        Trigger::When { cond: c, .. } => cond(v, c),
        Trigger::Static { filter, value, .. } => {
            if let Some(c) = filter {
                cond(v, c);
            }
            expr(v, value);
        }
    }
}

pub(crate) fn steps<V: Visitor>(v: &mut V, list: &mut Vec<Step>) {
    v.steps(list);
    for s in list {
        step(v, s);
    }
}

fn opt_expr<V: Visitor>(v: &mut V, e: &mut Option<Expr>) {
    if let Some(e) = e {
        expr(v, e);
    }
}

fn opt_set<V: Visitor>(v: &mut V, s: &mut Option<Set>) {
    if let Some(s) = s {
        set(v, s);
    }
}

fn until<V: Visitor>(v: &mut V, u: &mut Until) {
    if let Until::Cond(c) = u {
        cond(v, c);
    }
}

#[expect(clippy::too_many_lines, reason = "one arm per step kind")]
fn step<V: Visitor>(v: &mut V, s: &mut Step) {
    v.step(s);
    match s {
        Step::Kill { target, tier, .. } => {
            expr(v, target);
            expr(v, tier);
        }
        Step::Become {
            target,
            set: facets,
            ..
        } => {
            expr(v, target);
            for e in facets.values_mut() {
                expr(v, e);
            }
        }
        Step::Swap { a, b, .. } => {
            expr(v, a);
            expr(v, b);
        }
        Step::Mark {
            on,
            value,
            until: u,
            ..
        } => {
            opt_expr(v, on);
            opt_expr(v, value);
            until(v, u);
        }
        Step::Set {
            scope: sc, value, ..
        } => {
            scope(v, sc);
            expr(v, value);
        }
        Step::Grant {
            target,
            ability,
            until: u,
            context,
            ..
        } => {
            expr(v, target);
            expr(v, ability);
            until(v, u);
            if let Some(GrantContext { team: Some(t), .. }) = context {
                expr(v, t);
            }
        }
        Step::Use { actor, targets, .. } => {
            expr(v, actor);
            for e in targets.values_mut() {
                expr(v, e);
            }
        }
        Step::Tell {
            to, about, value, ..
        } => {
            set(v, to);
            opt_expr(v, about);
            expr(v, value);
        }
        Step::Reveal {
            to, of, until: u, ..
        } => {
            set(v, to);
            set(v, of);
            until(v, u);
        }
        Step::Present {
            of,
            r#as,
            to,
            until: u,
            ..
        } => {
            expr(v, of);
            expr(v, r#as);
            if let PresentTo::Seats(s) = to {
                set(v, s);
            }
            until(v, u);
        }
        Step::Channel {
            members,
            anonymous,
            until: u,
            ..
        } => {
            opt_set(v, members);
            opt_set(v, anonymous);
            until(v, u);
        }
        Step::Move {
            items, from, to, ..
        } => {
            set(v, items);
            opt_expr(v, &mut from.owner);
            opt_expr(v, &mut to.owner);
        }
        Step::Emit { fields, to, .. } => {
            for e in fields.values_mut() {
                expr(v, e);
            }
            opt_set(v, to);
        }
        Step::Call { args, .. } => args.values_mut().for_each(|e| expr(v, e)),
        Step::Win { who, .. } => set(v, who),
        Step::Rewrite { value, .. } | Step::Let { value, .. } => expr(v, value),
        Step::If {
            cond: c,
            then,
            otherwise,
        } => {
            cond(v, c);
            steps(v, then);
            steps(v, otherwise);
        }
        Step::Pick(p) => pick(v, p),
        Step::Each { set: s, body, .. } => {
            set(v, s);
            steps(v, body);
        }
        Step::After { body, .. } => steps(v, body),
        Step::RevealDeaths { of } => {
            if let Some(of) = of {
                set(v, of);
            }
        }
        Step::Cancel | Step::Judge { .. } | Step::Param(_) | Step::Preset { .. } => {}
    }
}

fn scope<V: Visitor>(v: &mut V, s: &mut Scope) {
    if let Scope::Team(e) = s {
        expr(v, e);
    }
}

pub(crate) fn pick<V: Visitor>(v: &mut V, p: &mut Pick) {
    set(v, &mut p.from);
    match &mut p.by {
        Chooser::Seat(e) | Chooser::Team(e) => expr(v, e),
        Chooser::Each(s) => set(v, s),
        Chooser::Me | Chooser::Fac | Chooser::Rand => {}
    }
    if let Some(c) = &mut p.constraint {
        cond(v, c);
    }
    if let Default::Value(e) = &mut p.default {
        expr(v, e);
    }
}

#[expect(
    clippy::many_single_char_names,
    reason = "operands are named as in the language reference"
)]
pub(crate) fn expr<V: Visitor>(v: &mut V, e: &mut Expr) {
    v.expr(e);
    match e {
        Expr::Field { of, .. } | Expr::Attr { of, .. } => expr(v, of),
        Expr::Test(c) => cond(v, c),
        Expr::Set(s) => set(v, s),
        Expr::Script {
            with, otherwise, ..
        } => {
            for e in with.values_mut() {
                expr(v, e);
            }
            if let Some(e) = otherwise {
                expr(v, e);
            }
        }
        Expr::Query { args, .. } | Expr::Table { keys: args, .. } => {
            for e in args.iter_mut() {
                expr(v, e);
            }
        }
        Expr::Agg { set: s, per, .. } => {
            set(v, s);
            if let Some(p) = per {
                expr(v, p);
            }
        }
        Expr::Dist { from, to, skip, .. } => {
            expr(v, from);
            expr(v, to);
            if let Some(c) = skip {
                cond(v, c);
            }
        }
        Expr::Var { scope: s, .. } => scope(v, s),
        Expr::Stmt { slots, .. } => slots.values_mut().for_each(|e| expr(v, e)),
        Expr::Op(op) => match op.as_mut() {
            Op::Add(a, b) | Op::Sub(a, b) | Op::Mul(a, b) => {
                expr(v, a);
                expr(v, b);
            }
            Op::Min(list) | Op::Max(list) => list.iter_mut().for_each(|e| expr(v, e)),
            Op::If(c, a, b) => {
                cond(v, c);
                expr(v, a);
                expr(v, b);
            }
            Op::SwapIn(l, a, b) => {
                expr(v, l);
                expr(v, a);
                expr(v, b);
            }
        },
        Expr::Lit(_)
        | Expr::Name(_)
        | Expr::Int(_)
        | Expr::Me
        | Expr::Src
        | Expr::Event
        | Expr::Arg
        | Expr::It
        | Expr::Get(_)
        | Expr::Param(_)
        | Expr::View { .. } => {}
    }
}

pub(crate) fn set<V: Visitor>(v: &mut V, s: &mut Set) {
    v.set(s);
    match s {
        Set::Players(filter) | Set::Roles { filter, .. } => {
            if let Some(c) = filter {
                cond(v, c);
            }
        }
        Set::Ring { from, k, skip, .. } => {
            expr(v, from);
            expr(v, k);
            if let Some(c) = skip {
                cond(v, c);
            }
        }
        Set::Log { window, filter, .. } => {
            if let Window::Since(e) = window {
                expr(v, e);
            }
            if let Some(c) = filter {
                cond(v, c);
            }
        }
        Set::Zone { owner, top, .. } => {
            opt_expr(v, owner);
            opt_expr(v, top);
        }
        Set::Marks { holder, owner, .. } => {
            opt_expr(v, holder);
            opt_expr(v, owner);
        }
        Set::Of(items) => items.iter_mut().for_each(|e| expr(v, e)),
        Set::Value(e) => expr(v, e),
        Set::Where(inner, c) => {
            set(v, inner);
            cond(v, c);
        }
        Set::Union(list) | Set::Inter(list) => list.iter_mut().for_each(|s| set(v, s)),
        Set::Minus(a, b) | Set::Product(a, b) => {
            set(v, a);
            set(v, b);
        }
        Set::Take { n, set: inner, by } => {
            expr(v, n);
            set(v, inner);
            if let Some(b) = by {
                expr(v, b);
            }
        }
        Set::Project(inner, _) => set(v, inner),
        Set::Param(_) => {}
    }
}

pub(crate) fn cond<V: Visitor>(v: &mut V, c: &mut Cond) {
    v.cond(c);
    match c {
        Cond::Holds(e) => expr(v, e),
        Cond::Is { of, value, .. } => {
            expr(v, of);
            expr(v, value);
        }
        Cond::Has { on, owner, min, .. } => {
            opt_expr(v, on);
            opt_expr(v, owner);
            opt_expr(v, min);
        }
        Cond::Rel { a, b, .. } | Cond::Cmp(a, _, b) => {
            expr(v, a);
            expr(v, b);
        }
        Cond::In(e, s) => {
            expr(v, e);
            set(v, s);
        }
        Cond::Qnt { set: s, test, .. } => {
            set(v, s);
            cond(v, test);
        }
        Cond::And(list) | Cond::Or(list) => list.iter_mut().for_each(|c| cond(v, c)),
        Cond::Not(inner) => cond(v, inner),
        Cond::True | Cond::Param(_) => {}
    }
}
