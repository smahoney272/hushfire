//! People watching who are shown more than the table: what a player sees, if that player lets them, or the whole
//! truth ([ADR 0166](../../../../../docs/adr/0166-seeing-more-than-the-table.md)).
//!
//! Visibility: everyone in the room is told what's possible and whether anyone is shown the truth. A player is told
//! who has asked to follow them and who does. Only whoever runs the room is told who's shown what. Nothing here is
//! kept: a restart puts everyone watching back to the public table.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_board::{Board, BoardError};
use hushfire_engine::id::SeatId;
use hushfire_engine::screen::feed::Feeds;
use hushfire_engine::screen::message::{DeadlineEnd, Room, ToScreen};
use hushfire_engine::screen::view::View;
use hushfire_engine::visibility::Viewer;
use tokio::time::Instant;

use crate::room::protocol::{Marks, Outgoing, PersonId, Truth, WatchRules, Watches};
use crate::room::socket;

use super::{Table, TableError, edition, ends, unix_now, until};

/// The most arrows someone can have on their overlays.
const ARROWS: usize = 20;

/// The longest the delay can be, in minutes.
const LONGEST: u8 = 60;

/// Whose view someone is sent, and of which moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sees {
    /// Their own, now. For someone watching, that's the public one or the one of a player they follow.
    Now(Viewer),
    /// The whole truth, now, for someone who doesn't run the game.
    Truth,
    /// A view of the game as it stood a while ago.
    Behind(Viewer),
}

/// Who watching is shown more than the table.
#[derive(Debug, Default)]
pub(super) struct Seeing {
    rules: WatchRules,
    /// Who's shown the truth, and how.
    truth: BTreeMap<PersonId, Truth>,
    /// Whom the truth couldn't be shown to, when that was last asked.
    refused: Option<PersonId>,
    /// Who follows which player, in the game being played.
    follows: BTreeMap<PersonId, PersonId>,
    /// What each of them points out on their own overlays, in the game being played.
    marks: BTreeMap<PersonId, Marks>,
    /// Who has asked which player.
    asks: BTreeMap<PersonId, PersonId>,
    /// Who was refused or stopped by which player. They can't ask that player again in this game.
    declined: BTreeSet<(PersonId, PersonId)>,
    /// The game that players have agreed in.
    game: Option<i32>,
    /// The game as it stood a while ago, while someone sees that.
    behind: Option<Behind>,
}

/// A game as it stood a while ago.
#[derive(Debug)]
struct Behind {
    number: i32,
    board: Board,
    batches: usize,
    /// The seats in the game then.
    seats: Vec<SeatId>,
    feeds: Feeds,
}

impl Seeing {
    /// Whether a player knows of someone watching, because they've asked to follow them or do.
    pub(super) fn is_known_to(&self, player: PersonId, watcher: PersonId) -> bool {
        self.asks.get(&watcher) == Some(&player) || self.follows.get(&watcher) == Some(&player)
    }

    /// Stops someone following a player, and asking them again.
    pub(super) fn part(&mut self, player: PersonId, watcher: PersonId) {
        if self.is_known_to(player, watcher) {
            self.asks.remove(&watcher);
            self.follows.remove(&watcher);
            self.declined.insert((watcher, player));
        }
    }

    /// How far behind the delay is, in seconds.
    fn delay(&self, minute: std::time::Duration) -> u32 {
        let seconds = minute.as_secs().saturating_mul(self.rules.minutes.into());
        u32::try_from(seconds).unwrap_or(u32::MAX)
    }
}

/// The truth as someone who doesn't run the game sees it, without what whoever does can do.
fn to_look_at(mut view: View) -> View {
    if let Some(narrator) = &mut view.narrator {
        narrator.prompts.clear();
        narrator.decisions.clear();
        narrator.timers.clear();
        narrator.warnings.clear();
    }
    view
}

impl Table {
    /// Whether people watching here can ever be shown more than the table. A room that's in no space or group is for
    /// people with its link, and is watched with public facts only (ADR 0096).
    pub(super) fn may_show_more(&self) -> bool {
        self.rules.place().is_some() && self.relayed.is_none()
    }

    /// Whether someone watching may be shown the truth now. In a game that the rules run, whoever leads it is a player,
    /// and could be the one watching.
    fn may_be_shown(&self, person: PersonId, truth: Truth) -> bool {
        self.may_show_more()
            && !self.by_rules()
            && (truth == Truth::Live || self.may_stream(person))
    }

    /// What someone watching is shown besides the table, or will be once the delay has passed.
    pub(super) fn watches(&self, person: PersonId) -> Option<Watches> {
        if !self.is_watching(person) {
            return None;
        }
        if let Some(truth) = self.seeing.truth.get(&person) {
            return self
                .may_be_shown(person, *truth)
                .then_some(Watches::Truth(*truth));
        }
        let player = self.seeing.follows.get(&person)?;
        let open = self.may_show_more() && self.seeing.rules.follow;
        let seat = self.seat_held(*player).filter(|_| open)?;
        Some(Watches::Follows(seat))
    }

    /// Whether something they're shown is delayed.
    const fn is_delayed(&self, watches: Watches) -> bool {
        match watches {
            Watches::Truth(truth) => matches!(truth, Truth::Delayed),
            Watches::Follows(_) => !self.seeing.rules.live,
        }
    }

    /// Whose view someone is sent. Until the delay has passed, someone who sees the game late sees the public table.
    pub(super) fn sees(&self, person: PersonId) -> Sees {
        let own = Sees::Now(self.viewer(person));
        let Some(watches) = self.watches(person) else {
            return own;
        };
        let viewer = match watches {
            Watches::Truth(_) => Viewer::Truth,
            Watches::Follows(seat) => Viewer::Seat(seat),
        };
        if !self.is_delayed(watches) {
            return match viewer {
                Viewer::Truth => Sees::Truth,
                other => Sees::Now(other),
            };
        }
        let was_there = |behind: &Behind| match viewer {
            Viewer::Seat(seat) => behind.seats.contains(&seat),
            Viewer::Public | Viewer::Truth => true,
        };
        match &self.seeing.behind {
            Some(behind) if was_there(behind) => Sees::Behind(viewer),
            _ => own,
        }
    }

    /// Whether anyone here sees the game late.
    fn has_late(&self) -> bool {
        self.playing.is_some()
            && self
                .connections
                .values()
                .filter_map(|c| self.watches(c.person))
                .any(|watches| self.is_delayed(watches))
    }

    /// When what's seen late next changes.
    pub(super) fn late_wakes_at(&self) -> Option<Instant> {
        let playing = self.playing.as_ref().filter(|_| self.has_late())?;
        let behind = self.seeing.behind.as_ref();
        let had = behind
            .filter(|behind| behind.number == playing.number)
            .map_or(0, |behind| behind.batches);
        let at = playing.board.saved().next_at(had)?;
        let due = at.saturating_add(self.seeing.delay(self.timing.delay_minute));
        Some(Instant::now() + until(due))
    }

    /// Changes the rules, as whoever leads the room asks.
    pub(super) fn set_watch_rules(&mut self, rules: WatchRules) {
        if !self.may_show_more() {
            return;
        }
        let rules = WatchRules {
            minutes: rules.minutes.clamp(1, LONGEST),
            ..rules
        };
        let had = std::mem::replace(&mut self.seeing.rules, rules);
        // A player agreed to being followed that far behind, and has to be asked again for any sooner.
        let sooner = !had.live && (rules.live || rules.minutes < had.minutes);
        if sooner {
            self.seeing.asks.clear();
            self.seeing.follows.clear();
        }
    }

    /// Shows someone watching the truth or stops, as whoever leads the room asks.
    pub(super) fn show_truth(&mut self, person: PersonId, truth: Option<Truth>) {
        self.seeing.refused = None;
        let Some(truth) = truth else {
            self.seeing.truth.remove(&person);
            return;
        };
        if !self.is_watching(person) {
            return;
        }
        if self.may_be_shown(person, truth) {
            self.seeing.truth.insert(person, truth);
        } else if self.may_be_shown(person, Truth::Live) {
            self.seeing.refused = Some(person);
        }
    }

    /// Someone watching asks to see what a player sees, or goes back to the table.
    pub(super) fn ask_to_follow(&mut self, from: PersonId, seat: Option<SeatId>) {
        self.seeing.asks.remove(&from);
        self.seeing.follows.remove(&from);
        let open = self.may_show_more() && self.seeing.rules.follow;
        let playing = self.playing.as_ref().filter(|p| open && !p.ended);
        let Some(player) = seat.and_then(|seat| playing?.holder(seat)) else {
            return;
        };
        if !self.seeing.declined.contains(&(from, player)) && !self.is_simulated(player) {
            self.seeing.asks.insert(from, player);
        }
    }

    /// A player lets someone who asked see what they see, or refuses or stops them.
    pub(super) fn let_follow(&mut self, player: PersonId, watcher: PersonId, may: bool) {
        if !may {
            self.seeing.part(player, watcher);
        } else if self.seeing.asks.get(&watcher) == Some(&player) {
            self.seeing.asks.remove(&watcher);
            self.seeing.follows.insert(watcher, player);
        }
    }

    /// Changes what someone watching points out on their own overlays. A seat nobody's in is left out.
    pub(super) fn mark(&mut self, from: PersonId, mut marks: Marks) {
        let Some(playing) = self.playing.as_ref().filter(|_| self.is_watching(from)) else {
            return;
        };
        let is_held = |seat: &SeatId| playing.holder(*seat).is_some();
        marks.seats.retain(is_held);
        let arrows = marks.arrows.into_iter();
        marks.arrows = arrows
            .filter(|arrow| arrow.from != arrow.to && is_held(&arrow.from) && is_held(&arrow.to))
            .take(ARROWS)
            .collect();
        self.seeing.marks.insert(from, marks);
    }

    /// What someone watching points out, if it's anything.
    pub(super) fn marks(&self, person: PersonId) -> Option<Marks> {
        let marks = self.seeing.marks.get(&person)?;
        let some = !marks.seats.is_empty() || !marks.arrows.is_empty();
        some.then(|| marks.clone())
    }

    /// The rules, where there can be any.
    pub(super) fn watch_rules(&self) -> Option<WatchRules> {
        self.may_show_more().then_some(self.seeing.rules)
    }

    /// Whom the truth couldn't be shown to, when that was last asked.
    pub(super) const fn refused_truth(&self) -> Option<PersonId> {
        self.seeing.refused
    }

    /// The seat of the player someone watching has asked, if they're waiting for an answer.
    pub(super) fn asked_to_follow(&self, person: PersonId) -> Option<SeatId> {
        self.seat_held(*self.seeing.asks.get(&person)?)
    }

    /// Who's asked to follow a player, and who follows them.
    pub(super) fn followers(&self, player: PersonId) -> [Vec<PersonId>; 2] {
        [&self.seeing.asks, &self.seeing.follows].map(|all| {
            let theirs = all.iter().filter(|(_, whom)| **whom == player);
            theirs.map(|(watcher, _)| *watcher).collect()
        })
    }

    /// Moves what's seen late on, and starts the screens of anyone who's now shown something else afresh.
    pub(super) fn tell_seeing(&mut self) -> Result<(), TableError> {
        let game = self.playing.as_ref().map(|p| p.number);
        let here: BTreeSet<PersonId> = self.members.iter().map(|m| m.id).collect();
        let seeing = &mut self.seeing;
        if seeing.game != game {
            // A player agrees for one game.
            seeing.game = game;
            seeing.asks.clear();
            seeing.follows.clear();
            seeing.declined.clear();
            seeing.marks.clear();
        }
        seeing.truth.retain(|person, _| here.contains(person));
        seeing.marks.retain(|person, _| here.contains(person));
        for all in [&mut seeing.asks, &mut seeing.follows] {
            all.retain(|watcher, player| here.contains(watcher) && here.contains(player));
        }
        self.catch_up_late()?;
        if self.playing.is_none() {
            return Ok(());
        }
        for (connection, person) in self.everyone() {
            let was = self.connections.get(&connection).and_then(|c| c.sees);
            if was.is_some_and(|was| was != self.sees(person)) {
                self.open_screen(connection, person, None)?;
            }
        }
        Ok(())
    }

    /// Brings the game that's seen late up to the end of the delay, and tells whoever sees it.
    fn catch_up_late(&mut self) -> Result<(), TableError> {
        let playing = self.playing.as_ref().filter(|_| self.has_late());
        let Some(playing) = playing else {
            self.seeing.behind = None;
            return Ok(());
        };
        let then = unix_now().saturating_sub(self.seeing.delay(self.timing.delay_minute));
        let batches = playing.board.saved().batches_by(then);
        let number = playing.number;
        let had = self.seeing.behind.take().filter(|b| b.number == number);
        if had.as_ref().is_some_and(|had| had.batches == batches) {
            self.seeing.behind = had;
            return Ok(());
        }
        let Some(board) = playing.board.after(batches)? else {
            return Ok(());
        };
        let mut feeds = had.map_or_else(Feeds::default, |had| had.feeds);
        let mut last = edition()?;
        let authority = board.authority().map_err(BoardError::from)?;
        let seats = authority.state().seats.clone();
        let updates = feeds.update_as(
            || {
                // If randomness runs out part way, an edition still has to differ from the last.
                last = edition().unwrap_or_else(|_| last.wrapping_add(0x9E37_79B1));
                last
            },
            |viewer| (to_look_at(authority.view(viewer)), authority.story(viewer)),
        );
        let mut texts = Vec::new();
        for (viewer, mut update) in updates {
            update.add_texts(|id| board.text(id).map(str::to_owned));
            let view = ToScreen::View(Box::new(update));
            texts.push((viewer, socket::text(&Outgoing::Screen(view))?));
        }
        drop(authority);
        self.seeing.behind = Some(Behind {
            number,
            board,
            batches,
            seats,
            feeds,
        });
        for (connection, person) in self.everyone() {
            let was = self.connections.get(&connection).and_then(|c| c.sees);
            let sees = self.sees(person);
            let Sees::Behind(viewer) = sees else {
                continue;
            };
            if was != Some(sees) {
                continue;
            }
            // The names and timers come first, so the view can be drawn with them.
            if let Some(room) = self.room_for(person) {
                self.send(connection, &Outgoing::Screen(ToScreen::Room(room)))?;
            }
            if let Some((_, text)) = texts.iter().find(|(whose, _)| *whose == viewer) {
                self.send_text(connection, text);
            }
        }
        Ok(())
    }

    /// Who sits where and when deadlines end, as one person is told: someone who sees the game late has the deadlines
    /// of then, as much later as they see them.
    pub(super) fn room_for(&self, person: PersonId) -> Option<Room> {
        let mut room = self.room_now(self.sees_photos(person))?;
        if let (Sees::Behind(_), Some(behind)) = (self.sees(person), &self.seeing.behind) {
            let delay = self.seeing.delay(self.timing.delay_minute);
            let then = ends(&behind.board.timers(), &BTreeMap::new(), &BTreeMap::new());
            let later = then.into_iter().map(|(id, end)| DeadlineEnd {
                id,
                ends_at: end.saturating_add(delay),
            });
            room.deadlines = later.collect();
        }
        Some(room)
    }

    /// Whether someone is told of the room apart from the rest, because they see it late.
    pub(super) fn is_late(&self, person: PersonId) -> bool {
        matches!(self.sees(person), Sees::Behind(_))
    }

    /// What someone's screen needs to draw what they see from the start, or from what it has.
    pub(super) fn whole_view(
        &mut self,
        sees: Sees,
        have: Option<hushfire_engine::screen::message::Place>,
    ) -> Result<Option<Outgoing>, TableError> {
        let edition = edition()?;
        let Some(playing) = &mut self.playing else {
            return Ok(None);
        };
        let (board, feeds, viewer) = match (sees, &mut self.seeing.behind) {
            (Sees::Now(viewer), _) => (&playing.board, &mut playing.feeds, viewer),
            (Sees::Truth, _) => (&playing.board, &mut playing.shown, Viewer::Truth),
            (Sees::Behind(viewer), Some(behind)) => (&behind.board, &mut behind.feeds, viewer),
            (Sees::Behind(_), None) => return Ok(None),
        };
        let authority = board.authority().map_err(BoardError::from)?;
        let mut update = feeds.join_as(viewer, have, edition, |viewer| {
            let view = authority.view(viewer);
            let view = if matches!(sees, Sees::Now(_)) {
                view
            } else {
                to_look_at(view)
            };
            (view, authority.story(viewer))
        });
        update.add_texts(|id| board.text(id).map(str::to_owned));
        let view = ToScreen::View(Box::new(update));
        Ok(Some(Outgoing::Screen(view)))
    }

    /// What people watching who are shown the truth as it happens have new to see.
    pub(super) fn truth_updates(&mut self) -> Result<Vec<(Sees, Outgoing)>, TableError> {
        let mut last = edition()?;
        let Some(playing) = &mut self.playing else {
            return Ok(Vec::new());
        };
        let board = &playing.board;
        let authority = board.authority().map_err(BoardError::from)?;
        let updates = playing.shown.update_as(
            || {
                last = edition().unwrap_or_else(|_| last.wrapping_add(0x9E37_79B1));
                last
            },
            |viewer| (to_look_at(authority.view(viewer)), authority.story(viewer)),
        );
        let ready = updates.into_iter().map(|(_, mut update)| {
            update.add_texts(|id| board.text(id).map(str::to_owned));
            let view = ToScreen::View(Box::new(update));
            (Sees::Truth, Outgoing::Screen(view))
        });
        Ok(ready.collect())
    }
}
