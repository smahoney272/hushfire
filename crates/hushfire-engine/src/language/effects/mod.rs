//! Doing: the 17 effects and the constructs that run them.

use std::collections::BTreeMap;

use crate::id::{Name, SeatId};
use crate::layers::Subject;
use crate::name;
use crate::value::Value;
use crate::visibility::{Visibility, VisibilityClass};

use super::ast::{
    Borrowed, Chooser, Default, Lens, OnEnter, OnMalf, Pick, PresentTo, PromptKind, Step, Toggle,
};
use super::eval::as_items;
use super::events;
use super::run::{Copy, Flow, Frame, Holder, LangError, Run};
use super::store;

mod appearance;
mod choose;
mod life;
mod marks;
mod roles;
mod tell;

/// Effects that change the game, which a malfunctioning ability skips unless it says otherwise.
fn changes_game(step: &Step) -> bool {
    matches!(
        step,
        Step::Kill { .. }
            | Step::RevealDeaths { .. }
            | Step::Become { .. }
            | Step::Swap { .. }
            | Step::Mark { .. }
            | Step::Grant { .. }
            | Step::Use { .. }
            | Step::Present { .. }
            | Step::Channel { .. }
            | Step::Move { .. }
            | Step::Emit { .. }
            | Step::Call { .. }
            | Step::Win { .. }
            | Step::Cancel
            | Step::Rewrite { .. }
            | Step::Judge { .. }
    )
}

impl Run<'_> {
    /// Construct `seq`: runs steps in order.
    pub(crate) fn steps(&mut self, f: &mut Frame, list: &[Step]) -> Flow {
        for (i, step) in list.iter().enumerate() {
            f.site.push(u32::try_from(i).unwrap_or(u32::MAX));
            let result = self.step(f, step);
            f.site.pop();
            result?;
        }
        Ok(())
    }

    fn seat(&self, f: &Frame, e: &super::ast::Expr) -> Flow<Option<SeatId>> {
        Ok(self.eval(f, None, e)?.as_seat())
    }

    fn seats(&self, f: &Frame, s: &super::ast::Set) -> Flow<Vec<SeatId>> {
        Ok(self
            .items(f, None, s)?
            .iter()
            .filter_map(Value::as_seat)
            .collect())
    }

    /// The ability being run, for a malfunction decision.
    fn on_malf(&self, f: &Frame) -> OnMalf {
        self.rules
            .abilities
            .get(&f.ability)
            .map_or(OnMalf::Skip, |a| a.options.flags.on_malf)
    }

    #[expect(clippy::too_many_lines, reason = "one arm per step kind")]
    fn step(&mut self, f: &mut Frame, step: &Step) -> Flow {
        if !f.healthy && changes_game(step) {
            match self.on_malf(f) {
                OnMalf::Run => {}
                OnMalf::Skip => return Ok(()),
                OnMalf::Fac => {
                    let pick = Pick {
                        var: name!("run"),
                        from: super::ast::Set::Of(vec![
                            super::ast::Expr::Lit(Value::Bool(false)),
                            super::ast::Expr::Lit(Value::Bool(true)),
                        ]),
                        by: Chooser::Fac,
                        n: 1,
                        constraint: None,
                        optional: false,
                        default: Default::Value(super::ast::Expr::Lit(Value::Bool(false))),
                        kind: PromptKind::Might,
                        fac_may_override: false,
                        visit: false,
                        memo: None,
                    };
                    if self.pick(f, &pick)? != Value::Bool(true) {
                        return Ok(());
                    }
                }
            }
        }
        match step {
            Step::Kill {
                target,
                cause,
                tier,
                bypass,
                hidden,
                victim,
            } => {
                let Some(target) = self.seat(f, target)? else {
                    return Ok(());
                };
                let tier = self.eval(f, None, tier)?.as_int().unwrap_or(1);
                let hidden = hidden.then_some(*victim);
                self.kill(f, target, cause, tier, *bypass, hidden)
            }
            Step::RevealDeaths { of } => {
                let seats = match of {
                    Some(of) => self.seats(f, of)?,
                    None => self.state.seats.clone(),
                };
                for seat in seats {
                    if store::hidden_death(&self.state, seat).is_some() {
                        self.write(Subject::Seat(seat), &store::HIDDEN_DEATH, Value::Unit)?;
                    }
                }
                Ok(())
            }
            Step::Become {
                target,
                set,
                inform,
                on_enter,
            } => {
                let Some(target) = self.seat(f, target)? else {
                    return Ok(());
                };
                let mut values = BTreeMap::new();
                for (facet, e) in set {
                    values.insert(facet.clone(), self.eval(f, None, e)?);
                }
                self.become_(f, target, values, *inform, *on_enter)
            }
            Step::Swap {
                a,
                b,
                facets,
                on_enter,
            } => {
                let (Some(a), Some(b)) = (self.seat(f, a)?, self.seat(f, b)?) else {
                    return Ok(());
                };
                self.swap(f, a, b, facets, *on_enter)
            }
            Step::Mark {
                on,
                kind,
                op,
                value,
                until,
            } => {
                let subject = match on {
                    Some(e) => match self.seat(f, e)? {
                        Some(s) => Subject::Seat(s),
                        None => return Ok(()),
                    },
                    None => Subject::Game,
                };
                let value = value
                    .as_ref()
                    .map(|v| self.eval(f, None, v))
                    .transpose()?
                    .unwrap_or(Value::Unit);
                self.mark(f, subject, kind, *op, value, store::until_value(until))
            }
            Step::Set {
                name,
                scope,
                value,
                add,
            } => {
                let value = self.eval(f, None, value)?;
                self.set_var(f, name, scope, &value, *add)
            }
            Step::Grant {
                target,
                ability,
                op,
                until,
                context,
                on_enter,
            } => {
                let Some(target) = self.seat(f, target)? else {
                    return Ok(());
                };
                let abilities = as_items(self.eval(f, None, ability)?);
                let team = match context.as_ref().and_then(|c| c.team.as_ref()) {
                    Some(t) => self.eval(f, None, t)?,
                    None => Value::Unit,
                };
                let borrowed = context.as_ref().map_or(Borrowed::AsHolder, |c| c.borrowed);
                let copy = GrantCopy {
                    until: store::until_value(until),
                    team,
                    borrowed,
                    on_enter: *on_enter,
                };
                self.grant(f, target, &abilities, *op, &copy)
            }
            Step::Use {
                ability,
                actor,
                targets,
            } => {
                if f.used {
                    // A used ability can't use again; the load-time check stops this too.
                    return Ok(());
                }
                let used = self
                    .rules
                    .abilities
                    .get(ability)
                    .cloned()
                    .ok_or_else(|| LangError::UnknownAbility(ability.clone()))?;
                let Some(actor) = self.seat(f, actor)? else {
                    return Ok(());
                };
                let copy = Copy {
                    ability: ability.clone(),
                    holder: Holder::Seat(actor),
                    source: f.me,
                    team: None,
                    borrowed: None,
                    believed: false,
                    granted: false,
                    owed: false,
                };
                let mut frame = self.frame(&copy, &used);
                frame.used = true;
                frame.healthy = self.healthy(Holder::Seat(actor), None)?;
                for (k, v) in targets {
                    frame.env.insert(k.clone(), self.eval(f, None, v)?);
                }
                if let Some(g) = &used.guard
                    && !self.test(&frame, None, g)?
                {
                    return Ok(());
                }
                if self.spend_for_use() {
                    self.run_ability(&used, frame)?;
                }
                Ok(())
            }
            Step::Tell {
                to,
                about,
                fact,
                value,
                truth,
                kind,
            } => self.tell(f, to, about.as_ref(), fact, value, truth, *kind),
            Step::Reveal {
                to,
                of,
                facets,
                lens,
                until,
            } => {
                let viewers = self.seats(f, to)?;
                let subjects = self.seats(f, of)?;
                let rec = store::record([
                    (
                        store::F_VIEWERS,
                        Value::List(viewers.into_iter().map(Value::Seat).collect()),
                    ),
                    (
                        store::F_SUBJECTS,
                        Value::List(subjects.into_iter().map(Value::Seat).collect()),
                    ),
                    (
                        store::F_FACETS,
                        Value::List(facets.iter().cloned().map(Value::Name).collect()),
                    ),
                    (store::F_LENS, Value::Name(lens_name(*lens))),
                    (store::F_UNTIL, store::until_value(until)),
                    (store::F_ABILITY, Value::Name(f.ability.clone())),
                    (store::F_SOURCE, store::seat_value(f.src)),
                    (store::F_SITE, store::site_value(&f.site)),
                    (store::F_SHOWN, Value::List(Vec::new())),
                ]);
                let mut list = store::list(&self.state, Subject::Game, &store::REVEALS);
                list.push(rec);
                self.write(Subject::Game, &store::REVEALS, Value::List(list))?;
                self.refresh_reveals()
            }
            Step::Present {
                of,
                facet,
                r#as,
                to,
                until,
                layer,
            } => {
                let Some(seat) = self.seat(f, of)? else {
                    return Ok(());
                };
                let shown = self.eval(f, None, r#as)?;
                let to = match to {
                    PresentTo::Checks => Value::Name(store::CHECKS),
                    PresentTo::Itself => Value::Name(store::ITSELF),
                    PresentTo::Seats(s) => {
                        Value::List(self.seats(f, s)?.into_iter().map(Value::Seat).collect())
                    }
                };
                let mut list = store::list(&self.state, Subject::Seat(seat), &store::PRESENTED);
                list.push(store::record([
                    (store::F_FACET, Value::Name(facet.clone())),
                    (store::F_AS, shown),
                    (store::F_TO, to),
                    (store::F_LAYER, Value::Int(*layer)),
                    (store::F_UNTIL, store::until_value(until)),
                    (store::F_ABILITY, Value::Name(f.ability.clone())),
                    (store::F_SOURCE, store::seat_value(f.src)),
                    (store::F_SITE, store::site_value(&f.site)),
                ]));
                self.write(Subject::Seat(seat), &store::PRESENTED, Value::List(list))?;
                self.sync_appearance(seat, facet)
            }
            Step::Channel {
                channel,
                op,
                members,
                anonymous,
                until,
            } => {
                if !self.rules.decls.channels.contains_key(channel) {
                    return Err(LangError::UnknownChannel(channel.clone()).into());
                }
                let extra = match members {
                    Some(s) => self.seats(f, s)?,
                    None => Vec::new(),
                };
                let anonymous = match anonymous {
                    Some(s) => self.seats(f, s)?,
                    None => Vec::new(),
                };
                let open = *op == Toggle::Add;
                let mut all = store::map(&self.state, Subject::Game, &store::CHANNELS);
                all.insert(
                    channel.clone(),
                    store::record([
                        (store::F_OPEN, Value::Bool(open)),
                        (
                            store::F_MEMBERS,
                            Value::List(extra.into_iter().map(Value::Seat).collect()),
                        ),
                        (
                            store::F_ANONYMOUS,
                            Value::List(anonymous.into_iter().map(Value::Seat).collect()),
                        ),
                        (store::F_UNTIL, store::until_value(until)),
                        (store::F_ABILITY, Value::Name(f.ability.clone())),
                        (store::F_SOURCE, store::seat_value(f.src)),
                        (store::F_SITE, store::site_value(&f.site)),
                    ]),
                );
                self.write(Subject::Game, &store::CHANNELS, Value::Map(all))?;
                self.announce_channel(channel, open)
            }
            Step::Move {
                items,
                from,
                to,
                top,
                shuffle,
                face,
            } => {
                let items = self.items(f, None, items)?;
                self.move_items(f, &items, from, to, *top, *shuffle, *face)
            }
            Step::Emit { event, fields, to } => {
                let mut data = BTreeMap::new();
                for (k, v) in fields {
                    data.insert(k.clone(), self.eval(f, None, v)?);
                }
                let Some(data) = self.intercept(f, event, Value::Map(data))? else {
                    return Ok(());
                };
                let class = events::class_of(self.rules, event)
                    .ok_or_else(|| LangError::UnknownAbility(event.clone()))?;
                let visibility = match class {
                    VisibilityClass::Public => Visibility::Public,
                    VisibilityClass::TruthOnly => Visibility::TruthOnly,
                    VisibilityClass::Seats => Visibility::Seats(match to {
                        Some(s) => self.seats(f, s)?.into_iter().collect(),
                        None => std::collections::BTreeSet::new(),
                    }),
                };
                self.raise(event.clone(), data, visibility)
            }
            Step::Call { module, op, args } => {
                let mut a = BTreeMap::new();
                for (k, v) in args {
                    a.insert(k.clone(), self.eval(f, None, v)?);
                }
                let data = store::record([
                    (name!("module"), Value::Name(module.0.clone())),
                    (name!("op"), Value::Name(op.clone())),
                    (name!("args"), Value::Map(a)),
                ]);
                self.raise(events::CALL, data, Visibility::TruthOnly)
            }
            Step::Win { who, result } => {
                let who = self.items(f, None, who)?;
                let result = Value::Name(match result {
                    super::ast::Outcome::Win => name!("win"),
                    super::ast::Outcome::Lose => name!("lose"),
                    super::ast::Outcome::CoWin => name!("co-win"),
                    super::ast::Outcome::Draw => name!("draw"),
                });
                let data =
                    store::record([(name!("who"), Value::List(who)), (name!("result"), result)]);
                self.raise(events::RESULT, data, Visibility::TruthOnly)
            }
            Step::Cancel => {
                let p = f
                    .pending
                    .and_then(|i| self.pending.get_mut(i))
                    .ok_or(LangError::NothingPending)?;
                p.cancelled = true;
                Ok(())
            }
            Step::Rewrite { field, value } => {
                let value = self.eval(f, None, value)?;
                let p = f
                    .pending
                    .and_then(|i| self.pending.get_mut(i))
                    .ok_or(LangError::NothingPending)?;
                if let Value::Map(m) = &mut p.data {
                    m.insert(field.clone(), value);
                }
                let data = p.data.clone();
                f.event = data;
                Ok(())
            }
            Step::If {
                cond,
                then,
                otherwise,
            } => {
                let (branch, body) = if self.test(f, None, cond)? {
                    (0, then)
                } else {
                    (1, otherwise)
                };
                f.site.push(branch);
                let r = self.steps(f, body);
                f.site.pop();
                r
            }
            Step::Judge { note } => {
                // A Narrator's pick with one answer, "done", that waits for them to give it.
                let pick = Pick {
                    var: name!("judged"),
                    from: super::ast::Set::Of(vec![super::ast::Expr::Lit(Value::Unit)]),
                    by: Chooser::Fac,
                    n: 1,
                    constraint: None,
                    optional: false,
                    default: Default::First,
                    kind: PromptKind::Judge,
                    fac_may_override: false,
                    visit: false,
                    memo: None,
                };
                self.pick_noted(f, &pick, Some(*note))?;
                Ok(())
            }
            Step::Pick(p) => {
                let v = self.pick(f, p)?;
                f.env.insert(p.var.clone(), v);
                Ok(())
            }
            Step::Each { var, set, body } => {
                let items = self.items(f, None, set)?;
                let saved = f.env.get(var).cloned();
                for (i, item) in items.into_iter().enumerate() {
                    f.env.insert(var.clone(), item);
                    f.site.push(u32::try_from(i).unwrap_or(u32::MAX));
                    let r = self.steps(f, body);
                    f.site.pop();
                    r?;
                }
                match saved {
                    Some(v) => f.env.insert(var.clone(), v),
                    None => f.env.remove(var),
                };
                Ok(())
            }
            Step::Let { var, value } => {
                let v = self.eval(f, None, value)?;
                f.env.insert(var.clone(), v);
                Ok(())
            }
            Step::After { when, .. } => {
                if self.dry {
                    return Ok(());
                }
                self.defer(f, when)
            }
            Step::Param(n) | Step::Preset { preset: n, .. } => {
                Err(LangError::Unbound(n.clone()).into())
            }
        }
    }

    fn spend_for_use(&mut self) -> bool {
        // `use` is one firing; it shares the cascade budget.
        self.fired_count < super::run::CASCADE_BUDGET && {
            self.fired_count += 1;
            true
        }
    }
}

fn toggle_name(op: Toggle) -> Name {
    match op {
        Toggle::Add => name!("add"),
        Toggle::Remove => name!("remove"),
    }
}

fn lens_name(lens: Lens) -> Name {
    match lens {
        Lens::Seen => name!("seen"),
        Lens::True => name!("true"),
        Lens::Believed => name!("believed"),
    }
}

/// How a `grant` gives its copies.
struct GrantCopy {
    until: Value,
    team: Value,
    borrowed: Borrowed,
    on_enter: OnEnter,
}
