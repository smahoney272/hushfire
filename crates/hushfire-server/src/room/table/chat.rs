//! Text chat in the room ([ADR 0064](../../../../../docs/adr/0064-chat-in-rooms.md)).
//!
//! Visibility: who can read a message is settled when it's sent, and kept with it: whoever was in its
//! channel then, or everyone in the room if the channel is open to all. The Narrator reads everything but
//! what's said in side rooms and whispers, unless the game lets them, and players are told which. Nobody is told of a channel they
//! can't read, or that anything was written in one: messages have random ids, and writing where they
//! can't is refused as if it weren't there.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use hushfire_board::{BoardError, Channel as GameChannel};
use hushfire_engine::id::{Name, SeatId};
use tokio::time::Instant;
use uuid::Uuid;

use super::pages::found_with;
use super::side::Places;
use super::talks::Talks;
use super::{Playing, Table, TableError, unix_now};
use crate::room::protocol::{
    Channel, Chat, ChatMessage, ChatRules, EDITABLE, Neighbours, OpenChannel, Outgoing, OwnPage,
    PersonId, Reacted, Reaction, ReadBy, RoomMessage, Says, Words, Writer,
};
use crate::room::store::chat::{Mark, Message, Reader};
use crate::room::words::{self, ListedSites};
use crate::safety::{Decision, Person, Question};

/// Someone can send this many messages at once, and then one each [`PACE`].
const BURST: u32 = 6;
const PACE: Duration = Duration::from_secs(2);

/// What a room knows of its chat, besides the messages.
#[derive(Debug, Default)]
pub(super) struct Talk {
    /// The sites whose links always work.
    listed: ListedSites,
    /// What whoever runs the room chose.
    pub(super) rules: ChatRules,
    /// When each person last wrote where other players read.
    pub(super) wrote: BTreeMap<PersonId, Instant>,
    /// When each player last whispered to another.
    pub(super) noticed: BTreeMap<(SeatId, SeatId), Instant>,
    /// Who the Narrator has stopped writing where other players read.
    pub(super) muted: BTreeSet<PersonId>,
    /// The messages moderators have taken down.
    taken: BTreeSet<Uuid>,
    /// The game's channels, and how many batches it had when they were worked out.
    channels: Option<(usize, Vec<GameChannel>)>,
    /// A game's id, and the roles it could have.
    roles: Option<(String, Vec<Name>)>,
    /// Who's in which side room.
    pub(super) side: Places,
    /// The Narrator's private talks with several players.
    pub(super) private: Talks,
    /// When each person's messages will have been paid for, at one each [`PACE`].
    paid: BTreeMap<PersonId, Instant>,
}

/// What a connection was last told of the chat, besides messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Told {
    game: Option<i32>,
    channels: Vec<OpenChannel>,
    muted: Vec<PersonId>,
    silenced: bool,
    rules: ChatRules,
    claims: Vec<Name>,
    pages: Vec<OwnPage>,
}

impl Talk {
    pub(super) fn new(
        listed: ListedSites,
        rules: ChatRules,
        muted: BTreeSet<PersonId>,
        taken: BTreeSet<Uuid>,
    ) -> Self {
        Self {
            listed,
            rules,
            muted,
            taken,
            ..Self::default()
        }
    }

    /// Takes in which messages moderators have taken down now. Returns whether that's changed.
    pub(super) fn now_taken(&mut self, taken: BTreeSet<Uuid>) -> bool {
        let changed = self.taken != taken;
        self.taken = taken;
        changed
    }

    /// Counts one more message from someone, unless they've sent too many lately.
    pub(super) fn spend(&mut self, from: PersonId, now: Instant) -> bool {
        let paid = self.paid.get(&from).map_or(now, |paid| (*paid).max(now));
        if paid - now > PACE * (BURST - 1) {
            return false;
        }
        self.paid.insert(from, paid + PACE);
        true
    }

    /// Whether slow mode has someone wait before they write again.
    pub(super) fn waits(&self, from: PersonId, now: Instant) -> bool {
        let wait = self.rules.slow.map(|s| Duration::from_secs(s.into()));
        let last = self.wrote.get(&from);
        wait.zip(last)
            .is_some_and(|(wait, last)| now < *last + wait)
    }

    /// Whether a channel is side rooms or whispers, in the game being played.
    fn is_private(&self, channel: &Channel) -> bool {
        let known = self.channels.iter().flat_map(|(_, known)| known);
        let mut theirs = known.filter(|c| Some(&c.id) == channel.id.as_ref());
        theirs.any(|c| c.rooms.is_some() || c.whispers.is_some())
    }

    /// The channels of a game as it stands.
    pub(super) fn of_game(&mut self, playing: &Playing) -> Result<&[GameChannel], BoardError> {
        let batches = playing.board.saved().batches().count();
        let known = self.channels.take().filter(|(at, _)| *at == batches);
        let now = match known {
            Some(now) => now,
            None => (batches, playing.board.channels()?),
        };
        Ok(&self.channels.insert(now).1)
    }
}

impl Table {
    /// Whether a message can be sent in the room's own channel: in the lobby, and once a game is over.
    fn is_open_talk(&self) -> bool {
        self.playing.as_ref().is_none_or(|p| p.ended)
    }

    /// The game whose channels there are now.
    pub(super) fn game_now(&self) -> Option<i32> {
        self.playing.as_ref().map(|p| p.number)
    }

    /// The channels someone can read now, and where they can write.
    pub(super) fn channels_for(
        &mut self,
        person: PersonId,
    ) -> Result<Vec<OpenChannel>, TableError> {
        let narrator = self.is_narrator(person);
        let quiet = self.talk.muted.contains(&person);
        let silenced = self.moderated.is_silenced(person);
        let seat = self.seat_held(person);
        let mut found = vec![OpenChannel {
            channel: Channel::default(),
            read_by: ReadBy::Everyone,
            write: self.is_open_talk() && !quiet && !silenced && !self.is_watching(person),
            unnamed: false,
            neighbours: None,
            overheard: false,
            deaf: false,
            on: None,
        }];
        let Some(playing) = &self.playing else {
            return Ok(found);
        };
        let on = !playing.ended && !silenced;
        let refusing = seat.map_or_default(|s| self.talk.side.now.refusing(s));
        let company = seat.is_some_and(|s| self.talk.side.now.with(s).len() > 1);
        let reads = self.private_talk().narrator_reads;
        let overheard = |c: &GameChannel| reads && (c.rooms.is_some() || c.whispers.is_some());
        for channel in self.talk.of_game(playing)? {
            let named = |line: Option<SeatId>| Channel {
                id: Some(channel.id.clone()),
                line,
                among: Vec::new(),
            };
            if narrator {
                let lines: Vec<Option<SeatId>> = if channel.private {
                    channel.members.iter().copied().map(Some).collect()
                } else {
                    vec![None]
                };
                let switchable = !channel.private && !playing.ended;
                found.extend(lines.into_iter().map(|line| OpenChannel {
                    channel: named(line),
                    read_by: read_by(channel),
                    write: on
                        && channel.on
                        && channel.rooms.is_none()
                        && channel.whispers.is_none(),
                    unnamed: false,
                    neighbours: None,
                    overheard: overheard(channel),
                    deaf: false,
                    on: switchable.then_some(channel.on),
                }));
                continue;
            }
            let seat = seat.filter(|seat| channel.members.contains(seat));
            if seat.is_none() && !channel.open {
                continue;
            }
            let writes = seat.is_some_and(|seat| channel.writers.contains(&seat));
            let neighbours = channel.whispers.as_ref().zip(seat).map(|(whispers, seat)| {
                let seats = whispers.neighbours.get(&seat).cloned().unwrap_or_default();
                let refusing = refusing.iter().copied().filter(|s| seats.contains(s));
                Neighbours {
                    refusing: refusing.collect(),
                    seats: seats.into_iter().collect(),
                }
            });
            found.push(OpenChannel {
                channel: named(seat.filter(|_| channel.private)),
                read_by: read_by(channel),
                // Someone who's muted can still talk to the Narrator.
                write: on
                    && writes
                    && (channel.private || !quiet)
                    && (channel.rooms.is_none() || company)
                    && neighbours.as_ref().is_none_or(|n| !n.seats.is_empty()),
                neighbours,
                overheard: overheard(channel),
                deaf: seat.is_some_and(|seat| channel.deaf.contains(&seat)),
                unnamed: seat.is_some_and(|seat| channel.anonymous.contains(&seat)),
                on: None,
            });
        }
        found.extend(self.talks_for(seat, narrator, on, quiet));
        Ok(found)
    }

    /// Who can read what `from` writes now in a channel, and whether the Narrator can't. `None` is everyone.
    /// Whispers are for whoever they're to.
    pub(super) fn readers_of(
        &mut self,
        from: PersonId,
        channel: &Channel,
    ) -> Result<(Option<BTreeSet<PersonId>>, bool), TableError> {
        let seat = self.seat_held(from);
        let runs = self.is_narrator(from);
        if !channel.among.is_empty() {
            let seats = channel.among.iter();
            let readers = seats.filter_map(|s| self.sitting(*s)).collect();
            return Ok((Some(readers), false));
        }
        let (Some(id), Some(playing)) = (&channel.id, &self.playing) else {
            return Ok((None, false));
        };
        let channels = self.talk.of_game(playing)?;
        let Some(found) = channels.iter().find(|c| c.id == *id) else {
            return Ok((Some(BTreeSet::new()), false));
        };
        // Whoever runs the game reaches everyone.
        let deaf = found.deaf.iter().filter(|_| !runs && !found.private);
        let deaf: BTreeSet<PersonId> = deaf.filter_map(|s| playing.holder(*s)).collect();
        if found.open {
            let everyone = self.members.iter().map(|m| m.id);
            let readers = everyone.filter(|p| *p == from || !deaf.contains(p));
            return Ok(((!deaf.is_empty()).then(|| readers.collect()), false));
        }
        if found.rooms.is_some() {
            let seats = seat.map_or(&[][..], |s| self.talk.side.now.with(s)).iter();
            let readers = seats.filter_map(|s| playing.holder(*s));
            let readers = readers
                .filter(|p| *p == from || !deaf.contains(p))
                .collect();
            return Ok((Some(readers), !self.private_talk().narrator_reads));
        }
        let members = found.members.iter().copied();
        let seats = members.filter(|seat| !found.private || channel.line == Some(*seat));
        let readers = seats.filter_map(|s| playing.holder(s));
        let readers = readers
            .filter(|p| *p == from || !deaf.contains(p))
            .collect();
        Ok((Some(readers), false))
    }

    /// Who can't hear or read anything other players say for now.
    pub(super) fn deaf(&mut self) -> Result<BTreeSet<PersonId>, TableError> {
        let Some(playing) = self.playing.as_ref().filter(|p| !p.ended) else {
            return Ok(BTreeSet::new());
        };
        let channels = self.talk.of_game(playing)?.iter();
        let seats: BTreeSet<SeatId> = channels.flat_map(|c| c.deaf.iter().copied()).collect();
        Ok(seats
            .into_iter()
            .filter_map(|s| playing.holder(s))
            .collect())
    }

    fn muted_for(&self, person: PersonId) -> Vec<PersonId> {
        let told = |m: &PersonId| self.is_narrator(person) || *m == person;
        self.talk.muted.iter().copied().filter(told).collect()
    }

    pub(super) fn reader(&self, person: PersonId) -> Reader {
        if self.is_narrator(person) {
            Reader::Narrator
        } else {
            Reader::Person(person)
        }
    }

    /// The roles someone can say they have: any the game could, while they've a seat in it.
    pub(super) fn claims_for(&mut self, person: PersonId) -> Result<Vec<Name>, TableError> {
        let seated = self.seat_held(person).is_some();
        let Some(playing) = self.playing.as_ref().filter(|p| seated && !p.ended) else {
            return Ok(Vec::new());
        };
        let game = playing.board.game();
        let known = self.talk.roles.take().filter(|(of, _)| of == game);
        let known = match known {
            Some(known) => known,
            None => (game.to_owned(), playing.board.roles()?),
        };
        Ok(self.talk.roles.insert(known).1.clone())
    }

    /// Tells everyone where they can read and write, if that's changed for them. A connection that
    /// hasn't been told, or is in another game now, is sent the latest messages too.
    ///
    /// A room that relays an in-person game has no chat: its players are together.
    pub(super) async fn tell_chat(&mut self) -> Result<(), TableError> {
        if self.relayed.is_some() {
            return Ok(());
        }
        self.read_talks().await?;
        self.find_wills().await?;
        for (connection, person) in self.everyone() {
            let now = Told {
                game: self.game_now(),
                channels: self.channels_for(person)?,
                muted: self.muted_for(person),
                silenced: self.moderated.is_silenced(person),
                rules: self.talk.rules,
                claims: self.claims_for(person)?,
                pages: self.pages_for(person)?,
            };
            let Some(open) = self.connections.get_mut(&connection) else {
                continue;
            };
            let was = open.chat.replace(now.clone());
            if was.as_ref() == Some(&now) {
                continue;
            }
            let Told {
                game,
                channels,
                muted,
                silenced,
                rules,
                claims,
                pages,
            } = now;
            let message = if was.is_some_and(|was| was.game == game) {
                RoomMessage::Channels {
                    channels,
                    muted,
                    silenced,
                    rules,
                    claims,
                    pages,
                }
            } else {
                let (messages, more) = self.store.latest(self.reader(person), game).await?;
                let messages = messages.iter().map(|m| self.shown(m, person)).collect();
                RoomMessage::Chat(Chat {
                    channels,
                    muted,
                    silenced,
                    rules,
                    always_filtered: self.always_filtered(),
                    claims,
                    pages,
                    messages,
                    more,
                })
            };
            self.send(connection, &Outgoing::Room(message))?;
        }
        Ok(())
    }

    /// Has everyone sent the whole chat again, because what someone is called has changed.
    pub(super) fn forget_chat(&mut self) {
        for connection in self.connections.values_mut() {
            connection.chat = None;
        }
    }

    /// A message as someone who can read it sees it.
    pub(super) fn shown(&self, message: &Message, to: PersonId) -> ChatMessage {
        let yours = message.person == to;
        let named = !message.unnamed || yours || self.is_narrator(to);
        let writer = || Writer {
            person: message.person,
            name: self.called(message.person),
            seat: message.seat,
            narrator: message.narrator,
        };
        ChatMessage {
            id: message.id,
            channel: message.channel.clone(),
            from: named.then(writer),
            yours,
            with: self.company(message, to),
            found: message
                .found
                .map(|found| found_with(found, self.is_narrator(to))),
            at: message.at,
            edited: !message.earlier_words.is_empty(),
            editable: editable(message, unix_now()).filter(|_| yours),
            says: match message.removed {
                Some(by) => Says::Removed(by),
                None => Says::Words {
                    links: self.links_in(&message.words),
                    words: Words(message.words.clone()),
                    claim: message.claim.clone(),
                },
            },
            reactions: self.reactions_shown(message, to),
        }
    }

    /// What someone is called now, unless they've left.
    fn called(&self, person: PersonId) -> Option<String> {
        let who = self.members.iter().find(|m| m.id == person);
        who.map(|m| m.intro.name.clone())
    }

    /// What the others who were in a side room when a message was sent there are called.
    ///
    /// Whoever a whisper is to is named to its writer even if the two are kept apart.
    fn company(&self, message: &Message, to: PersonId) -> Vec<String> {
        // Whoever isn't one of them is a Narrator the game lets read it.
        let outside = message.readers.as_ref().is_some_and(|r| !r.contains(&to));
        let told = message.person == to || outside;
        if let Some(seat) = message.whispered_to.filter(|_| told) {
            let whom = self.sitting(seat).and_then(|p| self.called(p));
            return whom.into_iter().collect();
        }
        let private = message.sealed || self.talk.is_private(&message.channel);
        let readers = message.readers.iter().filter(|_| private).flatten();
        let others = readers.filter(|p| **p != to && !(outside && **p == message.person));
        others.filter_map(|p| self.called(*p)).collect()
    }

    /// The reactions to a message as someone who can read it sees them. One that's been taken down has none.
    pub(super) fn reactions_shown(&self, message: &Message, to: PersonId) -> Vec<Reacted> {
        if message.removed.is_some() {
            return Vec::new();
        }
        let named = |mark: &&Mark| mark.person != to && (!mark.unnamed || self.is_narrator(to));
        let called = |mark: &Mark| self.called(mark.person);
        let shown = Reaction::ALL.into_iter().filter_map(|reaction| {
            let marks = message.reactions.iter().filter(|m| m.reaction == reaction);
            let marks: Vec<&Mark> = marks.collect();
            let count = u16::try_from(marks.len()).ok().filter(|n| *n > 0)?;
            Some(Reacted {
                reaction,
                count,
                yours: marks.iter().any(|m| m.person == to),
                names: marks
                    .iter()
                    .copied()
                    .filter(named)
                    .filter_map(called)
                    .collect(),
            })
        });
        shown.collect()
    }

    /// The links in a message that work for whoever reads it here.
    fn links_in(&self, said: &str) -> Vec<String> {
        let rules = self.rules.last_read();
        // Whether a link works turns on who the room is for, and not on who wrote it.
        let Some(anyone) = self.members.first().map(|m| Person::guest(m.age)) else {
            return Vec::new();
        };
        words::links(said, &self.talk.listed, |listed| {
            let audience = self.audience;
            let question = Question::PostLink { audience, listed };
            rules.decide(anyone, question) == Decision::Allow
        })
    }

    /// Everyone connected who can read a message.
    pub(super) fn readers_here(&self, message: &Message) -> Vec<(u64, PersonId)> {
        let mut here = self.everyone();
        here.retain(|(_, person)| {
            let readers = message.readers.as_ref();
            let narrates = !message.sealed && self.is_narrator(*person);
            narrates || readers.is_none_or(|r| r.contains(person))
        });
        here
    }
}

/// Who reads what's written in a channel.
const fn read_by(channel: &GameChannel) -> ReadBy {
    if channel.rooms.is_some() {
        ReadBy::SideRoom
    } else if channel.whispers.is_some() {
        ReadBy::Whisper
    } else if channel.open {
        ReadBy::Everyone
    } else {
        ReadBy::Members
    }
}

/// How many more seconds a message can be changed for, if it can.
pub(super) fn editable(message: &Message, now: u32) -> Option<u16> {
    let age = u16::try_from(now.saturating_sub(message.at)).ok()?;
    let left = EDITABLE.checked_sub(age).filter(|left| *left > 0);
    // A will says what it did when it was found.
    left.filter(|_| message.removed.is_none() && message.found.is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_few_messages_can_go_at_once_and_then_one_at_a_time() {
        let mut talk = Talk::default();
        let start = Instant::now();
        let ana = PersonId(1);
        for _ in 0..BURST {
            assert!(talk.spend(ana, start));
        }
        assert!(!talk.spend(ana, start));
        assert!(talk.spend(PersonId(2), start), "each person has their own");
        assert!(!talk.spend(ana, start + PACE - Duration::from_millis(1)));
        assert!(talk.spend(ana, start + PACE));
        assert!(!talk.spend(ana, start + PACE));
        // Waiting longer never earns more than a burst.
        let later = start + PACE * 100;
        let sent = (0..20).filter(|_| talk.spend(ana, later)).count();
        assert_eq!(sent, BURST as usize);
    }

    #[test]
    fn slow_mode_has_each_person_wait_from_when_they_last_wrote() {
        let start = Instant::now();
        let (ana, ben) = (PersonId(1), PersonId(2));
        let mut talk = Talk::default();
        talk.wrote.insert(ana, start);
        assert!(!talk.waits(ana, start), "it's off until it's chosen");
        talk.rules.slow = Some(30);
        let after = |seconds| start + Duration::from_secs(seconds);
        assert!(talk.waits(ana, after(29)));
        assert!(!talk.waits(ana, after(30)));
        assert!(!talk.waits(ben, after(1)), "nobody waits for anyone else");
    }
}
