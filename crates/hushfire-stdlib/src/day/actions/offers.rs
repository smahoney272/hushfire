//! Which actions each seat is offered, worked out again as the game changes.

use std::collections::BTreeMap;

use hushfire_engine::event::Event;
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::language::ast::Chooser;
use hushfire_engine::language::rules::Rules;
use hushfire_engine::language::survey::needs;
use hushfire_engine::layers::Subject;
use hushfire_engine::module::ModuleContext;
use hushfire_engine::name;
use hushfire_engine::rng::DetRng;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::abilities::{Table, Usable};
use crate::data::{map, set_game};
use crate::day::shown_alive;
use crate::night::ask_value;

use super::waiting::waiting;
use super::{
    ABILITY, ACTIONS, ASK, After, CLAIM, DAY_OFFERS, N, OFFERED, OPTIONAL, OPTIONS, Settings,
    claim, module_event, table, works_dead,
};

/// What an action asks its user, as offers carry it.
fn static_ask(rules: &Rules, ability: &Name) -> Value {
    let pick = rules
        .versions(ability)
        .into_iter()
        .flat_map(|version| needs(&version).picks)
        .find(|pick| pick.by == Chooser::Me);
    match pick {
        None => Value::Unit,
        Some(pick) => map([
            (name!("kind"), Value::Name(name!("seats"))),
            (N, Value::Int(i64::from(pick.n))),
            (OPTIONAL, Value::Bool(pick.optional)),
            (OPTIONS, Value::Unit),
        ]),
    }
}

/// The actions a seat may use now, as its offers list them.
fn offers_for(
    rules: &Rules,
    table: &Table<'_>,
    settings: &Settings,
    seat: SeatId,
    rng: &DetRng,
) -> Vec<Value> {
    // Offers come from what the table was told, so a death nobody was told of changes none.
    let alive = shown_alive(table.state, seat);
    let mut offers = Vec::new();
    // Using another would be refused as `busy` until this one is answered.
    if waiting(table.state).iter().any(|w| w.action.by == seat) {
        return offers;
    }
    for action in &settings.actions {
        let Some(ability) = rules.ability(&action.ability) else {
            continue;
        };
        if !alive && !works_dead(ability) {
            continue;
        }
        let (ask, claimed) = match claim(ability) {
            // Everyone is offered a claim alike, so holding it shows nowhere.
            Some(role) => (static_ask(rules, &action.ability), Some(role.clone())),
            None => match table.usable(seat, &action.ability, rng) {
                Usable::Asking(prompt) => (ask_value(Some(&prompt)), None),
                Usable::Yes => (ask_value(None), None),
                Usable::No => continue,
            },
        };
        let mut offer =
            BTreeMap::from([(ABILITY, Value::Name(action.ability.clone())), (ASK, ask)]);
        if let Some(role) = claimed {
            offer.insert(CLAIM, Value::Name(role));
        }
        offers.push(Value::Map(offer));
    }
    offers
}

/// Publishes each seat's offers where they've changed.
pub(super) fn update_offers(
    rules: &Rules,
    ctx: &ModuleContext<'_>,
    settings: &Settings,
    events: &mut Vec<Event>,
    rng: &DetRng,
) {
    let after = After::new(ctx, events);
    let table = table(rules, ctx, &after);
    let before = after.state.truth.get(Subject::Game, &OFFERED);
    let mut now = BTreeMap::new();
    let mut changed = Vec::new();
    for seat in &after.state.seats {
        let offers = Value::List(offers_for(rules, &table, settings, *seat, rng));
        let key = seat_key(*seat);
        let old = before.and_then(|b| b.get(&key)).cloned();
        let empty = offers.as_list().is_some_and(<[Value]>::is_empty);
        if old.as_ref() != Some(&offers) && !(old.is_none() && empty) {
            changed.push((*seat, offers.clone()));
        }
        now.insert(key, offers);
    }
    for (seat, offers) in changed {
        events.push(module_event(
            DAY_OFFERS,
            map([(ACTIONS, offers)]),
            Visibility::seat(seat),
        ));
    }
    events.push(set_game(OFFERED, Value::Map(now)));
}

/// Where a seat's offers are kept in [`OFFERED`].
fn seat_key(seat: SeatId) -> Name {
    Name::new(format!("seat-{}", seat.0)).unwrap_or(name!("seat"))
}

/// The offers a seat was last shown, from the truth.
pub(super) fn offered(state: &GameState, seat: SeatId) -> Vec<Value> {
    let key = seat_key(seat);
    state
        .truth
        .get(Subject::Game, &OFFERED)
        .and_then(|o| o.get(&key))
        .and_then(Value::as_list)
        .map_or_else(Vec::new, <[Value]>::to_vec)
}
