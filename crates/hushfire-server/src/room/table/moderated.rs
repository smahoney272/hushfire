//! What moderators do that reaches a room: people taken out of it, warnings, names, and its lock
//! ([safety.md section 5](../../../../../docs/design/safety.md#5-moderation)).
//!
//! Someone taken out keeps their row, so they're told why whenever they come back. Until the lobby
//! is open again they keep their seat too, for the Narrator to deal with as they would anyone who
//! had to go.
//!
//! Visibility: only the person themself is told of a warning, why they're out, or that they have to
//! choose another name. To everyone else they just aren't here, or go by a number. Everyone can see that a room is locked.

use std::collections::BTreeMap;
use std::time::Duration;

use tokio::time::Instant;
use uuid::Uuid;

use crate::moderation::MeasureKind;
use crate::moderation::actions::{Bearing, InRoom};
use crate::moderation::protocol::Statement;
use crate::names::fold::{passes_for, same};
use crate::names::store::Asking;
use crate::room::protocol::voice::VoiceMay;
use crate::room::protocol::{
    Closed, Introduction, JoinError, Lock, Outgoing, PersonId, RoomMessage,
};
use crate::room::store::{Known, Member, Moderation, Part};
use crate::room::{identity, socket};

use super::{Table, TableError, unix_now};

/// What moderators have said about the people in a room.
#[derive(Debug, Default)]
pub(super) struct Moderated {
    told: Vec<InRoom>,
}

impl Moderated {
    pub(super) fn new(told: Vec<InRoom>) -> Self {
        Self { told }
    }

    /// Why someone is out of the room, if they are: the latest reason, of any that last for good.
    pub(super) fn out(&self, person: PersonId) -> Option<&Statement> {
        let theirs = self.told.iter().filter(|t| t.person == person);
        theirs
            .filter(|t| t.bearing == Bearing::Out)
            .map(|t| &t.statement)
            .max_by_key(|s| (s.ends.unwrap_or(i64::MAX), s.given))
    }

    /// The name someone was called, and the action that has them choose another, until they have.
    fn renaming(&self, person: PersonId) -> Option<&Statement> {
        let mut theirs = self.warnings(person);
        theirs.find(|s| s.kind == MeasureKind::ForceRename)
    }

    /// Whether someone can't write in the chat now.
    pub(super) fn is_silenced(&self, person: PersonId) -> bool {
        let mut all = self.mutes();
        all.any(|(t, _)| t.person == person && matches!(t.bearing, Bearing::Silenced { .. }))
    }

    /// What moderators let someone do in the room's voice now.
    pub(super) fn voice_may(&self, person: PersonId) -> VoiceMay {
        let theirs = |t: &&InRoom| t.person == person;
        let voiceless = |t: &InRoom| matches!(t.bearing, Bearing::Voiceless { .. });
        let unheard = |t: &InRoom| matches!(t.bearing, Bearing::Unheard { .. });
        if self.told.iter().filter(theirs).any(voiceless) {
            VoiceMay::Nothing
        } else if self.mutes().any(|(t, _)| t.person == person && unheard(t)) {
            VoiceMay::Listen
        } else {
            VoiceMay::Talk
        }
    }

    /// The mutes that hold now, in the chat or in voice, and until when.
    fn mutes(&self) -> impl Iterator<Item = (&InRoom, i64)> {
        let now = i64::from(unix_now());
        let mute = |t: &&InRoom| {
            matches!(
                t.bearing,
                Bearing::Silenced { .. } | Bearing::Unheard { .. }
            )
        };
        let all = self.told.iter().filter(mute);
        all.filter_map(move |t| Some((t, t.statement.ends.filter(|end| *end > now)?)))
    }

    /// How long until someone can write in the chat again, or be heard.
    pub(super) fn next_to_speak(&self) -> Option<Duration> {
        let now = i64::from(unix_now());
        let soonest = self.mutes().map(|(_, end)| end - now).min()?;
        u64::try_from(soonest).ok().map(Duration::from_secs)
    }

    /// What someone hasn't seen, and that they have to choose another name.
    fn warnings(&self, person: PersonId) -> impl Iterator<Item = &Statement> {
        let theirs = self.told.iter();
        theirs
            .filter(|t| {
                matches!(
                    t.bearing,
                    Bearing::Told
                        | Bearing::Silenced { seen: false }
                        | Bearing::Unheard { seen: false }
                        | Bearing::Voiceless { seen: false }
                )
            })
            .filter(move |t| t.person == person)
            .map(|t| &t.statement)
    }

    /// Whether something that ends by itself has ended since this was read.
    fn is_stale(&self) -> bool {
        let now = i64::from(unix_now());
        let mut ends = self.told.iter().filter_map(|t| t.statement.ends);
        ends.any(|end| end <= now)
    }
}

impl Table {
    /// Whether someone has been taken out of the room.
    pub(super) fn is_out(&self, person: PersonId) -> bool {
        self.moderated.out(person).is_some()
    }

    /// Reads again what moderators have done, and does it here.
    pub(super) async fn refresh(&mut self) -> Result<(), TableError> {
        let Some(now) = self.store.moderation().await? else {
            return Ok(());
        };
        let Moderation {
            locked,
            told,
            called,
            taken,
            people,
        } = now;
        let corrected = self.now_corrected(&people);
        let taken = self.talk.now_taken(taken);
        let renamed = self.call(called);
        // Nobody is sent anything if there's nothing new: that something was looked at is news too.
        if !corrected && !renamed && !taken && locked == self.locked && told == self.moderated.told
        {
            return Ok(());
        }
        self.moderated = Moderated::new(told);
        if corrected || renamed || taken {
            self.forget_chat();
        }
        // As when the rules change: a game under way carries on, and the lobby checks again.
        if corrected && !self.is_playing() {
            self.turn_away_barred().await?;
        }
        self.send_out_removed()?;
        for (connection, person) in self.everyone() {
            self.tell_warnings(connection, person)?;
        }
        if locked != self.locked {
            self.locked = locked;
            self.send_all(&Outgoing::Room(RoomMessage::Locked { by: locked }))?;
        }
        self.tell_lobby()?;
        self.tell_room()
    }

    /// Takes everyone to be as old, and from where, as the database has now. Returns whether that changed anyone.
    fn now_corrected(&mut self, people: &BTreeMap<PersonId, Known>) -> bool {
        let mut changed = false;
        for (person, known) in people {
            let member = self.members.iter_mut().find(|m| m.id == *person);
            let news = |m: &&mut Member| (m.age.band, m.country) != (known.band, known.country);
            if let Some(member) = member.filter(news) {
                member.age.band = known.band;
                member.country = known.country;
                changed = true;
            }
        }
        changed
    }

    /// Reads it again only if someone's time out may be over.
    pub(super) async fn refresh_if_stale(&mut self) -> Result<(), TableError> {
        if self.moderated.is_stale() {
            self.refresh().await?;
        }
        Ok(())
    }

    /// Ends the connections of everyone who's been taken out, each told why.
    pub(super) fn send_out_removed(&mut self) -> Result<(), TableError> {
        // People are moved by their place among those here, so the others go last.
        let out = |id| self.moderated.out(id).is_some();
        self.members.sort_by_key(|m| (m.part, out(m.id)));
        let now = Instant::now();
        for (connection, person) in self.everyone() {
            let Some(why) = self.moderated.out(person) else {
                continue;
            };
            let closed = Outgoing::Room(closed_for(why.clone()));
            let text = socket::text(&closed)?;
            self.send_text(connection, &text);
            // Dropping the outbox ends the connection, once this has been sent.
            self.connections.remove(&connection);
            self.relay_gone(connection)?;
            if let Some(presence) = self.presence.get_mut(&person) {
                presence.gone = Some(now);
            }
        }
        if !self.has_people() {
            self.empty_since.get_or_insert(now);
        }
        Ok(())
    }

    /// Sends a connection what only its person is told when they come in.
    pub(super) fn tell_warnings(
        &mut self,
        connection: u64,
        person: PersonId,
    ) -> Result<(), TableError> {
        let warnings: Vec<Statement> = self.moderated.warnings(person).cloned().collect();
        for statement in warnings {
            let told = RoomMessage::Told { statement };
            self.send(connection, &Outgoing::Room(told))?;
        }
        Ok(())
    }

    /// Someone has read a warning, so it isn't shown again.
    pub(super) async fn seen(&mut self, from: PersonId, action: Uuid) -> Result<(), TableError> {
        let warned = self.moderated.warnings(from).any(|s| {
            // Reading that they need another name doesn't give them one.
            s.action == action && s.kind != MeasureKind::ForceRename
        });
        let member = self.members.iter().find(|m| m.id == from);
        let Some(member) = member.filter(|_| warned) else {
            return Ok(());
        };
        self.store.see(action, member.account, from).await?;
        self.moderated.told.retain_mut(|told| {
            if told.person != from || told.statement.action != action {
                return true;
            }
            // Seeing that they can't write or be heard doesn't let them.
            match &mut told.bearing {
                Bearing::Silenced { seen }
                | Bearing::Unheard { seen }
                | Bearing::Voiceless { seen } => {
                    *seen = true;
                    true
                }
                Bearing::Out | Bearing::Told => false,
            }
        });
        Ok(())
    }

    /// Calls everyone what the database does, with the photos it still has. Returns whether anything is new.
    fn call(&mut self, called: Vec<(PersonId, Introduction, Option<Uuid>)>) -> bool {
        let mut renamed = false;
        for (person, intro, photo) in called {
            let member = self.members.iter_mut().find(|m| m.id == person);
            if let Some(member) = member.filter(|m| m.intro != intro || m.photo != photo) {
                member.intro = intro;
                member.photo = photo;
                renamed = true;
            }
        }
        renamed
    }

    /// Someone who has to choose another name has. Names are otherwise fixed while they're here.
    pub(super) async fn rename(
        &mut self,
        connection: u64,
        reference: u32,
        from: PersonId,
        who: &Introduction,
    ) -> Result<(), TableError> {
        let refused = self.try_rename(from, who).await?.err();
        let answer = Outgoing::Room(RoomMessage::Renamed { reference, refused });
        if refused.is_some() {
            return self.send(connection, &answer);
        }
        for (theirs, person) in self.everyone() {
            if person == from {
                self.send(theirs, &answer)?;
            }
        }
        self.tell_lobby()?;
        self.tell_room()
    }

    async fn try_rename(
        &mut self,
        from: PersonId,
        who: &Introduction,
    ) -> Result<Result<(), JoinError>, TableError> {
        let intro = match identity::check(who) {
            Ok(intro) => intro,
            Err(refused) => return Ok(Err(refused)),
        };
        let member = self.members.iter().find(|m| m.id == from);
        let (Some(told), Some(member)) = (self.moderated.renaming(from).cloned(), member) else {
            return Ok(Err(JoinError::NameChanged));
        };
        let (someone, account, narrator) = (member.someone(), member.account, member.runs());
        let part = member.part;
        if self.is_taken(&intro.name, Some(from), part) {
            return Ok(Err(JoinError::NameTaken));
        }
        if self.rules.is_anothers_name(&intro.name, account).await? {
            return Ok(Err(JoinError::NameInSpace));
        }
        let asking = Asking {
            intro: &intro,
            rules: self.rules.last_read().name_rules(self.audience),
            narrator,
            account,
            not: told.called.as_deref(),
        };
        let flagged = match self.store.check_name(&self.names, asking).await? {
            Ok(flagged) => flagged,
            Err(refused) => return Ok(Err(refused)),
        };
        let action = told.action;
        if self.store.rename(from, account, action, &intro).await? {
            let game = self.playing.as_ref().map(|p| p.number);
            self.store.flag(game, someone, flagged).await;
        }
        // Undone while they were choosing, it gave them their old name back.
        self.refresh().await?;
        Ok(Ok(()))
    }

    /// Whether someone else here has a name, or one that could be mistaken for it. The Narrator's is
    /// the one worth pretending to have, so marks and spaces don't tell another from it.
    ///
    /// Someone who plays can have the name of someone who watches. Being told it's taken would tell them who does.
    pub(super) fn is_taken(&self, name: &str, but: Option<PersonId>, part: Part) -> bool {
        let known = |m: &&Member| part == Part::Watcher || m.part != Part::Watcher;
        let mut others = self
            .members
            .iter()
            .filter(known)
            .filter(|m| Some(m.id) != but);
        others.any(|m| {
            let theirs = &m.intro.name;
            same(theirs, name) || ((m.runs() || m.leads()) && passes_for(name, theirs))
        })
    }

    /// The Narrator locks the room, or undoes their own lock. A moderator's stays.
    pub(super) async fn lock(&mut self, from: PersonId, lock: bool) -> Result<(), TableError> {
        let narrator = self.members.iter().find(|m| m.id == from && m.leads());
        let Some(narrator) = narrator.map(Member::someone) else {
            return Ok(());
        };
        let wanted = lock.then_some(Lock::Narrator);
        if self.locked == Some(Lock::Moderator) || self.locked == wanted {
            return Ok(());
        }
        if self.store.lock(wanted, narrator).await? {
            self.locked = wanted;
            self.send_all(&Outgoing::Room(RoomMessage::Locked { by: wanted }))?;
        }
        Ok(())
    }
}

/// The last thing someone who's been taken out hears.
pub(super) fn closed_for(statement: Statement) -> RoomMessage {
    RoomMessage::Closed {
        reason: Closed::Moderated,
        statement: Some(Box::new(statement)),
    }
}
