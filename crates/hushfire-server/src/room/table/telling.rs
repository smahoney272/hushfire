//! Telling people what they may see: their view of the game, the room and the lobby.
//!
//! Visibility: everyone here is told the same about the people in the room, but for their photos, which only
//! those the rules show them to are told of. To anyone else it's as if there were none.

use axum::extract::ws::Utf8Bytes;
use hushfire_board::{BoardError, SetupChanges};
use hushfire_engine::id::Name;
use hushfire_engine::screen::message::{DeadlineEnd, Person, Room, ToScreen};
use tokio::sync::mpsc;

use crate::room::protocol::{Lobby, LobbyPerson, Outgoing, PersonId, PrivateTalk, RoomMessage};
use crate::room::socket;
use crate::room::store::Member;

use super::{Sees, Table, TableError, edition, unix_now};

impl Table {
    /// Sends a view to everyone who has something new to see, and to nobody else.
    pub(super) fn tell_views(&mut self) -> Result<(), TableError> {
        let mut last = edition()?;
        let Some(playing) = &mut self.playing else {
            return Ok(());
        };
        let authority = playing.board.authority().map_err(BoardError::from)?;
        let updates = playing.feeds.update(&authority, || {
            // If randomness runs out part way, an edition still has to differ from the last.
            last = edition().unwrap_or_else(|_| last.wrapping_add(0x9E37_79B1));
            last
        });
        // Each viewer gets the words of the texts its own screen mentions, and no others.
        let updates: Vec<_> = updates
            .into_iter()
            .map(|(viewer, mut update)| {
                update.add_texts(|id| playing.board.text(id).map(str::to_owned));
                (viewer, update)
            })
            .collect();
        // Someone seated or unseated now has someone else's view, and starts it afresh.
        let changed: Vec<(u64, PersonId)> = self
            .everyone()
            .into_iter()
            .filter(|(connection, person)| {
                let was = self.connections.get(connection).and_then(|c| c.sees);
                was.is_some_and(|was| was != self.sees(*person))
            })
            .collect();
        let mut updates: Vec<(Sees, Outgoing)> = updates
            .into_iter()
            .map(|(viewer, update)| {
                let view = ToScreen::View(Box::new(update));
                (Sees::Now(viewer), Outgoing::Screen(view))
            })
            .collect();
        updates.extend(self.truth_updates()?);
        for (sees, update) in updates {
            let text = socket::text(&update)?;
            for (connection, person) in self.everyone() {
                if self.sees(person) == sees && !changed.iter().any(|(c, _)| *c == connection) {
                    self.send_text(connection, &text);
                }
            }
        }
        for (connection, person) in changed {
            self.open_screen(connection, person, None)?;
        }
        Ok(())
    }

    /// Tells everyone the same thing about people and deadlines, if anything has changed.
    pub(super) fn tell_room(&mut self) -> Result<(), TableError> {
        if !self.is_playing() {
            return Ok(());
        }
        if !self.is_private() {
            let absence = self.timing.absence;
            for presence in self.presence.values_mut() {
                presence.shown = presence
                    .gone
                    .is_none_or(|since| presence.shown && since.elapsed() < absence);
            }
        }
        let Some(room) = self.room_now(true) else {
            return Ok(());
        };
        let people = self.waiting_now(true);
        let news = Some((room.people, room.deadlines, people));
        let told = match (&mut self.playing, &mut self.relayed) {
            (Some(playing), _) => &mut playing.told,
            (None, Some(relayed)) => relayed.told(),
            (None, None) => return Ok(()),
        };
        if *told != news {
            *told = news;
            for photos in [true, false] {
                let Some(room) = self.room_now(photos) else {
                    continue;
                };
                let people = self.waiting_now(photos);
                let room = socket::text(&Outgoing::Screen(ToScreen::Room(room)))?;
                let waiting = socket::text(&Outgoing::Room(RoomMessage::Waiting { people }))?;
                for (connection, person) in self.everyone() {
                    if self.sees_photos(person) == photos {
                        if self.is_late(person) {
                            if let Some(room) = self.room_for(person) {
                                self.send(connection, &Outgoing::Screen(ToScreen::Room(room)))?;
                            }
                        } else {
                            self.send_text(connection, &room);
                        }
                        self.send_text(connection, &waiting);
                    }
                }
            }
        }
        Ok(())
    }

    /// Who's waiting to be seated in the game being played: everyone who plays without a
    /// seat in it now, in the order they came, and then everyone who stands by. `photos` is whether it's for someone who's shown them.
    pub(super) fn waiting_now(&self, photos: bool) -> Vec<LobbyPerson> {
        let seated = |id: PersonId| match (&self.playing, &self.relayed) {
            (Some(playing), _) => playing.live.iter().any(|s| playing.holder(*s) == Some(id)),
            (None, Some(relayed)) => relayed.seat_of(id).is_some(),
            (None, None) => false,
        };
        if !self.is_playing() {
            return Vec::new();
        }
        self.players()
            .chain(self.standbys())
            .filter(|m| !seated(m.id))
            .map(|m| self.person(m, photos))
            .collect()
    }

    /// Who sits where and when deadlines end, or `None` in the lobby. `photos` is whether it's for someone
    /// who's shown them.
    pub(super) fn room_now(&self, photos: bool) -> Option<Room> {
        if let Some(relayed) = &self.relayed {
            return Some(self.relayed_room(relayed, photos));
        }
        let playing = self.playing.as_ref()?;
        let people = playing.live.iter().filter_map(|seat| {
            let person = playing.holder(*seat)?;
            let member = self.members.iter().find(|m| m.id == person)?;
            Some(Person {
                seat: *seat,
                name: member.intro.name.clone(),
                pronouns: member.intro.pronouns.clone(),
                picture: member.picture.clone(),
                photo: shown(member, photos),
                connected: self.presence.get(&person).is_some_and(|p| p.shown),
            })
        });
        let end = |(id, ends_at)| DeadlineEnd { id, ends_at };
        Some(Room {
            people: people.collect(),
            deadlines: playing.deadlines().into_iter().map(end).collect(),
            now: unix_now(),
            game: Some(self.plays.id.clone()),
            pack: playing.board.fetched_by(),
            number: Some(playing.number),
            modifiers: playing.board.modifiers().iter().cloned().collect(),
            left_out: left_out(playing.board.changes()),
            without: self.without.iter().copied().collect(),
        })
    }

    /// Sends everyone the lobby as it stands, unless a game is being played.
    pub(super) fn tell_lobby(&mut self) -> Result<(), TableError> {
        for (connection, you) in self.everyone() {
            if let Some(lobby) = self.lobby_for(you) {
                self.send(
                    connection,
                    &Outgoing::Room(RoomMessage::Lobby(Box::new(lobby))),
                )?;
            }
        }
        Ok(())
    }

    /// The lobby as someone in it sees it, unless a game is being played.
    pub(super) fn lobby_for(&self, you: PersonId) -> Option<Lobby> {
        if self.is_playing() {
            return None;
        }
        let photos = self.sees_photos(you);
        let person = |m: &Member| self.person(m, photos);
        Some(Lobby {
            you,
            narrator: self.lead().map(person)?,
            players: self.players().map(person).collect(),
            standby: self.standbys().map(person).collect(),
            least: self.plays.limits.least,
            most: self.plays.limits.most,
            game: self.plays.id.clone(),
            pack: self.plays.fetched_by(),
            newer: self.plays.newer.clone().filter(|_| self.is_lead(you)),
            audience: self.audience,
            place: self.rules.shown(),
            entry: self.rules.entry(),
            league: self.league.as_ref().map(|(_, name)| name.clone()),
            recaps: self.recaps,
            fill: self.can_fill() && self.is_lead(you),
            rules: self.by_rules(),
            needs_another: self.is_lead(you) && self.needs_another(),
            modifiers: self.plays.modifiers.iter().cloned().collect(),
            changes: self.plays.changes.clone(),
            spread_teams: self.spreads_teams,
            choose_seats: self.chooses_seats,
            without: self.without.iter().copied().collect(),
            private_talk: Some(self.private_talk()).filter(|t| *t != PrivateTalk::default()),
            wish: self.players().find(|m| m.id == you).map(|m| m.wish.clone()),
        })
    }

    /// Someone as the others are told of them. `photos` is whether it's for someone who's shown them.
    pub(super) fn person(&self, member: &Member, photos: bool) -> LobbyPerson {
        LobbyPerson {
            id: member.id,
            name: member.intro.name.clone(),
            pronouns: member.intro.pronouns.clone(),
            picture: member.picture.clone(),
            photo: shown(member, photos),
            connected: self.is_here(member.id),
        }
    }

    /// Whether someone here is shown the others' photos.
    pub(super) fn sees_photos(&self, person: PersonId) -> bool {
        let rules = self.rules.last_read();
        let mut members = self.members.iter();
        members.any(|m| m.id == person && rules.shows_photos(m.age.band, self.audience))
    }

    pub(super) fn send(&mut self, to: u64, message: &Outgoing) -> Result<(), TableError> {
        let text = socket::text(message)?;
        self.send_text(to, &text);
        Ok(())
    }

    pub(super) fn send_all(&mut self, message: &Outgoing) -> Result<(), TableError> {
        let text = socket::text(message)?;
        for (connection, _) in self.everyone() {
            self.send_text(connection, &text);
        }
        Ok(())
    }

    /// Sends without waiting. A connection too slow to keep up is dropped, so it can't hold up
    /// the table. It catches up when it comes back.
    pub(super) fn send_text(&mut self, to: u64, text: &Utf8Bytes) {
        if let Some(connection) = self.connections.get_mut(&to)
            && connection.outbox.try_send(text.clone()).is_err()
        {
            // Its task sees the channel end, and reports it gone.
            connection.outbox = mpsc::channel(1).0;
        }
    }
}

/// Someone's photo, for someone who's shown photos or isn't.
pub(super) fn shown(member: &Member, photos: bool) -> Option<String> {
    member.photo.filter(|_| photos).map(|id| id.to_string())
}

/// The roles a changed setup leaves out, by the names screens word them by.
pub(super) fn left_out(changes: &SetupChanges) -> Vec<Name> {
    let named = changes.without.iter().map(|role| Name::new(role.as_str()));
    named.filter_map(Result::ok).collect()
}
