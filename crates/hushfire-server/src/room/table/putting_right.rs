//! A space's moderators putting right a game the rules run
//! ([ADR 0179](../../../../../docs/adr/0179-when-a-game-without-a-narrator-goes-wrong.md)).
//!
//! Visibility: a moderator is shown what anyone watching is, and nothing hidden: neither this nor what they can do depends on it.
//! Everyone in the room is told what was done and why, and that a moderator did it, but not which.

use hushfire_board::When;
use hushfire_engine::name;
use hushfire_engine::screen::message::Outcome;

use crate::room::protocol::{Corrected, Correction, MOST_WHY, Outgoing, PersonId, RoomMessage};

use crate::room::store::Member;

use super::{Table, TableError, not_now, unix_now};

impl Table {
    /// Whether someone moderates the place the room is in. Read when they connect, and again whenever they put something right.
    pub(super) async fn moderates(&self, person: PersonId) -> Result<bool, TableError> {
        if !self.by_rules() {
            return Ok(false);
        }
        let member = self.members.iter().find(|m| m.id == person);
        let account = member.and_then(|m| m.account);
        Ok(self.rules.moderates(account).await?.is_some())
    }

    /// Whether someone has played in this game, so they know what a moderator who changes it mustn't.
    fn has_played(&self, person: PersonId) -> bool {
        let playing = self.playing.as_ref();
        playing.is_some_and(|p| p.played.contains(&person))
    }

    /// Puts something right for a moderator, who says why.
    pub(super) async fn put_right(
        &mut self,
        from: PersonId,
        what: Correction,
        why: &str,
    ) -> Result<Outcome, TableError> {
        let refused = |reason| Ok(Outcome::Refused { reason });
        let member = self.members.iter().find(|m| m.id == from);
        let account = member.and_then(|m| m.account);
        let (Some(place), Some(role)) = (self.rules.place(), self.rules.moderates(account).await?)
        else {
            return refused(name!("not-allowed"));
        };
        if self.has_played(from) {
            return refused(name!("you-played"));
        }
        let why = why.trim();
        if why.is_empty() || why.chars().count() > MOST_WHY {
            return refused(name!("bad-answer"));
        }
        let Some(by) = member.map(Member::someone) else {
            return refused(name!("not-allowed"));
        };
        let Some(playing) = self.playing.as_mut().filter(|p| !p.ended) else {
            return Ok(not_now());
        };
        let now = unix_now();
        let outcome = match &what {
            Correction::BackTo(when) => playing.board.back_to(when, now)?,
            Correction::SetAlive { seat, alive } => playing.board.mark_alive(*seat, *alive, now)?,
        };
        if outcome == Outcome::Accepted {
            let done = Corrected {
                what,
                why: why.to_owned(),
            };
            self.store.put_right(place, (by, role), &done).await?;
            playing.corrected = Some(done.clone());
            self.send_all(&Outgoing::Room(RoomMessage::Corrected(done)))?;
        }
        Ok(outcome)
    }

    /// Tells moderators who haven't played which days and nights they can go back to, if that's changed for them.
    pub(super) fn tell_putting_right(&mut self) -> Result<(), TableError> {
        let playing = self.playing.as_ref().filter(|p| !p.ended);
        let begun: Option<Vec<When>> = match playing {
            Some(playing) if self.connections.values().any(|c| c.moderates) => {
                Some(playing.board.begun())
            }
            _ => None,
        };
        for (connection, person) in self.everyone() {
            let played = self.has_played(person);
            let Some(open) = self.connections.get_mut(&connection) else {
                continue;
            };
            let theirs = begun.clone().filter(|_| open.moderates && !played);
            if open.begun == theirs {
                continue;
            }
            open.begun.clone_from(&theirs);
            let message = RoomMessage::PutsRight { begun: theirs };
            self.send(connection, &Outgoing::Room(message))?;
        }
        Ok(())
    }
}
