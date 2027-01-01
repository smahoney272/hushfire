//! Checking the words on a role's card against what its abilities do
//! ([game-model section 9](../../../../docs/design/game-model.md#9-rules-text)).
//!
//! Only what can be told from the words is checked, and only in English, so these are warnings.

use std::collections::BTreeMap;

use hushfire_engine::language::ast::{Ability, Chooser, Period, Step, Truth};

use crate::diagnostic::{Diagnostic, Problem};
use crate::pack::{Language, Role, RoleId};

use super::Compiler;

/// Ways to say that information could be true or false.
const UNSURE: [&str; 4] = [
    "might be false",
    "might be wrong",
    "might be true",
    "might not be true",
];

/// How each number from one to ten may be written.
const NUMBERS: [&[&str]; 10] = [
    &["1", "one", "once", "single", "only"],
    &["2", "two", "twice", "both", "pair"],
    &["3", "three"],
    &["4", "four"],
    &["5", "five"],
    &["6", "six"],
    &["7", "seven"],
    &["8", "eight"],
    &["9", "nine"],
    &["10", "ten"],
];

impl Compiler<'_, '_> {
    /// Warns where a role's card says something its abilities don't, or leaves out a number.
    pub(super) fn cards(
        &mut self,
        roles: &BTreeMap<RoleId, Role>,
        abilities: &[Ability],
        text: &BTreeMap<Language, BTreeMap<String, String>>,
    ) {
        for (language, messages) in text {
            if language.as_str().split('-').next() != Some("en") {
                continue;
            }
            let path = format!("i18n/{language}.ftl");
            for (id, role) in roles {
                let Some(card) = messages.get(&format!("role-{id}")).and_then(|m| help(m)) else {
                    continue;
                };
                let held: Vec<&Ability> = abilities
                    .iter()
                    .filter(|ability| role.abilities.contains(&ability.id))
                    .collect();
                for problem in problems(id, &card, &held) {
                    self.out.push(Diagnostic::warning(&path, None, problem));
                }
            }
        }
    }
}

/// A message's help, in lower case and on one line.
fn help(message: &str) -> Option<String> {
    let (_, help) = message.split_once("\n    .help =")?;
    let words: Vec<&str> = help.split_whitespace().collect();
    Some(words.join(" ").to_lowercase())
}

fn problems(role: &RoleId, card: &str, abilities: &[&Ability]) -> Vec<Problem> {
    let mut found = Vec::new();
    let mut told = Vec::new();
    let mut numbers = Vec::new();
    for ability in abilities {
        if let Some(limit) = &ability.options.limit
            && (limit.uses > 1 || limit.per == Period::Game)
        {
            numbers.push(limit.uses);
        }
        for pick in &ability.signature.targets {
            if pick.by == Chooser::Me && pick.n > 1 {
                numbers.push(pick.n);
            }
        }
        look(&ability.body, &mut told, &mut numbers);
    }
    let unsure =
        |truth: &Truth| matches!(truth, Truth::MayBeFalse | Truth::Arbitrary | Truth::Random);
    if !told.is_empty()
        && !told.iter().any(unsure)
        && let Some(said) = UNSURE.iter().find(|said| card.contains(**said))
    {
        found.push(Problem::CardSaysMight {
            role: role.clone(),
            said: (*said).to_owned(),
        });
    }
    numbers.sort_unstable();
    numbers.dedup();
    let words: Vec<&str> = card.split(|c: char| !c.is_alphanumeric()).collect();
    for number in numbers {
        let ways = usize::try_from(number)
            .ok()
            .and_then(|n| NUMBERS.get(n.checked_sub(1)?));
        // Bigger numbers can be written too many ways to look for.
        if ways.is_some_and(|ways| !ways.iter().any(|way| words.contains(way))) {
            found.push(Problem::CardLacksNumber {
                role: role.clone(),
                number,
            });
        }
    }
    found
}

/// How far what these steps tell can be trusted, and the numbers their holder needs to know.
fn look(steps: &[Step], told: &mut Vec<Truth>, numbers: &mut Vec<u32>) {
    for step in steps {
        match step {
            Step::Tell { truth, .. } => told.push(truth.clone()),
            Step::Pick(pick) if pick.by == Chooser::Me && pick.n > 1 => {
                numbers.push(pick.n);
            }
            Step::If {
                then, otherwise, ..
            } => {
                look(then, told, numbers);
                look(otherwise, told, numbers);
            }
            Step::Each { body, .. } | Step::After { body, .. } => look(body, told, numbers),
            _ => {}
        }
    }
}
