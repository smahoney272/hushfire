//! Reporting someone in the room ([safety.md section 4](../../../../../docs/design/safety.md#4-reports)).
//!
//! Visibility: the evidence is what the reporter's own screen would be sent if it connected again
//! now, built by the code that sends it. So it holds nothing they couldn't see, but for two things about a
//! reported message: who wrote it, if they aren't told, and its words, if it's been taken down. Whom they heard
//! talking comes from their own app, and only what they could have heard is kept. So do captions, and only ones they
//! were sent are kept. Nobody but the reporter is told a report was made, on any of their connections but the one
//! that made it.

use hushfire_board::BoardError;
use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::screen::message::{Room, ViewUpdate};
use serde::Serialize;
use uuid::Uuid;

use crate::moderation::store::NewReport;
use crate::moderation::{About, Category, Someone};
use crate::room::protocol::voice::{Caption, Spoke};
use crate::room::protocol::{
    ChatMessage, Lobby, LobbyPerson, Outgoing, PersonId, ReportRefused, Reported, RoomMessage,
    Words,
};
use crate::room::store::Member;
use crate::room::voice::heard::Stretch;

use super::captions::Said;
use super::{Table, TableError, edition, unix_now};

/// How many reports one person can make in a room in an hour.
const MOST_AN_HOUR: i64 = 10;

/// What's kept with a report. `version` changes if its shape does, because evidence never does.
#[derive(Serialize)]
struct Evidence {
    version: u8,
    /// When it was taken, in seconds since 1970.
    at: u32,
    reporter: Named,
    /// Whoever it's about, unless they wrote a message and have left the room since.
    #[serde(skip_serializing_if = "Option::is_none")]
    reported: Option<Named>,
    /// The message it's about, and those round it.
    #[serde(skip_serializing_if = "Option::is_none")]
    chat: Option<Quoted>,
    /// Whom the reporter's app says they heard talking, in the ten minutes before.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    voice: Vec<Talk>,
    /// The captions the reporter chose to show, each of which they were sent.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    captions: Vec<Said>,
    /// The lobby, before a game.
    #[serde(skip_serializing_if = "Option::is_none")]
    lobby: Option<Lobby>,
    /// Who sat where, during a game and after it.
    #[serde(skip_serializing_if = "Option::is_none")]
    room: Option<Room>,
    /// Who was waiting for a seat.
    waiting: Vec<LobbyPerson>,
    /// The game and its story, as the reporter saw them.
    #[serde(skip_serializing_if = "Option::is_none")]
    screen: Option<ViewUpdate>,
}

/// A reported message.
#[derive(Serialize)]
struct Quoted {
    message: Uuid,
    /// What it says, even if it's been taken down.
    words: Words,
    /// What it said before each time its writer changed it, the first first.
    earlier_words: Vec<Words>,
    /// The role it claims, if it claims one.
    #[serde(skip_serializing_if = "Option::is_none")]
    claim: Option<Name>,
    /// It, and those just before and after it in its channel, as the reporter saw them.
    messages: Vec<ChatMessage>,
}

/// Someone talking, and never what they said.
#[derive(Serialize)]
struct Talk {
    person: PersonId,
    /// What they're called, unless they've left the room.
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    /// When they started and stopped, in seconds since 1970.
    from: u32,
    to: u32,
    /// Whether it was in private.
    private: bool,
}

/// What a reporter's app tells of what they heard.
#[derive(Debug, Default)]
pub(super) struct FromApp {
    pub(super) heard: Vec<Spoke>,
    pub(super) captions: Vec<Caption>,
}

/// Someone, as they were called then. A later change of name doesn't change it.
#[derive(Serialize)]
struct Named {
    person: PersonId,
    name: String,
    pronouns: Option<String>,
    narrator: bool,
    seat: Option<SeatId>,
}

impl Table {
    /// Keeps a report of a message, which is about whoever wrote it.
    pub(super) async fn report_message(
        &mut self,
        connection: u64,
        reference: u32,
        from: PersonId,
        message: Uuid,
        category: Category,
        words: Words,
    ) -> Result<(), TableError> {
        let report = self.message_report(from, message, category, words).await?;
        self.keep_report(connection, reference, report).await
    }

    /// Keeps a report, and tells the connection that made it what became of it. If it can't be
    /// kept, the game goes on.
    pub(super) async fn keep_report(
        &mut self,
        connection: u64,
        reference: u32,
        report: Result<NewReport, ReportRefused>,
    ) -> Result<(), TableError> {
        let kept = match report {
            Err(refused) => Err(refused),
            Ok(report) => match self.store.report(&report, MOST_AN_HOUR).await {
                Ok(Some(id)) => Ok(id),
                Ok(None) => Err(ReportRefused::TooMany),
                Err(error) => {
                    tracing::error!(%error, "a report couldn't be kept");
                    Err(ReportRefused::Unavailable)
                }
            },
        };
        let answer = RoomMessage::Reported {
            reference,
            refused: kept.err(),
            report: kept.ok(),
        };
        self.send(connection, &Outgoing::Room(answer))
    }

    /// A report about someone, if they can make it.
    pub(super) fn reportable(
        &mut self,
        from: PersonId,
        about: Reported,
        category: Category,
        words: Words,
        told: &FromApp,
    ) -> Result<Result<NewReport, ReportRefused>, TableError> {
        if words.0.chars().count() > Words::MOST_IN_A_ROOM {
            return Ok(Err(ReportRefused::TooLong));
        }
        let whom = match about {
            Reported::Person(person) => Some(person),
            Reported::Seat(seat) => self.sitting(seat),
        };
        let member = |id| self.members.iter().find(|m| m.id == id);
        let (Some(reporter), Some(subject)) = (member(from), whom.and_then(member)) else {
            return Ok(Err(ReportRefused::NotHere));
        };
        if reporter.id == subject.id || !self.knows_of(from, subject) {
            return Ok(Err(ReportRefused::NotHere));
        }
        let (reporter, subject) = (reporter.clone(), subject.clone());
        // They can only report a photo they're shown.
        let photos = self.sees_photos(from);
        let evidence = self.evidence(&reporter, Some(&subject), None, told)?;
        Ok(Ok(NewReport {
            about: About::Person,
            subject: Some(subject.someone()),
            photo: subject.photo.filter(|_| photos),
            category,
            words: words.0,
            ..self.new_report(&reporter, evidence)
        }))
    }

    async fn message_report(
        &mut self,
        from: PersonId,
        message: Uuid,
        category: Category,
        words: Words,
    ) -> Result<Result<NewReport, ReportRefused>, TableError> {
        if words.0.chars().count() > Words::MOST_IN_A_ROOM {
            return Ok(Err(ReportRefused::TooLong));
        }
        let reader = self.reader(from);
        let (messages, account) = self.store.around(reader, message).await?;
        let member = |id| self.members.iter().find(|m| m.id == id).cloned();
        let theirs = messages.iter().find(|m| m.id == message);
        let (Some(reporter), Some(theirs)) = (member(from), theirs) else {
            return Ok(Err(ReportRefused::NotHere));
        };
        if theirs.person == from {
            return Ok(Err(ReportRefused::NotHere));
        }
        let writer = member(theirs.person);
        let left = account.map_or(Someone::Guest(theirs.person), Someone::Account);
        let quoted = Quoted {
            message,
            words: Words(theirs.words.clone()),
            earlier_words: theirs.earlier_words.iter().cloned().map(Words).collect(),
            claim: theirs.claim.clone(),
            messages: messages.iter().map(|m| self.shown(m, from)).collect(),
        };
        let evidence = self.evidence(
            &reporter,
            writer.as_ref(),
            Some(quoted),
            &FromApp::default(),
        )?;
        Ok(Ok(NewReport {
            about: About::Message(message.to_string()),
            subject: Some(writer.map_or(left, |w| w.someone())),
            category,
            words: words.0,
            ..self.new_report(&reporter, evidence)
        }))
    }

    /// A report by someone here, before what it says.
    fn new_report(&self, reporter: &Member, evidence: serde_json::Value) -> NewReport {
        let game = self.playing.as_ref().map(|p| p.number);
        NewReport {
            place: self.rules.place(),
            room: Some((self.store.room().to_owned(), game)),
            reporter: Some(reporter.someone()),
            about: About::Person,
            subject: None,
            photo: None,
            category: Category::Other,
            words: String::new(),
            evidence,
        }
    }

    fn evidence(
        &mut self,
        reporter: &Member,
        about: Option<&Member>,
        chat: Option<Quoted>,
        told: &FromApp,
    ) -> Result<serde_json::Value, TableError> {
        let from = reporter.id;
        let photos = self.sees_photos(from);
        let evidence = Evidence {
            version: 1,
            at: unix_now(),
            reporter: self.named(reporter),
            reported: about.map(|who| self.named(who)),
            chat,
            voice: self.heard_by(from, &told.heard),
            captions: self.captions_shown(from, &told.captions),
            lobby: self.lobby_for(from),
            room: self.room_now(photos),
            waiting: self.waiting_now(photos),
            screen: self.screen_of(from)?,
        };
        Ok(serde_json::to_value(evidence)?)
    }

    /// What someone's app says they heard, as far as it could be so.
    fn heard_by(&self, from: PersonId, heard: &[Spoke]) -> Vec<Talk> {
        let stretches = self.voices.heard.check(unix_now(), from, heard);
        let name = |id| self.members.iter().find(|m| m.id == id);
        let talk = |stretch: Stretch| Talk {
            person: stretch.person,
            name: name(stretch.person).map(|m| m.intro.name.clone()),
            from: stretch.from,
            to: stretch.to,
            private: stretch.private,
        };
        stretches.into_iter().map(talk).collect()
    }

    fn named(&self, member: &Member) -> Named {
        Named {
            person: member.id,
            name: member.intro.name.clone(),
            pronouns: member.intro.pronouns.clone(),
            narrator: member.runs(),
            seat: self.seat_held(member.id),
        }
    }

    /// Everything of the game someone's screen has been sent, or `None` if there's no game or, in
    /// a room that relays one, the server has no copy of what they see.
    fn screen_of(&mut self, person: PersonId) -> Result<Option<ViewUpdate>, TableError> {
        let viewer = self.viewer(person);
        if let Some(relayed) = &self.relayed {
            return Ok(relayed.catch_up(viewer, None));
        }
        let edition = edition()?;
        let Some(playing) = &mut self.playing else {
            return Ok(None);
        };
        let authority = playing.board.authority().map_err(BoardError::from)?;
        let mut update = playing.feeds.join(&authority, viewer, None, edition);
        update.add_texts(|id| playing.board.text(id).map(str::to_owned));
        Ok(Some(update))
    }
}
