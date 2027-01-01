//! Small builders for the values and events that every module here makes.

use hushfire_engine::deadline::DeadlineChange;
use hushfire_engine::event::Event;
use hushfire_engine::id::{DeadlineId, Fact, ModuleId, Name, SeatId};
use hushfire_engine::layers::Subject;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

/// A map of named values, such as an event's data.
pub(crate) fn map(entries: impl IntoIterator<Item = (Name, Value)>) -> Value {
    Value::Map(entries.into_iter().collect())
}

/// A list of seats.
pub(crate) fn seats(list: &[SeatId]) -> Value {
    Value::List(list.iter().copied().map(Value::Seat).collect())
}

/// The seats in a list, or none if there's no list. Anything else in it is left out.
pub(crate) fn read_seats(list: Option<&Value>) -> Vec<SeatId> {
    let list = list.and_then(Value::as_list).unwrap_or_default();
    list.iter().filter_map(Value::as_seat).collect()
}

/// A whole number, or the largest there is if it's too big for one.
pub(crate) fn int(n: impl TryInto<i64>) -> Value {
    Value::Int(n.try_into().unwrap_or(i64::MAX))
}

/// Sets a fact about something in the truth.
pub(crate) fn set_truth(subject: Subject, fact: Fact, value: Value) -> Event {
    Event::TruthSet {
        subject,
        fact,
        value,
    }
}

/// Sets a fact about the game in the truth.
pub(crate) fn set_game(fact: Fact, value: Value) -> Event {
    set_truth(Subject::Game, fact, value)
}

/// One of a module's own events.
pub(crate) fn event(module: ModuleId, name: Name, data: Value, visibility: Visibility) -> Event {
    Event::Module {
        module,
        name,
        data,
        visibility,
    }
}

/// Starts one of a module's timers, afresh if it's running.
pub(crate) fn set_timer(module: ModuleId, deadline: DeadlineId, seconds: u32) -> Event {
    Event::Deadline {
        module,
        deadline,
        change: DeadlineChange::Set { seconds },
    }
}

/// Ends one of a module's timers, if it's set.
pub(crate) fn end_timer(
    state: &GameState,
    module: ModuleId,
    deadline: DeadlineId,
) -> Option<Event> {
    state.deadlines.contains_key(&deadline).then_some({
        Event::Deadline {
            module,
            deadline,
            change: DeadlineChange::Ended,
        }
    })
}

#[cfg(test)]
mod tests {
    use hushfire_engine::name;

    use super::*;

    #[test]
    fn a_seat_list_reads_back_as_written() {
        let list = [SeatId(2), SeatId(0), SeatId(1)];
        assert_eq!(read_seats(Some(&seats(&list))), list);
    }

    #[test]
    fn anything_but_a_seat_is_left_out_of_a_seat_list() {
        let mixed = Value::List(vec![Value::Seat(SeatId(1)), Value::Name(name!("skip"))]);
        assert_eq!(read_seats(Some(&mixed)), [SeatId(1)]);
        assert_eq!(read_seats(Some(&Value::Unit)), []);
        assert_eq!(read_seats(None), []);
    }

    #[test]
    fn a_number_too_big_becomes_the_largest() {
        assert_eq!(int(3_usize), Value::Int(3));
        assert_eq!(int(u64::MAX), Value::Int(i64::MAX));
    }
}
