//! Doing the steps: what each does to the game, and who's told.

use std::collections::BTreeMap;

use hushfire_engine::event::Event;
use hushfire_engine::id::{Fact, Name, SeatId};
use hushfire_engine::language::rules::Rules;
use hushfire_engine::language::store;
use hushfire_engine::layers::{Chooser, Look, Subject};
use hushfire_engine::module::ModuleContext;
use hushfire_engine::rng::DetRng;
use hushfire_engine::state::GameState;
use hushfire_engine::value::Value;
use hushfire_engine::visibility::Visibility;

use crate::abilities::{put_out, raise};
use crate::data::{end_timer, event, int, map, read_seats, seats, set_timer};
use crate::day::{game_fact, seat_fact};
use crate::missions::{CHOSEN_TEAM, LEADER, players};
use crate::setup::TEAM;

use super::{
    CARD_KEY, CARD_PLAYED, CARDS, CARDS_ASKED, CARDS_DEALT, CARDS_DONE, CARDS_KEY, CARDS_OFFERED,
    CARDS_PUT, CARDS_TIMER, COUNT, COUNTS, CardsSettings, DECK_FILLED, DECK_REFILLED, HAND_GIVEN,
    HANDS_COUNTED, NO_CARD, NO_CARDS, Open, SEAT, SEATS, STEP, Step, TO, Who, ZONE,
};

/// What a player is told their hand is. An empty one has a word of its own.
fn told_hand(hand: Vec<Value>) -> Value {
    Value::List(if hand.is_empty() {
        vec![Value::Name(NO_CARD)]
    } else {
        hand
    })
}

/// One input's events as they're made, and the game they leave.
pub(super) struct Play<'a> {
    pub(super) ctx: &'a ModuleContext<'a>,
    pub(super) rules: Option<&'a Rules>,
    pub(super) settings: CardsSettings,
    pub(super) state: GameState,
    pub(super) events: Vec<Event>,
}

impl Play<'_> {
    fn push(&mut self, event: Event) {
        // The engine reports an event that doesn't fit when it applies it.
        let _ = self.state.apply(&event, self.ctx.at);
        self.events.push(event);
    }

    fn publish<const N: usize>(&mut self, name: Name, data: [(Name, Value); N]) {
        self.push(event(CARDS, name, map(data), Visibility::Public));
    }

    fn tell<const N: usize>(&mut self, seat: SeatId, name: Name, data: [(Name, Value); N]) {
        self.push(event(CARDS, name, map(data), Visibility::seat(seat)));
    }

    fn put(&mut self, subject: Subject, zone: &Name, items: Vec<Value>) {
        let event = store::put_zone(&self.state, subject, zone, items);
        self.push(event);
    }

    fn hand(&self, seat: SeatId) -> Vec<Value> {
        store::zone(&self.state, Subject::Seat(seat), &self.settings.kept_in)
    }

    fn put_hand(&mut self, seat: SeatId, cards: Vec<Value>) {
        let zone = self.settings.kept_in.clone();
        self.put(Subject::Seat(seat), &zone, cards);
    }

    /// Tells a player something about themselves.
    fn tell_own(&mut self, seat: SeatId, fact: Fact, value: Value) {
        self.push(Event::Told {
            seat,
            about: Subject::Seat(seat),
            fact,
            look: Look {
                truth: value.clone(),
                shown: value,
                chosen_by: Chooser::Truth,
            },
        });
    }

    /// Moves whoever holds one of these cards to its team, and tells only them.
    fn turn(&mut self, teams: &BTreeMap<Name, Name>) {
        // They see the card before what it does to them.
        self.tell_hands();
        for seat in players(&self.state) {
            let held = self.hand(seat);
            let team = teams
                .iter()
                .find(|(card, _)| held.contains(&Value::Name((*card).clone())));
            let Some(team) = team.map(|(_, team)| Value::Name(team.clone())) else {
                continue;
            };
            if *seat_fact(&self.state, seat, &TEAM) == team {
                continue;
            }
            self.push(Event::TruthSet {
                subject: Subject::Seat(seat),
                fact: TEAM,
                value: team.clone(),
            });
            self.tell_own(seat, TEAM, team);
        }
    }

    /// Who a step is for, and how many times over.
    fn who(&self, who: &Who) -> Vec<(SeatId, usize)> {
        let playing = players(&self.state);
        let chosen: Vec<SeatId> = match who {
            Who::Everyone => playing.clone(),
            Who::Leader => game_fact(&self.state, &LEADER)
                .as_seat()
                .into_iter()
                .collect(),
            Who::Team => read_seats(Some(game_fact(&self.state, &CHOSEN_TEAM))),
            Who::Marked(kind) => {
                let marks = |seat: &SeatId| store::count_markers(&self.state, *seat, kind);
                let marked = playing.iter().map(|seat| (*seat, marks(seat)));
                let times = |n| usize::try_from(n).ok().filter(|n| *n > 0);
                return marked.filter_map(|(s, n)| Some((s, times(n)?))).collect();
            }
        };
        let chosen = chosen.into_iter().filter(|seat| playing.contains(seat));
        chosen.map(|seat| (seat, 1)).collect()
    }

    /// Takes away the markers a step has acted on.
    fn settle(&mut self, who: &Who, seats: &[(SeatId, usize)]) {
        if let Who::Marked(kind) = who {
            for (seat, _) in seats {
                let event = store::clear_markers(&self.state, *seat, kind);
                self.push(event);
            }
        }
    }

    /// Does the steps from this one, until someone has to choose.
    pub(super) fn run(&mut self, from: usize, rng: &mut DetRng) {
        let steps = self.settings.steps.clone();
        for (at, step) in steps.iter().enumerate().skip(from) {
            match step {
                Step::Fill { zone, cards } => self.fill(zone, cards, rng),
                Step::Deal { .. } => self.deal(step, rng),
                Step::Put { .. } => {
                    if self.ask(at, step) {
                        self.count_hands();
                        return;
                    }
                    self.collect(step, &Open::default(), rng);
                }
                Step::HandTo { who, to } => self.hand_over(who, to),
                Step::Turns(teams) => self.turn(teams),
                Step::OutEmptyHanded => self.out(rng),
            }
        }
        self.count_hands();
        self.push(event(CARDS, CARDS_DONE, Value::Unit, Visibility::Public));
    }

    fn fill(&mut self, zone: &Name, cards: &BTreeMap<Name, u32>, rng: &mut DetRng) {
        let mut deck: Vec<Value> = Vec::new();
        for (card, n) in cards {
            deck.extend((0..*n).map(|_| Value::Name(card.clone())));
        }
        rng.shuffle(&mut deck);
        let count = int(deck.len());
        self.put(Subject::Game, zone, deck);
        let zone = Value::Name(zone.clone());
        self.publish(DECK_FILLED, [(ZONE, zone), (COUNT, count)]);
    }

    fn deal(&mut self, step: &Step, rng: &mut DetRng) {
        let Step::Deal {
            who,
            count,
            up_to,
            from,
            refill,
        } = step
        else {
            return;
        };
        let dealt_to = self.who(who);
        let mut dealt = 0_usize;
        for (seat, times) in &dealt_to {
            let mut hand = self.hand(*seat);
            let each = usize::try_from(*count).unwrap_or(usize::MAX);
            let needs = if *up_to {
                each.saturating_sub(hand.len())
            } else {
                each.saturating_mul(*times)
            };
            let mut deck = store::zone(&self.state, Subject::Game, from);
            if let Some(refill) = refill.as_ref().filter(|_| deck.len() < needs) {
                let mut used = store::zone(&self.state, Subject::Game, refill);
                if !used.is_empty() {
                    rng.shuffle(&mut used);
                    let (zone, count) = (Value::Name(from.clone()), int(used.len()));
                    self.publish(DECK_REFILLED, [(ZONE, zone), (COUNT, count)]);
                    self.put(Subject::Game, refill, Vec::new());
                    deck.extend(used);
                }
            }
            let rest = deck.split_off(needs.min(deck.len()));
            dealt = dealt.saturating_add(deck.len());
            hand.extend(deck);
            self.put(Subject::Game, from, rest);
            self.put_hand(*seat, hand);
        }
        self.settle(who, &dealt_to);
        let to: Vec<SeatId> = dealt_to.iter().map(|(seat, _)| *seat).collect();
        if dealt > 0 {
            self.publish(CARDS_DEALT, [(SEATS, seats(&to)), (COUNT, int(dealt))]);
        }
    }

    /// Asks whoever has a choice. False if nobody does.
    fn ask(&mut self, at: usize, step: &Step) -> bool {
        let Step::Put { who, count, to, .. } = step else {
            return false;
        };
        let owed = self.owed(who, *count);
        let choices: Vec<(SeatId, usize, Vec<Value>)> = owed
            .into_iter()
            .map(|(seat, n)| (seat, n, self.hand(seat)))
            .filter(|(_, n, hand)| *n < hand.len())
            .collect();
        if choices.is_empty() {
            return false;
        }
        let asked: Vec<SeatId> = choices.iter().map(|(seat, ..)| *seat).collect();
        let to = (TO, Value::Name(to.clone()));
        self.publish(CARDS_ASKED, [(STEP, int(at)), (SEATS, seats(&asked)), to]);
        for (seat, n, hand) in choices {
            let who = (SEAT, Value::Seat(seat));
            let cards = (CARDS_KEY, Value::List(hand));
            self.tell(seat, CARDS_OFFERED, [who, cards, (COUNT, int(n))]);
        }
        let timer = self.settings.seconds;
        if let Some(seconds) = timer {
            self.push(set_timer(CARDS, CARDS_TIMER, seconds));
        }
        true
    }

    /// How many cards each has to put down.
    fn owed(&self, who: &Who, count: u32) -> Vec<(SeatId, usize)> {
        let count = usize::try_from(count).unwrap_or(usize::MAX);
        let who = self.who(who).into_iter();
        who.map(|(seat, times)| (seat, count.saturating_mul(times)))
            .collect()
    }

    /// Moves what everyone picked out of their hands. Whoever didn't pick loses cards at random.
    fn collect(&mut self, step: &Step, open: &Open, rng: &mut DetRng) {
        let Step::Put {
            who,
            count,
            to,
            shown,
            shuffle,
        } = step
        else {
            return;
        };
        if let Some(event) = end_timer(&self.state, CARDS, CARDS_TIMER) {
            self.push(event);
        }
        let owed = self.owed(who, *count);
        self.settle(who, &owed);
        for (seat, n) in owed {
            let hand = self.hand(seat);
            let mut places: Vec<usize> = (0..hand.len()).collect();
            if n < hand.len() {
                let picked = open.picked.get(&seat);
                places = picked.cloned().unwrap_or_else(|| {
                    rng.shuffle(&mut places);
                    places.truncate(n);
                    places
                });
            }
            let (gone, kept): (Vec<_>, Vec<_>) = hand
                .into_iter()
                .enumerate()
                .partition(|(at, _)| places.contains(at));
            let cards = |list: Vec<(usize, Value)>| -> Vec<Value> {
                list.into_iter().map(|(_, card)| card).collect()
            };
            let (gone, kept) = (cards(gone), cards(kept));
            if gone.is_empty() {
                continue;
            }
            let mut zone = store::zone(&self.state, Subject::Game, to);
            zone.extend(gone.iter().cloned());
            self.put_hand(seat, kept);
            self.put(Subject::Game, to, zone);
            let seat = (SEAT, Value::Seat(seat));
            let place = (TO, Value::Name(to.clone()));
            if *shown {
                for card in gone {
                    let data = map([seat.clone(), (CARD_KEY, card), place.clone()]);
                    self.raise(event(CARDS, CARD_PLAYED, data, Visibility::Public), rng);
                }
            } else {
                self.publish(CARDS_PUT, [seat, (COUNT, int(gone.len())), place]);
            }
        }
        if *shuffle {
            let mut zone = store::zone(&self.state, Subject::Game, to);
            rng.shuffle(&mut zone);
            self.put(Subject::Game, to, zone);
        }
    }

    /// Publishes an event that abilities hear.
    fn raise(&mut self, raised: Event, rng: &mut DetRng) {
        let heard = raise(self.rules, self.ctx, &self.events, vec![raised], rng);
        for event in heard {
            self.push(event);
        }
    }

    fn hand_over(&mut self, who: &Who, to: &Who) {
        let from = self.who(who);
        let gets = self.who(to);
        self.settle(who, &from);
        self.settle(to, &gets);
        let Some((giver, _)) = from.first().copied() else {
            return;
        };
        let taker = gets.into_iter().map(|(seat, _)| seat);
        let Some(taker) = taker.into_iter().find(|seat| *seat != giver) else {
            return;
        };
        let cards = self.hand(giver);
        let mut both = self.hand(taker);
        let count = int(cards.len());
        both.extend(cards);
        self.put_hand(giver, Vec::new());
        self.put_hand(taker, both);
        let (giver, taker) = (Value::Seat(giver), Value::Seat(taker));
        self.publish(HAND_GIVEN, [(SEAT, giver), (TO, taker), (COUNT, count)]);
    }

    fn out(&mut self, rng: &mut DetRng) {
        for seat in players(&self.state) {
            if !self.hand(seat).is_empty() {
                continue;
            }
            let out = put_out(
                self.rules,
                self.ctx,
                &self.events,
                seat,
                (NO_CARDS, None),
                rng,
            );
            for event in out {
                self.push(event);
            }
        }
    }

    /// Tells everyone whose hand changed what's in it.
    fn tell_hands(&mut self) {
        let all = self.state.seats.clone();
        let fact = self.settings.told_as();
        for seat in &all {
            let cards = told_hand(self.hand(*seat));
            let about = Subject::Seat(*seat);
            let known = self.state.knowledge.seats.get(seat);
            let known = known.and_then(|known| {
                let mut told = known.iter().rev();
                told.find(|k| k.about == about && k.fact == fact)
            });
            let was = known.map_or_else(|| told_hand(Vec::new()), |known| known.value.clone());
            if was != cards {
                self.tell_own(*seat, fact.clone(), cards);
            }
        }
    }

    /// Tells everyone their hand, and the table how many cards each has.
    fn count_hands(&mut self) {
        self.tell_hands();
        let all = self.state.seats.clone();
        let counts = all.iter().map(|seat| int(self.hand(*seat).len()));
        let data = [
            (SEATS, seats(&all)),
            (COUNTS, Value::List(counts.collect())),
            (ZONE, Value::Name(self.settings.kept_in.clone())),
        ];
        self.publish(HANDS_COUNTED, data);
    }

    /// Goes on from the step everyone was picking for.
    pub(super) fn go_on(&mut self, open: &Open, rng: &mut DetRng) {
        let step = self.settings.steps.get(open.step).cloned();
        if let Some(step) = step {
            self.collect(&step, open, rng);
        }
        self.run(open.step.saturating_add(1), rng);
    }
}
