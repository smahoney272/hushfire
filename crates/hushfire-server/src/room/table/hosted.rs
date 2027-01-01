//! Rooms whose games the rules run: what the host does, who hosts once they've gone, and the players pausing
//! ([ADR 0071](../../../../../docs/adr/0071-rooms-without-a-narrator.md)).
//!
//! Visibility: the host plays, and is shown what their seat is. Everyone here is told who has asked to pause, or to carry
//! on. At night nothing shows who has lost connection, because being awake could look the same.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_board::Action;
use hushfire_engine::id::SeatId;
use hushfire_engine::name;
use hushfire_engine::screen::message::{Outcome, ToScreen};
use tokio::time::Instant;

use crate::room::protocol::{Outgoing, PersonId, RoomMessage};
use crate::room::store::Part;

use super::{Table, TableError, not_now, unix_now};

/// How many times each player can ask to pause in one game.
const MOST_ASKS: u8 = 3;

/// Who has asked to pause the game, or to carry on if it's paused.
#[derive(Debug, Default)]
pub(super) struct Asks {
    now: BTreeSet<PersonId>,
    /// How many times each has asked to pause.
    pauses: BTreeMap<PersonId, u8>,
}

/// What someone is told of the asks: who has asked, how many it takes, and how often they can still ask.
pub(super) type AsksTold = (Vec<SeatId>, u16, u8);

fn refused(reason: hushfire_engine::id::Name) -> Outcome {
    Outcome::Refused { reason }
}

impl Table {
    /// Whether the rules run the room's games, so that whoever leads it is a host.
    pub(super) fn by_rules(&self) -> bool {
        self.lead().is_some_and(|m| m.part == Part::Host)
    }

    /// Does what a host may during a game. The board refuses anything that takes a Narrator.
    pub(super) fn host_acts(
        &mut self,
        from: PersonId,
        action: Action,
    ) -> Result<Outcome, TableError> {
        if !self.is_lead(from) {
            return Ok(refused(name!("not-allowed")));
        }
        if let Action::Leave { seat } = action
            && let Some(refusal) = self.still_playing(seat)
        {
            return Ok(refusal);
        }
        match &mut self.playing {
            Some(playing) if !matches!(action, Action::TimeUp { .. }) => {
                Ok(playing.board.act(action, unix_now())?)
            }
            _ => Ok(not_now()),
        }
    }

    /// Why a host can't take out whoever holds this seat, or give it away: they haven't been shown to everyone
    /// as gone, or it's night, when nobody is.
    pub(super) fn still_playing(&self, seat: SeatId) -> Option<Outcome> {
        if self.is_private() {
            return Some(not_now());
        }
        let shown = |holder| self.presence.get(&holder).is_some_and(|p| p.shown);
        let here = self.sitting(seat).is_some_and(shown);
        here.then(|| refused(name!("still-here")))
    }

    /// Those with a seat in the game being played.
    fn seated(&self) -> Vec<(SeatId, PersonId)> {
        let Some(playing) = &self.playing else {
            return Vec::new();
        };
        let live = playing.live.iter();
        live.filter_map(|seat| Some((*seat, playing.holder(*seat)?)))
            .collect()
    }

    /// Since when nobody with a seat has been connected, if nobody is.
    pub(super) fn players_gone(&self) -> Option<Instant> {
        let gone: Option<Vec<Instant>> = self
            .seated()
            .into_iter()
            .map(|(_, person)| self.presence.get(&person).and_then(|p| p.gone))
            .collect();
        gone?.into_iter().max()
    }

    /// When someone else hosts if the host stays away: once they've been gone a while during a game, if anyone who
    /// could is here. Not at night, when it would show everyone that the host had gone.
    pub(super) fn host_passes_at(&self) -> Option<Instant> {
        if !self.by_rules() || self.playing.is_none() || self.is_private() {
            return None;
        }
        self.next_host()?;
        let host = self.lead().and_then(|m| self.presence.get(&m.id))?;
        Some(host.gone? + self.timing.narrator)
    }

    /// Who would host if the host left: the first player round the table who's here.
    fn next_host(&self) -> Option<PersonId> {
        self.players()
            .map(|m| m.id)
            .find(|id| !self.is_lead(*id) && self.is_here(*id) && !self.is_simulated(*id))
    }

    /// Has someone else host once the host has been gone a while.
    pub(super) async fn pass_on_hosting(&mut self) -> Result<(), TableError> {
        if self.host_passes_at().is_none_or(|at| at > Instant::now()) {
            return Ok(());
        }
        self.host_leaves().await?;
        Ok(())
    }

    /// Has someone else host. Says whether there was anyone.
    pub(super) async fn host_leaves(&mut self) -> Result<bool, TableError> {
        let host = self.lead().map(|m| m.id);
        let (Some(host), Some(next)) = (host, self.next_host()) else {
            return Ok(false);
        };
        self.give_part(host, next, Part::Host).await?;
        Ok(true)
    }

    /// A player asks for the game to be paused, or to carry on if it's paused, or takes that back. It happens once more
    /// than half of those who are here have asked.
    pub(super) async fn ask_to_pause(
        &mut self,
        connection: u64,
        from: PersonId,
        reference: u32,
        paused: bool,
        asks: bool,
    ) -> Result<(), TableError> {
        let outcome = self.count_ask(from, paused, asks);
        let done = outcome == Outcome::Accepted && self.enough_asked();
        let outcome = match &mut self.playing {
            Some(playing) if done => {
                playing.asks.now.clear();
                let why = name!("table-asked");
                if paused {
                    playing.board.pause_because(why, unix_now())?
                } else {
                    playing.board.resume_because(why, unix_now())?
                }
            }
            _ => outcome,
        };
        if done {
            return self.settle(connection, from, reference, outcome).await;
        }
        let reply = ToScreen::Reply { reference, outcome };
        self.send(connection, &Outgoing::Screen(reply))
    }

    fn count_ask(&mut self, from: PersonId, paused: bool, asks: bool) -> Outcome {
        if !self.by_rules() || self.seat_held(from).is_none() {
            return refused(name!("not-allowed"));
        }
        let Some(playing) = &mut self.playing else {
            return not_now();
        };
        // What they saw may have changed as they asked.
        if playing.ended || playing.paused == paused {
            return not_now();
        }
        if !asks {
            playing.asks.now.remove(&from);
            return Outcome::Accepted;
        }
        if paused && !playing.asks.now.contains(&from) {
            let asked = playing.asks.pauses.entry(from).or_default();
            if *asked >= MOST_ASKS {
                return refused(name!("no-asks-left"));
            }
            *asked += 1;
        }
        playing.asks.now.insert(from);
        Outcome::Accepted
    }

    /// How many have to ask: more than half of the players everyone is shown as here.
    fn asks_needed(&self) -> usize {
        let shown = |person| self.presence.get(&person).is_some_and(|p| p.shown);
        let seated = self.seated();
        let here = seated.iter().filter(|(_, person)| shown(*person));
        here.count() / 2 + 1
    }

    fn enough_asked(&self) -> bool {
        self.asked_now().len() >= self.asks_needed()
    }

    fn asked_now(&self) -> Vec<SeatId> {
        let Some(playing) = &self.playing else {
            return Vec::new();
        };
        let asked = &playing.asks.now;
        let seated = self.seated().into_iter();
        seated
            .filter(|(_, person)| asked.contains(person))
            .map(|(seat, _)| seat)
            .collect()
    }

    /// Tells everyone who has asked to pause or carry on, if that's changed for them.
    pub(super) fn tell_asks(&mut self) -> Result<(), TableError> {
        if !self.by_rules() || self.playing.is_none() {
            return Ok(());
        }
        let seats = self.asked_now();
        let needed = u16::try_from(self.asks_needed()).unwrap_or(u16::MAX);
        for (connection, you) in self.everyone() {
            let asked = self.playing.as_ref().map(|p| &p.asks.pauses);
            let asked = asked.and_then(|p| p.get(&you)).copied().unwrap_or(0);
            let told: AsksTold = (seats.clone(), needed, MOST_ASKS.saturating_sub(asked));
            let Some(open) = self.connections.get_mut(&connection) else {
                continue;
            };
            if open.asks.as_ref() == Some(&told) {
                continue;
            }
            open.asks = Some(told.clone());
            let (seats, needed, left) = told;
            let message = RoomMessage::Asks {
                seats,
                needed,
                left,
            };
            self.send(connection, &Outgoing::Room(message))?;
        }
        Ok(())
    }

    /// The game has paused or carried on, so what was asked for is over.
    pub(super) fn forget_asks(&mut self, was_paused: bool) {
        if let Some(playing) = &mut self.playing
            && playing.paused != was_paused
        {
            playing.asks.now.clear();
        }
    }
}
