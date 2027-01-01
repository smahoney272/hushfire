//! The commands that run a vote, for the authority and tests to send.

use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::input::{Actor, Command, Input};
use hushfire_engine::name;
use hushfire_engine::value::Value;

use super::{BY, Ballot, NOMINEE, SEAT, SUPPORT, VOTE, VOTE_KEY};
use crate::data::map;

pub(super) fn command(actor: Actor, action: Name, args: Value) -> Input {
    Input::Command(Command {
        actor,
        module: VOTE,
        action,
        args,
    })
}

/// An input in which `by` nominates `nominee`.
#[must_use]
pub fn nominate(by: SeatId, nominee: SeatId) -> Input {
    command(Actor::Seat(by), name!("nominate"), Value::Seat(nominee))
}

/// An input in which `seat` casts `ballot`.
#[must_use]
pub fn vote(seat: SeatId, ballot: Ballot) -> Input {
    command(Actor::Seat(seat), name!("vote"), ballot.to_value())
}

/// An input in which the Narrator records `seat`'s ballot, as when counting hands at a table.
#[must_use]
pub fn vote_for(seat: SeatId, ballot: Ballot) -> Input {
    command(
        Actor::Facilitator,
        name!("vote"),
        map([(SEAT, Value::Seat(seat)), (VOTE_KEY, ballot.to_value())]),
    )
}

/// An input in which `by` closes the open vote.
#[must_use]
pub fn close(by: Actor) -> Input {
    command(by, name!("close"), Value::Unit)
}

/// An input in which `by` ends the day's voting.
#[must_use]
pub fn resolve(by: Actor) -> Input {
    command(by, name!("resolve"), Value::Unit)
}

/// An input in which the Narrator executes `seat` without a vote.
#[must_use]
pub fn execute(seat: SeatId) -> Input {
    command(Actor::Facilitator, name!("execute"), Value::Seat(seat))
}

/// An input in which the Narrator breaks a tie: `seat`, or nobody.
#[must_use]
pub fn break_tie(seat: Option<SeatId>) -> Input {
    let pick = seat.map_or(Ballot::Skip, Ballot::For);
    command(Actor::Facilitator, name!("break-tie"), pick.to_value())
}

/// An input in which `by` calls for `nominee`'s exile.
#[must_use]
pub fn call_exile(by: SeatId, nominee: SeatId) -> Input {
    command(Actor::Seat(by), name!("exile"), Value::Seat(nominee))
}

/// An input in which the Narrator calls for `nominee`'s exile, on `by`'s behalf if given.
#[must_use]
pub fn call_exile_for(by: Option<SeatId>, nominee: SeatId) -> Input {
    let mut data = vec![(NOMINEE, Value::Seat(nominee))];
    data.extend(by.map(|s| (BY, Value::Seat(s))));
    command(Actor::Facilitator, name!("exile"), map(data))
}

/// An input in which `seat` supports the exile being called, or doesn't.
#[must_use]
pub fn support(seat: SeatId, yes: bool) -> Input {
    command(Actor::Seat(seat), name!("support"), Value::Bool(yes))
}

/// An input in which the Narrator records `seat`'s answer to the exile being called.
#[must_use]
pub fn support_for(seat: SeatId, yes: bool) -> Input {
    let data = map([(SEAT, Value::Seat(seat)), (SUPPORT, Value::Bool(yes))]);
    command(Actor::Facilitator, name!("support"), data)
}
