//! Spreading teams around, in a room opened that way
//! ([ADR 0084](../../../../../docs/adr/0084-spreading-teams-around.md)).
//!
//! Visibility: everyone here is told the room does this. Nobody is told what team anyone was last on.

use std::collections::BTreeMap;

use hushfire_board::TeamId;
use hushfire_engine::id::SeatId;

use crate::room::protocol::PersonId;

use super::{Table, TableError};

impl Table {
    /// The team each player was last on, for a new game to make less likely. None unless the room
    /// spreads teams around, or for a team the game doesn't have.
    pub(super) async fn last_teams(&self) -> Result<BTreeMap<SeatId, TeamId>, TableError> {
        if !self.spreads_teams {
            return Ok(BTreeMap::new());
        }
        let known = self.teams();
        let mut last = self.store.last_teams().await?;
        last.retain(|_, team| known.contains(team));
        let seats = (0..).map(SeatId).zip(self.players());
        Ok(seats
            .filter_map(|(seat, member)| Some((seat, last.remove(&member.id)?)))
            .collect())
    }

    /// The team everyone was on in the game that's just over, to keep if the room spreads teams around.
    pub(super) fn teams_played(&self) -> Result<BTreeMap<PersonId, TeamId>, TableError> {
        let Some(playing) = self.playing.as_ref().filter(|_| self.spreads_teams) else {
            return Ok(BTreeMap::new());
        };
        let teams = playing.board.teams()?.into_iter();
        Ok(teams
            .filter_map(|(seat, team)| Some((*playing.seats.get(&seat)?, team)))
            .collect())
    }
}
