//! What's kept of a room's games once they're over: those who played have them in their own history
//! ([ADR 0151](../../../../../docs/adr/0151-your-games-and-what-others-see.md)), and they count in the room's league
//! ([ADR 0145](../../../../../docs/adr/0145-leagues.md)).
//!
//! Visibility: everyone here is told which league the room's games count in, before they play. What's kept and counted is only
//! said once the game's reveal has shown everyone which side each player was on, and going back takes it out again.

use std::collections::BTreeMap;

use hushfire_board::EndedAs;
use uuid::Uuid;

use super::{Table, TableError};
use crate::played::Ended;
use crate::played::protocol::Recaps;
use crate::room::PersonId;

impl Table {
    /// Keeps the game and counts it once its reveal has been shown, or takes it out if that's undone.
    pub(super) async fn note_ending(&mut self) -> Result<(), TableError> {
        let Some(playing) = &mut self.playing else {
            return Ok(());
        };
        if !playing.ended && !playing.noted {
            return Ok(());
        }
        let ending = playing.board.ending()?;
        if ending.is_some() == playing.noted {
            return Ok(());
        }
        playing.noted = ending.is_some();
        let accounts: BTreeMap<PersonId, Uuid> = self
            .members
            .iter()
            .filter_map(|member| Some((member.id, member.account?)))
            .collect();
        let narrators = || self.members.iter().filter(|member| member.runs());
        let ended = ending.map(|ending| Ended {
            at: (self.store.room(), playing.number),
            board: &playing.board,
            sides: ending.sides.into_iter().collect(),
            seats: ending
                .seats
                .into_iter()
                .map(|(seat, ended)| {
                    let person = playing.seats.get(&seat);
                    (seat, (person.and_then(|p| accounts.get(p)).copied(), ended))
                })
                .collect(),
            for_members: matches!(self.recaps, Some(Recaps::Members | Recaps::Anyone)),
            for_anyone: self.recaps == Some(Recaps::Anyone),
            narrated: narrators().next().is_some(),
            ran: narrators().filter_map(|member| member.account).collect(),
        });
        // The game goes on whatever becomes of these.
        let kept = self.store.keep_game(playing.number, ended.as_ref());
        if let Err(error) = kept.await {
            tracing::error!(%error, "a game couldn't be kept for those who played it");
        }
        if let Some((league, _)) = &self.league {
            let won = |(account, ended): &(Option<Uuid>, EndedAs)| Some(((*account)?, ended.won));
            let played: Option<Vec<(Uuid, bool)>> =
                ended.map(|ended| ended.seats.values().filter_map(won).collect());
            let counted = self
                .store
                .count_in_league(*league, playing.number, played.as_deref());
            if let Err(error) = counted.await {
                tracing::error!(%error, "a game couldn't be counted in its league");
            }
        }
        Ok(())
    }
}
