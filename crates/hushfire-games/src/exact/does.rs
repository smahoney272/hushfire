//! What each effect of an ability does.

use hushfire_engine::language::ast::{
    Expr, Face, Lens, Note, OnEnter, Outcome, PresentTo, Step, TellKind, Toggle, Truth, Victim,
    ZoneRef,
};

use super::says::named;
use super::{Said, Saying, say};

impl Saying {
    /// What an effect does, or nothing for a step that only leads to others, which `step` says.
    #[expect(clippy::too_many_lines, reason = "one arm for each effect")]
    pub(super) fn change(&mut self, step: &Step) -> Option<Vec<Said>> {
        let mut also = Vec::new();
        let said = match step {
            Step::Kill {
                target,
                cause,
                tier,
                bypass,
                hidden,
                victim,
            } => {
                if *bypass {
                    also.push(say!("kill-bypass"));
                } else if *tier != Expr::Int(1) {
                    also.push(say!("kill-tier", "tier": self.expr(tier)));
                }
                if *hidden {
                    also.push(match victim {
                        Victim::NotTold => say!("kill-hidden"),
                        Victim::Told => say!("kill-hidden-told"),
                    });
                }
                say!("kill", "target": self.expr(target), "cause": named("cause", cause))
            }
            Step::RevealDeaths { of } => match of {
                Some(of) => say!("reveal-deaths-of", "of": self.set(of)),
                None => say!("reveal-deaths"),
            },
            Step::Become {
                target,
                set,
                inform,
                on_enter,
            } => {
                let target = self.expr(target);
                let set = set.iter().map(|(facet, value)| {
                    let value = self.expr(value);
                    say!("entry", "name": named("facet", facet), "value": value)
                });
                let set = Said::And(set.collect());
                also.push(if *inform {
                    say!("become-told")
                } else {
                    say!("become-not-told")
                });
                also.extend(enters(*on_enter));
                say!("become", "target": target, "set": set)
            }
            Step::Swap {
                a,
                b,
                facets,
                on_enter,
            } => {
                also.extend(enters(*on_enter));
                let facets = facets.iter().map(|facet| named("facet", facet)).collect();
                say!("swap", "facets": Said::And(facets), "a": self.expr(a), "b": self.expr(b))
            }
            Step::Mark {
                on,
                kind,
                op,
                value,
                until,
            } => {
                let on = match on {
                    Some(on) => self.expr(on),
                    None => say!("the-game"),
                };
                let kind = named("marker", kind);
                match (op, value) {
                    (Toggle::Remove, _) => say!("unmark", "on": on, "kind": kind),
                    (Toggle::Add, None) => {
                        say!("mark", "on": on, "kind": kind, "until": self.until(until))
                    }
                    (Toggle::Add, Some(value)) => {
                        let value = self.expr(value);
                        let until = self.until(until);
                        say!("mark-value", "on": on, "kind": kind, "value": value, "until": until)
                    }
                }
            }
            Step::Set {
                name,
                scope,
                value,
                add,
            } => {
                let var = self.stored(name, scope);
                let value = self.expr(value);
                if *add {
                    say!("set-add", "var": var, "value": value)
                } else {
                    say!("set", "var": var, "value": value)
                }
            }
            Step::Grant {
                target,
                ability,
                op,
                until,
                context,
                on_enter,
            } => {
                let target = self.expr(target);
                let ability = self.expr(ability);
                match op {
                    Toggle::Remove => say!("grant-remove", "target": target, "ability": ability),
                    Toggle::Add => {
                        if let Some(team) = context.as_ref().and_then(|c| c.team.as_ref()) {
                            also.push(say!("grant-team", "team": self.expr(team)));
                        }
                        also.extend(enters(*on_enter));
                        let until = self.until(until);
                        say!("grant", "target": target, "ability": ability, "until": until)
                    }
                }
            }
            Step::Use {
                ability,
                actor,
                targets,
            } => {
                let targets: Vec<Said> = targets.values().map(|to| self.expr(to)).collect();
                if !targets.is_empty() {
                    also.push(say!("use-on", "targets": Said::And(targets)));
                }
                say!("use", "ability": named("ability", ability), "actor": self.expr(actor))
            }
            Step::Tell {
                to,
                about,
                fact: _,
                value,
                truth,
                kind,
            } => {
                also.push(match truth {
                    Truth::Auto => say!("truth-auto"),
                    Truth::True => say!("truth-true"),
                    Truth::False => say!("truth-false"),
                    Truth::MayBeFalse => say!("truth-may-be-false"),
                    Truth::Arbitrary => say!("truth-arbitrary"),
                    Truth::Random => say!("truth-random"),
                });
                let about = about.as_ref().filter(|about| !speaks_of(value, about));
                let value = self.expr(value);
                let value = match about {
                    Some(about) => say!("about", "about": self.expr(about), "value": value),
                    None => value,
                };
                match kind {
                    TellKind::Public => say!("tell-everyone", "value": value),
                    TellKind::Private => say!("tell", "to": self.set(to), "value": value),
                }
            }
            Step::Reveal {
                to,
                of,
                facets,
                lens,
                until,
            } => {
                also.extend(through(*lens));
                let facets = facets.iter().map(|facet| named("facet", facet)).collect();
                let (to, of, until) = (self.set(to), self.set(of), self.until(until));
                say!("reveal", "to": to, "of": of, "facets": Said::And(facets), "until": until)
            }
            Step::Present {
                of,
                facet,
                r#as,
                to,
                until,
                layer: _,
            } => {
                let to = match to {
                    PresentTo::Checks => say!("to-checks"),
                    PresentTo::Seats(seats) => say!("to-checks-by", "set": self.set(seats)),
                    PresentTo::Itself => say!("to-itself"),
                };
                let (of, shown) = (self.expr(of), self.expr(r#as));
                let (facet, until) = (named("facet", facet), self.until(until));
                say!("present", "of": of, "facet": facet, "as": shown, "to": to, "until": until)
            }
            Step::Channel {
                channel,
                op,
                members,
                anonymous,
                until,
            } => {
                let channel = named("channel", channel);
                match op {
                    Toggle::Remove => say!("channel-close", "channel": channel),
                    Toggle::Add => {
                        if let Some(members) = members {
                            also.push(say!("channel-members", "set": self.set(members)));
                        }
                        if let Some(hidden) = anonymous {
                            also.push(say!("channel-anonymous", "set": self.set(hidden)));
                        }
                        say!("channel-open", "channel": channel, "until": self.until(until))
                    }
                }
            }
            Step::Move {
                items,
                from,
                to,
                top,
                shuffle,
                face,
            } => {
                also.push(match face {
                    Face::Down => say!("move-down"),
                    Face::Up => say!("move-up"),
                    Face::Unseen => say!("move-unseen"),
                });
                if *shuffle {
                    also.push(say!("move-shuffle"));
                }
                let (items, from, to) = (self.set(items), self.place(from), self.place(to));
                if *top {
                    say!("move-top", "items": items, "from": from, "to": to)
                } else {
                    say!("move", "items": items, "from": from, "to": to)
                }
            }
            Step::Emit {
                event,
                fields: _,
                to,
            } => {
                let event = named("event", event);
                match to {
                    Some(to) => say!("emit-to", "event": event, "to": self.set(to)),
                    None => say!("emit", "event": event),
                }
            }
            Step::Call { module, op, .. } => {
                say!("call", "module": named("module", &module.0), "op": named("op", op))
            }
            Step::Win { who, result } => {
                let who = self.set(who);
                match result {
                    Outcome::Win => say!("win", "who": who),
                    Outcome::Lose => say!("lose", "who": who),
                    Outcome::CoWin => say!("co-win", "who": who),
                    Outcome::Draw => say!("draw"),
                }
            }
            Step::Cancel => say!("cancel"),
            Step::Rewrite { field, value } => {
                say!("rewrite", "field": named("field", field), "value": self.expr(value))
            }
            Step::Judge { note } => {
                if *note == Note::Required {
                    also.push(say!("judge-note"));
                }
                say!("judge")
            }
            Step::Param(name) => say!("param", "name": named("param", name)),
            Step::Preset { preset, .. } => say!("param", "name": named("preset", preset)),
            Step::Pick(_)
            | Step::If { .. }
            | Step::Each { .. }
            | Step::Let { .. }
            | Step::After { .. } => return None,
        };
        also.insert(0, said);
        Some(also)
    }

    pub(super) fn place(&mut self, zone: &ZoneRef) -> Said {
        let name = named("zone", &zone.zone);
        match &zone.owner {
            Some(owner) => say!("zone-of", "zone": name, "owner": self.expr(owner)),
            None => name,
        }
    }
}

/// Whether what's told already names whom it's about.
fn speaks_of(value: &Expr, about: &Expr) -> bool {
    matches!(value, Expr::Attr { of, .. } if **of == *about)
}

/// What a role or a copy that starts mid-game does with its first night.
fn enters(on_enter: OnEnter) -> Option<Said> {
    match on_enter {
        OnEnter::Night => Some(say!("enters-night")),
        OnEnter::Skip => None,
        OnEnter::Apply => Some(say!("enters-now")),
        OnEnter::Fac => Some(say!("enters-narrator")),
    }
}

/// Which layer a standing view goes through, if it isn't what a check gets.
fn through(lens: Lens) -> Option<Said> {
    match lens {
        Lens::Seen => None,
        Lens::True => Some(say!("reveal-true")),
        Lens::Believed => Some(say!("reveal-believed")),
    }
}
