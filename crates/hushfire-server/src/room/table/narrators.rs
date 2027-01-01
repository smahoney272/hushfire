//! Who runs the game: the lead, any co-Narrators, and handing over
//! ([ADR 0068](../../../../../docs/adr/0068-co-narrators-and-handover.md)).
//!
//! Visibility: everyone here is told who runs the game. Only those who do are told which of them did what.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::screen::view;
use tokio::time::Instant;

use crate::room::protocol::{
    HandRefused, LobbyPerson, Outgoing, PersonId, Reported, RoomMessage, WhichNarrator,
};
use crate::room::store::{Member, Part};

use super::{Table, TableError};

/// How many people can run one game, the lead among them.
const MOST: usize = 4;

/// Who's each of the two Narrators ([ADR 0184](../../../../../docs/adr/0184-two-people-as-the-two-narrators.md)).
pub(super) type Two = BTreeMap<WhichNarrator, PersonId>;

/// Whether players each ask one of two Narrators, which everyone sees on their seats.
pub(super) fn has_two(table: &view::Table) -> bool {
    let mut badges = table.seats.iter().flat_map(|seat| &seat.badges);
    badges.any(|badge| badge.key.as_str() == "asks-narrator")
}

impl Table {
    /// The one who leads those who run the game.
    pub(super) fn lead(&self) -> Option<&Member> {
        self.members.iter().find(|m| m.leads())
    }

    pub(super) fn is_lead(&self, person: PersonId) -> bool {
        self.lead().is_some_and(|m| m.id == person)
    }

    /// Since when nobody who runs the game has been connected, if nobody is. Where the rules run it, the players keep
    /// it going.
    pub(super) fn runners_gone(&self) -> Option<Instant> {
        if self.by_rules() {
            return self.players_gone();
        }
        let narrators = self.members.iter().filter(|m| m.runs());
        let gone: Option<Vec<Instant>> = narrators
            .map(|m| self.presence.get(&m.id).and_then(|p| p.gone))
            .collect();
        gone?.into_iter().max()
    }

    /// Reads again which of those who run the game may run games there alone.
    pub(super) async fn read_who_may_run(&mut self) -> Result<(), TableError> {
        let mut may_run = BTreeSet::new();
        for member in self.members.iter().filter(|m| m.runs()) {
            if self.rules.may_run_games(member.account).await? {
                may_run.insert(member.id);
            }
        }
        self.may_run = may_run;
        Ok(())
    }

    /// Whether whoever leads may only run games beside someone who may run them alone, and nobody here is
    /// ([ADR 0181](../../../../../docs/adr/0181-looking-after-a-space.md)). Where the rules run it, nobody has to.
    pub(super) fn needs_another(&self) -> bool {
        let learns = self.lead().is_some_and(|m| m.runs() && self.learns(m.id));
        learns && self.relayed.is_none() && !self.may_run.iter().any(|id| self.is_beside(*id))
    }

    fn learns(&self, person: PersonId) -> bool {
        !self.may_run.contains(&person)
    }

    /// Whether someone runs the game and is here.
    fn is_beside(&self, person: PersonId) -> bool {
        self.is_narrator(person) && self.is_here(person) && !self.is_out(person)
    }

    /// Makes someone a co-Narrator or has them stop, and tells the connection that asked what became of it.
    pub(super) async fn help(
        &mut self,
        connection: u64,
        reference: u32,
        from: PersonId,
        person: PersonId,
        helps: bool,
    ) -> Result<(), TableError> {
        let part = if helps {
            Part::CoNarrator
        } else {
            Part::Player
        };
        let refused = self.may_help(from, person, helps).err();
        if refused.is_none() {
            self.give_part(from, person, part).await?;
        }
        let answer = RoomMessage::Handed { reference, refused };
        self.send(connection, &Outgoing::Room(answer))
    }

    /// Gives someone the lead, and tells the connection that asked what became of it.
    pub(super) async fn hand_over(
        &mut self,
        connection: u64,
        reference: u32,
        from: PersonId,
        to: Reported,
    ) -> Result<(), TableError> {
        let person = match to {
            Reported::Person(person) => Some(person),
            Reported::Seat(seat) => self.sitting(seat),
        };
        let allowed = person.ok_or(HandRefused::NotHere).and_then(|person| {
            let account = self.may_hand_over(from, person)?;
            Ok((person, account))
        });
        let refused = match allowed {
            Err(refused) => Some(refused),
            // A host sees and does no more than the table lets them, so anyone can be one.
            Ok((person, _)) if self.by_rules() => {
                self.give_part(from, person, Part::Host).await?;
                None
            }
            Ok((person, account)) if self.may_lead(person, account).await? => {
                self.give_part(from, person, Part::Lead).await?;
                None
            }
            Ok(_) => Some(HandRefused::CantHost),
        };
        let answer = RoomMessage::Handed { reference, refused };
        self.send(connection, &Outgoing::Room(answer))
    }

    /// Whether the place lets someone lead: they may run games there, or they're learning to and someone who may is
    /// beside them.
    async fn may_lead(
        &self,
        person: PersonId,
        account: Option<uuid::Uuid>,
    ) -> Result<bool, TableError> {
        if self.rules.may_run_games(account).await? {
            return Ok(true);
        }
        let mut others = self.may_run.iter().filter(|id| **id != person);
        Ok(others.any(|id| self.is_beside(*id)) && self.rules.may_run_beside(account).await?)
    }

    /// Whether the game goes on only because someone who may run games is beside whoever leads.
    fn teaches(&self, person: PersonId) -> bool {
        let learning = self.lead().is_some_and(|m| self.learns(m.id));
        self.playing.is_some() && learning && self.may_run.iter().all(|id| *id == person)
    }

    fn may_help(&self, from: PersonId, person: PersonId, helps: bool) -> Result<(), HandRefused> {
        // An in-person game's Narrator is the board that holds the game.
        if self.relayed.is_some()
            || self.by_rules()
            || !(self.is_lead(from) || (!helps && from == person))
        {
            return Err(HandRefused::NotAllowed);
        }
        let whom = self.someone_here(person)?;
        if helps {
            let playing = self.playing.is_some() && self.seat_held(person).is_some();
            return match whom.part {
                Part::Player if playing => Err(HandRefused::Playing),
                Part::Player | Part::Standby => self.has_space_to_run(),
                Part::Lead | Part::CoNarrator | Part::Host | Part::Watcher => {
                    Err(HandRefused::NotAllowed)
                }
            };
        }
        match whom.part {
            Part::CoNarrator if self.teaches(person) => Err(HandRefused::Teaching),
            Part::CoNarrator => Ok(()),
            Part::Lead | Part::Host | Part::Player | Part::Standby | Part::Watcher => {
                Err(HandRefused::NotAllowed)
            }
        }
    }

    /// Whether someone may be given the lead, besides what the place it's in says, and their account.
    fn may_hand_over(
        &self,
        from: PersonId,
        person: PersonId,
    ) -> Result<Option<uuid::Uuid>, HandRefused> {
        let runs = self.is_narrator(from) || self.is_lead(from);
        if self.relayed.is_some() || !runs || self.is_lead(person) {
            return Err(HandRefused::NotAllowed);
        }
        if !self.is_lead(from) {
            // A co-Narrator can only take over themself, and only from someone who's gone or learning.
            if person != from {
                return Err(HandRefused::NotAllowed);
            }
            let lead = self.lead().and_then(|m| self.presence.get(&m.id));
            let gone = lead.and_then(|p| p.gone);
            let from_learner = self.lead().is_some_and(|m| self.learns(m.id));
            let teaches = from_learner && !self.learns(from);
            if !teaches && gone.is_none_or(|since| since.elapsed() < self.timing.narrator) {
                return Err(HandRefused::StillHere);
            }
        }
        let whom = self.someone_here(person)?;
        if !self.is_here(person) {
            return Err(HandRefused::NotHere);
        }
        if !whom.runs() && !self.by_rules() {
            self.has_space_to_run()?;
        }
        Ok(whom.account)
    }

    /// Someone in the room who a moderator hasn't taken out. A simulated player can't run a game.
    fn someone_here(&self, person: PersonId) -> Result<&Member, HandRefused> {
        let mut members = self.members.iter();
        members
            .find(|m| m.id == person && !self.is_out(m.id) && !self.is_simulated(m.id))
            // Whoever watches would have to play first.
            .filter(|m| m.part != Part::Watcher)
            .ok_or(HandRefused::NotHere)
    }

    fn has_space_to_run(&self) -> Result<(), HandRefused> {
        if self.members.iter().filter(|m| m.runs()).count() < MOST {
            Ok(())
        } else {
            Err(HandRefused::TooMany)
        }
    }

    pub(super) async fn give_part(
        &mut self,
        from: PersonId,
        person: PersonId,
        part: Part,
    ) -> Result<(), TableError> {
        let find = |id| self.members.iter().find(|m| m.id == id);
        let (Some(by), Some(whom)) = (find(from), find(person)) else {
            return Ok(());
        };
        self.store
            .give_part(person, part, by.someone(), whom.someone())
            .await?;
        for member in &mut self.members {
            if member.id == person {
                member.part = part;
            } else if part == Part::Lead && member.leads() {
                member.part = Part::CoNarrator;
            } else if part == Part::Host && member.leads() {
                member.part = Part::Player;
            }
        }
        if part == Part::Host {
            // They see and sit as they did.
            return self.tell_lobby();
        }
        if part == Part::Player {
            // Behind those who were there already.
            self.members.sort_by_key(|m| (m.part, m.id == person));
        } else {
            self.members.sort_by_key(|m| m.part);
            self.talk.muted.remove(&person);
            self.voices.unlimit(person);
            if let Some(playing) = &mut self.playing {
                playing.seats.retain(|_, holder| *holder != person);
            }
        }
        self.store.arrange(&self.members).await?;
        self.read_who_may_run().await?;
        // They can read something else now, not only from now on.
        for connection in self.connections.values_mut() {
            if connection.person == person {
                connection.chat = None;
            }
        }
        self.tell_lobby()?;
        self.tell_views()?;
        self.tell_room()
    }

    /// Has two of those who run the game be its two Narrators, once there are two. The first to be free is whoever
    /// leads, and nobody who's one already is moved.
    pub(super) async fn settle_two(&mut self) -> Result<(), TableError> {
        if !self.playing.as_ref().is_some_and(|p| p.two) {
            return Ok(());
        }
        let running = self
            .members
            .iter()
            .filter(|m| m.runs() && !self.is_out(m.id));
        let running: Vec<PersonId> = running.map(|m| m.id).collect();
        let mut two = self.two.clone();
        two.retain(|_, person| running.contains(person));
        for narrator in WhichNarrator::BOTH {
            let mut free = running.iter().filter(|id| !two.values().any(|t| t == *id));
            if !two.contains_key(&narrator)
                && let Some(person) = free.next().copied()
            {
                two.insert(narrator, person);
            }
        }
        self.keep_two(two).await
    }

    async fn keep_two(&mut self, two: Two) -> Result<(), TableError> {
        if two != self.two {
            self.store.keep_two(&two).await?;
            self.two = two;
        }
        Ok(())
    }

    /// The lead says who's Narrator 1 or 2. Whoever was swaps with them, if they were the other.
    pub(super) async fn play_narrator(
        &mut self,
        connection: u64,
        reference: u32,
        from: PersonId,
        person: PersonId,
        narrator: WhichNarrator,
    ) -> Result<(), TableError> {
        let refused = if !self.is_lead(from) || self.two_now().is_empty() {
            Some(HandRefused::NotAllowed)
        } else if !self.is_narrator(person) || self.is_out(person) {
            Some(HandRefused::NotHere)
        } else {
            let mut two = self.two.clone();
            let before = two.insert(narrator, person);
            let other = narrator.other();
            if two.get(&other) == Some(&person)
                && let Some(before) = before
            {
                two.insert(other, before);
            }
            self.keep_two(two).await?;
            None
        };
        let answer = RoomMessage::Handed { reference, refused };
        self.send(connection, &Outgoing::Room(answer))
    }

    /// Narrator 1 and Narrator 2, in a game that has two and two people for them.
    fn two_now(&self) -> Vec<PersonId> {
        let has_two = self.playing.as_ref().is_some_and(|p| p.two);
        if has_two && self.two.len() == WhichNarrator::BOTH.len() {
            self.two.values().copied().collect()
        } else {
            Vec::new()
        }
    }

    /// Tells everyone who runs the game, if that's changed for them.
    pub(super) fn tell_narrators(&mut self) -> Result<(), TableError> {
        if self.relayed.is_some() {
            return Ok(());
        }
        let two = self.two_now();
        for (connection, you) in self.everyone() {
            let people = self.narrators_now(self.sees_photos(you));
            let Some(open) = self.connections.get_mut(&connection) else {
                continue;
            };
            let now = Some((people, two.clone()));
            if open.narrators == now {
                continue;
            }
            open.narrators.clone_from(&now);
            let Some((people, two)) = now else { continue };
            let rules = self.by_rules();
            let message = RoomMessage::Narrators {
                you,
                people,
                rules,
                two,
            };
            self.send(connection, &Outgoing::Room(message))?;
        }
        Ok(())
    }

    fn narrators_now(&self, photos: bool) -> Vec<LobbyPerson> {
        let narrators = self.members.iter().filter(|m| m.runs() || m.leads());
        narrators
            .filter(|m| !self.is_out(m.id))
            .map(|m| self.person(m, photos))
            .collect()
    }

    /// Tells the others who run the game that this one did something in it.
    pub(super) fn tell_decided(&mut self, by: PersonId) -> Result<(), TableError> {
        if !self.is_narrator(by) {
            return Ok(());
        }
        let decided = Outgoing::Room(RoomMessage::Decided { by });
        for (connection, person) in self.everyone() {
            if person != by && self.is_narrator(person) {
                self.send(connection, &decided)?;
            }
        }
        Ok(())
    }
}
