//! People who watch a room without playing ([ADR 0096](../../../../../docs/adr/0096-watching-a-room.md)).
//!
//! Visibility: someone watching gets the public view, what everyone in the room is told, and nothing else.
//! Everyone is told that people can watch and how many are, but only whoever runs the room is told who, and
//! what the link is.

use hushfire_engine::name;
use hushfire_engine::screen::message::{FromScreen, Outcome};

use crate::room::identity::RoomId;
use crate::room::protocol::{
    Closed, Incoming, JoinError, Outgoing, PersonId, RoomMessage, RoomRequest, WatchAsk, WatchDesk,
    Watcher, Watches, Watching,
};
use crate::room::store::{Member, Part};
use crate::safety::{Decision, Question};

use super::{Table, TableError};

/// The most people who can watch a room at once.
const MOST: usize = 20;

impl Table {
    /// Whether someone watches the room, and doesn't play.
    pub(super) fn is_watching(&self, person: PersonId) -> bool {
        self.watchers().any(|m| m.id == person)
    }

    fn watchers(&self) -> impl Iterator<Item = &Member> {
        self.members.iter().filter(|m| m.part == Part::Watcher)
    }

    /// Whether someone in the room knows that a person is in it: everyone does, but for those who watch. A player knows
    /// of someone who has asked to follow them.
    pub(super) fn knows_of(&self, who: PersonId, person: &Member) -> bool {
        person.part != Part::Watcher
            || self.is_narrator(who)
            || self.is_lead(who)
            || self.seeing.is_known_to(who, person.id)
    }

    /// Why nobody else can watch now, if they can't.
    pub(super) fn cant_watch(&self) -> Option<JoinError> {
        if self.watch.is_none() || self.relayed.is_some() {
            // The link was turned off as they followed it.
            return Some(JoinError::NotFound);
        }
        (self.watchers().count() >= MOST).then_some(JoinError::Full)
    }

    /// Does what whoever leads the room asks about watching.
    pub(super) async fn watching(
        &mut self,
        from: PersonId,
        ask: WatchAsk,
    ) -> Result<(), TableError> {
        match ask {
            WatchAsk::Follow { seat } if self.is_watching(from) => self.ask_to_follow(from, seat),
            WatchAsk::Let { person, may } => self.let_follow(from, person, may),
            _ => {}
        }
        // Phones round a table have a screen of their own to share (ADR 0037).
        if !self.is_lead(from) || self.relayed.is_some() {
            return Ok(());
        }
        match ask {
            WatchAsk::Open if self.watch.is_none() => {
                let link = RoomId::random()?;
                self.store.let_watch(Some(&link)).await?;
                self.watch = Some(link);
            }
            WatchAsk::Close => {
                self.store.let_watch(None).await?;
                self.watch = None;
                let all: Vec<PersonId> = self.watchers().map(|m| m.id).collect();
                for person in all {
                    self.remove_because(person, Closed::NotWatched).await?;
                }
            }
            WatchAsk::Remove { person } if self.is_watching(person) => {
                self.send_out(from, person).await?;
            }
            WatchAsk::SetRules(rules) => self.set_watch_rules(rules),
            WatchAsk::Show { person, truth } => self.show_truth(person, truth),
            WatchAsk::Open
            | WatchAsk::Remove { .. }
            | WatchAsk::Follow { .. }
            | WatchAsk::Let { .. }
            | WatchAsk::Mark(_) => {}
        }
        Ok(())
    }

    /// Handles a message from someone who watches. They can report or block someone, read back through the chat
    /// and leave, ask to follow a player and point things out on their own overlays, and that's all.
    pub(super) async fn watcher_said(
        &mut self,
        connection: u64,
        from: PersonId,
        message: Incoming,
    ) -> Result<(), TableError> {
        match message {
            Incoming::Room(
                RoomRequest::Report { .. }
                | RoomRequest::ReportMessage { .. }
                | RoomRequest::Block { .. }
                | RoomRequest::Seen { .. }
                | RoomRequest::Rename { .. }
                | RoomRequest::Earlier { .. },
            ) => {
                self.said_of_room(connection, from, message).await?;
            }
            Incoming::Room(RoomRequest::Watching(ask @ WatchAsk::Follow { .. })) => {
                self.watching(from, ask).await?;
            }
            Incoming::Room(RoomRequest::Watching(WatchAsk::Mark(marks))) => self.mark(from, marks),
            Incoming::Room(RoomRequest::Leave) => self.remove(from).await?,
            Incoming::Screen(FromScreen::Answer { reference, .. })
            | Incoming::Room(RoomRequest::Act { reference, .. }) => {
                let outcome = Outcome::Refused {
                    reason: name!("not-allowed"),
                };
                self.settle(connection, from, reference, outcome).await?;
            }
            // Nothing their screen offers.
            _ => {}
        }
        Ok(())
    }

    /// Tells everyone about who watches, if that's changed for them.
    pub(super) fn tell_watching(&mut self) -> Result<(), TableError> {
        for (connection, person) in self.everyone() {
            let now = self.watching_for(person);
            let Some(open) = self.connections.get_mut(&connection) else {
                continue;
            };
            if open.watching == now {
                continue;
            }
            open.watching.clone_from(&now);
            self.send(connection, &Outgoing::Room(RoomMessage::Watching(now)))?;
        }
        Ok(())
    }

    /// Whether someone who watches may put the game on a stream, which depends on the youngest person playing it
    /// or running it ([ADR 0049](../../../../../docs/adr/0049-protections-for-minors.md)).
    pub(super) fn may_stream(&self, person: PersonId) -> bool {
        let Some(watcher) = self.watchers().find(|m| m.id == person) else {
            return false;
        };
        let others: Vec<_> = self
            .members
            .iter()
            .filter(|m| m.part != Part::Watcher)
            .collect();
        let rules = self.rules.last_read();
        // Each of them by their own country's rules, so the youngest one's age is looked at too.
        let lets = |m: &&Member| {
            let youngest = m.age.band;
            let asked = Question::Broadcast { youngest };
            rules.in_country(m.country).decide(watcher.person(), asked) == Decision::Allow
        };
        !others.is_empty() && others.iter().all(lets)
    }

    fn watching_for(&self, person: PersonId) -> Option<Watching> {
        let link = self.watch.as_ref()?;
        let here = self.watchers().filter(|m| self.is_here(m.id)).count();
        let photos = self.sees_photos(person);
        let runs = self.is_narrator(person) || self.is_lead(person);
        let told = |ids: Vec<PersonId>| {
            let members = self.members.iter().filter(|m| ids.contains(&m.id));
            members.map(|m| self.person(m, photos)).collect()
        };
        let [asks, followers] = self.followers(person).map(told);
        let shown: Vec<Watcher> = self
            .watchers()
            .filter_map(|m| {
                let watches = self.watches(m.id)?;
                Some(Watcher {
                    person: m.id,
                    watches,
                })
            })
            .collect();
        let is_truth = |w: &Watcher| matches!(w.watches, Watches::Truth(_));
        Some(Watching {
            count: u16::try_from(here).unwrap_or(u16::MAX),
            you: self.is_watching(person),
            streams: self.may_stream(person),
            rules: self.watch_rules(),
            truth: shown.iter().any(is_truth),
            shown: self.watches(person),
            marks: self.marks(person),
            asked: self.asked_to_follow(person),
            asks,
            followers,
            desk: runs.then(|| WatchDesk {
                link: link.as_str().to_owned(),
                people: self
                    .watchers()
                    .filter(|m| !self.is_out(m.id))
                    .map(|m| self.person(m, photos))
                    .collect(),
                shown,
                refused: self.refused_truth(),
            }),
        })
    }
}
