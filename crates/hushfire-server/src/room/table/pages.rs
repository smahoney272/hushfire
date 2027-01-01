//! Wills and notes: what players write to be read once the table is told of a death
//! ([ADR 0186](../../../../../docs/adr/0186-wills-and-deafening.md)).
//!
//! Visibility: only its writer reads a page until it's found, not even the Narrator. Then it's a message in the open
//! channel, which names whoever it was found with. Only the Narrator is told who wrote it and that it's a forgery.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_board as board;
use hushfire_board::{WillShown, Wills};
use hushfire_engine::id::SeatId;
use tokio::time::Instant;
use uuid::Uuid;

use super::{Playing, Table, TableError, unix_now};
use crate::room::protocol::{
    Channel, FoundWith, Outgoing, OwnPage, PersonId, RoomMessage, SayRefused, WillPage, Words,
};
use crate::room::store::chat::{Found, Message};
use crate::room::store::pages::Pages;

/// A game's wills, as the room knows them.
#[derive(Default)]
pub(super) struct Left {
    /// The wills, and how many batches the game had when they were worked out. Nothing in a game without them.
    now: Option<(usize, Option<Wills>)>,
    /// What everyone's written, once it's been read.
    pages: Option<BTreeMap<PersonId, Pages>>,
    /// The deaths whose wills have been found.
    seen: BTreeSet<(SeatId, u32)>,
    /// What's been found and hasn't been read out yet.
    waiting: Vec<board::Found>,
}

const fn page(page: board::Page) -> WillPage {
    match page {
        board::Page::Will => WillPage::Will,
        board::Page::Note => WillPage::Note,
        board::Page::Forgery => WillPage::Forgery,
    }
}

/// As someone who can read it sees whose death a message was found with.
pub(super) fn found_with(found: Found, truth: bool) -> FoundWith {
    let page = match found.page {
        WillPage::Forgery if !truth => WillPage::Will,
        page => page,
    };
    FoundWith {
        seat: found.victim,
        page,
    }
}

impl Playing {
    /// The wills as the game stands. What's been found since is left waiting to be read out.
    fn wills(&mut self) -> Result<Option<Wills>, TableError> {
        let batches = self.board.saved().batches().count();
        let left = &mut self.left;
        // What was found before the room opened was read out then.
        let opened = left.now.is_none();
        if left.now.as_ref().is_some_and(|(at, _)| *at == batches) {
            return Ok(left.now.as_ref().and_then(|(_, wills)| wills.clone()));
        }
        let now = self.board.wills()?;
        left.now = Some((batches, now.clone()));
        let Some(wills) = now else {
            return Ok(None);
        };
        let deaths = wills.found.iter().map(|found| (found.victim, found.nth));
        let before = std::mem::replace(&mut left.seen, deaths.collect());
        let is_new =
            |found: &&board::Found| !opened && !before.contains(&(found.victim, found.nth));
        left.waiting.extend(wills.found.iter().filter(is_new));
        Ok(Some(wills))
    }
}

impl Table {
    /// Reads out what's been found with whoever the table has just been told is dead.
    pub(super) async fn find_wills(&mut self) -> Result<(), TableError> {
        let Some(playing) = &mut self.playing else {
            return Ok(());
        };
        if playing.wills()?.is_none() {
            return Ok(());
        }
        if playing.left.pages.is_none() {
            playing.left.pages = Some(self.store.pages(playing.number).await?);
        }
        let found = std::mem::take(&mut playing.left.waiting);
        for found in found {
            let will = match found.will {
                WillShown::Own => Some((found.victim, WillPage::Will)),
                WillShown::Forged(by) => Some((by, WillPage::Forgery)),
                WillShown::Lost => None,
            };
            let note = found.note.map(|by| (by, WillPage::Note));
            for (by, page) in will.into_iter().chain(note) {
                let found = Found {
                    victim: found.victim,
                    nth: found.nth,
                    page,
                };
                self.read_out(by, found).await?;
            }
        }
        if self
            .playing
            .as_ref()
            .is_some_and(|p| p.ended && !p.left.is_forgotten())
        {
            self.store.forget_pages().await?;
            if let Some(playing) = &mut self.playing {
                playing.left.pages = Some(BTreeMap::new());
            }
        }
        Ok(())
    }

    /// Sends what a seat wrote to everyone, as a message in the open channel. Nobody is told of one that can't be.
    async fn read_out(&mut self, by: SeatId, found: Found) -> Result<(), TableError> {
        let Some(playing) = &self.playing else {
            return Ok(());
        };
        let Some(writer) = playing.seats.get(&by).copied() else {
            return Ok(());
        };
        let pages = playing.left.pages.as_ref().and_then(|all| all.get(&writer));
        let words = pages.and_then(|pages| pages.get(&found.page)).cloned();
        let mut channels = self.talk.of_game(playing)?.iter();
        let open = channels
            .find(|c| c.open && !c.private)
            .map(|c| c.id.clone());
        let (Some(words), Some(open)) = (words, open) else {
            return Ok(());
        };
        let Some(account) = self
            .members
            .iter()
            .find(|m| m.id == writer)
            .map(|m| m.account)
        else {
            return Ok(());
        };
        // Whatever stops them writing now stops this too.
        if self.may_not_write(writer) {
            return Ok(());
        }
        let Ok(words) = self.allowed(&Words(words)) else {
            return Ok(());
        };
        let channel = Channel {
            id: Some(open),
            ..Channel::default()
        };
        let (readers, sealed) = self.readers_of(writer, &channel)?;
        let message = Message {
            id: Uuid::new_v4(),
            game: self.game_now(),
            readers,
            sealed,
            whispered_to: None,
            found: Some(found),
            channel,
            person: writer,
            seat: Some(by),
            unnamed: true,
            narrator: false,
            words,
            earlier_words: Vec::new(),
            claim: None,
            at: unix_now(),
            removed: None,
            reactions: Vec::new(),
        };
        // Going back over a death and through it again finds nothing twice.
        if self.store.say(&message, account).await? {
            self.deliver(&message)?;
        }
        Ok(())
    }

    fn may_not_write(&self, person: PersonId) -> bool {
        self.moderated.is_silenced(person) || self.talk.muted.contains(&person)
    }

    /// The pages someone can write now, as they are so far.
    pub(super) fn pages_for(&mut self, person: PersonId) -> Result<Vec<OwnPage>, TableError> {
        let seat = self.seat_held(person);
        if self.may_not_write(person) {
            return Ok(Vec::new());
        }
        let Some((playing, seat)) = self.playing.as_mut().filter(|p| !p.ended).zip(seat) else {
            return Ok(Vec::new());
        };
        let Some(wills) = playing.wills()? else {
            return Ok(Vec::new());
        };
        let theirs = playing.left.pages.as_ref().and_then(|all| all.get(&person));
        let can = wills.writers.iter().filter(|(_, who)| who.contains(&seat));
        let pages = can.map(|(which, _)| {
            let page = page(*which);
            let words = theirs.and_then(|pages| pages.get(&page));
            let words = Words(words.cloned().unwrap_or_default());
            OwnPage { page, words }
        });
        Ok(pages.collect())
    }

    /// Keeps what someone writes on one of their pages.
    pub(super) async fn keep_page(
        &mut self,
        connection: u64,
        reference: u32,
        from: PersonId,
        (page, words): (WillPage, Words),
    ) -> Result<(), TableError> {
        let refused = self.keeps(from, page, &words).await?.err();
        let answer = RoomMessage::Sent { reference, refused };
        self.send(connection, &Outgoing::Room(answer))
    }

    async fn keeps(
        &mut self,
        from: PersonId,
        page: WillPage,
        words: &Words,
    ) -> Result<Result<(), SayRefused>, TableError> {
        if self.moderated.is_silenced(from) {
            return Ok(Err(SayRefused::Silenced));
        }
        if self.talk.muted.contains(&from) {
            return Ok(Err(SayRefused::Muted));
        }
        if !self.pages_for(from)?.iter().any(|own| own.page == page) {
            return Ok(Err(SayRefused::Closed));
        }
        let words = match self.allowed(words) {
            Ok(words) => Some(words),
            Err(SayRefused::NoWords) => None,
            Err(refused) => return Ok(Err(refused)),
        };
        if !self.talk.spend(from, Instant::now()) {
            return Ok(Err(SayRefused::TooFast));
        }
        let Some(playing) = &mut self.playing else {
            return Ok(Err(SayRefused::Closed));
        };
        if playing.left.pages.is_none() {
            playing.left.pages = Some(self.store.pages(playing.number).await?);
        }
        let all = playing.left.pages.get_or_insert_default();
        let theirs = all.entry(from).or_default();
        match words {
            Some(words) => theirs.insert(page, words),
            None => theirs.remove(&page),
        };
        self.store.keep_pages(playing.number, from, theirs).await?;
        Ok(Ok(()))
    }
}

impl Left {
    fn is_forgotten(&self) -> bool {
        self.pages.as_ref().is_some_and(BTreeMap::is_empty)
    }
}
