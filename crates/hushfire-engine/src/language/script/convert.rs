//! Values, as scripts hold them and back.

use rhai::{Array, Dynamic, ImmutableString, Map};

use crate::id::{FreeTextRef, Name, SeatId};
use crate::value::Value;

/// How deeply an answer's lists and maps can nest. The log is stored as JSON, which readers limit.
const MAX_DEPTH: usize = 8;

/// A value for a script. Seats and texts stay what they are, so a script can compare them and hand
/// them back, and nothing else.
pub(super) fn to_script(value: &Value) -> Dynamic {
    match value {
        Value::Unit => Dynamic::UNIT,
        Value::Bool(yes) => (*yes).into(),
        Value::Int(number) => (*number).into(),
        Value::Name(name) => ImmutableString::from(name.as_str()).into(),
        Value::Seat(seat) => Dynamic::from(*seat),
        Value::Text(text) => Dynamic::from(*text),
        Value::List(items) => items.iter().map(to_script).collect::<Array>().into(),
        Value::Map(map) => {
            let entries = map.iter();
            let entries = entries.map(|(name, value)| (name.as_str().into(), to_script(value)));
            entries.collect::<Map>().into()
        }
    }
}

/// A script's answer. `None` if it's something the game has no value for, such as text that isn't
/// a name.
pub(super) fn from_script(answer: Dynamic) -> Option<Value> {
    read(answer, 0)
}

fn read(answer: Dynamic, depth: usize) -> Option<Value> {
    if depth > MAX_DEPTH {
        return None;
    }
    let deeper = depth.saturating_add(1);
    if answer.is_unit() {
        return Some(Value::Unit);
    }
    if let Ok(yes) = answer.as_bool() {
        return Some(Value::Bool(yes));
    }
    if let Ok(number) = answer.as_int() {
        return Some(Value::Int(number));
    }
    if let Some(seat) = answer.clone().try_cast::<SeatId>() {
        return Some(Value::Seat(seat));
    }
    if let Some(text) = answer.clone().try_cast::<FreeTextRef>() {
        return Some(Value::Text(text));
    }
    if answer.is_array() {
        let items = answer.into_array().ok()?.into_iter();
        let items = items.map(|item| read(item, deeper));
        return items.collect::<Option<_>>().map(Value::List);
    }
    if answer.is_map() {
        let entries = answer.try_cast::<Map>()?.into_iter();
        let entries = entries.map(|(name, value)| Some((name_of(&name)?, read(value, deeper)?)));
        return entries.collect::<Option<_>>().map(Value::Map);
    }
    let text = answer.into_immutable_string().ok()?;
    name_of(&text).map(Value::Name)
}

/// A name, which a script may have written with `_` as it does its inputs'.
fn name_of(text: &str) -> Option<Name> {
    Name::new(text.replace('_', "-")).ok()
}
