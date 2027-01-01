//! What players would rather be dealt, which each chooses for themself before a game
//! ([ADR 0082](../../../../../docs/adr/0082-preferences-in-the-deal.md)).
//!
//! Visibility: only whoever chose it is told, on every device they're here on. The Narrator hears of it
//! only from the deal, if it goes against one.

use std::collections::BTreeMap;

use hushfire_board::Wish;
use hushfire_engine::id::SeatId;

use crate::room::protocol::{Outgoing, PersonId, RoomMessage};

use super::{Table, TableError};

impl Table {
    /// Keeps what a player would rather be dealt, from the next game on. Between games only: nobody can
    /// choose once they've seen their role.
    pub(super) async fn wish(&mut self, from: PersonId, wish: Wish) -> Result<(), TableError> {
        let plays = self.players().any(|m| m.id == from);
        if self.is_playing() || !plays || self.possible(&wish) != wish {
            return Ok(());
        }
        self.store.wish(from, &wish).await?;
        if let Some(member) = self.members.iter_mut().find(|m| m.id == from) {
            member.wish = wish;
        }
        let Some(lobby) = self.lobby_for(from) else {
            return Ok(());
        };
        let told = Outgoing::Room(RoomMessage::Lobby(Box::new(lobby)));
        for (connection, person) in self.everyone() {
            if person == from {
                self.send(connection, &told)?;
            }
        }
        Ok(())
    }

    /// The wishes a new game starts with, by seat.
    pub(super) fn wishes(&self) -> BTreeMap<SeatId, Wish> {
        let seats = (0..).map(SeatId).zip(self.players());
        let wishes = seats.map(|(seat, member)| (seat, self.possible(&member.wish)));
        wishes
            .filter(|(_, wish)| *wish != Wish::default())
            .collect()
    }

    /// A wish without the teams the room's game doesn't have, which an update to it can take away.
    fn possible(&self, wish: &Wish) -> Wish {
        let teams = self.teams();
        let mut wish = wish.clone();
        wish.avoids.retain(|team| teams.contains(team));
        wish
    }
}
