//! Deaths as the table learns of them: announced, hidden and revealed.

use hushfire_engine::event::Event;
use hushfire_engine::id::{BatchIndex, Fact, SeatId};
use hushfire_engine::language::store::{HIDDEN_DEATH, hidden_death};
use hushfire_engine::layers::Subject;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::day::{ALIVE, is_alive, shown_alive};

/// The seat this event kills or brings back, if it does.
pub(crate) fn life_changed(event: &Event) -> Option<SeatId> {
    match event {
        // A hidden death revealed is news too.
        Event::TruthSet {
            subject: Subject::Seat(seat),
            fact,
            ..
        } if *fact == ALIVE || fact.0 == HIDDEN_DEATH => Some(*seat),
        _ => None,
    }
}

/// Reveals every hidden death, as the end of the game does: each is cleared and announced
/// ([ADR 0040](../../../../docs/adr/0040-shown-alive-and-hidden-deaths.md)).
pub(crate) fn reveal_hidden_deaths(state: &GameState) -> Vec<Event> {
    let mut events = Vec::new();
    for &seat in &state.seats {
        if hidden_death(state, seat).is_none() {
            continue;
        }
        events.push(Event::TruthSet {
            subject: Subject::Seat(seat),
            fact: Fact(HIDDEN_DEATH),
            value: Value::Unit,
        });
        if shown_alive(state, seat) && !is_alive(state, seat) {
            events.push(Event::Announced {
                about: Subject::Seat(seat),
                fact: ALIVE,
                value: Value::Bool(false),
            });
        }
    }
    events
}

/// Applies what abilities did to `state`, and returns it as everyone sees it: first what only the
/// truth sees, then who died or came back, then what players were told. The announcements are
/// applied too.
pub(super) fn tell_once(
    state: &mut GameState,
    done: Vec<Event>,
    reveal: Option<&Fact>,
    at: BatchIndex,
) -> Vec<Event> {
    let mut lives = Vec::new();
    for event in &done {
        // The engine reports an event that doesn't fit when it applies it.
        let _ = state.apply(event, at);
        lives.extend(life_changed(event).filter(|seat| !lives.contains(seat)));
    }
    let (mut events, told): (Vec<Event>, Vec<Event>) = done
        .into_iter()
        .partition(|event| event.visibility() == Visibility::TruthOnly);
    for seat in lives {
        let news = announce_life(state, seat, reveal);
        for event in &news {
            let _ = state.apply(event, at);
        }
        events.extend(news);
    }
    events.extend(told);
    events
}

/// The seat this event tells everyone is dead, if it does.
pub(crate) fn death_announced(event: &Event) -> Option<SeatId> {
    match event {
        Event::Announced {
            about: Subject::Seat(seat),
            fact,
            value: Value::Bool(false),
        } if *fact == ALIVE => Some(*seat),
        _ => None,
    }
}

/// Tells everyone whether a seat is alive, with its `reveal` fact if it's dead. Nothing if it's
/// what everyone already thinks, or if its death is hidden.
pub(crate) fn announce_life(state: &GameState, seat: SeatId, reveal: Option<&Fact>) -> Vec<Event> {
    let about = Subject::Seat(seat);
    let alive = is_alive(state, seat);
    if alive == shown_alive(state, seat) || hidden_death(state, seat).is_some() {
        return Vec::new();
    }
    let mut events = vec![Event::Announced {
        about,
        fact: ALIVE,
        value: Value::Bool(alive),
    }];
    if let Some(fact) = reveal.filter(|_| !alive)
        && let Some(value) = state.truth.get(about, fact)
    {
        events.push(Event::Announced {
            about,
            fact: fact.clone(),
            value: value.clone(),
        });
    }
    events
}
