//! People coming and going: joining, connecting, leaving, and who may be in the room.

use std::collections::BTreeSet;

use axum::extract::ws::Utf8Bytes;
use hushfire_board::Wish;
use hushfire_engine::id::SeatId;
use hushfire_engine::screen::message::{Place, ToScreen};
use hushfire_engine::visibility::Viewer;
use tokio::sync::{mpsc, oneshot};
use tokio::time::Instant;
use uuid::Uuid;

use crate::listings::MOST_STANDBY;
use crate::names::store::Asking;
use crate::room::identity::{Credential, KeyHash};
use crate::room::protocol::{
    Closed, Introduction, JoinError, Outgoing, PersonId, Reported, RoomMessage,
};
use crate::room::store::{Member, Part};
use crate::room::{MAX_CONNECTIONS, SeatRefused, barred, socket};
use crate::safety::{Age, Audience, Person, Refusal};

use super::moderated::closed_for;
use super::{Connection, Presence, Table, TableError};

impl Table {
    pub(super) async fn join(
        &mut self,
        intro: Introduction,
        key: KeyHash,
        who: Person,
        account: Option<Uuid>,
        part: Part,
    ) -> Result<Result<(), JoinError>, TableError> {
        if self.rules.is_for_members() {
            // What a space tightens isn't read with the instance's rules.
            self.rules.read().await?;
        }
        let Some(comes) = self.rules.comes_as(account).await? else {
            return Ok(Err(if self.rules.is_among_strangers() {
                JoinError::NoSeat
            } else {
                JoinError::MembersOnly
            }));
        };
        let part = if part == Part::Player { comes } else { part };
        if part != Part::Watcher {
            self.rules.came(account).await?;
        }
        if self.rules.is_anothers_name(&intro.name, account).await? {
            return Ok(Err(JoinError::NameInSpace));
        }
        self.enter(intro, key, who, account, part).await
    }

    /// Lets someone into the room, if its rules and the people in it do. Whether they're a member of the
    /// space it's in is for whoever calls this to check.
    pub(super) async fn enter(
        &mut self,
        intro: Introduction,
        key: KeyHash,
        who: Person,
        account: Option<Uuid>,
        part: Part,
    ) -> Result<Result<(), JoinError>, TableError> {
        if let Err(refusal) = self.rules.last_read().enter_place(who, self.audience) {
            return Ok(Err(barred(refusal)));
        }
        if account.is_some() && self.members.iter().any(|m| m.account == account) {
            return Ok(Err(JoinError::AlreadyHere));
        }
        if self.locked.is_some() {
            return Ok(Err(JoinError::Locked));
        }
        let watches = part == Part::Watcher;
        if watches && let Some(refused) = self.cant_watch() {
            return Ok(Err(refused));
        }
        if !watches && self.is_full(part) {
            return Ok(Err(JoinError::Full));
        }
        if self.is_taken(&intro.name, None, part) {
            return Ok(Err(JoinError::NameTaken));
        }
        let asking = Asking {
            intro: &intro,
            rules: self.rules.last_read().name_rules(self.audience),
            narrator: false,
            account,
            not: None,
        };
        let flagged = match self.store.check_name(&self.names, asking).await? {
            Ok(flagged) => flagged,
            Err(refused) => return Ok(Err(refused)),
        };
        // Last, so a refusal anyone would get is never mistaken for this one, or shows it.
        if let Some(account) = account
            && !self.may_share(account, who).await?
        {
            return Ok(Err(barred(Refusal::Private)));
        }
        // Reports and actions name a guest by their number, so nobody ever gets one that was
        // someone else's.
        let Some(id) = self.last_person.checked_add(1) else {
            return Ok(Err(JoinError::Full));
        };
        let age = who.age;
        let (picture, photo) = self.store.pictures_of(account).await?;
        let member = Member {
            id: PersonId(id),
            key,
            intro,
            picture,
            photo,
            age,
            country: who.country,
            part,
            account,
            wish: Wish::default(),
        };
        self.store.add(&member, self.members.len() + 1).await?;
        let game = self.playing.as_ref().map(|p| p.number);
        self.store.flag(game, member.someone(), flagged).await;
        self.last_person = id;
        let presence = Presence {
            shown: false,
            gone: None,
        };
        self.presence.insert(member.id, presence);
        // Whoever stands by comes after everyone who plays, and whoever watches after them.
        let before = self.members.iter().filter(|m| m.part <= part);
        let at = before.count();
        self.members.insert(at, member);
        if account.is_some() {
            // A moderator may have taken the account out of this room before.
            self.refresh().await?;
        }
        self.tell_lobby()?;
        self.tell_room()?;
        Ok(Ok(()))
    }

    pub(super) async fn connect(
        &mut self,
        who: &Credential,
        watches: bool,
        have: Option<Place>,
        outbox: mpsc::Sender<Utf8Bytes>,
        reply: oneshot::Sender<Result<(u64, usize), Box<RoomMessage>>>,
    ) -> Result<(), TableError> {
        self.refresh_if_stale().await?;
        let by_this_link = |m: &&Member| who.proves(m) && (m.part == Part::Watcher) == watches;
        let Some(member) = self.members.iter().find(by_this_link) else {
            let _ = reply.send(Err(Box::new(RoomMessage::closed(Closed::NotFound))));
            return Ok(());
        };
        if let Some(why) = self.moderated.out(member.id) {
            let _ = reply.send(Err(Box::new(closed_for(why.clone()))));
            return Ok(());
        }
        // The rules may have changed since they joined. A game under way keeps its audience until
        // it ends, so only the lobby checks again: back in the lobby, `turn_away_barred` sends
        // them off, and `start` doesn't seat them. Nobody else is told: to them, this person just
        // hasn't come back.
        // A room for teens only can't wait for that.
        let refused = if self.is_playing() {
            self.is_shut_out(member).await?
        } else {
            !self.lets_in(member).await?
        };
        if refused {
            let _ = reply.send(Err(Box::new(RoomMessage::closed(Closed::Refused))));
            return Ok(());
        }
        let person = member.id;
        let connection = self.next_connection;
        let board = self.relayed.is_some() && member.runs();
        let longest = if board {
            socket::MAX_BOARD_MESSAGE_BYTES
        } else {
            socket::MAX_MESSAGE_BYTES
        };
        if reply.send(Ok((connection, longest))).is_err() {
            return Ok(());
        }
        self.next_connection += 1;
        let moderates = self.moderates(person).await?;
        if !self.is_simulated(person) {
            self.empty_since = None;
        }
        self.make_space(person)?;
        self.connections.insert(
            connection,
            Connection {
                person,
                outbox,
                sees: None,
                chat: None,
                side: None,
                watching: None,
                voice: None,
                discord: None,
                narrators: None,
                asks: None,
                offered: Vec::new(),
                moderates,
                begun: None,
            },
        );
        if let Some(presence) = self.presence.get_mut(&person) {
            presence.gone = None;
        }
        self.tell_warnings(connection, person)?;
        if self.locked.is_some() {
            let locked = RoomMessage::Locked { by: self.locked };
            self.send(connection, &Outgoing::Room(locked))?;
        }
        if self.relayed.is_some() {
            return self.relay_connected(connection, person, have);
        }
        if self.playing.is_none() {
            return self.tell_lobby();
        }
        if let Some(corrected) = self.playing.as_ref().and_then(|p| p.corrected.clone()) {
            let corrected = RoomMessage::Corrected(corrected);
            self.send(connection, &Outgoing::Room(corrected))?;
        }
        // Everyone else hears of it if it's news to them.
        self.tell_room()?;
        self.open_screen(connection, person, have)
    }

    /// Makes whoever has `key` an account's. Nobody is told: nothing about them that anyone sees
    /// has changed.
    ///
    /// Their age in the room is the younger of what they said when they joined and the account's,
    /// so signing up can't make anyone older here (ADR 0026).
    pub(super) async fn give_account(
        &mut self,
        key: &KeyHash,
        account: Uuid,
        age: Age,
    ) -> Result<Result<(), SeatRefused>, TableError> {
        let Some(at) = self.members.iter().position(|m| m.key == *key) else {
            return Ok(Err(SeatRefused::NotFound));
        };
        // An in-person game's Narrator is the board that holds the game, not a seat.
        if self.relayed.is_some() && self.members[at].runs() {
            return Ok(Err(SeatRefused::NotFound));
        }
        match self.members[at].account {
            Some(theirs) if theirs == account => return Ok(Ok(())),
            Some(_) => return Ok(Err(SeatRefused::SeatTaken)),
            None => {}
        }
        if self.members.iter().any(|m| m.account == Some(account)) {
            return Ok(Err(SeatRefused::AlreadySeated));
        }
        let member = &self.members[at];
        let (id, age) = (member.id, member.age.younger(age));
        if !self.may_share(account, Person::guest(age)).await? {
            return Ok(Err(SeatRefused::Private));
        }
        self.store.give_account(id, account, age).await?;
        let member = &mut self.members[at];
        member.account = Some(account);
        member.age = age;
        // As when the rules change: a game under way carries on, and the lobby checks again.
        if !self.is_playing() && !self.admits(&self.members[at]) {
            self.turn_away_barred().await?;
            self.tell_lobby()?;
        }
        // The account may have been taken out of this room before.
        self.refresh().await?;
        Ok(Ok(()))
    }

    /// Ends someone's oldest connections, if one more would be too many.
    fn make_space(&mut self, person: PersonId) -> Result<(), TableError> {
        let theirs = self.connections.iter().filter(|(_, c)| c.person == person);
        // Numbers go up, so the oldest come first.
        let theirs: Vec<u64> = theirs.map(|(id, _)| *id).collect();
        let reason = Closed::Elsewhere;
        for old in theirs.iter().rev().skip(MAX_CONNECTIONS - 1) {
            self.send(*old, &Outgoing::Room(RoomMessage::closed(reason)))?;
            // Dropping the outbox ends the connection, once this has been sent.
            self.connections.remove(old);
        }
        Ok(())
    }

    /// Sends one connection everything its screen needs to draw the game.
    pub(super) fn open_screen(
        &mut self,
        connection: u64,
        person: PersonId,
        have: Option<Place>,
    ) -> Result<(), TableError> {
        // The names come first, so the first view can be drawn with them.
        if let Some(room) = self.room_for(person) {
            self.send(connection, &Outgoing::Screen(ToScreen::Room(room)))?;
            let people = self.waiting_now(self.sees_photos(person));
            self.send(connection, &Outgoing::Room(RoomMessage::Waiting { people }))?;
        }
        let sees = self.sees(person);
        if let Some(open) = self.connections.get_mut(&connection) {
            open.sees = Some(sees);
        }
        match self.whole_view(sees, have)? {
            Some(view) => self.send(connection, &view),
            None => Ok(()),
        }
    }

    pub(super) fn gone(&mut self, connection: u64) -> Result<(), TableError> {
        let Some(Connection { person, .. }) = self.connections.remove(&connection) else {
            return Ok(());
        };
        self.relay_gone(connection)?;
        let now = Instant::now();
        if !self.has_people() {
            self.empty_since.get_or_insert(now);
        }
        if self.is_here(person) {
            return Ok(());
        }
        if let Some(presence) = self.presence.get_mut(&person) {
            presence.gone = Some(now);
        }
        self.tell_lobby()
    }

    pub(super) async fn remove(&mut self, person: PersonId) -> Result<(), TableError> {
        self.remove_because(person, Closed::Removed).await
    }

    pub(super) async fn remove_because(
        &mut self,
        person: PersonId,
        why: Closed,
    ) -> Result<(), TableError> {
        self.store.remove(person).await?;
        self.let_go(person, why)
    }

    /// Whoever leads the room sends someone out of it. That goes in the audit log.
    pub(super) async fn send_out(
        &mut self,
        from: PersonId,
        person: PersonId,
    ) -> Result<(), TableError> {
        let find = |id| self.members.iter().find(|m| m.id == id);
        let (Some(by), Some(whom)) = (find(from), find(person)) else {
            return Ok(());
        };
        let (by, whom) = (by.someone(), whom.someone());
        self.store.send_out(person, by, whom).await?;
        self.let_go(person, Closed::Removed)
    }

    /// The Narrator sends someone out during a game. A player's seat waits for someone else to take it.
    pub(super) async fn send_out_of_game(
        &mut self,
        from: PersonId,
        who: Reported,
    ) -> Result<(), TableError> {
        let person = match who {
            Reported::Person(person) => Some(person),
            Reported::Seat(seat) => self.sitting(seat),
        };
        let allowed = |p: &PersonId| self.members.iter().any(|m| m.id == *p && !m.runs());
        let Some(person) = person.filter(allowed) else {
            return Ok(());
        };
        self.send_out(from, person).await?;
        self.talk.muted.remove(&person);
        self.voices.unlimit(person);
        if let Some(playing) = &mut self.playing {
            playing.seats.retain(|_, holder| *holder != person);
        }
        self.tell_lobby()?;
        self.tell_views()?;
        self.tell_room()
    }

    /// Forgets someone who's no longer in the room, and tells their connections why.
    fn let_go(&mut self, person: PersonId, why: Closed) -> Result<(), TableError> {
        self.members.retain(|m| m.id != person);
        self.presence.remove(&person);
        let closed = socket::text(&Outgoing::Room(RoomMessage::closed(why)))?;
        let theirs = self.connections.extract_if(.., |_, c| c.person == person);
        for (_, connection) in theirs {
            // Dropping the outbox ends the connection, once this has been sent.
            let _ = connection.outbox.try_send(closed.clone());
        }
        if !self.has_people() {
            self.empty_since.get_or_insert_with(Instant::now);
        }
        #[cfg(feature = "simulated-players")]
        self.simulated.gone(person);
        Ok(())
    }

    /// Whether the instance's rules let this member into the room as it is now.
    fn admits(&self, member: &Member) -> bool {
        self.rules
            .last_read()
            .enter_place(member.person(), self.audience)
            .is_ok()
    }

    /// Whether someone may still be in the room: its rules admit them, and they're a member of the space
    /// or group it's in, if it's in one.
    async fn lets_in(&self, member: &Member) -> Result<bool, TableError> {
        Ok(self.admits(member)
            && (self.is_simulated(member.id) || self.rules.takes(member.account).await?))
    }

    /// Whether this is a room for teens only that someone isn't let into any more, such as an adult who no
    /// longer counts as vetted. That holds even during a game.
    async fn is_shut_out(&self, member: &Member) -> Result<bool, TableError> {
        Ok(self.audience == Audience::TeensOnly
            && !self.is_simulated(member.id)
            && !self.rules.takes(member.account).await?)
    }

    /// Ends the connections of anyone shut out of a room for teens only, whatever is going on in it.
    pub(super) async fn turn_away_unvetted(&mut self) -> Result<(), TableError> {
        let mut out = BTreeSet::new();
        for member in &self.members {
            if self.is_shut_out(member).await? {
                out.insert(member.id);
            }
        }
        if !out.is_empty() {
            self.turn_away(&out)?;
            self.tell_lobby()?;
        }
        Ok(())
    }

    /// Everyone here who may no longer be.
    pub(super) async fn barred(&self) -> Result<Vec<PersonId>, TableError> {
        let mut barred = Vec::new();
        for member in &self.members {
            if !self.lets_in(member).await? {
                barred.push(member.id);
            }
        }
        Ok(barred)
    }

    /// Ends the connections of anyone the rules no longer let in, now that the lobby is open
    /// again. They hear only `refused`, and to everyone else they just aren't here.
    pub(super) async fn turn_away_barred(&mut self) -> Result<(), TableError> {
        let barred = self.barred().await?.into_iter().collect();
        self.turn_away(&barred)
    }

    fn turn_away(&mut self, barred: &BTreeSet<PersonId>) -> Result<(), TableError> {
        if barred.is_empty() {
            return Ok(());
        }
        let refused = socket::text(&Outgoing::Room(RoomMessage::closed(Closed::Refused)))?;
        let now = Instant::now();
        let theirs = self
            .connections
            .extract_if(.., |_, c| barred.contains(&c.person));
        for (_, connection) in theirs {
            // Dropping the outbox ends the connection, once this has been sent.
            let _ = connection.outbox.try_send(refused.clone());
            if let Some(presence) = self.presence.get_mut(&connection.person) {
                presence.gone = Some(now);
            }
        }
        if !self.has_people() {
            self.empty_since.get_or_insert(now);
        }
        Ok(())
    }

    /// Whether there's no place for anyone else who plays, or stands by. During a game they wait to be seated. A player who's gone
    /// leaves room for someone to take their place, though not without end, since they're still kept.
    fn is_full(&self, part: Part) -> bool {
        if part == Part::Standby {
            return self.standbys().count() >= usize::from(MOST_STANDBY);
        }
        let most = usize::from(self.plays.limits.most);
        let gone = |m: &&Member| self.presence.get(&m.id).is_some_and(|p| p.gone.is_some());
        let kept = self.players().count();
        let gone = match self.playing {
            Some(_) => self.players().filter(gone).count(),
            None => 0,
        };
        kept - gone >= most || kept >= most * 2
    }

    /// Everyone but those who run the game, stand by or only watch, except anyone a moderator took out.
    pub(super) fn players(&self) -> impl Iterator<Item = &Member> {
        let plays = |m: &&Member| matches!(m.part, Part::Host | Part::Player);
        let players = self.members.iter().filter(plays);
        players.filter(|m| !self.is_out(m.id))
    }

    /// Everyone who stands by, except anyone a moderator took out.
    pub(super) fn standbys(&self) -> impl Iterator<Item = &Member> {
        let standbys = self.members.iter().filter(|m| m.part == Part::Standby);
        standbys.filter(|m| !self.is_out(m.id))
    }

    /// Has someone who stands by play, after everyone who does already.
    pub(super) async fn stand_in(&mut self, person: PersonId) -> Result<(), TableError> {
        let standing = |m: &Member| m.id == person && m.part == Part::Standby;
        let Some(from) = self.members.iter().position(standing) else {
            return Ok(());
        };
        self.store.stand_in(person).await?;
        let mut member = self.members.remove(from);
        member.part = Part::Player;
        let players = self.members.iter().filter(|m| m.part <= Part::Player);
        let to = players.count();
        self.members.insert(to, member);
        self.store.arrange(&self.members).await?;
        Ok(())
    }

    pub(super) fn is_narrator(&self, person: PersonId) -> bool {
        self.members.iter().any(|m| m.id == person && m.runs())
    }

    /// Whether anyone but simulated players is connected.
    pub(super) fn has_people(&self) -> bool {
        self.connections
            .values()
            .any(|c| !self.is_simulated(c.person))
    }

    /// Whether someone is a simulated player this table seated.
    #[cfg_attr(
        not(feature = "simulated-players"),
        expect(
            clippy::unused_self,
            reason = "only a development build has simulated players"
        )
    )]
    pub(super) fn is_simulated(&self, person: PersonId) -> bool {
        #[cfg(feature = "simulated-players")]
        return self.simulated.has(person);
        #[cfg(not(feature = "simulated-players"))]
        {
            let _ = person;
            false
        }
    }

    pub(super) fn is_here(&self, person: PersonId) -> bool {
        self.connections.values().any(|c| c.person == person)
    }

    pub(super) fn everyone(&self) -> Vec<(u64, PersonId)> {
        let pairs = self.connections.iter();
        pairs.map(|(id, c)| (*id, c.person)).collect()
    }

    /// Whose view someone gets. Only the Narrator gets the truth.
    pub(super) fn viewer(&self, person: PersonId) -> Viewer {
        if self.is_narrator(person) {
            return Viewer::Truth;
        }
        self.seat_held(person).map_or(Viewer::Public, Viewer::Seat)
    }

    /// The seat someone holds in the game being played, if any.
    pub(super) fn seat_held(&self, person: PersonId) -> Option<SeatId> {
        if let Some(relayed) = &self.relayed {
            return relayed.seat_of(person);
        }
        let playing = self.playing.as_ref()?;
        let mut live = playing.live.iter().copied();
        live.find(|seat| playing.holder(*seat) == Some(person))
    }

    /// Who holds a seat in the game being played, if anyone in the room does.
    pub(super) fn sitting(&self, seat: SeatId) -> Option<PersonId> {
        match (&self.relayed, &self.playing) {
            (Some(relayed), _) => relayed.holder(seat),
            (None, playing) => playing.as_ref()?.holder(seat),
        }
    }
}
