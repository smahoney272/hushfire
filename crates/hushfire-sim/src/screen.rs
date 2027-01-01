//! What one simulated player's screen has been sent, and the checks every message passes.
//!
//! Every message is checked as it arrives
//! ([testing.md](../../../docs/design/testing.md#simulated-players)):
//!
//! - it reads as exactly one of the messages the engine and the room define, with nothing left
//!   over, so a field the screen doesn't know about can't slip through;
//! - its place follows on from the last, and its story lines fit the story so far;
//! - its view is one this screen may have: a player gets their own seat's section and never the
//!   Narrator's, and never learns who else saw a line;
//! - every prompt can be answered, and every reply is to something this screen asked.
//!
//! What one screen can't tell alone, such as whether a player's section matches the Narrator's
//! copy of it, [`agree`] checks across screens.

use std::collections::BTreeSet;

use hushfire_engine::id::SeatId;
use hushfire_engine::screen::SCREEN_FORMAT;
use hushfire_engine::screen::message::{
    FromScreen, Outcome, Place, PromptAnswer, Room, Side, ToScreen, ViewUpdate,
};
use hushfire_engine::screen::prompt::Prompt;
use hushfire_engine::screen::view::{Line, Status, View};
use thiserror::Error;

use crate::random::possible;
use crate::wire::{Closed, Lobby, Received, RoomMessage, Sent};

/// Something wrong with what a screen was sent.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Problem {
    /// The message isn't one the screen knows.
    #[error("a message can't be read: {0}")]
    Unreadable(String),
    /// The message has something the screen's types don't, such as an unknown field.
    #[error("a message has more in it than the screen format has")]
    NotExact,
    /// The view is in another format version.
    #[error("a view is in format {0}")]
    Format(u32),
    /// The view's place doesn't follow on from the last one.
    #[error("a view's place went from {had:?} to {got:?}")]
    Place {
        /// The last place.
        had: Option<Place>,
        /// The new one.
        got: Place,
    },
    /// The view's story lines don't fit the story so far.
    #[error("a view's lines start after {before} lines, but the story had {had}")]
    Lines {
        /// How many lines the screen had.
        had: usize,
        /// How many the update said come before its lines.
        before: u32,
    },
    /// A player was sent the Narrator's section.
    #[error("a player was sent the Narrator's section")]
    NarratorSection,
    /// The Narrator wasn't sent their section.
    #[error("the Narrator wasn't sent their section")]
    NoNarratorSection,
    /// The Narrator was sent a player's section.
    #[error("the Narrator was sent a player's section")]
    PlayerSection,
    /// A seated player wasn't sent their own section.
    #[error("a player wasn't sent their own section")]
    NoPlayerSection,
    /// A player was sent another seat's section.
    #[error("seat {sent} was sent seat {got}'s section")]
    WrongSeat {
        /// The seat the room gave them.
        sent: SeatId,
        /// The seat whose section they got.
        got: SeatId,
    },
    /// A player's story says who else saw a line.
    #[error("a player's story says who else saw a line")]
    SharedLine,
    /// The table's seats aren't every seat in order.
    #[error("the seats aren't numbered in table order")]
    SeatOrder,
    /// Two prompts have the same identifier.
    #[error("two prompts are called `{0}`")]
    SamePrompt(String),
    /// A prompt offers no answer at all.
    #[error("prompt `{0}` can't be answered")]
    Unanswerable(String),
    /// A prompt's answer as it stands isn't one it accepts.
    #[error("prompt `{0}` has an answer it doesn't accept")]
    BadCurrent(String),
    /// A reply to something this screen never asked.
    #[error("a reply to reference {0}, which this screen never used")]
    UnaskedReply(u32),
    /// The lobby says this screen is someone who isn't in it.
    #[error("the lobby says this screen is someone who isn't in it")]
    NotInLobby,
    /// Screens disagree about what they share.
    #[error("screens disagree: {0}")]
    Disagree(String),
}

/// Who a screen belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Role {
    /// The Narrator, who opened the room.
    Narrator,
    /// A player, by the name they joined with.
    Player(String),
}

/// What one screen has been sent.
#[derive(Debug, Clone)]
pub struct Screen {
    role: Role,
    /// The seat the room gave this player, once a game has started.
    seat: Option<SeatId>,
    lobby: Option<Lobby>,
    view: Option<View>,
    place: Option<Place>,
    story: Vec<Line>,
    room: Option<Room>,
    closed: Option<Closed>,
    update: Option<Side>,
    /// Whether the next view catches up a new connection.
    catching_up: bool,
    asked: BTreeSet<u32>,
    next_reference: u32,
    replies: Vec<Outcome>,
    /// How many views this screen has been sent, on every connection.
    views: u64,
}

impl Screen {
    /// A screen that has been sent nothing.
    #[must_use]
    pub fn new(role: Role) -> Self {
        Self {
            role,
            seat: None,
            lobby: None,
            view: None,
            place: None,
            story: Vec::new(),
            room: None,
            closed: None,
            update: None,
            catching_up: true,
            asked: BTreeSet::new(),
            next_reference: 0,
            replies: Vec::new(),
            views: 0,
        }
    }

    /// Who it belongs to.
    #[must_use]
    pub fn role(&self) -> &Role {
        &self.role
    }

    /// The seat the room gave this player, once a game has started.
    #[must_use]
    pub fn seat(&self) -> Option<SeatId> {
        self.seat
    }

    /// The lobby, while there's no game.
    #[must_use]
    pub fn lobby(&self) -> Option<&Lobby> {
        self.lobby.as_ref()
    }

    /// The game's view, once a game has started.
    #[must_use]
    pub fn view(&self) -> Option<&View> {
        self.view.as_ref()
    }

    /// Where this screen is on its own timeline.
    #[must_use]
    pub fn place(&self) -> Option<Place> {
        self.place
    }

    /// The story so far.
    #[must_use]
    pub fn story(&self) -> &[Line] {
        &self.story
    }

    /// Who sits where, and when deadlines end.
    #[must_use]
    pub fn room(&self) -> Option<&Room> {
        self.room.as_ref()
    }

    /// Why this screen is no longer in the room, if it isn't.
    #[must_use]
    pub fn closed(&self) -> Option<Closed> {
        self.closed
    }

    /// Which side the server said must update, if the formats differ.
    #[must_use]
    pub fn must_update(&self) -> Option<Side> {
        self.update
    }

    /// Whether the game on this screen is over.
    #[must_use]
    pub fn ended(&self) -> bool {
        self.view
            .as_ref()
            .is_some_and(|v| v.table.status == Status::Ended)
    }

    /// Whether an answer is waiting for its reply.
    #[must_use]
    pub fn waiting(&self) -> bool {
        !self.asked.is_empty()
    }

    /// How many views this screen has been sent, on every connection.
    #[must_use]
    pub fn views(&self) -> u64 {
        self.views
    }

    /// The replies so far, in order.
    #[must_use]
    pub fn replies(&self) -> &[Outcome] {
        &self.replies
    }

    /// The prompts this screen can answer: a player's own, or the Narrator's own.
    #[must_use]
    pub fn prompts(&self) -> &[Prompt] {
        let Some(view) = &self.view else {
            return &[];
        };
        match &self.role {
            Role::Narrator => view.narrator.as_ref().map_or(&[], |n| &n.prompts),
            Role::Player(_) => view.you.as_ref().map_or(&[], |y| &y.prompts),
        }
    }

    /// Starts again on a new connection. With `kept`, the screen still has what it had, and says
    /// so in its hello. Without, it starts from nothing, as a reloaded page does.
    pub fn reconnect(&mut self, kept: bool) {
        self.catching_up = true;
        self.asked.clear();
        self.closed = None;
        if !kept {
            let views = self.views;
            *self = Self::new(self.role.clone());
            self.views = views;
        }
    }

    /// An answer to a prompt, as a message to send.
    pub fn answer(&mut self, answer: PromptAnswer) -> Sent {
        let reference = self.next_reference;
        self.next_reference = self.next_reference.wrapping_add(1);
        self.asked.insert(reference);
        Sent::Screen(FromScreen::Answer { reference, answer })
    }

    /// Takes a message the server sent, after checking it.
    ///
    /// # Errors
    ///
    /// Returns the first [`Problem`] with it.
    pub fn take(&mut self, text: &str) -> Result<Received, Problem> {
        let received = exact(text)?;
        match &received {
            Received::Screen(ToScreen::View(update)) => self.take_view(update)?,
            Received::Screen(ToScreen::Room(room)) => self.take_room(room)?,
            Received::Screen(ToScreen::Reply { reference, outcome }) => {
                if !self.asked.remove(reference) {
                    return Err(Problem::UnaskedReply(*reference));
                }
                self.replies.push(outcome.clone());
            }
            Received::Screen(ToScreen::Update { who }) => self.update = Some(*who),
            Received::Room(RoomMessage::Lobby(lobby)) => self.take_lobby(lobby)?,
            Received::Room(RoomMessage::Closed { reason }) => self.closed = Some(*reason),
            // Simulated players are all seated when the game starts, and seat nobody. What people
            // write is no part of the game they play.
            Received::Room(
                RoomMessage::Waiting { .. }
                | RoomMessage::Chat(_)
                | RoomMessage::Channels(_)
                | RoomMessage::Message(_)
                | RoomMessage::Unsaid(_)
                | RoomMessage::Narrators(_)
                | RoomMessage::Voice(_)
                | RoomMessage::Asks(_),
            ) => {}
        }
        Ok(received)
    }

    fn take_view(&mut self, update: &ViewUpdate) -> Result<(), Problem> {
        if update.format != SCREEN_FORMAT {
            return Err(Problem::Format(update.format));
        }
        let had = self.story.len();
        let got = update.place;
        let same = self.place.filter(|p| p.edition == got.edition);
        let in_step = match (same, self.catching_up) {
            // A screen that kept its story catches up from where it was.
            (Some(was), true) => got.step >= was.step,
            (Some(was), false) => got.step == was.step.saturating_add(1),
            (None, true) => true,
            // Anything else starts a new edition.
            (None, false) => got.step == 0,
        };
        if !in_step {
            return Err(Problem::Place {
                had: self.place,
                got,
            });
        }
        // The same edition carries on the story. A new one starts it again.
        let fits = match same {
            Some(_) => lines(update, had),
            None => update.lines_before == 0,
        };
        if !fits {
            return Err(Problem::Lines {
                had,
                before: update.lines_before,
            });
        }
        self.check_view(&update.view, &update.lines)?;
        self.story
            .truncate(usize::try_from(update.lines_before).unwrap_or(0));
        self.story.extend(update.lines.iter().cloned());
        self.place = Some(got);
        self.view = Some(update.view.clone());
        self.lobby = None;
        self.catching_up = false;
        self.views += 1;
        Ok(())
    }

    fn check_view(&mut self, view: &View, lines: &[Line]) -> Result<(), Problem> {
        let numbered = (0..)
            .zip(&view.table.seats)
            .all(|(n, s)| s.seat == SeatId(n));
        if !numbered {
            return Err(Problem::SeatOrder);
        }
        match &self.role {
            Role::Narrator => {
                if view.you.is_some() {
                    return Err(Problem::PlayerSection);
                }
                let narrator = view.narrator.as_ref().ok_or(Problem::NoNarratorSection)?;
                if let Some(seat) = narrator.seats.iter().find(|s| s.you.seat != s.seat) {
                    return Err(Problem::WrongSeat {
                        sent: seat.seat,
                        got: seat.you.seat,
                    });
                }
                check_prompts(&narrator.prompts)?;
                let copies = narrator.seats.iter().map(|s| &s.you.prompts);
                copies.into_iter().try_for_each(|p| check_prompts(p))?;
            }
            Role::Player(_) => {
                if view.narrator.is_some() {
                    return Err(Problem::NarratorSection);
                }
                if lines.iter().any(|l| !l.to.is_empty()) {
                    return Err(Problem::SharedLine);
                }
                let you = view.you.as_ref().ok_or(Problem::NoPlayerSection)?;
                match self.seat {
                    Some(sent) if sent != you.seat => {
                        return Err(Problem::WrongSeat {
                            sent,
                            got: you.seat,
                        });
                    }
                    Some(_) => {}
                    None => self.seat = Some(you.seat),
                }
                check_prompts(&you.prompts)?;
            }
        }
        Ok(())
    }

    fn take_room(&mut self, room: &Room) -> Result<(), Problem> {
        let numbered = (0..).zip(&room.people).all(|(n, p)| p.seat == SeatId(n));
        if !numbered {
            return Err(Problem::SeatOrder);
        }
        if let Role::Player(name) = &self.role
            && let Some(person) = room.people.iter().find(|p| &p.name == name)
        {
            match self.seat {
                Some(got) if got != person.seat => {
                    return Err(Problem::WrongSeat {
                        sent: person.seat,
                        got,
                    });
                }
                _ => self.seat = Some(person.seat),
            }
        }
        self.room = Some(room.clone());
        Ok(())
    }

    fn take_lobby(&mut self, lobby: &Lobby) -> Result<(), Problem> {
        let people = std::iter::once(&lobby.narrator).chain(&lobby.players);
        let me = people.into_iter().find(|p| p.id == lobby.you);
        let fits = match (&self.role, me) {
            (Role::Narrator, Some(me)) => me.id == lobby.narrator.id,
            (Role::Player(name), Some(me)) => &me.name == name && me.id != lobby.narrator.id,
            (_, None) => false,
        };
        if !fits {
            return Err(Problem::NotInLobby);
        }
        // The lobby replaces any game on the screen.
        self.view = None;
        self.place = None;
        self.story.clear();
        self.room = None;
        self.seat = None;
        self.lobby = Some(lobby.clone());
        Ok(())
    }
}

/// Whether an update's lines follow on from a story of `had` lines.
fn lines(update: &ViewUpdate, had: usize) -> bool {
    usize::try_from(update.lines_before).is_ok_and(|before| before == had)
}

/// Reads a message, and checks that the screen's types hold all of it.
fn exact(text: &str) -> Result<Received, Problem> {
    let unreadable = |error: serde_json::Error| Problem::Unreadable(error.to_string());
    let value: serde_json::Value = serde_json::from_str(text).map_err(unreadable)?;
    let received: Received = serde_json::from_value(value.clone()).map_err(unreadable)?;
    let again = serde_json::to_value(&received).map_err(unreadable)?;
    if again != value {
        return Err(Problem::NotExact);
    }
    Ok(received)
}

fn check_prompts(prompts: &[Prompt]) -> Result<(), Problem> {
    let mut ids = BTreeSet::new();
    for prompt in prompts {
        let id = || prompt.id.0.clone();
        if !ids.insert(&prompt.id) {
            return Err(Problem::SamePrompt(id()));
        }
        if possible(prompt).is_empty() {
            return Err(Problem::Unanswerable(id()));
        }
        if prompt.current.as_ref().is_some_and(|c| !prompt.accepts(c)) {
            return Err(Problem::BadCurrent(id()));
        }
    }
    Ok(())
}

/// Checks what screens of one game share, at a moment when every one of them has been sent
/// everything: the table is the same for all, and each player's section is exactly the
/// Narrator's copy of it.
///
/// # Errors
///
/// Returns a [`Problem::Disagree`] that says where they differ.
pub fn agree(narrator: &Screen, players: &[&Screen]) -> Result<(), Problem> {
    let disagree = |what: String| Err(Problem::Disagree(what));
    let Some(truth) = narrator.view() else {
        return disagree("the Narrator has no view".to_owned());
    };
    let Some(section) = &truth.narrator else {
        return disagree("the Narrator has no section".to_owned());
    };
    for player in players {
        let Some(view) = player.view() else {
            return disagree(format!("{:?} has no view", player.role()));
        };
        if view.table != truth.table {
            return disagree(format!("{:?} has another table", player.role()));
        }
        let copy = section
            .seats
            .iter()
            .find(|s| Some(s.seat) == player.seat())
            .map(|s| &s.you);
        if copy != view.you.as_ref() {
            return disagree(format!(
                "{:?}'s section isn't the Narrator's copy",
                player.role()
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use hushfire_engine::engine::Authority;
    use hushfire_engine::id::AuthorityEpoch;
    use hushfire_engine::input::Input;
    use hushfire_engine::name;
    use hushfire_engine::rng::Seed;
    use hushfire_engine::screen::feed::Feeds;
    use hushfire_engine::screen::message::{Person, Room};
    use hushfire_engine::screen::prompt::{Answer, PromptId};
    use hushfire_engine::visibility::Viewer;
    use hushfire_games::catalog;

    use super::*;

    const NAMES: [&str; 5] = ["Ana", "Cai", "Dee", "Eli", "Fay"];

    type Updates = Vec<(Viewer, ViewUpdate)>;

    fn text(message: &ToScreen) -> String {
        serde_json::to_string(message).unwrap()
    }

    fn view(update: ViewUpdate) -> String {
        text(&ToScreen::View(Box::new(update)))
    }

    fn room() -> String {
        let people = (0..).zip(NAMES).map(|(seat, name)| Person {
            seat: SeatId(seat),
            name: name.to_owned(),
            pronouns: None,
            picture: None,
            photo: None,
            connected: true,
        });
        text(&ToScreen::Room(Room {
            people: people.collect(),
            deadlines: Vec::new(),
            now: 0,
            game: None,
            pack: None,
            number: None,
            modifiers: Vec::new(),
            left_out: Vec::new(),
            without: Vec::new(),
        }))
    }

    /// Plays a few of the Narrator's steps in a real game, and returns every viewer's first update
    /// and the updates that followed.
    fn updates() -> (Updates, Updates) {
        let werewolf = catalog::built_in().unwrap().find("werewolf").unwrap();
        let game = werewolf.build(5).unwrap();
        let mut engine = Authority::new(&game, Seed::from_u64(0), AuthorityEpoch(0), None);
        engine.submit(Input::Start).unwrap();
        let mut feeds = Feeds::new();
        let viewers = [
            Viewer::Truth,
            Viewer::Seat(SeatId(0)),
            Viewer::Seat(SeatId(1)),
        ];
        let first = viewers
            .iter()
            .map(|v| (*v, feeds.join(&engine, *v, None, 9)))
            .collect();
        let deal = PromptAnswer {
            prompt: PromptId("deal-roles".to_owned()),
            for_seat: None,
            answer: Answer::Acknowledge,
        };
        engine.answer(Viewer::Truth, &deal).unwrap();
        let later = feeds.update(&engine, || 9);
        (first, later)
    }

    fn of(updates: &[(Viewer, ViewUpdate)], viewer: Viewer) -> ViewUpdate {
        updates
            .iter()
            .find(|(v, _)| *v == viewer)
            .unwrap()
            .1
            .clone()
    }

    #[test]
    fn a_screen_takes_its_own_updates_in_order() {
        let (first, later) = updates();
        let mut narrator = Screen::new(Role::Narrator);
        narrator.take(&view(of(&first, Viewer::Truth))).unwrap();
        narrator.take(&view(of(&later, Viewer::Truth))).unwrap();
        assert_eq!(narrator.views(), 2);
        let mut ana = Screen::new(Role::Player("Ana".to_owned()));
        ana.take(&room()).unwrap();
        ana.take(&view(of(&first, Viewer::Seat(SeatId(0)))))
            .unwrap();
        assert_eq!(ana.seat(), Some(SeatId(0)));
    }

    #[test]
    fn a_player_sent_the_narrators_section_is_caught() {
        let (first, _) = updates();
        let mut ana = Screen::new(Role::Player("Ana".to_owned()));
        let leak = ana.take(&view(of(&first, Viewer::Truth)));
        assert_eq!(leak.unwrap_err(), Problem::NarratorSection);
    }

    #[test]
    fn a_player_sent_another_seats_section_is_caught() {
        let (first, _) = updates();
        let mut ana = Screen::new(Role::Player("Ana".to_owned()));
        ana.take(&room()).unwrap();
        let leak = ana.take(&view(of(&first, Viewer::Seat(SeatId(1)))));
        let wrong = Problem::WrongSeat {
            sent: SeatId(0),
            got: SeatId(1),
        };
        assert_eq!(leak.unwrap_err(), wrong);
    }

    #[test]
    fn a_skipped_or_repeated_update_is_caught() {
        let (first, later) = updates();
        let mut narrator = Screen::new(Role::Narrator);
        narrator.take(&view(of(&first, Viewer::Truth))).unwrap();
        let mut skipped = of(&later, Viewer::Truth);
        skipped.place.step += 1;
        let problem = narrator.take(&view(skipped)).unwrap_err();
        assert!(matches!(problem, Problem::Place { .. }), "{problem}");
        let repeated = narrator.take(&view(of(&first, Viewer::Truth))).unwrap_err();
        assert!(matches!(repeated, Problem::Place { .. }), "{repeated}");
    }

    #[test]
    fn lines_that_dont_follow_the_story_are_caught() {
        let (first, later) = updates();
        let mut narrator = Screen::new(Role::Narrator);
        narrator.take(&view(of(&first, Viewer::Truth))).unwrap();
        let mut gap = of(&later, Viewer::Truth);
        gap.lines_before += 1;
        let problem = narrator.take(&view(gap)).unwrap_err();
        assert!(matches!(problem, Problem::Lines { .. }), "{problem}");
    }

    #[test]
    fn a_field_the_screen_format_doesnt_have_is_caught() {
        let (first, _) = updates();
        let mut value =
            serde_json::to_value(ToScreen::View(Box::new(of(&first, Viewer::Truth)))).unwrap();
        value["view"]["view"]["secret"] = serde_json::json!("the werewolf is Ana");
        let mut narrator = Screen::new(Role::Narrator);
        let problem = narrator.take(&value.to_string()).unwrap_err();
        assert_eq!(problem, Problem::NotExact);
    }

    #[test]
    fn a_reply_to_something_never_asked_is_caught() {
        let mut ana = Screen::new(Role::Player("Ana".to_owned()));
        let reply = text(&ToScreen::Reply {
            reference: 4,
            outcome: Outcome::Accepted,
        });
        assert_eq!(ana.take(&reply).unwrap_err(), Problem::UnaskedReply(4));
    }

    #[test]
    fn screens_that_disagree_about_a_players_section_are_caught() {
        let (first, _) = updates();
        let mut narrator = Screen::new(Role::Narrator);
        narrator.take(&view(of(&first, Viewer::Truth))).unwrap();
        let mut ana = Screen::new(Role::Player("Ana".to_owned()));
        ana.take(&room()).unwrap();
        let mut update = of(&first, Viewer::Seat(SeatId(0)));
        agree(&narrator, &[&ana]).unwrap_err();
        ana.take(&view(update.clone())).unwrap();
        agree(&narrator, &[&ana]).unwrap();
        let you = update.view.you.as_mut().unwrap();
        you.told.push(hushfire_engine::screen::view::Told {
            about: hushfire_engine::layers::Subject::Seat(SeatId(1)),
            fact: hushfire_engine::id::Fact(name!("role")),
            value: hushfire_engine::screen::text::Detail::Nothing,
        });
        let mut told = Screen::new(Role::Player("Ana".to_owned()));
        told.take(&room()).unwrap();
        told.take(&view(update)).unwrap();
        let problem = agree(&narrator, &[&told]).unwrap_err();
        assert!(matches!(problem, Problem::Disagree(_)), "{problem}");
    }
}
