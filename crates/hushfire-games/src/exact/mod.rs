//! Exact rules text: what an ability does, said from its own parts
//! ([ADR 0101](../../../../docs/adr/0101-exact-rules-text.md)).
//!
//! Nothing here is in any language. Each sentence is a [`Said`]: the key of a template, and what goes in its
//! gaps. The app has the templates, so translating them once words the rules of every pack. Every match here is
//! exhaustive, so a new part of the ability language doesn't compile until it can be said.
//!
//! Whoever holds the ability is "you". Each thing chosen or worked out goes by a letter from then on, so it's
//! always clear which one a later step means.

mod does;
mod says;

use std::collections::BTreeMap;

use hushfire_engine::id::Name;
use hushfire_engine::language::ast::{
    Ability, Borrowed, Chooser, Default as Fallback, Edge, Later, Limit, Memo, Occurrence,
    OnDouble, OnMalf, Period, Pick, Rearm, Step, Trigger,
};
use hushfire_engine::language::rules::Override;
use serde::Serialize;

/// Something said, in no language yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Said {
    /// A template by its key, with what goes in its gaps.
    Say(&'static str, BTreeMap<&'static str, Said>),
    /// A whole number.
    Number(i64),
    /// Something the pack names, by the kind of thing it is, such as the `role` called `seer`.
    Name(&'static str, Name),
    /// Something chosen or worked out earlier: 0 is A.
    Letter(usize),
    /// All of these, as a list.
    And(Vec<Said>),
    /// Any of these, as a list.
    Or(Vec<Said>),
}

/// A line of an ability's rules, and those under it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    /// What it says.
    pub said: Said,
    /// The steps it leads to.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub under: Vec<Line>,
}

/// What one ability does, line by line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Exact {
    /// The ability.
    pub ability: Name,
    /// Its rules, in the order they happen.
    pub lines: Vec<Line>,
}

/// Says a template, with or without gaps.
macro_rules! say {
    ($key:literal $(, $gap:literal: $value:expr)* $(,)?) => {
        $crate::exact::Said::Say($key, std::collections::BTreeMap::from([$(($gap, $value)),*]))
    };
}
use say;

fn line(said: Said) -> Line {
    Line {
        said,
        under: Vec::new(),
    }
}

/// The exact rules of an ability, in a pack with these overrides.
#[must_use]
pub fn exact(ability: &Ability, overrides: &[Override]) -> Exact {
    let mut saying = Saying::default();
    let mut lines = vec![line(saying.trigger(&ability.trigger))];
    if let Some(guard) = &ability.guard {
        lines.push(line(say!("guard", "cond": saying.cond(guard))));
    }
    if let Some(limit) = &ability.options.limit {
        Saying::limit(limit, &mut lines);
    }
    let flags = &ability.options.flags;
    if flags.dead_ok {
        lines.push(line(say!("dead-ok")));
    }
    if flags.public {
        lines.push(line(say!("public")));
    }
    for target in &ability.signature.targets {
        lines.extend(saying.pick(target));
    }
    lines.extend(saying.steps(&ability.body));
    let signature = &ability.signature;
    if signature.borrowed != Borrowed::default() {
        lines.push(line(match signature.borrowed {
            Borrowed::AsHolder => say!("borrowed-holder"),
            Borrowed::AsSource => say!("borrowed-source"),
        }));
    }
    if signature.on_double != OnDouble::default() {
        lines.push(line(match signature.on_double {
            OnDouble::Once => say!("double-once"),
            OnDouble::Each => say!("double-each"),
        }));
    }
    match flags.on_malf {
        OnMalf::Skip => {}
        OnMalf::Run => lines.push(line(say!("malf-run"))),
        OnMalf::Fac => lines.push(line(say!("malf-narrator"))),
    }
    for change in overrides.iter().filter(|o| o.ability == ability.id) {
        lines.push(line(say!("override", "cond": saying.cond(&change.when))));
    }
    Exact {
        ability: ability.id.clone(),
        lines,
    }
}

/// What's been given a letter so far.
#[derive(Debug, Default)]
struct Saying {
    /// The variables, in the order they were given their letters.
    letters: Vec<Name>,
}

impl Saying {
    /// The letter of a variable, giving it the next one if it has none.
    fn letter(&mut self, var: &Name) -> Said {
        let at = self.letters.iter().position(|known| known == var);
        Said::Letter(at.unwrap_or_else(|| {
            self.letters.push(var.clone());
            self.letters.len() - 1
        }))
    }

    fn trigger(&mut self, trigger: &Trigger) -> Said {
        match trigger {
            Trigger::Phase { phase, edge, n } => {
                let phase = Said::Name("phase", phase.0.clone());
                let when = match edge {
                    Edge::Start => say!("phase-start", "phase": phase),
                    Edge::End => say!("phase-end", "phase": phase),
                    Edge::Step(step) => {
                        say!("phase-step", "phase": phase, "step": Said::Name("step", step.clone()))
                    }
                };
                match n {
                    Occurrence::Any => say!("each-time", "when": when),
                    Occurrence::First => say!("first-time", "when": when),
                    Occurrence::NotFirst => say!("not-first-time", "when": when),
                    Occurrence::Nth(n) => say!("nth-time", "when": when, "n": Said::Number(*n)),
                    Occurrence::Every(n) => say!("every-nth", "when": when, "n": Said::Number(*n)),
                    Occurrence::Is(n) => say!("nth-time", "when": when, "n": self.expr(n)),
                }
            }
            Trigger::Event { event, filter } => {
                let event = Said::Name("event", event.clone());
                match filter {
                    Some(cond) => say!("after-event-if", "event": event, "cond": self.cond(cond)),
                    None => say!("after-event", "event": event),
                }
            }
            Trigger::Act {
                window,
                mandatory,
                claim,
            } => {
                let when = if window.as_str() == "any" {
                    say!("any-time")
                } else {
                    Said::Name("window", window.clone())
                };
                match (claim, mandatory) {
                    (Some(role), _) => {
                        say!("act-claim", "when": when, "role": Said::Name("role", role.clone()))
                    }
                    (None, true) => say!("act-must", "when": when),
                    (None, false) => say!("act", "when": when),
                }
            }
            Trigger::When { cond, rearm } => {
                let cond = self.cond(cond);
                match rearm {
                    Rearm::Once => say!("when-once", "cond": cond),
                    Rearm::Every => say!("when-every", "cond": cond),
                }
            }
            Trigger::Intercept { event, filter } => {
                let event = Said::Name("event", event.clone());
                match filter {
                    Some(cond) => say!("before-event-if", "event": event, "cond": self.cond(cond)),
                    None => say!("before-event", "event": event),
                }
            }
            Trigger::Static {
                query,
                filter,
                value,
            } => {
                let query = Said::Name("query", query.clone());
                let value = self.expr(value);
                match filter {
                    Some(cond) => {
                        let cond = self.cond(cond);
                        say!("static-if", "query": query, "value": value, "cond": cond)
                    }
                    None => say!("static", "query": query, "value": value),
                }
            }
        }
    }

    fn limit(limit: &Limit, lines: &mut Vec<Line>) {
        let count = Said::Number(i64::from(limit.uses));
        lines.push(line(match limit.per {
            Period::Game => say!("limit-game", "count": count),
            Period::Day => say!("limit-day", "count": count),
            Period::Night => say!("limit-night", "count": count),
            Period::Phase => say!("limit-phase", "count": count),
        }));
        if limit.cooldown > 0 {
            let count = Said::Number(i64::from(limit.cooldown));
            lines.push(line(say!("cooldown", "count": count)));
        }
        if let Some(from) = limit.from {
            lines.push(line(say!("limit-from", "n": Said::Number(from))));
        }
        if let Some(until) = limit.until {
            lines.push(line(say!("limit-until", "n": Said::Number(until))));
        }
    }

    fn pick(&mut self, pick: &Pick) -> Vec<Line> {
        let from = self.set(&pick.from);
        let to_choose = self.letter(&pick.var);
        let who = match &pick.by {
            Chooser::Me => say!("you"),
            Chooser::Seat(seat) => self.expr(seat),
            Chooser::Each(set) => say!("each-of", "set": self.set(set)),
            Chooser::Team(team) => say!("the-team", "team": self.expr(team)),
            Chooser::Fac => say!("narrator"),
            // Its own template says so.
            Chooser::Rand => say!("nothing"),
        };
        let count = Said::Number(i64::from(pick.n));
        let mut lines = vec![line(if pick.by == Chooser::Rand {
            say!("pick-random", "count": count, "from": from, "letter": to_choose)
        } else if pick.optional {
            say!("pick-may", "who": who, "count": count, "from": from, "letter": to_choose)
        } else {
            say!("pick-must", "who": who, "count": count, "from": from, "letter": to_choose)
        })];
        if let Some(cond) = &pick.constraint {
            lines.push(line(say!("pick-where", "cond": self.cond(cond))));
        }
        if pick.fac_may_override {
            lines.push(line(say!("pick-override")));
        }
        if pick.visit {
            let letter = self.letter(&pick.var);
            lines.push(line(say!("pick-visit", "letter": letter)));
        }
        if pick.by != Chooser::Rand {
            match &pick.default {
                Fallback::Rand => {}
                Fallback::First => lines.push(line(say!("default-first"))),
                Fallback::None => lines.push(line(say!("default-none"))),
                Fallback::Value(value) => {
                    lines.push(line(say!("default-value", "value": self.expr(value))));
                }
            }
        }
        match pick.memo {
            None | Some(Memo::Check) => {}
            Some(Memo::Resolution) => lines.push(line(say!("kept-resolution"))),
            Some(Memo::Phase) => lines.push(line(say!("kept-phase"))),
            Some(Memo::Game) => lines.push(line(say!("kept-game"))),
        }
        lines
    }

    fn steps(&mut self, steps: &[Step]) -> Vec<Line> {
        steps.iter().flat_map(|step| self.step(step)).collect()
    }

    fn step(&mut self, step: &Step) -> Vec<Line> {
        if let Some(changed) = self.change(step) {
            return changed.into_iter().map(line).collect();
        }
        match step {
            Step::Pick(pick) => self.pick(pick),
            Step::If {
                cond,
                then,
                otherwise,
            } => {
                let mut lines = vec![Line {
                    said: say!("if", "cond": self.cond(cond)),
                    under: self.steps(then),
                }];
                if !otherwise.is_empty() {
                    lines.push(Line {
                        said: say!("otherwise"),
                        under: self.steps(otherwise),
                    });
                }
                lines
            }
            Step::Each { var, set, body } => {
                let set = self.set(set);
                vec![Line {
                    said: say!("for-each", "set": set, "letter": self.letter(var)),
                    under: self.steps(body),
                }]
            }
            Step::Let { var, value } => {
                let value = self.expr(value);
                vec![line(
                    say!("let", "letter": self.letter(var), "value": value),
                )]
            }
            Step::After { when, body } => {
                let when = match when {
                    Later::Step(step) => {
                        say!("later-step", "step": Said::Name("step", step.clone()))
                    }
                    Later::Next { phase, step } => {
                        let phase = Said::Name("phase", phase.0.clone());
                        match step {
                            Some(step) => {
                                let step = Said::Name("step", step.clone());
                                say!("later-phase-step", "phase": phase, "step": step)
                            }
                            None => say!("later-phase", "phase": phase),
                        }
                    }
                };
                vec![Line {
                    said: when,
                    under: self.steps(body),
                }]
            }
            // `change` says every other step.
            _ => Vec::new(),
        }
    }
}
