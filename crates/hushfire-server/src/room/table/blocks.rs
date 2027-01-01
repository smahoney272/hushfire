//! Blocks between people in a room
//! ([ADR 0047](../../../../../docs/adr/0047-blocks-between-accounts.md)).
//!
//! A block is checked when an account comes into a room. It moves nobody who's already in one, so
//! blocking someone can't change a game, or show anyone that it happened.
//!
//! Visibility: only the connection that made a block is told anything about it.

use uuid::Uuid;

use crate::room::protocol::{BlockRefused, Outgoing, PersonId, Reported, RoomMessage};
use crate::safety::{Decision, Person, Question};

use super::{Table, TableError};

impl Table {
    /// Blocks someone else in the room, and tells the connection that asked what became of it.
    pub(super) async fn block(
        &mut self,
        connection: u64,
        reference: u32,
        from: PersonId,
        about: Reported,
    ) -> Result<(), TableError> {
        let refused = match self.blockable(from, about) {
            Err(refused) => Some(refused),
            Ok((by, whom, name)) => match self.store.block(by, whom, &name).await {
                Ok(()) => {
                    self.keep_apart_aloud(from, about);
                    None
                }
                Err(error) => {
                    tracing::error!(%error, "a block couldn't be kept");
                    Some(BlockRefused::Unavailable)
                }
            },
        };
        let answer = RoomMessage::Blocked { reference, refused };
        self.send(connection, &Outgoing::Room(answer))
    }

    /// Stops them hearing each other aloud at once.
    fn keep_apart_aloud(&mut self, from: PersonId, about: Reported) {
        let whom = match about {
            Reported::Person(person) => Some(person),
            Reported::Seat(seat) => self.sitting(seat),
        };
        if let Some(whom) = whom {
            self.voices.keep_apart(from, whom);
            self.seeing.part(from, whom);
        }
    }

    /// The two accounts, and what the one being blocked is called here.
    fn blockable(
        &self,
        from: PersonId,
        about: Reported,
    ) -> Result<(Uuid, Uuid, String), BlockRefused> {
        let whom = match about {
            Reported::Person(person) => Some(person),
            Reported::Seat(seat) => self.sitting(seat),
        };
        let member = |id| self.members.iter().find(|m| m.id == id);
        let (Some(asking), Some(other)) = (member(from), whom.and_then(member)) else {
            return Err(BlockRefused::NotHere);
        };
        if asking.id == other.id || !self.knows_of(from, other) {
            return Err(BlockRefused::NotHere);
        }
        let by = asking.account.ok_or(BlockRefused::Guest)?;
        let whom = other.account.ok_or(BlockRefused::NoAccount)?;
        Ok((by, whom, other.intro.name.clone()))
    }

    /// Whether the rules let an account be in the room with everyone who's in it, connected or not.
    /// Someone a moderator took out for good doesn't keep anyone else out.
    pub(super) async fn may_share(&self, account: Uuid, who: Person) -> Result<bool, TableError> {
        let gone = |id| self.moderated.out(id).is_some_and(|why| why.ends.is_none());
        let here = self.members.iter().filter(|m| !gone(m.id));
        let others: Vec<_> = here
            .filter_map(|m| Some((m.account?, m)))
            .filter(|(theirs, _)| *theirs != account)
            .collect();
        if others.is_empty() {
            return Ok(true);
        }
        let accounts: Vec<Uuid> = others.iter().map(|(theirs, _)| *theirs).collect();
        let blocks = self.store.blocks_between(account, &accounts).await?;
        let rules = self.rules.last_read();
        Ok(others.into_iter().all(|(theirs, member)| {
            let with = member.other(blocks.contains(&theirs));
            rules.decide(who, Question::ShareRoom { with }) == Decision::Allow
        }))
    }
}
