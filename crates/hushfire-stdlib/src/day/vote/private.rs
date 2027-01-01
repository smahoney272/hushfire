//! Private nominations: kept between whoever makes one and the Narrator until the day's
//! nominations end, then put to the vote one nominee at a time.
//!
//! Nothing here tells the table, or a player, about anyone else's nomination: a player may name
//! someone already nominated, and isn't told so.

use hushfire_engine::event::Event;
use hushfire_engine::id::SeatId;
use hushfire_engine::layers::Subject;
use hushfire_engine::module::Refusal;
use hushfire_engine::name;
use hushfire_engine::rng::DetRng;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::data::{int, map, set_timer};
use crate::day::{game_fact, seat_fact, shown_alive};

use super::settings::Nominations;
use super::{
    BY, CALLED, NOMINATION, NOMINATION_SENT, NOMINATIONS_MADE, NOMINEE, Run, TIMES_NOMINATED, VOTE,
    VOTE_TIMER, WAITING, count,
};

/// A nomination nobody has voted on yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Sent {
    pub(super) nominee: SeatId,
    /// Nobody, if it's the Narrator's own.
    pub(super) by: Option<SeatId>,
}

impl Sent {
    fn to_value(self) -> Value {
        let mut data = vec![(NOMINEE, Value::Seat(self.nominee))];
        data.extend(self.by.map(|s| (BY, Value::Seat(s))));
        map(data)
    }

    /// The nominations waiting, in the order they were made.
    pub(super) fn read(state: &GameState) -> Vec<Self> {
        let waiting = game_fact(state, &WAITING).as_list().unwrap_or_default();
        let sent = waiting.iter().filter_map(|sent| {
            Some(Self {
                nominee: sent.get(&NOMINEE)?.as_seat()?,
                by: sent.get(&BY).and_then(Value::as_seat),
            })
        });
        sent.collect()
    }
}

impl Run<'_> {
    /// Whether a nomination made now is kept until the day's nominations end. Once the day's voting
    /// has resumed after its execution, each goes to the vote as it's made.
    pub(super) fn keeps_nominations(&self) -> bool {
        self.settings.nominations == Nominations::Private && self.day.resumed.is_none()
    }

    /// Keeps a nomination, telling only whoever made it.
    pub(super) fn send(&mut self, sent: Sent) -> Result<(), Refusal> {
        if let Some(by) = sent.by {
            // Naming the same player again would only use a nomination up.
            if self.day.waiting.contains(&sent) {
                return Err(Refusal(name!("already-nominated")));
            }
            let made = count(seat_fact(self.state, by, &NOMINATIONS_MADE));
            let made = int(made.saturating_add(1));
            self.truth(Subject::Seat(by), NOMINATIONS_MADE, made);
        }
        self.tell_sender(sent);
        self.day.waiting.push(sent);
        self.keep_waiting();
        Ok(())
    }

    /// With private nominations, tells whoever made this one that it was taken.
    pub(super) fn tell_sender(&mut self, sent: Sent) {
        let private = self.settings.nominations == Nominations::Private;
        if let Some(by) = sent.by.filter(|_| private) {
            self.events.push(Event::Module {
                module: VOTE,
                name: NOMINATION_SENT,
                data: sent.to_value(),
                visibility: Visibility::seat(by),
            });
        }
    }

    fn keep_waiting(&mut self) {
        let waiting = self.day.waiting.iter().map(|s| s.to_value()).collect();
        self.truth(Subject::Game, WAITING, Value::List(waiting));
    }

    /// Ends the day's nominations. Whether any are waiting to be put to the vote.
    pub(super) fn call_nominations(&mut self) -> bool {
        if self.day.waiting.is_empty() {
            return false;
        }
        self.day.called = true;
        self.truth(Subject::Game, CALLED, Value::Bool(true));
        true
    }

    /// Forgets any nominations left, as the day's voting ends.
    pub(super) fn drop_waiting(&mut self) {
        if !self.day.waiting.is_empty() {
            self.day.waiting.clear();
            self.truth(Subject::Game, WAITING, Value::Unit);
        }
        if self.day.called {
            self.day.called = false;
            self.truth(Subject::Game, CALLED, Value::Unit);
        }
    }

    /// Once the day's nominations have ended and no vote is open, puts the next nominee to the
    /// vote, in seat order, so the order says nothing of when they were nominated. With none left,
    /// the day's voting is resolved.
    pub(super) fn put_next(&mut self, rng: &mut DetRng) {
        while self.day.called && !self.day.done && self.day.open.is_none() {
            let Some(nominee) = self.day.waiting.iter().map(|s| s.nominee).min() else {
                self.drop_waiting();
                self.resolve(rng);
                return;
            };
            let (theirs, left) = std::mem::take(&mut self.day.waiting)
                .into_iter()
                .partition(|s| s.nominee == nominee);
            self.day.waiting = left;
            self.keep_waiting();
            self.put_to_vote(nominee, theirs, rng);
        }
    }

    /// Opens the vote on a nominee, unless they've died. Abilities hear each nomination first.
    fn put_to_vote(&mut self, nominee: SeatId, nominations: Vec<Sent>, rng: &mut DetRng) {
        for sent in nominations {
            if !shown_alive(&self.now(), nominee) {
                return;
            }
            self.raise(NOMINATION, sent.to_value(), Visibility::TruthOnly, rng);
            if self.day.done {
                return;
            }
        }
        if !shown_alive(&self.now(), nominee) {
            return;
        }
        let times = count(seat_fact(self.state, nominee, &TIMES_NOMINATED));
        let times = int(times.saturating_add(1));
        self.truth(Subject::Seat(nominee), TIMES_NOMINATED, times);
        // The last vote's timer may still be running.
        if let Some(seconds) = self.settings.seconds {
            self.events.push(set_timer(VOTE, VOTE_TIMER, seconds));
        }
        self.open(Some(nominee), None, rng);
    }
}
