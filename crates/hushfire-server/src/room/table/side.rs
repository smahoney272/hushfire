//! Side rooms at this table ([ADR 0091](../../../../../docs/adr/0091-side-rooms.md)): who may be in one,
//! and what everyone is told.
//!
//! Visibility: who's in each is told to everyone, once the game has them. Nobody but those inside is told who
//! has been asked in or is knocking. A block shows nobody that it's there: whoever asked or knocked sees
//! only that there's no answer yet.

use std::collections::BTreeSet;
use std::num::NonZeroU16;
use std::time::Duration;

use hushfire_engine::id::SeatId;
use tokio::time::Instant;

use super::{Table, TableError};
use crate::room::protocol::{
    Outgoing, PersonId, PrivateTalk, RoomMessage, SideAsk, SideRoom, SideRooms, Standing,
};
use crate::room::side::{Longest, Side};
use crate::safety::{Decision, Question};

/// Who's in which side room of which of the room's games.
#[derive(Debug, Default)]
pub(super) struct Places {
    game: Option<i32>,
    pub(super) now: Side,
    /// When everyone goes back, once they've been called.
    closes: Option<Instant>,
}

impl Table {
    /// How the room's players talk in private: as the game being played has it, or the one they'd play next.
    pub(super) fn private_talk(&self) -> PrivateTalk {
        let playing = self.playing.as_ref();
        let talk = playing.map_or(self.plays.private_talk, |p| p.board.private_talk());
        PrivateTalk {
            a_day: talk.side_rooms_a_day.map(NonZeroU16::get),
            seconds: talk.side_room_seconds.map(NonZeroU16::get),
            not_while_voting: talk.not_while_voting,
            narrator_reads: talk.narrator_reads && !self.by_rules(),
        }
    }

    fn longest(&self) -> Option<Longest> {
        let seconds = self.private_talk().seconds?;
        Some(Longest {
            lasts: Duration::from_secs(seconds.into()),
            warning: self.timing.called_back,
        })
    }

    /// When side rooms next change by themselves.
    pub(super) fn side_wakes_at(&self) -> Option<Instant> {
        let side = &self.talk.side;
        let ends = self.longest();
        let ends = ends.and_then(|longest| side.now.next_end(Instant::now(), longest));
        side.closes.into_iter().chain(ends).min()
    }

    /// How many more talks someone can go into today, if that's limited.
    fn talks_left(&self, seat: SeatId) -> Option<u16> {
        let day = self.playing.as_ref().and_then(|p| p.day);
        let been = self.talk.side.now.been(seat, day);
        Some(self.private_talk().a_day?.saturating_sub(been))
    }

    /// Those of these players who can go into one more today.
    fn free_to_talk(&self, seats: &BTreeSet<SeatId>) -> BTreeSet<SeatId> {
        let free = |seat: &&SeatId| self.talks_left(**seat) != Some(0);
        seats.iter().filter(free).copied().collect()
    }

    /// Who can be in a side room now, or `None` if the game has none.
    fn side_allowed(&mut self) -> Result<Option<BTreeSet<SeatId>>, TableError> {
        let Some(playing) = self.playing.as_ref().filter(|p| !p.ended) else {
            return Ok(None);
        };
        let mut channels = self.talk.of_game(playing)?.iter().filter(|c| c.on);
        Ok(channels.find_map(|c| c.rooms.clone()))
    }

    /// Takes out whoever can't be in one any more, and tells everyone what's changed for them.
    pub(super) fn tell_side(&mut self) -> Result<(), TableError> {
        let allowed = self.side_allowed()?;
        let game = self.playing.as_ref().map(|p| p.number);
        if self.talk.side.game != game {
            self.talk.side = Places {
                game,
                ..Places::default()
            };
        }
        let day = self.playing.as_ref().and_then(|p| p.day);
        let time = Instant::now();
        let places = &mut self.talk.side;
        if places.closes.is_some_and(|at| at <= time) {
            places.now.close(None);
        }
        let longest = self.longest();
        let nobody = BTreeSet::new();
        let side = &mut self.talk.side.now;
        side.keep_only(allowed.as_ref().unwrap_or(&nobody));
        if let Some(longest) = longest {
            side.end_long(time, longest);
        }
        side.note(time, day);
        let free = self.free_to_talk(allowed.as_ref().unwrap_or(&nobody));
        let used_up = allowed.iter().flatten().filter(|s| !free.contains(s));
        let used_up = used_up.copied().collect();
        self.talk.side.now.keep_out(&used_up);
        if self.talk.side.now.is_empty() {
            self.talk.side.closes = None;
        }
        let closing = self.talk.side.closes.is_some();
        let limits = Some(self.private_talk()).filter(|l| *l != PrivateTalk::default());
        let any = !self.talk.side.now.is_empty();
        for (connection, person) in self.everyone() {
            let seat = self.seat_held(person);
            let asks = any && self.is_narrator(person);
            let now = allowed.as_ref().map(|allowed| SideRooms {
                others: match seat.filter(|s| allowed.contains(s)) {
                    Some(seat) => free.iter().copied().filter(|s| *s != seat).collect(),
                    None => Vec::new(),
                },
                rooms: self.side_seen_by(seat, time, longest),
                free: free.iter().copied().filter(|_| asks).collect(),
                closing,
                limits,
                left: seat
                    .filter(|s| allowed.contains(s))
                    .and_then(|s| self.talks_left(s)),
                talked: self.talk.side.now.talked().to_vec(),
                refusing: seat.map_or_default(|s| self.talk.side.now.refusing(s)),
            });
            let Some(open) = self.connections.get_mut(&connection) else {
                continue;
            };
            if open.side == now {
                continue;
            }
            open.side.clone_from(&now);
            self.send(connection, &Outgoing::Room(RoomMessage::SideRooms(now)))?;
        }
        Ok(())
    }

    fn side_seen_by(
        &self,
        seat: Option<SeatId>,
        now: Instant,
        longest: Option<Longest>,
    ) -> Vec<SideRoom> {
        let side = &self.talk.side.now;
        let mut rooms = side.seen_by(seat);
        for room in &mut rooms {
            let inside = room.you == Some(Standing::Inside);
            room.ending = inside && longest.is_some_and(|l| side.is_ending(room.number, now, l));
        }
        rooms
    }

    /// Something someone does about side rooms.
    pub(super) async fn side(&mut self, from: PersonId, ask: SideAsk) -> Result<(), TableError> {
        // It counts for whispers too, so it doesn't wait for side rooms.
        if let SideAsk::Refuse { seat: whom, on } = ask {
            if let Some(seat) = self.seat_held(from) {
                self.talk.side.now.refuse(seat, whom, on);
            }
            return Ok(());
        }
        let Some(allowed) = self.side_allowed()? else {
            return Ok(());
        };
        if let SideAsk::Close { room } = ask {
            if self.is_narrator(from) {
                self.talk.side.now.close(room);
            }
            return Ok(());
        }
        if let SideAsk::SendBack { seat } = ask {
            if self.is_narrator(from) {
                self.talk.side.now.leave(seat);
            }
            return Ok(());
        }
        if let SideAsk::AskInto { room, seat } = ask {
            let free = self.free_to_talk(&allowed).contains(&seat);
            let closing = self.talk.side.closes.is_some();
            if self.is_narrator(from) && free && !closing && self.talk.spend(from, Instant::now()) {
                let inside = self.talk.side.now.inside(room).iter().copied().collect();
                let apart = match self.sitting(seat) {
                    Some(whom) => !self.kept_apart(whom, &inside).await?.is_empty(),
                    None => true,
                };
                self.talk.side.now.ask_into(room, seat, apart);
            }
            return Ok(());
        }
        if ask == SideAsk::CallBack {
            if self.is_narrator(from) && !self.talk.side.now.is_empty() {
                let at = Instant::now() + self.timing.called_back;
                self.talk.side.closes.get_or_insert(at);
            }
            return Ok(());
        }
        let Some(seat) = self.seat_held(from).filter(|s| allowed.contains(s)) else {
            return Ok(());
        };
        // Someone who has used up their talks can still do what they like in the one they're in.
        let free = self.free_to_talk(&allowed);
        if matches!(ask, SideAsk::Start { .. } | SideAsk::Enter { .. }) && !free.contains(&seat) {
            return Ok(());
        }
        // Asking and knocking reach other people, so they're limited as messages are.
        let reaches = matches!(
            ask,
            SideAsk::Start { .. } | SideAsk::Ask { .. } | SideAsk::Enter { .. }
        );
        if reaches && !self.talk.spend(from, Instant::now()) {
            return Ok(());
        }
        match ask {
            // Nobody goes off while everyone's being called back.
            SideAsk::Start { .. } if self.talk.side.closes.is_some() => {}
            SideAsk::Start { with } => {
                let with = with.into_iter().filter(|s| free.contains(s)).collect();
                let apart = self.kept_apart(from, &with).await?;
                self.talk.side.now.start(seat, &with, &apart);
            }
            SideAsk::Ask { seat: whom } if free.contains(&whom) => {
                let apart = self.kept_apart(from, &[whom].into()).await?;
                self.talk.side.now.ask(seat, whom, !apart.is_empty());
            }
            SideAsk::Enter { room } => {
                let inside = self.talk.side.now.inside(room).iter().copied().collect();
                let apart = self.kept_apart(from, &inside).await?;
                self.talk.side.now.enter(seat, room, &apart);
            }
            SideAsk::Decline { room } => self.talk.side.now.decline(seat, room),
            SideAsk::Leave => self.talk.side.now.leave(seat),
            SideAsk::SetDoor { door } => self.talk.side.now.set_door(seat, door),
            SideAsk::Answer { seat: whom, answer } => {
                self.talk.side.now.answer(seat, whom, answer);
            }
            SideAsk::Ask { .. }
            | SideAsk::AskInto { .. }
            | SideAsk::CallBack
            | SideAsk::Close { .. }
            | SideAsk::Refuse { .. }
            | SideAsk::SendBack { .. } => {}
        }
        Ok(())
    }

    /// Which of these players the rules don't let someone talk to privately, or have turned them down.
    pub(super) async fn kept_apart(
        &self,
        from: PersonId,
        seats: &BTreeSet<SeatId>,
    ) -> Result<BTreeSet<SeatId>, TableError> {
        let member = |id| self.members.iter().find(|m| m.id == id);
        let Some(asking) = member(from) else {
            return Ok(seats.clone());
        };
        let others = seats.iter().filter_map(|seat| {
            let whom = self.sitting(*seat).and_then(member)?;
            Some((*seat, whom.account, whom))
        });
        let others: Vec<_> = others.collect();
        let accounts: Vec<_> = others
            .iter()
            .filter_map(|(_, account, _)| *account)
            .collect();
        let blocks = match asking.account.filter(|_| !accounts.is_empty()) {
            Some(account) => self.store.blocks_between(account, &accounts).await?,
            None => Vec::new(),
        };
        let rules = self.rules.last_read();
        let apart = others.into_iter().filter(|(_, account, whom)| {
            let to = whom.other(account.is_some_and(|a| blocks.contains(&a)));
            rules.decide(asking.person(), Question::Whisper { to }) != Decision::Allow
        });
        let mut apart: BTreeSet<_> = apart.map(|(seat, _, _)| seat).collect();
        if let Some(asking) = self.seat_held(from) {
            let refused = self.talk.side.now.refused_by(asking);
            apart.extend(refused.intersection(seats).copied());
        }
        Ok(apart)
    }
}
