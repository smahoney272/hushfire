//! Who's in which side room ([ADR 0091](../../../../docs/adr/0091-side-rooms.md)). This part only
//! keeps track. The table decides who may be in one, and tells people.
//!
//! Visibility: everyone sees which there are, who's in each and its door. Only those in one see who has been
//! asked in and who's knocking, and each player sees how they stand with it themself.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use hushfire_engine::id::SeatId;
use tokio::time::Instant;

use super::protocol::{Door, Knock, KnockAnswer, SideRoom, Standing, Talked};

/// How many talks are remembered, which is more than a table reads. The oldest go first.
const TALKS: usize = 100;

/// A game's side rooms.
#[derive(Debug, Default)]
pub(super) struct Side {
    rooms: BTreeMap<u16, Room>,
    /// The number the last one started had, so none is used again.
    last: u16,
    /// Who has turned whom down for the rest of the game.
    refused: BTreeSet<(SeatId, SeatId)>,
    /// The talks going on now, by the room they're in.
    talking: BTreeMap<u16, Talking>,
    talked: Vec<Talked>,
    /// How many talks each player has gone into on the last day they went into one.
    been: BTreeMap<SeatId, (Option<u32>, u16)>,
}

/// How long a talk can go on, and how long before the end those in it are told.
#[derive(Debug, Clone, Copy)]
pub(super) struct Longest {
    pub(super) lasts: Duration,
    pub(super) warning: Duration,
}

#[derive(Debug)]
struct Talking {
    day: Option<u32>,
    seats: Vec<SeatId>,
    began: Instant,
}

#[derive(Debug, Default)]
struct Room {
    /// Whoever has been in it longest first. There's always someone.
    seats: Vec<SeatId>,
    door: Door,
    /// Who's been asked in, and whether they were told. Someone kept apart from whoever asked isn't, and
    /// nothing says so.
    asked: BTreeMap<SeatId, bool>,
    knocks: Vec<Knocking>,
    turned_away: BTreeSet<SeatId>,
}

#[derive(Debug)]
struct Knocking {
    seat: SeatId,
    waiting: bool,
    /// Those inside who aren't told, because they're kept apart.
    unheard: BTreeSet<SeatId>,
}

impl Room {
    fn forget(&mut self, seat: SeatId) {
        self.asked.remove(&seat);
        self.knocks.retain(|k| k.seat != seat);
    }

    fn seen_by(&self, number: u16, seat: Option<SeatId>) -> SideRoom {
        let inside = seat.is_some_and(|s| self.seats.contains(&s));
        let standing = |seat: SeatId| {
            if inside {
                return Some(Standing::Inside);
            }
            if self.asked.get(&seat) == Some(&true) {
                return Some(Standing::Asked);
            }
            match self.knocks.iter().find(|k| k.seat == seat) {
                Some(knock) if knock.waiting => Some(Standing::Waiting),
                Some(_) => Some(Standing::Knocked),
                None => {
                    let away = self.turned_away.contains(&seat);
                    away.then_some(Standing::TurnedAway)
                }
            }
        };
        let heard = |k: &&Knocking| inside && seat.is_some_and(|s| !k.unheard.contains(&s));
        SideRoom {
            number,
            seats: self.seats.clone(),
            door: self.door,
            ending: false,
            you: seat.and_then(standing),
            asked: if inside {
                self.asked.keys().copied().collect()
            } else {
                Vec::new()
            },
            knocks: self
                .knocks
                .iter()
                .filter(heard)
                .map(|k| Knock {
                    seat: k.seat,
                    waiting: k.waiting,
                })
                .collect(),
        }
    }
}

impl Side {
    /// Who's in each room.
    pub(super) fn rooms(&self) -> Vec<Vec<SeatId>> {
        self.rooms.values().map(|room| room.seats.clone()).collect()
    }

    /// The same, with each room's number.
    pub(super) fn numbered(&self) -> impl Iterator<Item = (u16, &[SeatId])> {
        let rooms = self.rooms.iter();
        rooms.map(|(number, room)| (*number, room.seats.as_slice()))
    }

    /// The rooms as someone sees them, seated or not.
    pub(super) fn seen_by(&self, seat: Option<SeatId>) -> Vec<SideRoom> {
        let rooms = self.rooms.iter();
        rooms.map(|(n, room)| room.seen_by(*n, seat)).collect()
    }

    /// Who's in the same one as someone, themself too. It's empty if they aren't in one.
    pub(super) fn with(&self, seat: SeatId) -> &[SeatId] {
        let mut rooms = self.rooms.values();
        rooms
            .find(|r| r.seats.contains(&seat))
            .map_or(&[], |r| &r.seats)
    }

    /// Who's in one, by its number.
    pub(super) fn inside(&self, room: u16) -> &[SeatId] {
        self.rooms.get(&room).map_or(&[], |r| &r.seats)
    }

    /// Keeps track of who has talked with whom, after anything's changed.
    pub(super) fn note(&mut self, now: Instant, day: Option<u32>) {
        for (number, room) in self.rooms.iter().filter(|(_, r)| r.seats.len() > 1) {
            let talking = self.talking.entry(*number).or_insert_with(|| Talking {
                day,
                seats: Vec::new(),
                began: now,
            });
            for seat in &room.seats {
                if !talking.seats.contains(seat) {
                    talking.seats.push(*seat);
                    let been = self.been.entry(*seat).or_insert((day, 0));
                    if been.0 != day {
                        *been = (day, 0);
                    }
                    been.1 = been.1.saturating_add(1);
                }
            }
        }
        let rooms = &self.rooms;
        let still = |number: &u16| rooms.get(number).is_some_and(|r| r.seats.len() > 1);
        let over = self.talking.extract_if(.., |number, _| !still(number));
        self.talked.extend(over.map(|(_, talk)| Talked {
            day: talk.day,
            seats: talk.seats,
            seconds: u32::try_from((now - talk.began).as_secs()).unwrap_or(u32::MAX),
        }));
        let extra = self.talked.len().saturating_sub(TALKS);
        self.talked.drain(..extra);
    }

    /// How many talks someone has gone into today.
    pub(super) fn been(&self, seat: SeatId, day: Option<u32>) -> u16 {
        let today = self.been.get(&seat).filter(|(on, _)| *on == day);
        today.map_or(0, |(_, talks)| *talks)
    }

    /// Ends every talk that has gone on as long as it can.
    pub(super) fn end_long(&mut self, now: Instant, longest: Longest) {
        let over = |t: &Talking| t.began + longest.lasts <= now;
        let over = self.talking.iter().filter(|(_, t)| over(t));
        let over: Vec<u16> = over.map(|(number, _)| *number).collect();
        for number in over {
            self.close(Some(number));
        }
    }

    /// Whether a talk's time is nearly up.
    pub(super) fn is_ending(&self, room: u16, now: Instant, longest: Longest) -> bool {
        let began = self.talking.get(&room).map(|t| t.began);
        began.is_some_and(|began| began + longest.lasts <= now + longest.warning)
    }

    /// When a talk's time is next up, or nearly up.
    pub(super) fn next_end(&self, now: Instant, longest: Longest) -> Option<Instant> {
        let ends = self.talking.values().map(|t| t.began + longest.lasts);
        let times = ends.flat_map(|end| [end.checked_sub(longest.warning), Some(end)]);
        times.flatten().filter(|at| *at > now).min()
    }

    /// Takes back everyone else's asking in and knocking, for those who can't go into another.
    pub(super) fn keep_out(&mut self, used_up: &BTreeSet<SeatId>) {
        for room in self.rooms.values_mut() {
            room.asked.retain(|s, _| !used_up.contains(s));
            room.knocks.retain(|k| !used_up.contains(&k.seat));
        }
    }

    /// Who has talked with whom, latest last.
    pub(super) fn talked(&self) -> &[Talked] {
        &self.talked
    }

    /// Turns someone down for the rest of the game, or lets them ask again.
    pub(super) fn refuse(&mut self, seat: SeatId, whom: SeatId, on: bool) {
        if !on {
            self.refused.remove(&(seat, whom));
            return;
        }
        if seat == whom {
            return;
        }
        self.refused.insert((seat, whom));
        if let Some(room) = self.own(seat) {
            for knock in room.knocks.iter_mut().filter(|k| k.seat == whom) {
                knock.unheard.insert(seat);
            }
        }
    }

    /// Who someone has turned down.
    pub(super) fn refusing(&self, seat: SeatId) -> Vec<SeatId> {
        let theirs = self.refused.iter().filter(|(by, _)| *by == seat);
        theirs.map(|(_, whom)| *whom).collect()
    }

    /// Who has turned someone down.
    pub(super) fn refused_by(&self, whom: SeatId) -> BTreeSet<SeatId> {
        let theirs = self.refused.iter().filter(|(_, it)| *it == whom);
        theirs.map(|(by, _)| *by).collect()
    }

    /// Whether anyone is in one.
    pub(super) fn is_empty(&self) -> bool {
        self.rooms.is_empty()
    }

    fn own(&mut self, seat: SeatId) -> Option<&mut Room> {
        self.rooms.values_mut().find(|r| r.seats.contains(&seat))
    }

    /// Takes out everyone who can't be in one any more.
    pub(super) fn keep_only(&mut self, allowed: &BTreeSet<SeatId>) {
        for room in self.rooms.values_mut() {
            room.seats.retain(|s| allowed.contains(s));
            room.asked.retain(|s, _| allowed.contains(s));
            room.knocks.retain(|k| allowed.contains(&k.seat));
        }
        self.tidy();
    }

    /// Nobody can be in one that everyone has left.
    fn tidy(&mut self) {
        self.rooms.retain(|_, room| !room.seats.is_empty());
    }

    /// Starts one, and asks some others in. Those kept `apart` from whoever started it aren't told.
    pub(super) fn start(
        &mut self,
        seat: SeatId,
        with: &BTreeSet<SeatId>,
        apart: &BTreeSet<SeatId>,
    ) {
        let asked = with.iter().filter(|s| **s != seat);
        let asked: BTreeMap<_, _> = asked.map(|s| (*s, !apart.contains(s))).collect();
        if asked.is_empty() {
            return;
        }
        self.leave(seat);
        self.last = self.last.saturating_add(1);
        let room = Room {
            seats: vec![seat],
            asked,
            ..Room::default()
        };
        self.rooms.insert(self.last, room);
    }

    /// Asks someone into the one `seat` is in.
    pub(super) fn ask(&mut self, seat: SeatId, whom: SeatId, apart: bool) {
        let Some(room) = self.own(seat) else {
            return;
        };
        if !room.seats.contains(&whom) && !room.asked.contains_key(&whom) {
            room.asked.insert(whom, !apart);
        }
    }

    /// Has someone asked into one by whoever runs the game. If they're kept `apart` from anyone inside, they aren't told.
    pub(super) fn ask_into(&mut self, number: u16, whom: SeatId, apart: bool) {
        let refused = &self.refused;
        let Some(room) = self.rooms.get_mut(&number) else {
            return;
        };
        if room.seats.contains(&whom) || room.asked.contains_key(&whom) {
            return;
        }
        let mut inside = room.seats.iter();
        let turned_down =
            inside.any(|s| refused.contains(&(*s, whom)) || refused.contains(&(whom, *s)));
        room.asked.insert(whom, !apart && !turned_down);
    }

    /// Goes into one, or knocks. Those kept `apart` from them don't hear it.
    pub(super) fn enter(&mut self, seat: SeatId, number: u16, apart: &BTreeSet<SeatId>) {
        let Some(room) = self.rooms.get_mut(&number) else {
            return;
        };
        if room.seats.contains(&seat) {
            return;
        }
        if room.door == Door::Open || room.asked.get(&seat) == Some(&true) {
            self.move_in(seat, number);
        } else if room.door == Door::Knock
            && !room.turned_away.contains(&seat)
            && !room.knocks.iter().any(|k| k.seat == seat)
        {
            // Nobody knocks in two places at once.
            for other in self.rooms.values_mut() {
                other.knocks.retain(|k| k.seat != seat);
            }
            if let Some(room) = self.rooms.get_mut(&number) {
                room.knocks.push(Knocking {
                    seat,
                    waiting: false,
                    unheard: apart.clone(),
                });
            }
        }
    }

    fn move_in(&mut self, seat: SeatId, number: u16) {
        self.leave(seat);
        for room in self.rooms.values_mut() {
            room.knocks.retain(|k| k.seat != seat);
        }
        if let Some(room) = self.rooms.get_mut(&number) {
            room.forget(seat);
            room.turned_away.remove(&seat);
            room.seats.push(seat);
        }
    }

    /// Says no to being asked in, or stops knocking.
    pub(super) fn decline(&mut self, seat: SeatId, number: u16) {
        if let Some(room) = self.rooms.get_mut(&number) {
            room.forget(seat);
        }
    }

    /// Goes back to the others.
    pub(super) fn leave(&mut self, seat: SeatId) {
        for room in self.rooms.values_mut() {
            room.seats.retain(|s| *s != seat);
        }
        self.tidy();
    }

    /// Changes the door, for whoever has been in it longest. Opening it lets in whoever is knocking.
    pub(super) fn set_door(&mut self, seat: SeatId, door: Door) {
        let mut rooms = self.rooms.iter_mut();
        let Some((number, room)) = rooms.find(|(_, r)| r.seats.first() == Some(&seat)) else {
            return;
        };
        let number = *number;
        room.door = door;
        if door == Door::Open {
            let knocking: Vec<SeatId> = room.knocks.iter().map(|k| k.seat).collect();
            for seat in knocking {
                self.move_in(seat, number);
            }
        }
    }

    /// Answers someone knocking at the one `seat` is in.
    pub(super) fn answer(&mut self, seat: SeatId, whom: SeatId, answer: KnockAnswer) {
        let mut rooms = self.rooms.iter_mut();
        let Some((number, room)) = rooms.find(|(_, r)| r.seats.contains(&seat)) else {
            return;
        };
        let heard = |k: &&mut Knocking| k.seat == whom && !k.unheard.contains(&seat);
        let Some(knock) = room.knocks.iter_mut().find(heard) else {
            return;
        };
        match answer {
            KnockAnswer::Wait => knock.waiting = true,
            KnockAnswer::TurnAway => {
                room.forget(whom);
                room.turned_away.insert(whom);
            }
            KnockAnswer::LetIn => {
                let number = *number;
                self.move_in(whom, number);
            }
        }
    }

    /// Sends everyone in one back to the others, or everyone in any.
    pub(super) fn close(&mut self, number: Option<u16>) {
        self.rooms.retain(|n, _| number.is_some_and(|it| it != *n));
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const ANA: SeatId = SeatId(0);
    const BEN: SeatId = SeatId(1);
    const CAT: SeatId = SeatId(2);
    const DEE: SeatId = SeatId(3);

    #[test]
    fn the_narrator_has_someone_asked_in_unless_anyone_inside_is_kept_from_them() {
        let asked = |side: &Side, who| side.seen_by(Some(who))[0].you == Some(Standing::Asked);
        let mut side = talking();
        side.ask_into(1, CAT, false);
        assert!(asked(&side, CAT));
        side.enter(CAT, 1, &none());
        assert_eq!(side.with(ANA), [ANA, BEN, CAT]);

        side.ask_into(1, DEE, true);
        assert!(!asked(&side, DEE));
        // Nor if either has turned the other down.
        let mut side = talking();
        side.refuse(BEN, DEE, true);
        side.refuse(CAT, ANA, true);
        side.ask_into(1, DEE, false);
        side.ask_into(1, CAT, false);
        assert!(!asked(&side, DEE) && !asked(&side, CAT));
    }

    fn none() -> BTreeSet<SeatId> {
        BTreeSet::new()
    }

    /// Ana and Ben are talking in room 1.
    fn talking() -> Side {
        let mut side = Side::default();
        side.start(ANA, &[BEN].into(), &none());
        side.enter(BEN, 1, &none());
        assert_eq!(side.with(ANA), [ANA, BEN]);
        side
    }

    fn you(side: &Side, seat: SeatId) -> Option<Standing> {
        side.seen_by(Some(seat)).first().and_then(|r| r.you)
    }

    #[test]
    fn whoever_is_asked_comes_in_or_says_no() {
        let mut side = Side::default();
        side.start(ANA, &[ANA].into(), &none());
        assert_eq!(side.seen_by(None), Vec::new(), "nobody talks to themself");
        side.start(ANA, &[BEN, CAT].into(), &none());
        assert_eq!(you(&side, BEN), Some(Standing::Asked));
        side.enter(BEN, 1, &none());
        side.decline(CAT, 1);
        assert_eq!(side.with(BEN), [ANA, BEN]);
        assert_eq!(you(&side, CAT), None);
        side.ask(BEN, CAT, false);
        assert_eq!(you(&side, CAT), Some(Standing::Asked));
    }

    #[test]
    fn a_knock_waits_until_someone_inside_answers() {
        let mut side = talking();
        side.enter(CAT, 1, &none());
        assert_eq!(you(&side, CAT), Some(Standing::Knocked));
        side.answer(BEN, CAT, KnockAnswer::Wait);
        assert_eq!(you(&side, CAT), Some(Standing::Waiting));
        side.answer(DEE, CAT, KnockAnswer::LetIn);
        assert_eq!(side.with(CAT), [], "only someone inside answers");
        side.answer(BEN, CAT, KnockAnswer::LetIn);
        assert_eq!(side.with(CAT), [ANA, BEN, CAT]);

        side.enter(DEE, 1, &none());
        side.answer(ANA, DEE, KnockAnswer::TurnAway);
        assert_eq!(you(&side, DEE), Some(Standing::TurnedAway));
        side.enter(DEE, 1, &none());
        assert_eq!(you(&side, DEE), Some(Standing::TurnedAway));
    }

    #[test]
    fn whoever_has_been_there_longest_has_the_door() {
        let mut side = talking();
        side.set_door(BEN, Door::Open);
        assert_eq!(side.seen_by(None)[0].door, Door::Knock);
        side.set_door(ANA, Door::Closed);
        side.enter(CAT, 1, &none());
        assert_eq!(you(&side, CAT), None, "nobody knocks at a closed door");
        side.set_door(ANA, Door::Knock);
        side.enter(CAT, 1, &none());
        side.leave(ANA);
        side.set_door(BEN, Door::Open);
        assert_eq!(side.with(CAT), [BEN, CAT]);
        side.enter(ANA, 1, &none());
        assert_eq!(side.with(ANA), [BEN, CAT, ANA]);
    }

    #[test]
    fn only_those_inside_see_who_is_asked_and_who_knocks() {
        let mut side = talking();
        side.ask(ANA, DEE, false);
        side.enter(CAT, 1, &none());
        for seat in [ANA, BEN] {
            let room = &side.seen_by(Some(seat))[0];
            assert_eq!(room.asked, [DEE]);
            assert_eq!(room.knocks.len(), 1);
        }
        for seat in [Some(CAT), Some(DEE), Some(SeatId(4)), None] {
            let room = &side.seen_by(seat)[0];
            assert_eq!(room.seats, [ANA, BEN], "everyone sees who's in it");
            assert!(room.asked.is_empty() && room.knocks.is_empty(), "{seat:?}");
        }
    }

    #[test]
    fn who_talked_with_whom_is_kept_once_its_over() {
        let mut side = Side::default();
        let start = Instant::now();
        let at = |seconds| start + std::time::Duration::from_secs(seconds);
        side.start(ANA, &[BEN].into(), &none());
        side.note(at(0), Some(1));
        side.enter(BEN, 1, &none());
        side.note(at(60), Some(1));
        side.ask(BEN, CAT, false);
        side.enter(CAT, 1, &none());
        side.note(at(90), Some(1));
        side.leave(ANA);
        side.note(at(100), Some(1));
        assert_eq!(side.talked(), [], "two are still talking");
        side.leave(CAT);
        side.note(at(180), Some(2));
        let talk = Talked {
            day: Some(1),
            seats: vec![ANA, BEN, CAT],
            seconds: 120,
        };
        assert_eq!(side.talked(), [talk], "not the minute Ana was alone");
        side.leave(BEN);
        side.note(at(200), Some(2));
        assert_eq!(side.talked().len(), 1);
    }

    #[test]
    fn each_talk_counts_once_for_each_player_and_each_day_starts_afresh() {
        let mut side = Side::default();
        let now = Instant::now();
        side.start(ANA, &[BEN].into(), &none());
        side.note(now, Some(1));
        assert_eq!(side.been(ANA, Some(1)), 0, "nobody is there to talk to");
        side.enter(BEN, 1, &none());
        side.note(now, Some(1));
        // Cat comes in, and Ben goes out and comes back.
        side.ask(ANA, CAT, false);
        side.enter(CAT, 1, &none());
        side.leave(BEN);
        side.note(now, Some(1));
        side.set_door(ANA, Door::Open);
        side.enter(BEN, 1, &none());
        side.note(now, Some(1));
        for seat in [ANA, BEN, CAT] {
            assert_eq!(side.been(seat, Some(1)), 1);
        }
        assert_eq!(side.been(DEE, Some(1)), 0);
        assert_eq!(side.been(ANA, Some(2)), 0);
        side.close(None);
        side.note(now, Some(2));
        side.start(ANA, &[BEN].into(), &none());
        side.enter(BEN, 2, &none());
        side.note(now, Some(2));
        assert_eq!(side.been(ANA, Some(2)), 1);
    }

    #[test]
    fn whoever_cant_go_into_another_is_no_longer_asked_in_or_knocking() {
        let mut side = talking();
        side.ask(ANA, DEE, false);
        side.enter(CAT, 1, &none());
        side.keep_out(&[CAT, DEE, ANA].into());
        assert_eq!((you(&side, CAT), you(&side, DEE)), (None, None));
        assert_eq!(side.with(ANA), [ANA, BEN], "nobody is sent away");
    }

    #[test]
    fn a_talk_ends_when_its_time_is_up_with_a_warning_first() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let longest = Longest {
            lasts: Duration::from_secs(120),
            warning: Duration::from_secs(20),
        };
        let mut side = talking();
        assert_eq!(side.next_end(at(0), longest), None);
        side.note(at(0), Some(1));
        assert_eq!(side.next_end(at(0), longest), Some(at(100)));
        assert!(!side.is_ending(1, at(99), longest));
        assert!(side.is_ending(1, at(100), longest));
        assert_eq!(side.next_end(at(100), longest), Some(at(120)));
        side.end_long(at(119), longest);
        assert_eq!(side.with(ANA), [ANA, BEN]);
        side.end_long(at(120), longest);
        side.note(at(120), Some(1));
        assert!(side.is_empty());
        assert_eq!(side.talked()[0].seconds, 120);
        assert_eq!(side.next_end(at(120), longest), None);
    }

    #[test]
    fn someone_turned_down_is_told_nothing_until_theyre_let_ask_again() {
        let mut side = talking();
        side.enter(CAT, 1, &none());
        side.refuse(ANA, CAT, true);
        side.refuse(ANA, ANA, true);
        assert_eq!(side.refusing(ANA), [CAT]);
        assert_eq!(side.refused_by(CAT), [ANA].into());
        assert_eq!((side.refusing(CAT), side.refused_by(ANA)), (vec![], none()));
        assert_eq!(side.seen_by(Some(ANA))[0].knocks, [], "not heard any more");
        assert_eq!(side.seen_by(Some(BEN))[0].knocks.len(), 1);
        assert_eq!(you(&side, CAT), Some(Standing::Knocked));
        side.refuse(ANA, CAT, false);
        assert_eq!(side.refusing(ANA), []);
    }

    #[test]
    fn someone_kept_apart_is_never_told_and_nothing_shows_it() {
        let mut side = talking();
        side.ask(ANA, CAT, true);
        assert_eq!(side.seen_by(Some(ANA))[0].asked, [CAT]);
        assert_eq!(you(&side, CAT), None);
        // They can still knock, like anyone.
        side.enter(CAT, 1, &[ANA].into());
        assert_eq!(side.seen_by(Some(ANA))[0].knocks, []);
        side.answer(ANA, CAT, KnockAnswer::LetIn);
        assert_eq!(you(&side, CAT), Some(Standing::Knocked));
        side.answer(BEN, CAT, KnockAnswer::LetIn);
        assert_eq!(side.with(CAT), [ANA, BEN, CAT]);
    }

    #[test]
    fn a_room_goes_when_its_empty_or_closed_and_its_number_isnt_used_again() {
        let mut side = talking();
        side.keep_only(&[BEN, CAT].into());
        assert_eq!(side.with(BEN), [BEN]);
        side.leave(BEN);
        assert_eq!(side.seen_by(None), Vec::new());
        side.start(CAT, &[BEN].into(), &none());
        side.start(ANA, &[DEE].into(), &none());
        let numbers =
            |side: &Side| -> Vec<u16> { side.seen_by(None).iter().map(|r| r.number).collect() };
        assert_eq!(numbers(&side), [2, 3]);
        side.close(Some(2));
        assert_eq!(numbers(&side), [3]);
        side.close(None);
        assert!(side.rooms.is_empty());
    }

    proptest! {
        /// Whatever people do, nobody is in two places, knocking where they are, or in an empty room.
        #[test]
        fn nobody_is_in_two_places(steps in prop::collection::vec((0u8..8, 0u16..5, 0u16..5), 0..60)) {
            let mut side = Side::default();
            for (what, seat, other) in steps {
                let (seat, whom) = (SeatId(seat), SeatId(other));
                match what {
                    0 => side.start(seat, &[whom].into(), &none()),
                    1 => side.ask(seat, whom, false),
                    2 => side.enter(seat, other, &none()),
                    3 => side.decline(seat, other),
                    4 => side.leave(seat),
                    5 => side.set_door(seat, if other % 2 == 0 { Door::Open } else { Door::Knock }),
                    6 => side.answer(seat, whom, KnockAnswer::LetIn),
                    _ => side.close(Some(other)),
                }
                let mut placed = BTreeSet::new();
                for room in side.rooms.values() {
                    prop_assert!(!room.seats.is_empty());
                    prop_assert!(room.seats.iter().all(|s| placed.insert(*s)));
                    let inside = |s: &SeatId| room.seats.contains(s);
                    prop_assert!(!room.asked.keys().any(inside));
                    prop_assert!(!room.knocks.iter().any(|k| inside(&k.seat)));
                }
            }
        }
    }
}
