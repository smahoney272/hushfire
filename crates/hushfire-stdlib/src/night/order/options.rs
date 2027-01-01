//! A question's options, and whether an answer fits them.

use std::collections::BTreeSet;

use hushfire_engine::id::Name;
use hushfire_engine::language::run::Prompt;
use hushfire_engine::name;
use hushfire_engine::value::Value;

use crate::data::map;

/// Whether a choice's options are seats, which are then offered from the public table. A choice
/// with no options at all is treated as one of seats.
pub(crate) fn offers_seats(options: &[Value]) -> bool {
    options.iter().all(|option| option.as_seat().is_some())
}

/// What an option is called in an answer: a name as itself, yes or no, or its place in the list.
pub(crate) fn option_id(index: usize, option: &Value) -> Name {
    match option {
        Value::Name(name) => name.clone(),
        Value::Bool(true) => name!("yes"),
        Value::Bool(false) => name!("no"),
        _ => Name::new(format!("option-{index}")).unwrap_or(name!("option")),
    }
}

/// The options an answer names, one alone or several as a list. `None` if it names none.
pub(crate) fn option_value(options: &[Value], answer: &Value) -> Option<Value> {
    let one = |answer: &Value| {
        let name = answer.as_name()?;
        let found = options
            .iter()
            .enumerate()
            .find(|(i, o)| option_id(*i, o) == *name);
        found.map(|(_, option)| option.clone())
    };
    match answer {
        Value::List(items) => items
            .iter()
            .map(one)
            .collect::<Option<_>>()
            .map(Value::List),
        other => one(other),
    }
}

/// Whether an answer is `n` distinct options, or nothing when that's allowed.
pub(crate) fn fits(options: &[Value], n: u32, optional: bool, answer: &Value) -> bool {
    if *answer == Value::Unit {
        // A judged ability's one answer is unit: the Narrator has done what it says.
        return optional || options == [Value::Unit];
    }
    if n == 1 {
        return options.contains(answer);
    }
    answer.as_list().is_some_and(|items| {
        u32::try_from(items.len()).ok() == Some(n)
            && items.iter().all(|item| options.contains(item))
            && distinct(items)
    })
}

pub(super) fn distinct(items: &[Value]) -> bool {
    let set: BTreeSet<&Value> = items.iter().collect();
    set.len() == items.len()
}

/// What a woken seat is asked, as its `woken` event carries it: unit if nothing, else the kind
/// of answer, how many, and the options unless they're seats.
pub(crate) fn ask_value(prompt: Option<&Prompt>) -> Value {
    let Some(prompt) = prompt else {
        return Value::Unit;
    };
    let seats = offers_seats(&prompt.options);
    let options = if seats {
        Value::Unit
    } else {
        Value::List(prompt.options.clone())
    };
    map([
        (
            name!("kind"),
            Value::Name(if seats {
                name!("seats")
            } else {
                name!("options")
            }),
        ),
        (name!("n"), Value::Int(i64::from(prompt.n))),
        (name!("optional"), Value::Bool(prompt.optional)),
        (name!("options"), options),
    ])
}
