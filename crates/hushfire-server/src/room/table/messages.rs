//! Writing in the room's chat ([ADR 0064](../../../../../docs/adr/0064-chat-in-rooms.md)), and what's done with
//! a message once it's written: changing it, taking it down and reactions.
//!
//! Visibility: who can read a message is settled when it's sent, and whatever is done with it later is told
//! only to them. Writing where someone can't is refused as if the channel weren't there.

use std::collections::BTreeSet;
use std::time::Duration;

use hushfire_engine::id::{Name, SeatId};
use tokio::time::Instant;
use uuid::Uuid;

use super::chat::editable;
use super::{Table, TableError, unix_now};
use crate::names::Verdict;
use crate::room::protocol::{
    Channel, ChatRules, OpenChannel, Outgoing, PersonId, Reaction, RemovedBy, Reported,
    RoomMessage, RoomRequest, SLOWEST, SayRefused, Words,
};
use crate::room::store::chat::{Mark, Message};
use crate::room::words;
use crate::safety::Audience;

/// How long two players go on whispering before the table is told again.
const NOTICE_AGAIN: Duration = Duration::from_mins(1);

/// Something someone would like to say.
struct Said<'a> {
    channel: Channel,
    words: &'a Words,
    claim: Option<Name>,
    /// Who it's to, for a whisper.
    to: Option<SeatId>,
}

impl Table {
    /// Something asked of the chat.
    pub(super) async fn chat(
        &mut self,
        connection: u64,
        from: PersonId,
        request: RoomRequest,
    ) -> Result<(), TableError> {
        match request {
            RoomRequest::Say {
                reference,
                channel,
                words,
                claim,
                to,
            } => {
                let said = Said {
                    channel,
                    words: &words,
                    claim,
                    to,
                };
                self.say(connection, reference, from, said).await
            }
            RoomRequest::Keep {
                reference,
                page,
                words,
            } => {
                self.keep_page(connection, reference, from, (page, words))
                    .await
            }
            RoomRequest::Unsay { message } => self.unsay(from, message).await,
            RoomRequest::Edit {
                reference,
                message,
                words,
            } => {
                self.edit(connection, reference, from, message, &words)
                    .await
            }
            RoomRequest::React {
                message,
                reaction,
                on,
            } => self.react(from, message, reaction, on).await,
            RoomRequest::Earlier { channel, before } => {
                self.earlier(connection, from, channel, before).await
            }
            RoomRequest::Mute { about, muted } => self.mute(from, about, muted).await,
            RoomRequest::SetChatRules(rules) => self.set_chat_rules(from, rules).await,
            RoomRequest::ReportMessage {
                reference,
                message,
                category,
                words,
            } => {
                self.report_message(connection, reference, from, message, category, words)
                    .await
            }
            _ => Ok(()),
        }
    }

    /// Sends a message to whoever can read it, and tells the connection it came from what became of it.
    async fn say(
        &mut self,
        connection: u64,
        reference: u32,
        from: PersonId,
        said: Said<'_>,
    ) -> Result<(), TableError> {
        let refused = match self.sayable(from, said).await? {
            Err(refused) => Some(refused),
            Ok(message) => {
                let account = self.members.iter().find(|m| m.id == from);
                let account = account.and_then(|m| m.account);
                match self.store.say(&message, account).await {
                    Ok(_) => {
                        self.deliver(&message)?;
                        self.notice(&message)?;
                        None
                    }
                    Err(error) => {
                        tracing::error!(%error, "a message couldn't be kept");
                        Some(SayRefused::Unavailable)
                    }
                }
            }
        };
        let answer = RoomMessage::Sent { reference, refused };
        self.send(connection, &Outgoing::Room(answer))
    }

    /// Sends a new message to everyone here who can read it.
    pub(super) fn deliver(&mut self, message: &Message) -> Result<(), TableError> {
        for (theirs, person) in self.readers_here(message) {
            let shown = self.shown(message, person);
            self.send(theirs, &Outgoing::Room(RoomMessage::Message(shown)))?;
        }
        Ok(())
    }

    /// Tells the table who is whispering to whom, if the game does, and not every time. Neither of the
    /// two is told: whoever was meant to hear it may have been kept from it.
    fn notice(&mut self, message: &Message) -> Result<(), TableError> {
        let (Some(from), Some(to), Some(playing)) =
            (message.seat, message.whispered_to, &self.playing)
        else {
            return Ok(());
        };
        let channels = self.talk.of_game(playing)?.iter();
        let mut whispers = channels.filter_map(|c| c.whispers.as_ref());
        if !whispers.any(|w| w.noticed) {
            return Ok(());
        }
        let now = Instant::now();
        let last = self.talk.noticed.insert((from, to), now);
        if last.is_some_and(|last| now < last + NOTICE_AGAIN) {
            return Ok(());
        }
        let two = [Some(message.person), self.sitting(to)];
        for (connection, person) in self.everyone() {
            if !two.contains(&Some(person)) {
                let told = RoomMessage::Whispering { from, to };
                self.send(connection, &Outgoing::Room(told))?;
            }
        }
        Ok(())
    }

    /// Who hears a whisper, unless it can't be to them now. Someone the rules keep apart from its writer,
    /// or who has turned them down, doesn't, and nobody is told.
    async fn whispered(
        &mut self,
        from: PersonId,
        here: &OpenChannel,
        to: Option<SeatId>,
    ) -> Result<Option<BTreeSet<PersonId>>, TableError> {
        let next_to = |s: &SeatId| {
            here.neighbours
                .as_ref()
                .is_some_and(|n| n.seats.contains(s))
        };
        let Some(to) = to.filter(next_to) else {
            return Ok(None);
        };
        let apart = self.kept_apart(from, &[to].into()).await?;
        let deaf = self.deaf()?;
        let heard = self
            .sitting(to)
            .filter(|p| apart.is_empty() && !deaf.contains(p));
        Ok(Some(heard.into_iter().chain([from]).collect()))
    }

    async fn sayable(
        &mut self,
        from: PersonId,
        said: Said<'_>,
    ) -> Result<Result<Message, SayRefused>, TableError> {
        let Said {
            channel,
            words,
            claim,
            to,
        } = said;
        let here = match self.writable(from, &channel)? {
            Ok(here) => here,
            Err(refused) => return Ok(Err(refused)),
        };
        if let Some(role) = &claim
            && !self.claims_for(from)?.contains(role)
        {
            return Ok(Err(SayRefused::Closed));
        }
        let words = match self.allowed(words) {
            Ok(words) => words,
            // A claim says enough without any.
            Err(SayRefused::NoWords) if claim.is_some() && words.0.trim().is_empty() => {
                String::new()
            }
            Err(refused) => return Ok(Err(refused)),
        };
        let now = Instant::now();
        // Whoever runs the room never waits, and nobody waits to write to the Narrator.
        let slow = !self.runs_room(from) && channel.line.is_none();
        if slow && self.talk.waits(from, now) {
            return Ok(Err(SayRefused::SlowMode));
        }
        if !self.talk.spend(from, now) {
            return Ok(Err(SayRefused::TooFast));
        }
        if slow {
            self.talk.wrote.insert(from, now);
        }
        let (readers, sealed) = if here.neighbours.is_some() {
            match self.whispered(from, &here, to).await? {
                Some(readers) => (Some(readers), !self.private_talk().narrator_reads),
                None => return Ok(Err(SayRefused::Closed)),
            }
        } else {
            self.readers_of(from, &channel)?
        };
        Ok(Ok(Message {
            id: Uuid::new_v4(),
            game: self.game_now().filter(|_| channel.is_of_game()),
            readers,
            sealed,
            whispered_to: to.filter(|_| here.neighbours.is_some()),
            found: None,
            channel,
            person: from,
            seat: self.seat_held(from),
            unnamed: here.unnamed,
            narrator: self.is_narrator(from),
            words,
            earlier_words: Vec::new(),
            claim,
            at: unix_now(),
            removed: None,
            reactions: Vec::new(),
        }))
    }

    /// The channel, if someone can write in it now.
    fn writable(
        &mut self,
        from: PersonId,
        channel: &Channel,
    ) -> Result<Result<OpenChannel, SayRefused>, TableError> {
        let theirs = if self.relayed.is_some() {
            None
        } else {
            let mut channels = self.channels_for(from)?.into_iter();
            channels.find(|c| c.channel == *channel)
        };
        let Some(here) = theirs else {
            return Ok(Err(SayRefused::Closed));
        };
        if !here.write {
            let muted = self.talk.muted.contains(&from);
            return Ok(Err(if self.moderated.is_silenced(from) {
                SayRefused::Silenced
            } else if muted {
                SayRefused::Muted
            } else {
                SayRefused::Closed
            }));
        }
        Ok(Ok(here))
    }

    /// What someone writes as it's kept, if it can be said here.
    pub(super) fn allowed(&self, words: &Words) -> Result<String, SayRefused> {
        let words = words::check(&words.0)?;
        let rules = self.rules.last_read().name_rules(self.audience);
        let checked = self.always_filtered() || self.talk.rules.filter;
        if checked && self.names.text(&words, rules) == Verdict::Block {
            return Err(SayRefused::BlockedWord);
        }
        Ok(words)
    }

    /// Whether messages here are checked whatever is chosen, because minors can join.
    pub(super) fn always_filtered(&self) -> bool {
        self.audience != Audience::AdultsOnly
    }

    /// Whether someone is the Narrator, helps them, or hosts a game the rules run.
    fn runs_room(&self, person: PersonId) -> bool {
        self.is_narrator(person) || self.is_lead(person)
    }

    /// Changes the rules for the chat, for the Narrator or the host. Everyone is told.
    async fn set_chat_rules(&mut self, from: PersonId, rules: ChatRules) -> Result<(), TableError> {
        let slow = rules.slow.is_none_or(|s| (1..=SLOWEST).contains(&s));
        if !self.is_lead(from) || !slow || rules == self.talk.rules {
            return Ok(());
        }
        self.store.set_chat_rules(rules).await?;
        self.talk.rules = rules;
        Ok(())
    }

    /// Changes what a message says, and tells everyone who could read it.
    async fn edit(
        &mut self,
        connection: u64,
        reference: u32,
        from: PersonId,
        message: Uuid,
        words: &Words,
    ) -> Result<(), TableError> {
        let refused = match self.editing(from, message, words).await? {
            Err(refused) => Some(refused),
            Ok(message) => {
                for (theirs, person) in self.readers_here(&message) {
                    let shown = self.shown(&message, person);
                    self.send(theirs, &Outgoing::Room(RoomMessage::Edited(shown)))?;
                }
                None
            }
        };
        let answer = RoomMessage::Sent { reference, refused };
        self.send(connection, &Outgoing::Room(answer))
    }

    /// Marks a message with a reaction, or takes theirs back, and tells everyone who could read it.
    async fn react(
        &mut self,
        from: PersonId,
        message: Uuid,
        reaction: Reaction,
        on: bool,
    ) -> Result<(), TableError> {
        let Some(mut message) = self.store.readable(self.reader(from), message).await? else {
            return Ok(());
        };
        let mine = |m: &Mark| m.person == from && m.reaction == reaction;
        if message.reactions.iter().any(mine) == on {
            return Ok(());
        }
        // A reaction says something too, so it needs what writing there does.
        let Ok(here) = self.still_writable(from, &message)? else {
            return Ok(());
        };
        if !self.talk.spend(from, Instant::now()) {
            return Ok(());
        }
        let mark = Mark {
            person: from,
            reaction,
            unnamed: here.unnamed,
        };
        self.store.react(message.id, mark, on).await?;
        if on {
            message.reactions.push(mark);
            message.reactions.sort_by_key(|m| m.person);
        } else {
            message.reactions.retain(|m| !mine(m));
        }
        for (theirs, person) in self.readers_here(&message) {
            let told = RoomMessage::Reacted {
                message: message.id,
                reactions: self.reactions_shown(&message, person),
            };
            self.send(theirs, &Outgoing::Room(told))?;
        }
        Ok(())
    }

    /// The channel a message is in, if someone could write there again now to the same people. Someone who's
    /// left the channel since would be told something new.
    fn still_writable(
        &mut self,
        from: PersonId,
        message: &Message,
    ) -> Result<Result<OpenChannel, SayRefused>, TableError> {
        let here = match self.writable(from, &message.channel)? {
            Ok(here) => here,
            Err(refused) => return Ok(Err(refused)),
        };
        let game = self.game_now().filter(|_| message.channel.is_of_game());
        if let Some(to) = message.whispered_to {
            // The two of them, while they still sit next to each other.
            let other = if message.person == from {
                Some(to)
            } else {
                message.seat
            };
            let next_to = here.neighbours.as_ref().map(|n| &n.seats);
            let still = next_to.zip(other).is_some_and(|(n, s)| n.contains(&s));
            return Ok(if message.game == game && still {
                Ok(here)
            } else {
                Err(SayRefused::Closed)
            });
        }
        if message.game != game || self.readers_of(from, &message.channel)?.0 != message.readers {
            return Ok(Err(SayRefused::Closed));
        }
        Ok(Ok(here))
    }

    /// Keeps a message's new words, if it can still be changed, and returns it with them.
    async fn editing(
        &mut self,
        from: PersonId,
        message: Uuid,
        words: &Words,
    ) -> Result<Result<Message, SayRefused>, TableError> {
        let Some(mut message) = self.store.written_by(from, message).await? else {
            return Ok(Err(SayRefused::Closed));
        };
        if let Err(refused) = self.still_writable(from, &message)? {
            return Ok(Err(refused));
        }
        if editable(&message, unix_now()).is_none() {
            return Ok(Err(SayRefused::TooLate));
        }
        let words = match self.allowed(words) {
            Ok(words) => words,
            Err(refused) => return Ok(Err(refused)),
        };
        if words == message.words {
            return Ok(Ok(message));
        }
        if !self.talk.spend(from, Instant::now()) {
            return Ok(Err(SayRefused::TooFast));
        }
        if !self.store.edit(message.id, &words).await? {
            return Ok(Err(SayRefused::Closed));
        }
        let before = std::mem::replace(&mut message.words, words);
        message.earlier_words.push(before);
        Ok(Ok(message))
    }

    /// Takes a message down, for whoever wrote it or the Narrator. Everyone who could read it is told.
    async fn unsay(&mut self, from: PersonId, message: Uuid) -> Result<(), TableError> {
        // The Narrator's own is theirs as its writer, which reads the same.
        let by = if self.is_narrator(from) {
            RemovedBy::Narrator
        } else {
            RemovedBy::Writer
        };
        let Some(gone) = self.store.unsay(message, from, by).await? else {
            return Ok(());
        };
        let told = Outgoing::Room(RoomMessage::Unsaid { message, by });
        for (connection, _) in self.readers_here(&gone) {
            self.send(connection, &told)?;
        }
        Ok(())
    }

    /// Sends the messages before one, in the same channel.
    async fn earlier(
        &mut self,
        connection: u64,
        from: PersonId,
        channel: Channel,
        before: Uuid,
    ) -> Result<(), TableError> {
        if self.relayed.is_some() {
            return Ok(());
        }
        let (reader, game) = (self.reader(from), self.game_now());
        let (found, more) = self.store.before(reader, game, &channel, before).await?;
        let earlier = RoomMessage::Earlier {
            channel,
            messages: found.iter().map(|m| self.shown(m, from)).collect(),
            more: !more.is_empty(),
        };
        self.send(connection, &Outgoing::Room(earlier))
    }

    /// The Narrator stops someone writing where other players read, or lets them again. They and the
    /// Narrator are told, and nobody else.
    async fn mute(
        &mut self,
        from: PersonId,
        about: Reported,
        muted: bool,
    ) -> Result<(), TableError> {
        let whom = match about {
            Reported::Person(person) => Some(person),
            Reported::Seat(seat) => self.sitting(seat),
        };
        let find = |id| self.members.iter().find(|m| m.id == id);
        let whom = whom.and_then(find).filter(|m| !m.runs());
        let (Some(by), Some(member), true) = (find(from), whom, self.is_narrator(from)) else {
            return Ok(());
        };
        let whom = member.id;
        if self.talk.muted.contains(&whom) == muted {
            return Ok(());
        }
        let (by, member) = (by.someone(), member.someone());
        self.store.mute(whom, muted, by, member).await?;
        if muted {
            self.talk.muted.insert(whom);
        } else {
            self.talk.muted.remove(&whom);
        }
        Ok(())
    }
}
