//! A room that relays an in-person game run on the Narrator's own device
//! ([ADR 0037](../../../../../docs/adr/0037-in-person-relay-and-backup.md)).
//!
//! The board is the authority. The room holds no game: it passes each seat's updates to whoever
//! holds the seat, keeps a [copy](Feed::copy) of every viewer's feed to catch phones up while the
//! board is away, and passes answers given on phones back to the board.
//!
//! Visibility: the board sends each viewer's updates apart, built for that viewer alone, and never
//! the truth. A connection is sent only the updates of the viewer its person is now: a seat they
//! hold, or the public view while they wait. Whoever loses a seat starts the public view afresh,
//! so nothing of the seat stays on their screen.

use std::collections::BTreeMap;

use hushfire_engine::id::SeatId;
use hushfire_engine::name;
use hushfire_engine::screen::feed::Feed;
use hushfire_engine::screen::message::{
    DeadlineEnd, FromScreen, Outcome, Person, Place, PromptAnswer, Room, ToScreen, ViewUpdate,
};
use hushfire_engine::visibility::Viewer;

use super::telling::{left_out, shown};
use super::{Carry, Sees, Table, TableError, unix_now};
use crate::room::identity::KeyHash;
use crate::room::protocol::{
    Closed, Incoming, LobbyPerson, Outgoing, PersonId, RelayedUpdate, Relaying, RoomMessage,
    RoomRequest,
};
use crate::room::socket;

/// What everyone was last told about people, deadlines and who's waiting.
type Told = Option<(Vec<Person>, Vec<DeadlineEnd>, Vec<LobbyPerson>)>;

/// What a relaying room knows of the game on the board.
#[derive(Debug)]
pub(super) struct Relayed {
    /// Who holds each seat. Only a [live](Self::live) seat is anyone's now.
    seats: BTreeMap<SeatId, PersonId>,
    /// The seats in the game, in table order, as the board last said.
    live: Vec<SeatId>,
    night: bool,
    deadlines: Vec<DeadlineEnd>,
    /// A copy of each viewer's feed on the board.
    copies: BTreeMap<Viewer, Feed>,
    /// The words of the texts each viewer's screen has mentioned, by identifier.
    texts: BTreeMap<Viewer, BTreeMap<String, String>>,
    /// The board's connection, while it's connected.
    board: Option<u64>,
    /// Answers passed to the board, by the number they were passed with: who gave each, and
    /// their screen's reference.
    pending: BTreeMap<u32, (u64, u32)>,
    next: u32,
    told: Told,
}

impl Relayed {
    /// A room as it was left. Until the board says otherwise, every seat someone holds is live.
    pub(super) fn new(seats: BTreeMap<SeatId, PersonId>) -> Self {
        Self {
            live: seats.keys().copied().collect(),
            seats,
            night: false,
            deadlines: Vec::new(),
            copies: BTreeMap::new(),
            texts: BTreeMap::new(),
            board: None,
            pending: BTreeMap::new(),
            next: 0,
            told: None,
        }
    }

    pub(super) const fn is_night(&self) -> bool {
        self.night
    }

    pub(super) fn told(&mut self) -> &mut Told {
        &mut self.told
    }

    /// The seat someone holds in the game now, if any.
    pub(super) fn seat_of(&self, person: PersonId) -> Option<SeatId> {
        self.live
            .iter()
            .find(|seat| self.seats.get(seat) == Some(&person))
            .copied()
    }

    /// Who holds a seat in the game now, if anyone with a phone does.
    pub(super) fn holder(&self, seat: SeatId) -> Option<PersonId> {
        self.live
            .contains(&seat)
            .then(|| self.seats.get(&seat).copied())
            .flatten()
    }

    /// What a viewer's screen needs to catch up from `have`, from the copy, if there is one.
    pub(super) fn catch_up(&self, viewer: Viewer, have: Option<Place>) -> Option<ViewUpdate> {
        let mut update = self.copies.get(&viewer)?.catch_up(have);
        if let Some(texts) = self.texts.get(&viewer) {
            update.add_texts(|id| texts.get(&id.0.to_string()).cloned());
        }
        Some(update)
    }

    /// Takes one update into its viewer's copy. Says whether the copy follows on, or needs the
    /// whole story from the board.
    fn take(&mut self, viewer: Viewer, update: &ViewUpdate) -> bool {
        let followed = match self.copies.get_mut(&viewer) {
            Some(copy) => copy.follow(update).is_ok(),
            None => match Feed::copy(update) {
                Ok(copy) => {
                    self.copies.insert(viewer, copy);
                    true
                }
                Err(_) => false,
            },
        };
        if !followed {
            self.copies.remove(&viewer);
            return false;
        }
        let texts = self.texts.entry(viewer).or_default();
        if update.lines_before == 0 {
            // A new story: words only the old one mentioned go.
            texts.clear();
        }
        texts.extend(update.texts.clone());
        true
    }
}

const fn seat_of(viewer: Viewer) -> Option<SeatId> {
    match viewer {
        Viewer::Seat(seat) => Some(seat),
        Viewer::Public | Viewer::Truth => None,
    }
}

fn narrator_away() -> Outcome {
    Outcome::Refused {
        reason: name!("narrator-away"),
    }
}

fn not_allowed() -> Outcome {
    Outcome::Refused {
        reason: name!("not-allowed"),
    }
}

impl Table {
    fn relayed_mut(&mut self) -> Option<&mut Relayed> {
        self.relayed.as_mut()
    }

    /// Who sits where and when deadlines end, as the board last said.
    pub(super) fn relayed_room(&self, relayed: &Relayed, photos: bool) -> Room {
        let people = relayed.live.iter().filter_map(|seat| {
            let person = relayed.seats.get(seat)?;
            let member = self.members.iter().find(|m| m.id == *person)?;
            Some(Person {
                seat: *seat,
                name: member.intro.name.clone(),
                pronouns: member.intro.pronouns.clone(),
                picture: member.picture.clone(),
                photo: shown(member, photos),
                connected: self.presence.get(person).is_some_and(|p| p.shown),
            })
        });
        Room {
            people: people.collect(),
            deadlines: relayed.deadlines.clone(),
            now: unix_now(),
            game: Some(self.plays.id.clone()),
            pack: self.plays.fetched_by(),
            number: None,
            modifiers: self.plays.modifiers.iter().cloned().collect(),
            left_out: left_out(&self.plays.changes),
            without: self.without.iter().copied().collect(),
        }
    }

    /// Someone has connected to a relaying room.
    pub(super) fn relay_connected(
        &mut self,
        connection: u64,
        person: PersonId,
        have: Option<Place>,
    ) -> Result<(), TableError> {
        let photos = self.sees_photos(person);
        let room = self.room_now(photos).map(ToScreen::Room);
        let people = self.waiting_now(photos);
        if let Some(room) = room {
            self.send(connection, &Outgoing::Screen(room))?;
        }
        let waiting = RoomMessage::Waiting { people };
        self.send(connection, &Outgoing::Room(waiting))?;
        if !self.is_narrator(person) {
            let connected = self.relayed.as_ref().is_some_and(|r| r.board.is_some());
            let narrator = RoomMessage::Narrator { connected };
            self.send(connection, &Outgoing::Room(narrator))?;
            self.open_relayed(connection, person, have)?;
            return self.tell_room();
        }
        // One board at a time: an older connection of the Narrator's is the board no longer.
        let older: Vec<u64> = self
            .connections
            .iter()
            .filter(|(id, c)| c.person == person && **id != connection)
            .map(|(id, _)| *id)
            .collect();
        for old in older {
            let reason = Closed::Elsewhere;
            self.send(old, &Outgoing::Room(RoomMessage::closed(reason)))?;
            self.connections.remove(&old);
        }
        if let Some(relayed) = self.relayed_mut() {
            relayed.board = Some(connection);
            relayed.pending.clear();
        }
        self.send_all(&Outgoing::Room(RoomMessage::Narrator { connected: true }))?;
        // Anyone the server has no copy for needs their whole story.
        let lacking: Vec<Viewer> = self
            .everyone()
            .into_iter()
            .filter(|(_, p)| !self.is_narrator(*p))
            .map(|(_, p)| self.viewer(p))
            .filter(|viewer| {
                self.relayed
                    .as_ref()
                    .is_some_and(|r| !r.copies.contains_key(viewer))
            })
            .collect();
        for viewer in lacking {
            self.ask_board(viewer)?;
        }
        self.tell_room()
    }

    /// Sends a player's connection their screen from the copy, or asks the board for it.
    fn open_relayed(
        &mut self,
        connection: u64,
        person: PersonId,
        have: Option<Place>,
    ) -> Result<(), TableError> {
        let viewer = self.viewer(person);
        let update = self.relayed.as_ref().and_then(|r| r.catch_up(viewer, have));
        let Some(update) = update else {
            if let Some(open) = self.connections.get_mut(&connection) {
                open.sees = None;
            }
            return self.ask_board(viewer);
        };
        if let Some(open) = self.connections.get_mut(&connection) {
            open.sees = Some(Sees::Now(viewer));
        }
        self.send(
            connection,
            &Outgoing::Screen(ToScreen::View(Box::new(update))),
        )
    }

    /// Asks the board for a viewer's whole story, if it's connected.
    fn ask_board(&mut self, viewer: Viewer) -> Result<(), TableError> {
        let Some(board) = self.relayed.as_ref().and_then(|r| r.board) else {
            return Ok(());
        };
        if viewer == Viewer::Truth {
            return Ok(());
        }
        let seat = seat_of(viewer);
        self.send(board, &Outgoing::Room(RoomMessage::CatchUp { seat }))
    }

    /// A connection has gone. If it was the board, phones can't answer until it's back.
    pub(super) fn relay_gone(&mut self, connection: u64) -> Result<(), TableError> {
        let Some(relayed) = self.relayed_mut() else {
            return Ok(());
        };
        if relayed.board != Some(connection) {
            return Ok(());
        }
        relayed.board = None;
        let pending = std::mem::take(&mut relayed.pending);
        for (from, reference) in pending.into_values() {
            let outcome = narrator_away();
            self.send(
                from,
                &Outgoing::Screen(ToScreen::Reply { reference, outcome }),
            )?;
        }
        self.send_all(&Outgoing::Room(RoomMessage::Narrator { connected: false }))
    }

    /// Someone in a relaying room said something.
    pub(super) async fn relay_said(
        &mut self,
        connection: u64,
        from: PersonId,
        message: Incoming,
    ) -> Result<Carry, TableError> {
        let board = self.relayed.as_ref().and_then(|r| r.board) == Some(connection);
        match message {
            Incoming::Room(RoomRequest::Relay(relaying)) if board => self.take_relay(*relaying)?,
            Incoming::Room(RoomRequest::Replied { to, outcome }) if board => {
                let asked = self.relayed_mut().and_then(|r| r.pending.remove(&to));
                if let Some((from, reference)) = asked {
                    self.send(
                        from,
                        &Outgoing::Screen(ToScreen::Reply { reference, outcome }),
                    )?;
                }
            }
            Incoming::Room(RoomRequest::Give {
                reference,
                person,
                seat,
            }) => {
                let outcome = if board {
                    self.give(person, seat).await?
                } else {
                    not_allowed()
                };
                self.send(
                    connection,
                    &Outgoing::Screen(ToScreen::Reply { reference, outcome }),
                )?;
            }
            Incoming::Room(RoomRequest::Remove { person })
                if board && !self.is_narrator(person) =>
            {
                self.send_out(from, person).await?;
                self.relay_free(person)?;
            }
            Incoming::Room(RoomRequest::Leave) if !self.is_narrator(from) => {
                self.remove(from).await?;
                self.relay_free(from)?;
            }
            Incoming::Room(RoomRequest::Close) if self.is_narrator(from) => {
                self.store.delete().await?;
                return self.end();
            }
            Incoming::Screen(FromScreen::Answer { reference, answer }) => {
                self.pass_answer(connection, from, reference, answer)?;
            }
            // Nothing else is for a relaying room.
            Incoming::Room(_) | Incoming::Screen(FromScreen::Hello { .. }) => {}
        }
        Ok(Carry::Continue(()))
    }

    /// Frees any seat held by someone who's no longer in the room.
    fn relay_free(&mut self, person: PersonId) -> Result<(), TableError> {
        if let Some(relayed) = self.relayed_mut() {
            relayed.seats.retain(|_, holder| *holder != person);
        }
        self.tell_room()
    }

    /// Passes an answer given on a phone to the board, for the seat its player holds.
    fn pass_answer(
        &mut self,
        connection: u64,
        from: PersonId,
        reference: u32,
        mut answer: PromptAnswer,
    ) -> Result<(), TableError> {
        let seat = self.relayed.as_ref().and_then(|r| r.seat_of(from));
        let board = self.relayed.as_ref().and_then(|r| r.board);
        let (Some(seat), Some(board)) = (seat, board) else {
            let outcome = if seat.is_some() {
                narrator_away()
            } else {
                not_allowed()
            };
            let reply = ToScreen::Reply { reference, outcome };
            return self.send(connection, &Outgoing::Screen(reply));
        };
        // A player answers for their own seat and no other.
        answer.for_seat = None;
        let Some(relayed) = self.relayed_mut() else {
            return Ok(());
        };
        let to = relayed.next;
        relayed.next = relayed.next.wrapping_add(1);
        relayed.pending.insert(to, (connection, reference));
        let passed = RoomMessage::Answer { to, seat, answer };
        self.send(board, &Outgoing::Room(passed))
    }

    /// Takes what the board sent, and passes each update to whoever it's for.
    fn take_relay(&mut self, relaying: Relaying) -> Result<(), TableError> {
        let Relaying {
            updates,
            seats,
            night,
            deadlines,
        } = relaying;
        let Some(relayed) = self.relayed_mut() else {
            return Ok(());
        };
        let seated_before: Vec<(PersonId, Option<SeatId>)> = relayed
            .seats
            .values()
            .map(|person| (*person, relayed.seat_of(*person)))
            .collect();
        relayed.live = seats;
        relayed.night = night;
        relayed.deadlines = deadlines;
        // A seat that has left the game, or been undone, leaves its holder waiting.
        let moved: Vec<PersonId> = seated_before
            .into_iter()
            .filter(|(person, seat)| relayed.seat_of(*person) != *seat)
            .map(|(person, _)| person)
            .collect();
        for RelayedUpdate { seat, update } in updates {
            let viewer = seat.map_or(Viewer::Public, Viewer::Seat);
            let Some(relayed) = self.relayed_mut() else {
                return Ok(());
            };
            if !relayed.take(viewer, &update) {
                self.ask_board(viewer)?;
                continue;
            }
            let text = socket::text(&Outgoing::Screen(ToScreen::View(Box::new(update))))?;
            for (connection, person) in self.everyone() {
                if self.is_narrator(person) || self.viewer(person) != viewer {
                    continue;
                }
                let synced = self
                    .connections
                    .get(&connection)
                    .is_some_and(|c| c.sees == Some(Sees::Now(viewer)));
                if synced {
                    self.send_text(connection, &text);
                } else {
                    self.open_relayed(connection, person, None)?;
                }
            }
        }
        for person in moved {
            self.reopen(person)?;
        }
        self.tell_room()
    }

    /// Gives someone a seat on the board, or takes theirs away. Whoever held it waits again.
    async fn give(
        &mut self,
        person: PersonId,
        seat: Option<SeatId>,
    ) -> Result<Outcome, TableError> {
        if self.is_narrator(person) || !self.members.iter().any(|m| m.id == person) {
            return Ok(Outcome::Refused {
                reason: name!("bad-answer"),
            });
        }
        let Some(relayed) = self.relayed.as_ref() else {
            return Ok(not_allowed());
        };
        let before = seat.and_then(|seat| relayed.seats.get(&seat).copied());
        match seat {
            Some(seat) if !relayed.live.contains(&seat) => {
                return Ok(Outcome::Refused {
                    reason: name!("bad-answer"),
                });
            }
            Some(seat) => self.store.seat(person, seat).await?,
            None => self.store.unseat(person).await?,
        }
        let Some(relayed) = self.relayed_mut() else {
            return Ok(not_allowed());
        };
        relayed.seats.retain(|_, holder| *holder != person);
        if let Some(seat) = seat {
            relayed.seats.insert(seat, person);
        }
        self.reopen(person)?;
        if let Some(before) = before.filter(|b| *b != person) {
            self.reopen(before)?;
        }
        self.tell_room()?;
        Ok(Outcome::Accepted)
    }

    /// Starts someone's screens afresh, as the viewer they are now.
    fn reopen(&mut self, person: PersonId) -> Result<(), TableError> {
        let theirs: Vec<u64> = self
            .connections
            .iter()
            .filter(|(_, c)| c.person == person)
            .map(|(id, _)| *id)
            .collect();
        for connection in theirs {
            self.open_relayed(connection, person, None)?;
        }
        Ok(())
    }

    /// Gives the Narrator a new key, if the proof from the backup code is right. The old board is
    /// told it's been replaced, and can't relay or back up any more.
    pub(super) async fn restore(
        &mut self,
        proof: &KeyHash,
        key: KeyHash,
    ) -> Result<bool, TableError> {
        if self.relayed.is_none() || !self.store.restore(proof, &key).await? {
            return Ok(false);
        }
        let Some(narrator) = self.members.iter_mut().find(|m| m.runs()) else {
            return Ok(true);
        };
        narrator.key = key;
        let person = narrator.id;
        let replaced = socket::text(&Outgoing::Room(RoomMessage::closed(Closed::Replaced)))?;
        let theirs: Vec<u64> = self
            .connections
            .iter()
            .filter(|(_, c)| c.person == person)
            .map(|(id, _)| *id)
            .collect();
        for connection in theirs {
            self.send_text(connection, &replaced);
            self.connections.remove(&connection);
            self.relay_gone(connection)?;
        }
        Ok(true)
    }
}
