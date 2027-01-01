//! Thanking someone after a game ([ADR 0128](../../../../../docs/adr/0128-kudos.md)).
//!
//! It waits for the game to be over, so thanking someone can't say anything about it.
//!
//! Visibility: only the connection that thanked someone is told anything about it.

use std::collections::BTreeSet;

use uuid::Uuid;

use crate::account::protocol::Kudo;
use crate::room::protocol::{Outgoing, PersonId, Reported, RoomMessage, ThankRefused};

use super::{Table, TableError};

impl Table {
    /// Thanks someone who took part in the game that's over, and tells the connection that asked what became of it.
    pub(super) async fn thank(
        &mut self,
        connection: u64,
        reference: u32,
        (from, about): (PersonId, Reported),
        mut kudos: BTreeSet<Kudo>,
    ) -> Result<(), TableError> {
        let refused = match self.thankable(from, about) {
            Err(refused) => Some(refused),
            Ok((by, whom, ran)) => {
                kudos.retain(|kudo| *kudo != Kudo::GreatNarrator || ran);
                let kept = self.store.thank(by, whom, &kudos).await;
                kept.err().map(|error| {
                    tracing::error!(%error, "someone's thanks couldn't be kept");
                    ThankRefused::Unavailable
                })
            }
        };
        let answer = RoomMessage::Thanked { reference, refused };
        self.send(connection, &Outgoing::Room(answer))
    }

    /// The two accounts, and whether the one being thanked ran the game.
    fn thankable(
        &self,
        from: PersonId,
        about: Reported,
    ) -> Result<(Uuid, Uuid, bool), ThankRefused> {
        let whom = match about {
            Reported::Person(person) => Some(person),
            Reported::Seat(seat) => self.sitting(seat),
        };
        let over = self.playing.as_ref().is_some_and(|playing| playing.ended);
        let took_part = |id| over && (self.is_narrator(id) || self.seat_held(id).is_some());
        let member = |id| self.members.iter().find(|m| m.id == id && took_part(id));
        let (Some(asking), Some(other)) = (member(from), whom.and_then(member)) else {
            return Err(ThankRefused::NotNow);
        };
        if asking.id == other.id {
            return Err(ThankRefused::NotNow);
        }
        let by = asking.account.ok_or(ThankRefused::Guest)?;
        let whom = other.account.ok_or(ThankRefused::NoAccount)?;
        Ok((by, whom, self.is_narrator(other.id)))
    }

    /// Notes that everyone with an account who took part in the game that's over played together, so they can find each
    /// other afterwards ([ADR 0134](../../../../../docs/adr/0134-friends.md)).
    /// It counts towards how often its setup has been played ([ADR 0143](../../../../../docs/adr/0143-likes-and-plays.md)),
    /// once however often its end is undone.
    pub(super) async fn note_played(&mut self) {
        let took_part = |id| self.is_narrator(id) || self.seat_held(id).is_some();
        let here = self.members.iter().filter(|member| took_part(member.id));
        let people: Vec<(Uuid, String)> = here
            .filter_map(|member| Some((member.account?, member.intro.name.clone())))
            .collect();
        if let Some(playing) = &mut self.playing
            && !playing.counted
            && !people.is_empty()
        {
            playing.counted = true;
            // Nobody outside a space can start from a game of its own.
            let game = playing.board.game();
            let everyones = self.packs.catalog_in(None).await;
            let everyones = everyones.is_ok_and(|all| all.find(game).is_some());
            let accounts: Vec<Uuid> = people.iter().map(|(account, _)| *account).collect();
            if everyones && let Err(error) = self.store.note_setup(&playing.board, &accounts).await
            {
                tracing::error!(%error, "how often a setup is played couldn't be kept");
            }
        }
        if people.len() < 2 {
            return;
        }
        // The game's over either way, so nobody is kept waiting for this.
        if let Err(error) = self.store.note_played(&people).await {
            tracing::error!(%error, "who played together couldn't be kept");
        }
    }
}
