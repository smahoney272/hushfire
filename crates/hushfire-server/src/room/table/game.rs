//! Running the game: filling seats, starting, answers, and time running out.

use std::collections::BTreeMap;

use hushfire_board::{Action, Board, BoardError, Played, RunBy};
use hushfire_engine::id::SeatId;
use hushfire_engine::name;
use hushfire_engine::screen::message::{Outcome, ToScreen};
use tokio::time::Instant;

use crate::room::identity::random;
use crate::room::protocol::{Outgoing, PersonId, RoomRequest};
use crate::room::store::{Member, Part};
#[cfg(feature = "simulated-players")]
use crate::room::{identity::Key, protocol::Introduction, simulated::Seats};
#[cfg(feature = "simulated-players")]
use crate::safety::Person;

use super::{Playing, Table, TableError, not_now, since, unix_now, until};

impl Table {
    /// What can be asked for in the lobby.
    pub(super) async fn arrange(
        &mut self,
        from: PersonId,
        lead: bool,
        request: RoomRequest,
    ) -> Result<(), TableError> {
        match request {
            RoomRequest::Start if lead => return self.start().await,
            RoomRequest::PlayVersion { pack } if lead => self.play_version(pack).await?,
            #[cfg(feature = "simulated-players")]
            RoomRequest::Fill { players } if lead => self.fill(players).await?,
            RoomRequest::Move { person, to } if lead || (self.chooses_seats && person == from) => {
                let plays =
                    |m: &Member| m.id == person && matches!(m.part, Part::Host | Part::Player);
                let Some(at) = self.members.iter().position(plays) else {
                    return Ok(());
                };
                let member = self.members.remove(at);
                // Those who run the game are always first, and have no seat.
                let running = self.members.iter().filter(|m| m.runs()).count();
                let last = self.members.iter().filter(|m| m.part <= Part::Player);
                let last = last.count();
                let to = (usize::from(to) + running).min(last);
                self.members.insert(to, member);
                self.store.arrange(&self.members).await?;
            }
            RoomRequest::Shuffle if lead => {
                // Those who run the game are always first, and whoever doesn't play is last.
                let running = self.members.iter().filter(|m| m.runs()).count();
                let last = self.members.iter().filter(|m| m.part <= Part::Player);
                let last = last.count();
                for at in (running + 1..last).rev() {
                    let among = u64::try_from(at + 1 - running).unwrap_or(1);
                    // So many bits over that no order is likelier than another by any amount that matters.
                    let pick = u64::from_le_bytes(random()?) % among;
                    let with = running + usize::try_from(pick).unwrap_or(0);
                    self.members.swap(at, with);
                }
                self.store.arrange(&self.members).await?;
            }
            RoomRequest::ChooseSeats { on } if lead && on != self.chooses_seats => {
                self.store.choose_seats(on).await?;
                self.chooses_seats = on;
            }
            RoomRequest::StandIn { person } if lead => self.stand_in(person).await?,
            RoomRequest::Remove { person }
                if lead && !self.is_narrator(person) && !self.is_lead(person) =>
            {
                self.send_out(from, person).await?;
            }
            // A host who leaves passes it on, unless there's nobody to host.
            RoomRequest::Leave if self.by_rules() && lead => {
                if !self.host_leaves().await? {
                    return Ok(());
                }
                self.remove(from).await?;
            }
            RoomRequest::Leave if !self.is_narrator(from) => self.remove(from).await?,
            _ => return Ok(()),
        }
        self.tell_lobby()
    }

    /// Seats up to `players` simulated players, as far as the room has seats. They're let in as
    /// the Narrator was.
    #[cfg(feature = "simulated-players")]
    pub(super) async fn fill(&mut self, players: u16) -> Result<(), TableError> {
        let Some(age) = self
            .lead()
            .map(|m| m.age)
            .filter(|_| self.simulated.ready())
        else {
            return Ok(());
        };
        for _ in 0..players {
            let taken: Vec<&str> = self.members.iter().map(|m| m.intro.name.as_str()).collect();
            let name = Seats::name(&taken);
            let intro = Introduction {
                name: name.clone(),
                pronouns: None,
            };
            let key = Key::random()?;
            if self
                .enter(intro, key.hash(), Person::guest(age), None, Part::Player)
                .await?
                .is_err()
            {
                break;
            }
            let person = PersonId(self.last_person);
            self.simulated.seat(person, name, key)?;
        }
        Ok(())
    }

    async fn start(&mut self) -> Result<(), TableError> {
        // Someone the rules have barred since they joined can't come back to the lobby, and
        // would only be an empty seat all game. They leave the room instead. That much shows, but
        // not why.
        self.rules.read().await?;
        self.read_who_may_run().await?;
        if self.needs_another() {
            return self.tell_lobby();
        }
        let mut barred = self.barred().await?;
        barred.retain(|person| !self.is_narrator(*person) && !self.is_lead(*person));
        for person in &barred {
            self.remove(*person).await?;
        }
        // An update can change what they were told of the game. They see that first, and start again.
        if self.update_game().await? {
            return self.tell_lobby();
        }
        let Some(game) = self.plays.game.clone() else {
            return self.tell_lobby();
        };
        let seats = u16::try_from(self.players().count()).unwrap_or(u16::MAX);
        if !(self.plays.limits.least..=self.plays.limits.most).contains(&seats) {
            if !barred.is_empty() {
                self.tell_lobby()?;
            }
            return Ok(());
        }
        let by = if self.by_rules() {
            RunBy::Rules
        } else {
            RunBy::Narrator
        };
        let modifiers = self.plays.modifiers.clone();
        let wishes = self.wishes();
        let last_teams = self.last_teams().await?;
        let played = Played {
            by,
            modifiers,
            wishes,
            last_teams,
            changes: self.plays.changes.clone(),
        };
        let board = Board::start_from(&game, seats, random()?, unix_now(), played)?;
        // Seats are numbered in the order the players sit.
        let seats: BTreeMap<SeatId, PersonId> = (0..)
            .map(SeatId)
            .zip(self.players().map(|m| m.id))
            .collect();
        let number = self.store.start(board.saved(), &seats).await?;
        self.playing = Some(Playing::new(number, board, seats)?);
        let now = Instant::now();
        let here: Vec<PersonId> = self.connections.values().map(|c| c.person).collect();
        for (person, presence) in &mut self.presence {
            let here = here.contains(person);
            presence.shown = here;
            presence.gone = (!here).then_some(now);
        }
        for (connection, person) in self.everyone() {
            self.open_screen(connection, person, None)?;
        }
        Ok(())
    }

    /// Writes down what an action did, answers the one who asked, and tells whoever it changed
    /// something for.
    pub(super) async fn settle(
        &mut self,
        connection: u64,
        from: PersonId,
        reference: u32,
        outcome: Outcome,
    ) -> Result<(), TableError> {
        let accepted = outcome == Outcome::Accepted;
        if accepted {
            self.record(Some(from)).await?;
        }
        let reply = ToScreen::Reply { reference, outcome };
        self.send(connection, &Outgoing::Screen(reply))?;
        if accepted {
            self.tell_views()?;
            self.tell_room()?;
            self.tell_decided(from)?;
        }
        Ok(())
    }

    /// Seats someone who's waiting, in a seat that joins the game after `after`.
    pub(super) async fn seat(
        &mut self,
        narrator: bool,
        person: PersonId,
        after: Option<SeatId>,
    ) -> Result<Outcome, TableError> {
        if !narrator {
            return Ok(Outcome::Refused {
                reason: name!("not-allowed"),
            });
        }
        let waiting = self.waiting_now(false).iter().any(|w| w.id == person);
        let Some(playing) = &mut self.playing else {
            return Ok(not_now());
        };
        if !waiting {
            return Ok(Outcome::Refused {
                reason: name!("not-waiting"),
            });
        }
        let outcome = playing.board.act(Action::Join { after }, unix_now())?;
        if outcome != Outcome::Accepted {
            return Ok(outcome);
        }
        let now = playing.board.authority().map_err(BoardError::from)?;
        let joined = now
            .state()
            .seats
            .iter()
            .find(|seat| !playing.live.contains(seat))
            .copied();
        let Some(seat) = joined else {
            return Ok(outcome);
        };
        // A person holds one seat, as their row does. A seat number freed by an undo can be used
        // again, so inserting it replaces whoever held it before.
        playing.seats.retain(|_, holder| *holder != person);
        playing.seats.insert(seat, person);
        self.store.seat(person, seat).await?;
        self.stand_in(person).await?;
        Ok(outcome)
    }

    /// Gives someone who's waiting the seat of a player who isn't connected.
    pub(super) async fn replace(
        &mut self,
        from: PersonId,
        person: PersonId,
        seat: SeatId,
    ) -> Result<Outcome, TableError> {
        let refused = |reason| Ok(Outcome::Refused { reason });
        let hosts = self.by_rules() && self.is_lead(from);
        if !hosts && !self.is_narrator(from) {
            return refused(name!("not-allowed"));
        }
        if hosts && let Some(refusal) = self.still_playing(seat) {
            return Ok(refusal);
        }
        if self
            .sitting(seat)
            .is_some_and(|holder| self.is_here(holder))
        {
            return refused(name!("still-here"));
        }
        let waiting = self.waiting_now(false).iter().any(|w| w.id == person);
        let Some(playing) = &mut self.playing else {
            return Ok(not_now());
        };
        if playing.ended || !playing.live.contains(&seat) {
            return Ok(not_now());
        }
        if !waiting {
            return refused(name!("not-waiting"));
        }
        self.give_seat(person, seat).await?;
        Ok(Outcome::Accepted)
    }

    /// Has someone who waits hold a seat in the game from now on.
    pub(super) async fn give_seat(
        &mut self,
        person: PersonId,
        seat: SeatId,
    ) -> Result<(), TableError> {
        if let Some(playing) = &mut self.playing {
            // A person holds one seat, as their row does.
            playing.seats.retain(|_, holder| *holder != person);
            playing.seats.insert(seat, person);
        }
        self.store.seat(person, seat).await?;
        self.stand_in(person).await
    }

    async fn record(&mut self, by: Option<PersonId>) -> Result<(), TableError> {
        if let Some(playing) = &mut self.playing {
            let saved = playing.board.saved();
            self.store
                .record(playing.number, saved, playing.written, by)
                .await?;
            playing.written = saved.batches().count();
            let paused = playing.paused;
            let going = !playing.ended;
            playing.notice()?;
            let over = going && playing.ended;
            // The Narrator can undo what ended it.
            if going == playing.ended {
                self.store.set_ended(playing.number, playing.ended).await?;
            }
            self.forget_asks(paused);
            if over {
                self.note_played().await;
            }
            self.note_ending().await?;
        }
        Ok(())
    }

    /// Ends every deadline whose time is up, soonest first.
    pub(super) async fn time_up(&mut self) -> Result<(), TableError> {
        let grace = self.timing.grace;
        let mut acted = false;
        while let Some(playing) = &mut self.playing {
            // Each one acted on changes the game, so the next is found afresh.
            let due = playing
                .deadlines()
                .into_iter()
                .find(|(_, end)| until(*end).is_zero() && since(*end) >= grace);
            let Some((deadline, end)) = due else {
                break;
            };
            playing.fired.insert(deadline.clone(), end);
            let done = playing.board.act(Action::TimeUp { deadline }, unix_now())?;
            if done == Outcome::Accepted {
                acted = true;
            } else {
                tracing::warn!(?done, "a deadline couldn't end");
            }
        }
        if !acted {
            return Ok(());
        }
        self.record(None).await?;
        self.tell_views()
    }

    /// Whether the game would pause if the Narrator went.
    pub(super) fn pauses_without_narrator(&self) -> bool {
        self.playing.as_ref().is_some_and(|p| !p.ended && !p.paused)
    }

    /// Pauses the game once everyone who runs it has been gone a while, since nobody else can move it on or put it
    /// right. Where the rules run it, that's once every player has. It stays paused until someone resumes it.
    pub(super) async fn pause_without_narrator(&mut self) -> Result<(), TableError> {
        let away = |since: Instant| since.elapsed() >= self.timing.narrator;
        if !self.pauses_without_narrator() || !self.runners_gone().is_some_and(away) {
            return Ok(());
        }
        let by_rules = self.by_rules();
        let Some(playing) = &mut self.playing else {
            return Ok(());
        };
        let why = if by_rules {
            name!("everyone-away")
        } else {
            name!("narrator-away")
        };
        if playing.board.pause_because(why, unix_now())? != Outcome::Accepted {
            return Ok(());
        }
        self.record(None).await?;
        self.tell_views()
    }

    /// Whether the Narrator can fill seats with simulated players: only in a development build.
    #[cfg_attr(
        not(feature = "simulated-players"),
        expect(
            clippy::unused_self,
            reason = "only a development build has simulated players"
        )
    )]
    pub(super) fn can_fill(&self) -> bool {
        #[cfg(feature = "simulated-players")]
        return self.simulated.ready();
        #[cfg(not(feature = "simulated-players"))]
        false
    }
}
