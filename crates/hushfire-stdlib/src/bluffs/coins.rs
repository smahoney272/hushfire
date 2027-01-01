//! Coins: what actions cost and bring in ([ADR 0119](../../../../../docs/adr/0119-coins.md)).
//!
//! Each player's are in the variable [`COINS`], which stays with them and which their abilities can
//! read. What's shown to the table is counted from there.

use std::collections::BTreeMap;

use hushfire_engine::event::Event;
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::language::store;
use hushfire_engine::name;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use super::{BLUFFS, BluffSettings, COUNT, FROM, Play, SEAT, SEATS};
use crate::data::{event, map, read_seats, seats};

/// The player variable that holds how many coins someone has.
pub const COINS: Name = name!("coins");

/// Someone paid for an action. Public. Data: `{seat, count}`.
pub const COINS_PAID: Name = name!("coins-paid");
/// They got the price back, because their claim was false. Public. Data: `{seat, count}`.
pub const COINS_RETURNED: Name = name!("coins-returned");
/// An action brought coins in. Public. Data: `{seat, count}`.
pub const COINS_GAINED: Name = name!("coins-gained");
/// An action took coins from its target. Public. Data: `{seat, from, count}`.
pub const COINS_TAKEN: Name = name!("coins-taken");
/// How many coins each player has. Public. Data: `{seats, counts}`.
pub const COINS_COUNTED: Name = name!("coins-counted");

const COUNTS: Name = name!("counts");

/// How many coins someone has. Fewer than none counts as none.
fn held(state: &GameState, seat: SeatId) -> Option<i64> {
    let held = store::player_var(state, seat, &COINS).as_int();
    held.map(|n| n.max(0))
}

/// How many each player has, for the table. `start` is what someone with no count yet has.
fn count(state: &GameState, start: i64) -> Event {
    let each = state.seats.iter();
    let counts = each.map(|seat| Value::Int(held(state, *seat).unwrap_or(start)));
    let data = map([
        (SEATS, seats(&state.seats)),
        (COUNTS, Value::List(counts.collect())),
    ]);
    event(BLUFFS, COINS_COUNTED, data, Visibility::Public)
}

/// Gives coins to start with to whoever has never had any, and counts everyone's.
pub(super) fn open(state: &GameState, settings: &BluffSettings) -> Vec<Event> {
    let Some(start) = settings.coins.map(i64::from) else {
        return Vec::new();
    };
    let new = state
        .seats
        .iter()
        .filter(|seat| held(state, **seat).is_none());
    let given = new.map(|seat| store::put_player_var(state, *seat, &COINS, Value::Int(start)));
    given.chain([count(state, start)]).collect()
}

/// How many coins each player was last counted to have.
pub(super) fn counted(data: &Value) -> BTreeMap<SeatId, i64> {
    let counts = data.get(&COUNTS).and_then(Value::as_list);
    let counts = counts.unwrap_or_default().iter();
    let counts = counts.map(|n| n.as_int().unwrap_or(0));
    read_seats(data.get(&SEATS))
        .into_iter()
        .zip(counts)
        .collect()
}

impl Play<'_> {
    /// Changes how many coins someone has.
    fn give(&mut self, seat: SeatId, coins: i64) {
        let state = self.state();
        let now = held(&state, seat).unwrap_or(0).saturating_add(coins);
        let event = store::put_player_var(&state, seat, &COINS, Value::Int(now.max(0)));
        self.events.push(event);
    }

    /// Tells the table how many coins everyone has now.
    pub(super) fn count_coins(&mut self) {
        if self.settings.coins.is_some() {
            let count = count(&self.state(), 0);
            self.events.push(count);
        }
    }

    fn price(&self) -> i64 {
        let taken = self.turn.taken.as_ref();
        let action = taken.and_then(|taken| self.settings.action(&taken.action));
        action.map_or(0, |action| action.costs.into())
    }

    /// The player pays for the action they've just taken.
    pub(super) fn pay(&mut self) {
        let (by, price) = (self.turn.by, self.price());
        if price > 0 {
            self.give(by, -price);
            let data = [(SEAT, Value::Seat(by)), (COUNT, Value::Int(price))];
            self.publish(COINS_PAID, data);
            self.count_coins();
        }
    }

    /// The player gets back what they paid, because their claim was false.
    pub(super) fn pay_back(&mut self) {
        let (by, price) = (self.turn.by, self.price());
        if price > 0 {
            self.give(by, price);
            let data = [(SEAT, Value::Seat(by)), (COUNT, Value::Int(price))];
            self.publish(COINS_RETURNED, data);
        }
    }

    /// What an action brings in, once it has gone ahead.
    pub(super) fn bring_in(&mut self) {
        let by = self.turn.by;
        let Some(taken) = self.turn.taken.clone() else {
            return;
        };
        let Some(action) = self.settings.action(&taken.action) else {
            return;
        };
        let (gains, most) = (i64::from(action.gains), i64::from(action.takes));
        if gains > 0 {
            self.give(by, gains);
            let data = [(SEAT, Value::Seat(by)), (COUNT, Value::Int(gains))];
            self.publish(COINS_GAINED, data);
        }
        if let Some(from) = taken.target {
            let stolen = most.min(held(&self.state(), from).unwrap_or(0));
            if stolen > 0 {
                self.give(from, -stolen);
                self.give(by, stolen);
                let data = [
                    (SEAT, Value::Seat(by)),
                    (FROM, Value::Seat(from)),
                    (COUNT, Value::Int(stolen)),
                ];
                self.publish(COINS_TAKEN, data);
            }
        }
    }
}
