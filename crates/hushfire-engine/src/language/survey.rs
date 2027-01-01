//! What an ability asks of whoever runs it, so a host can refuse abilities it can't run when a
//! pack compiles rather than in play.

use std::collections::BTreeSet;

use crate::id::Name;
use crate::name;
use crate::value::Value;

use super::ast::{
    Ability, Chooser, Expr, OnEnter, Pick, Set, Step, Toggle, Trigger, Truth, Until, Victim,
};
use super::store;
use super::walk::{self, Visitor};

/// What an ability needs from its host.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Needs {
    /// Every choice in it, targets first.
    pub picks: Vec<Pick>,
    /// When its lasting effects end.
    pub ends: Vec<Until>,
    /// The abilities it uses.
    pub uses: BTreeSet<Name>,
    /// Whether it leaves steps to run later, with `after`.
    pub later: bool,
    /// Whether it asks another module to do something, with `call`.
    pub calls: bool,
    /// Whether it declares a result, with `win`.
    pub wins: bool,
    /// The roles it can make a seat with `on-enter: night`, which owes the seat a first night as
    /// each.
    pub enters: Enters,
    /// The abilities it can grant with `on-enter: night`, whose copies are owed a first night
    /// when granted after it.
    pub grants: Enters,
}

/// The roles, or abilities, an ability can owe a first night as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Enters {
    /// These, each named.
    Named(BTreeSet<Name>),
    /// Any: one is worked out in play.
    Any,
}

impl Default for Enters {
    fn default() -> Self {
        Self::Named(BTreeSet::new())
    }
}

impl Enters {
    /// Whether a first night can be owed as this role or ability.
    #[must_use]
    pub fn includes(&self, role: &Name) -> bool {
        match self {
            Self::Named(roles) => roles.contains(role),
            Self::Any => true,
        }
    }

    /// Adds what another ability can owe.
    pub fn extend(&mut self, other: &Self) {
        match (&mut *self, other) {
            (Self::Any, _) => {}
            (_, Self::Any) => *self = Self::Any,
            (Self::Named(mine), Self::Named(theirs)) => mine.extend(theirs.iter().cloned()),
        }
    }
}

/// Looks through an ability for what it needs.
#[must_use]
pub fn needs(ability: &Ability) -> Needs {
    let mut found = Needs {
        picks: ability.signature.targets.clone(),
        ..Needs::default()
    };
    // Walking may change what it visits, so it gets a copy.
    walk::ability(&mut found, &mut ability.clone());
    found
}

/// Whether the Narrator carries an ability out, with `judge`.
#[must_use]
pub fn judges(ability: &Ability) -> bool {
    let mut found = Judges(false);
    walk::ability(&mut found, &mut ability.clone());
    found.0
}

/// How open what an ability tells players can be.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Answers {
    /// It tells nobody anything, or only what's true.
    #[default]
    True,
    /// There's more than one allowed answer only while it malfunctions, or its holder is lied to.
    OpenWhileFailing,
    /// There's always more than one.
    Open,
}

/// Looks through an ability for how open what it tells is, as somebody's choice. What's left to
/// the seeded random source is nobody's.
#[must_use]
pub fn answers(ability: &Ability) -> Answers {
    let mut found = Answers::True;
    walk::ability(&mut found, &mut ability.clone());
    found
}

impl Visitor for Answers {
    fn step(&mut self, step: &mut Step) {
        if let Step::Tell { truth, .. } = step {
            let open = match truth {
                Truth::True | Truth::Random => Self::True,
                Truth::Auto | Truth::MayBeFalse => Self::OpenWhileFailing,
                Truth::False | Truth::Arbitrary => Self::Open,
            };
            *self = open.max(*self);
        }
    }
}

/// Whether an ability can make a seat's abilities malfunction.
#[must_use]
pub fn makes_others_fail(ability: &Ability) -> bool {
    let mut found = Fails(false);
    walk::ability(&mut found, &mut ability.clone());
    found.0
        || matches!(&ability.trigger, Trigger::Static { query, .. } if *query == name!("healthy"))
}

struct Fails(bool);

impl Visitor for Fails {
    fn step(&mut self, step: &mut Step) {
        self.0 |= match step {
            Step::Mark { kind, op, .. } => *kind == store::MALFUNCTION && *op == Toggle::Add,
            Step::Kill { hidden, victim, .. } => *hidden && *victim == Victim::NotTold,
            _ => false,
        };
    }
}

/// What an ability can do that anyone else's turn could notice.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reach {
    /// It can kill, so a death may be told.
    pub kills: bool,
    /// It can do something other than kill, mark a seat or tell its holder something. That could
    /// change who acts later, what they're asked, or what they know when they choose.
    pub shifts: bool,
}

/// Looks through an ability for what it can do to a turn that comes after it.
#[must_use]
pub fn reach(ability: &Ability) -> Reach {
    let mut found = Reach::default();
    let targets = ability.signature.targets.iter();
    found.shifts = targets.clone().any(asks_another);
    walk::ability(&mut found, &mut ability.clone());
    found
}

fn asks_another(pick: &Pick) -> bool {
    !matches!(pick.by, Chooser::Me | Chooser::Fac | Chooser::Rand)
}

impl Visitor for Reach {
    fn step(&mut self, step: &mut Step) {
        match step {
            Step::Kill { hidden: false, .. } => self.kills = true,
            Step::Tell { to, .. } => self.shifts |= *to != Set::Of(vec![Expr::Me]),
            Step::Pick(pick) => self.shifts |= asks_another(pick),
            Step::Mark { .. }
            | Step::Let { .. }
            | Step::If { .. }
            | Step::Each { .. }
            | Step::Cancel
            | Step::Rewrite { .. } => {}
            _ => self.shifts = true,
        }
    }
}

/// Whether what an ability asks its holder is the same whatever has happened: nothing, or first
/// of all to choose a seat or one of a fixed list. How many uses it has left changes only when it's
/// used, or by a step that [`reach`] says shifts things.
#[must_use]
pub fn asks_alike(ability: &Ability) -> bool {
    let mut asked = needs(ability).picks;
    asked.retain(|pick| pick.by != Chooser::Rand);
    if asked.iter().all(|pick| pick.by != Chooser::Me) {
        return true;
    }
    let ((Some(first), _) | (None, Some(Step::Pick(first)))) =
        (ability.signature.targets.first(), ability.body.first())
    else {
        return false;
    };
    let fixed = match &first.from {
        Set::Players(_) => first.n == 1,
        Set::Of(items) => items
            .iter()
            .all(|item| matches!(item, Expr::Lit(_) | Expr::Name(_) | Expr::Int(_))),
        _ => false,
    };
    first.by == Chooser::Me && fixed && ability.guard.is_none()
}

/// Whether an ability can give a seat a copy of another.
#[must_use]
pub fn grants(ability: &Ability) -> bool {
    let mut found = Grants(false);
    walk::ability(&mut found, &mut ability.clone());
    found.0
}

struct Grants(bool);

impl Visitor for Grants {
    fn step(&mut self, step: &mut Step) {
        self.0 |= matches!(step, Step::Grant { .. });
    }
}

struct Judges(bool);

impl Visitor for Judges {
    fn step(&mut self, step: &mut Step) {
        if matches!(step, Step::Judge { .. }) {
            self.0 = true;
        }
    }
}

impl Visitor for Needs {
    fn step(&mut self, step: &mut Step) {
        match step {
            Step::Pick(pick) => self.picks.push(pick.clone()),
            Step::Use { ability, .. } => {
                self.uses.insert(ability.clone());
            }
            Step::After { .. } => self.later = true,
            Step::Call { .. } => self.calls = true,
            Step::Win { .. } => self.wins = true,
            Step::Become {
                set,
                on_enter: OnEnter::Night,
                ..
            } => match set.get(&store::ROLE) {
                None => {}
                Some(Expr::Name(role)) => {
                    let named = Enters::Named(BTreeSet::from([role.clone()]));
                    self.enters.extend(&named);
                }
                Some(_) => self.enters = Enters::Any,
            },
            // A swap can hand a seat whichever role the other seat holds.
            Step::Swap {
                facets,
                on_enter: OnEnter::Night,
                ..
            } if facets.contains(&store::ROLE) => self.enters = Enters::Any,
            Step::Grant {
                ability,
                op: Toggle::Add,
                until,
                on_enter: OnEnter::Night,
                ..
            } => {
                self.ends.push(until.clone());
                let names: Option<BTreeSet<Name>> = match ability {
                    Expr::Name(name) | Expr::Lit(Value::Name(name)) => {
                        Some(BTreeSet::from([name.clone()]))
                    }
                    Expr::Lit(Value::List(items)) => {
                        items.iter().map(|v| v.as_name().cloned()).collect()
                    }
                    _ => None,
                };
                match names {
                    Some(names) => self.grants.extend(&Enters::Named(names)),
                    None => self.grants = Enters::Any,
                }
            }
            Step::Mark { until, .. }
            | Step::Grant { until, .. }
            | Step::Reveal { until, .. }
            | Step::Present { until, .. }
            | Step::Channel { until, .. } => self.ends.push(until.clone()),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value as Json, json};

    use super::*;

    /// An ability someone uses at night, with these steps and targets.
    fn ability(body: &Json, targets: &Json) -> Ability {
        let whole = json!({
            "id": "sample",
            "trigger": { "act": { "window": "night" } },
            "body": body,
            "signature": { "targets": targets },
        });
        serde_json::from_value(whole).unwrap()
    }

    fn does(body: &Json) -> Ability {
        ability(body, &json!([]))
    }

    fn tells(to: &Json, truth: &str) -> Json {
        json!({ "tell": { "to": to, "fact": "team", "value": { "int": 1 }, "truth": truth } })
    }

    /// Steps inside another step count as much as those outside one.
    fn nested(step: &Json) -> Json {
        json!([{ "if": { "cond": "true", "then": [step] } }])
    }

    #[test]
    fn how_open_an_answer_is_goes_by_the_most_open_thing_told() {
        let me = json!({ "of": ["me"] });
        let told = |truths: &[&str]| {
            let steps: Vec<Json> = truths.iter().map(|truth| tells(&me, truth)).collect();
            answers(&does(&json!(steps)))
        };
        assert_eq!(told(&[]), Answers::True);
        for (truth, open) in [
            ("true", Answers::True),
            // Nobody chooses it.
            ("random", Answers::True),
            ("auto", Answers::OpenWhileFailing),
            ("may-be-false", Answers::OpenWhileFailing),
            ("false", Answers::Open),
            ("arbitrary", Answers::Open),
        ] {
            assert_eq!(told(&[truth]), open, "{truth}");
        }
        assert_eq!(told(&["arbitrary", "true"]), Answers::Open);
        assert_eq!(answers(&does(&nested(&tells(&me, "false")))), Answers::Open);
    }

    #[test]
    fn what_makes_others_fail_is_found() {
        let mark = |kind: &str, op: &str| json!({ "mark": { "kind": kind, "op": op } });
        let kill = |hidden: bool, victim: &str| json!({ "kill": { "target": "me", "hidden": hidden, "victim": victim } });
        for (step, fails) in [
            (mark("malfunction", "add"), true),
            (mark("malfunction", "remove"), false),
            (mark("silenced", "add"), false),
            // Someone who doesn't know they're dead goes on using what no longer works.
            (kill(true, "not-told"), true),
            (kill(true, "told"), false),
            (kill(false, "not-told"), false),
        ] {
            assert_eq!(makes_others_fail(&does(&json!([step]))), fails, "{step}");
            assert_eq!(makes_others_fail(&does(&nested(&step))), fails, "{step}");
        }
        for (query, fails) in [("healthy", true), ("registers", false)] {
            let mut rule = does(&json!([]));
            let trigger = json!({ "static": { "query": query, "value": { "int": 1 } } });
            rule.trigger = serde_json::from_value(trigger).unwrap();
            assert_eq!(makes_others_fail(&rule), fails, "{query}");
        }
    }

    #[test]
    fn what_a_later_turn_could_notice_is_found() {
        let reaches = |step: &Json| {
            let found = reach(&does(&json!([step])));
            (found.kills, found.shifts)
        };
        let picks =
            |by: &str| json!({ "pick": { "var": "x", "from": { "players": null }, "by": by } });
        for (step, found) in [
            (json!({ "kill": { "target": "me" } }), (true, false)),
            // Nobody hears of a hidden death, but it changes what comes after.
            (
                json!({ "kill": { "target": "me", "hidden": true } }),
                (false, true),
            ),
            (tells(&json!({ "of": ["me"] }), "true"), (false, false)),
            (tells(&json!({ "players": null }), "true"), (false, true)),
            (json!({ "mark": { "kind": "silenced" } }), (false, false)),
            (json!("cancel"), (false, false)),
            (picks("me"), (false, false)),
            (picks("fac"), (false, false)),
            (picks("rand"), (false, false)),
            (
                json!({ "become": { "target": "me", "set": {} } }),
                (false, true),
            ),
        ] {
            assert_eq!(reaches(&step), found, "{step}");
        }
        let another = json!({ "var": "x", "from": { "players": null }, "by": { "seat": "src" } });
        let pick = json!([{ "pick": another }]);
        assert!(reach(&does(&pick)).shifts);
        assert!(reach(&ability(&json!([]), &json!([another]))).shifts);
        let both = reach(&does(
            &json!([picks("me"), { "pick": another }, picks("me")]),
        ));
        assert!(both.shifts, "a later choice of their own doesn't undo it");
    }

    /// If it's not, whoever's asked could learn something from the question itself.
    #[test]
    fn a_question_is_alike_only_if_nothing_could_change_it() {
        let pick = |from: &Json, n: u32| json!({ "var": "x", "from": from, "n": n });
        let alike = |targets: Json| asks_alike(&ability(&json!([]), &targets));
        let players = json!({ "players": null });
        assert!(alike(json!([])));
        assert!(alike(json!([pick(&players, 1)])));
        assert!(!alike(json!([pick(&players, 2)])));
        let fixed = json!({ "of": [{ "int": 1 }, { "name": "seer" }] });
        assert!(alike(json!([pick(&fixed, 1)])));
        let worked_out = json!({ "of": [{ "int": 1 }, { "get": "y" }] });
        assert!(!alike(json!([pick(&worked_out, 1)])));
        let roles = json!({ "roles": {} });
        assert!(!alike(json!([pick(&roles, 1)])));
        // Asking them nothing is alike, whatever the Narrator or chance chooses from.
        let by = |by: &str| json!([{ "var": "x", "from": roles, "by": by }]);
        assert!(alike(by("rand")) && alike(by("fac")));

        // Its first step can ask instead of its targets, and nothing may come before.
        let step = json!({ "pick": pick(&players, 1) });
        assert!(asks_alike(&does(&json!([step]))));
        let before = json!({ "mark": { "kind": "silenced" } });
        assert!(!asks_alike(&does(&json!([before, step]))));
        let someone_else = json!({ "var": "y", "from": players, "by": "fac" });
        assert!(!asks_alike(&ability(
            &json!([step]),
            &json!([someone_else])
        )));

        let mut guarded = ability(&json!([]), &json!([pick(&players, 1)]));
        guarded.guard = Some(super::super::ast::Cond::True);
        assert!(!asks_alike(&guarded));
    }

    #[test]
    fn whats_granted_judged_called_or_become_is_found() {
        let grant = json!({ "grant": { "target": "me", "ability": { "name": "peek" } } });
        let judge = json!({ "judge": { "note": "required" } });
        for body in [json!([grant]), nested(&grant)] {
            assert!(grants(&does(&body)) && !judges(&does(&body)), "{body}");
        }
        for body in [json!([judge]), nested(&judge)] {
            assert!(judges(&does(&body)) && !grants(&does(&body)), "{body}");
        }
        assert!(!grants(&does(&json!([]))) && !judges(&does(&json!([]))));

        let call = json!({ "call": { "module": "vote", "op": "end" } });
        assert!(needs(&does(&json!([call]))).calls);
        assert!(!needs(&does(&json!([grant]))).calls);

        // Only a swap of roles owes anyone a first night as another.
        let swap = |facet: &str| {
            let swap = json!({ "a": "me", "b": "src", "facets": [facet], "on-enter": "night" });
            needs(&does(&json!([{ "swap": swap }]))).enters
        };
        assert_eq!(swap("role"), Enters::Any);
        assert_eq!(swap("team"), Enters::default());
    }
}
