//! Voice at this table ([ADR 0106](../../../../../docs/adr/0106-two-tracks-each.md)): who's in it, and what each
//! person's app is told to do.
//!
//! Visibility: everyone is told who's in voice. What someone's own app does is told to them alone, and changes only
//! when it does: going somewhere private changes nothing for anyone who isn't there.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::id::SeatId;

use super::captions::Captioning;
use super::{Table, TableError, unix_now};
use crate::room::protocol::voice::{
    CameraUse, Cameras, Voice, VoiceAsk, VoiceLimit, VoiceMay, VoicePerson, VoiceRefused,
    VoiceRoute, VoiceRules,
};
use crate::room::protocol::{Channel, Outgoing, PersonId, Reported, RoomMessage};
use crate::room::store::Member;
use crate::room::store::voice::StoredVoice;
use crate::room::voice::heard::Heard;
use crate::room::voice::livekit::LiveKit;
use crate::room::voice::places::{Game, Someone, Where, is_square_closed, places};
use crate::room::voice::{Place, Route, Speaks, routes};
use crate::safety::{Decision, Game as CameBy, Person, Question, Refusal, Rule};

/// A room's voice.
#[derive(Debug, Default)]
pub(super) struct Voices {
    /// The voice server, and what it calls this room. Without one there's no voice.
    pub(super) server: Option<(LiveKit, String)>,
    /// Who's in voice.
    here: BTreeSet<PersonId>,
    /// Whose cameras are on.
    cameras: BTreeSet<PersonId>,
    /// Who may sign on camera. It isn't kept in the database, since it can say something about someone's health.
    signs: BTreeSet<PersonId>,
    /// Where each Narrator has gone.
    goes: BTreeMap<PersonId, Channel>,
    /// Pairs of people of whom one has blocked the other, both ways round.
    blocked: BTreeSet<(PersonId, PersonId)>,
    /// The rules for it.
    rules: VoiceRules,
    /// What the Narrator lets people do in it, where that isn't everything.
    limits: BTreeMap<PersonId, VoiceMay>,
    /// Its captions, and never what they say.
    pub(super) captions: Captioning,
    /// Whom each person could hear lately, to check a report by.
    pub(super) heard: Heard,
}

impl Voices {
    pub(super) fn new(StoredVoice { rules, limits }: StoredVoice) -> Self {
        Self {
            rules,
            limits,
            ..Self::default()
        }
    }

    /// Has a voice server carry it, by the name it has for this room.
    pub(super) fn carried_by(&mut self, server: Option<(LiveKit, String)>) {
        self.server = server;
    }

    /// Lets someone do everything here again.
    pub(super) fn unlimit(&mut self, person: PersonId) {
        self.limits.remove(&person);
    }

    /// Lets everyone whose voice was taken away for a game have it back.
    pub(super) fn give_back(&mut self) {
        self.limits.retain(|_, may| *may != VoiceMay::Nothing);
    }

    /// What the Narrator lets someone do here.
    fn lets(&self, person: PersonId) -> VoiceMay {
        self.limits.get(&person).copied().unwrap_or_default()
    }

    /// Notes that one of two people has blocked the other.
    pub(super) fn keep_apart(&mut self, one: PersonId, other: PersonId) {
        self.blocked.extend([(one, other), (other, one)]);
    }

    /// Takes someone out of voice, here and at the voice server.
    fn take_out(&mut self, person: PersonId) {
        self.goes.remove(&person);
        self.cameras.remove(&person);
        self.captions.forget(person);
        if !self.here.remove(&person) {
            return;
        }
        if let Some((server, room)) = self.server.clone() {
            // Nobody hears them any more whether or not this works, since nobody's app has them listed.
            tokio::spawn(async move {
                if let Err(error) = server.put_out(&room, person).await {
                    tracing::warn!(%error, "someone couldn't be put out of voice");
                }
            });
        }
    }
}

impl Table {
    /// Whether this room has voice in the app. Phones round a table have none, nor does a room that talks on Discord.
    const fn has_voice(&self) -> bool {
        self.voices.server.is_some() && self.relayed.is_none() && !self.discord.is_on()
    }

    /// Takes everyone out of voice in the app, as the room starts or stops talking on Discord.
    pub(super) fn put_everyone_out_of_voice(&mut self) {
        for person in self.voices.here.clone() {
            self.voices.take_out(person);
        }
        // So that each app is told how it is when it's back.
        for open in self.connections.values_mut() {
            open.voice = None;
        }
    }

    /// Does what someone asks of voice.
    pub(super) async fn voice(
        &mut self,
        connection: u64,
        from: PersonId,
        ask: VoiceAsk,
    ) -> Result<(), TableError> {
        match ask {
            VoiceAsk::Join => {
                let answer = match self.may_speak(from).await? {
                    Ok((server, room)) => {
                        let pass = server.pass(&room, from, self.may_show(from));
                        self.read_blocks(from).await?;
                        self.store.came_into_voice(from).await?;
                        self.voices.here.insert(from);
                        RoomMessage::VoicePass(pass)
                    }
                    Err(refused) => RoomMessage::VoiceRefused { reason: refused },
                };
                self.send(connection, &Outgoing::Room(answer))?;
            }
            VoiceAsk::Leave => {
                // Their app leaves by itself. If it doesn't, nobody's lists them any more.
                self.voices.here.remove(&from);
                self.voices.goes.remove(&from);
                self.voices.cameras.remove(&from);
                self.voices.captions.forget(from);
            }
            VoiceAsk::Camera { on } => {
                let lets = self.camera_rules().has_cameras() || self.voices.signs.contains(&from);
                if on && lets && self.voices.here.contains(&from) && self.may_show(from) {
                    self.voices.cameras.insert(from);
                } else {
                    self.voices.cameras.remove(&from);
                }
            }
            VoiceAsk::Go { to } => {
                if self.is_narrator(from) && self.voices.here.contains(&from) {
                    match to {
                        Some(channel) => self.voices.goes.insert(from, channel),
                        None => self.voices.goes.remove(&from),
                    };
                }
            }
            VoiceAsk::Let { about, may } => self.limit_voice(from, about, may).await?,
            VoiceAsk::Sign { about, on } => self.let_sign(from, about, on),
            VoiceAsk::Captions(ask) => self.caption(from, ask)?,
            VoiceAsk::SetRules(rules) => {
                if self.is_lead(from) && rules != self.voices.rules {
                    self.store.set_voice_rules(rules).await?;
                    self.voices.rules = rules;
                }
            }
        }
        Ok(())
    }

    /// Whoever runs the game or leads the room lets someone sign on camera, where the safety settings allow video. It turns
    /// nobody's camera on.
    fn let_sign(&mut self, from: PersonId, about: Reported, on: bool) {
        let Some(person) = self.whom(about) else {
            return;
        };
        if !self.is_narrator(from) && !self.is_lead(from) {
            return;
        }
        if on && self.may_show(person) && !self.is_watching(person) {
            self.voices.signs.insert(person);
        } else if self.voices.signs.remove(&person) && !self.camera_rules().has_cameras() {
            self.voices.cameras.remove(&person);
        }
    }

    /// The person somebody means.
    fn whom(&self, about: Reported) -> Option<PersonId> {
        match about {
            Reported::Person(person) => Some(person),
            Reported::Seat(seat) => self.sitting(seat),
        }
    }

    /// The Narrator lets someone do more or less in voice. They and whoever runs the game are told.
    async fn limit_voice(
        &mut self,
        from: PersonId,
        about: Reported,
        may: VoiceMay,
    ) -> Result<(), TableError> {
        let whom = self.whom(about);
        let find = |id| self.members.iter().find(|m| m.id == id);
        let whom = whom.and_then(find).filter(|m| !m.runs());
        let (Some(by), Some(whom), true) = (find(from), whom, self.is_narrator(from)) else {
            return Ok(());
        };
        let person = whom.id;
        if self.voices.lets(person) == may {
            return Ok(());
        }
        let (by, whom) = (by.someone(), whom.someone());
        self.store.limit_voice(person, may, by, whom).await?;
        self.voices.limits.insert(person, may);
        if may == VoiceMay::Talk {
            self.voices.unlimit(person);
        }
        Ok(())
    }

    /// What someone may do in voice: the less of what the Narrator and moderators let them.
    pub(super) fn voice_may(&self, person: PersonId) -> VoiceMay {
        self.voices
            .lets(person)
            .max(self.moderated.voice_may(person))
    }

    /// Where someone's voice goes, once they're kept to what they may do. Someone the Narrator keeps from talking can
    /// still answer them in private, as they can write to them. Nobody hears someone a moderator has muted.
    fn kept_to(&self, person: PersonId, there: &Where) -> Place {
        let mut place = there.place.clone();
        if self.voice_may(person) == VoiceMay::Talk {
            return place;
        }
        place.in_square = false;
        let with_narrator = there.channel.as_ref().is_some_and(|c| c.line.is_some());
        if !with_narrator || self.moderated.voice_may(person) != VoiceMay::Talk {
            place.speaks = Speaks::Nowhere;
        }
        place
    }

    /// Where the setup being played lets people have their cameras on, or the one they'd play next.
    fn setup_cameras(&self) -> CameraUse {
        let playing = self.playing.as_ref();
        let setup = playing.map_or(self.plays.cameras, |p| p.board.cameras());
        CameraUse {
            not_in_square: setup.not_in_square,
            not_in_side_rooms: setup.not_in_side_rooms,
            paused_for_private_talk: setup.paused_for_private_talk,
        }
    }

    /// The rules for voice, as far as the setup allows them.
    fn camera_rules(&self) -> VoiceRules {
        self.voices.rules.within(self.setup_cameras())
    }

    /// Whether someone may have their camera on here, if whoever leads the room lets people.
    fn may_show(&self, person: PersonId) -> bool {
        let member = self.members.iter().find(|m| m.id == person);
        let audience = self.audience;
        let question = Question::ShowVideo { audience };
        let rules = self.rules.last_read();
        member.is_some_and(|m| rules.decide(m.person(), question) == Decision::Allow)
    }

    /// The voice server someone may talk through here.
    async fn may_speak(
        &self,
        person: PersonId,
    ) -> Result<Result<(LiveKit, String), VoiceRefused>, TableError> {
        let server = self.voices.server.clone().filter(|_| self.has_voice());
        let server = server.filter(|_| !self.is_watching(person));
        let Some(server) = server else {
            return Ok(Err(VoiceRefused::NotHere));
        };
        Ok(self.kept_from_voice(person).await?.map_or(Ok(server), Err))
    }

    /// Why someone may not talk aloud in this room, if they may not.
    pub(super) async fn kept_from_voice(
        &self,
        person: PersonId,
    ) -> Result<Option<VoiceRefused>, TableError> {
        let member = self.members.iter().find(|m| m.id == person);
        let Some(member) = member.filter(|_| !self.is_watching(person)) else {
            return Ok(Some(VoiceRefused::NotHere));
        };
        if self.voice_may(person) == VoiceMay::Nothing {
            return Ok(Some(VoiceRefused::TakenAway));
        }
        // Those who came by a listing or were put together are strangers, so how long they've had an account counts.
        let (game, account_hours) = if self.rules.is_among_strangers() {
            (CameBy::Listed, self.store.account_hours(person).await?)
        } else {
            (CameBy::Invited, None)
        };
        let who = Person {
            account_hours,
            ..member.person()
        };
        let asked = Question::Speak { game };
        Ok(match self.rules.last_read().decide(who, asked) {
            Decision::Allow => None,
            Decision::Refuse(Refusal::Rule {
                rule: Rule::VoiceWait,
                ..
            }) => Some(VoiceRefused::NewAccount),
            Decision::Safer(_) | Decision::Refuse(_) => Some(VoiceRefused::NotAllowed),
        })
    }

    /// Finds who in the room has blocked someone, or been blocked by them.
    async fn read_blocks(&mut self, person: PersonId) -> Result<(), TableError> {
        let account = |id| self.members.iter().find(|m| m.id == id)?.account;
        let Some(account) = account(person) else {
            return Ok(());
        };
        let others = self.members.iter().filter(|m| m.id != person);
        let others: Vec<_> = others.filter_map(|m| Some((m.id, m.account?))).collect();
        let accounts: Vec<_> = others.iter().map(|(_, theirs)| *theirs).collect();
        let blocks = self.store.blocks_between(account, &accounts).await?;
        for (other, _) in others.iter().filter(|(_, theirs)| blocks.contains(theirs)) {
            self.voices.keep_apart(person, *other);
        }
        Ok(())
    }

    /// Who may talk to whom aloud in private, by the safety settings.
    pub(super) fn may_whisper(&self) -> impl Fn(PersonId, PersonId) -> bool + use<> {
        // A block keeps two apart whether or not they're somewhere private, and mustn't show.
        let people: BTreeMap<_, _> = self
            .members
            .iter()
            .map(|m| (m.id, (m.person(), m.other(false))))
            .collect();
        let rules = self.rules.last_read();
        move |from, to| {
            let (Some((from, _)), Some((_, to))) = (people.get(&from), people.get(&to)) else {
                return false;
            };
            let question = Question::WhisperAloud { to: *to };
            rules.decide(*from, question) == Decision::Allow
        }
    }

    /// Whom the Narrator lets do less in voice. Only whoever runs the game is told.
    pub(super) fn voice_limits(&self) -> Vec<VoiceLimit> {
        let limited = |member: &Member| {
            let may = *self.voices.limits.get(&member.id)?;
            Some(VoiceLimit {
                person: member.id,
                name: member.intro.name.clone(),
                may,
            })
        };
        self.members.iter().filter_map(limited).collect()
    }

    /// Where everyone in the room is, in voice or not.
    fn whereabouts(&mut self) -> Result<BTreeMap<PersonId, Where>, TableError> {
        let overheard = self.private_talk().narrator_reads;
        let rules = self.camera_rules();
        let pauses = self.setup_cameras().paused_for_private_talk;
        let playing = self.playing.as_ref().filter(|p| !p.ended);
        let people: BTreeMap<PersonId, Someone> = self
            .members
            .iter()
            .filter(|m| !self.is_watching(m.id))
            .map(|m| {
                let who = Someone {
                    seat: self.seat_held(m.id),
                    narrator: m.runs(),
                    goes: self.voices.goes.get(&m.id).cloned(),
                    camera: self.voices.cameras.contains(&m.id) && self.may_show(m.id),
                    camera_in_square: rules.cameras || self.voices.signs.contains(&m.id),
                };
                (m.id, who)
            })
            .collect();
        let may = self.may_whisper();
        let Some(playing) = playing else {
            return Ok(places(&people, None, may));
        };
        let side_rooms = self.talk.side.now.rooms();
        let talks: Vec<BTreeSet<SeatId>> = self.talk.private.going();
        let game = Game {
            channels: self.talk.of_game(playing)?,
            side_rooms: &side_rooms,
            talks: &talks,
            overheard,
            side_cameras: rules.side_cameras,
            pauses,
        };
        Ok(places(&people, Some(game), may))
    }

    /// Everyone's cameras, if the safety settings allow them in this room.
    fn cameras(&mut self, all: &BTreeMap<PersonId, Where>) -> Result<Option<Cameras>, TableError> {
        if !self.members.iter().any(|m| self.may_show(m.id)) {
            return Ok(None);
        }
        let on = self.voices.cameras.iter().copied();
        let on = on.filter(|id| self.may_show(*id)).collect();
        let signs = self.members.iter().map(|m| m.id);
        let signs = signs.filter(|id| self.voices.signs.contains(id) && self.may_show(*id));
        let signs = signs.collect();
        let playing = self.playing.as_ref().filter(|p| !p.ended);
        let paused = all.values().any(|there| there.paused);
        let asleep = match playing {
            Some(playing) => paused || is_square_closed(self.talk.of_game(playing)?),
            None => false,
        };
        Ok(Some(Cameras { on, signs, asleep }))
    }

    /// Tells everyone about voice, if that's changed for them, and puts out whoever isn't here any more.
    pub(super) fn tell_voice(&mut self) -> Result<(), TableError> {
        if !self.has_voice() {
            return Ok(());
        }
        // So that nobody's is on when they're allowed again but by turning it on.
        if !self.camera_rules().has_cameras() {
            let signs = &self.voices.signs;
            self.voices.cameras.retain(|person| signs.contains(person));
        }
        let setup = Some(self.setup_cameras()).filter(|it| *it != CameraUse::default());
        let stays = |id: &PersonId| {
            let known = self.presence.get(id).is_some_and(|p| p.shown);
            (known || self.is_here(*id))
                && !self.is_out(*id)
                && self.voice_may(*id) != VoiceMay::Nothing
        };
        let gone: Vec<PersonId> = self
            .voices
            .here
            .iter()
            .copied()
            .filter(|p| !stays(p))
            .collect();
        for person in gone {
            self.voices.take_out(person);
        }
        let all = if self.voices.here.is_empty() {
            BTreeMap::new()
        } else {
            self.whereabouts()?
        };
        let here: BTreeMap<PersonId, Place> = all
            .iter()
            .filter(|(id, _)| self.voices.here.contains(id))
            .map(|(id, there)| (*id, self.kept_to(*id, there)))
            .collect();
        let cameras = self.cameras(&all)?;
        let deaf = self.deaf()?;
        let runs = |person: PersonId| self.is_narrator(person);
        let blocked = &self.voices.blocked;
        let routes = routes(&here, |one, other| {
            !blocked.contains(&(one, other)) && (!deaf.contains(&one) || runs(other))
        });
        self.voices.heard.note(unix_now(), &routes);
        self.voices.captions.now(&routes);
        let named = |member: &Member| VoicePerson {
            id: member.id,
            name: member.intro.name.clone(),
            seat: self.seat_held(member.id),
        };
        let members = self.members.iter().filter(|m| here.contains_key(&m.id));
        let mut people: Vec<VoicePerson> = members.map(named).collect();
        people.sort_by_key(|person| person.id);
        let limits = self.voice_limits();
        for (connection, person) in self.everyone() {
            let route = routes.get(&person).zip(all.get(&person));
            let now = Voice {
                people: people.clone(),
                route: route.map(|(route, there)| told(route, there)),
                rules: self.voices.rules,
                cameras: cameras.clone(),
                setup: setup.filter(|_| cameras.is_some()),
                captions: self.voices.captions.told(),
                may: self.voice_may(person),
                limits: if self.is_narrator(person) {
                    limits.clone()
                } else {
                    Vec::new()
                },
            };
            let Some(open) = self.connections.get_mut(&connection) else {
                continue;
            };
            if open.voice.as_ref() == Some(&now) {
                continue;
            }
            open.voice = Some(now.clone());
            self.send(connection, &Outgoing::Room(RoomMessage::Voice(now)))?;
        }
        Ok(())
    }
}

/// What someone's app is told to do.
fn told(route: &Route, there: &Where) -> VoiceRoute {
    let list = |people: &BTreeSet<PersonId>| people.iter().copied().collect();
    VoiceRoute {
        mic: route.mic,
        square: list(&route.square),
        private: list(&route.private),
        from_square: list(&route.from_square),
        from_private: list(&route.from_private),
        camera: route.camera,
        from_cameras: list(&route.from_cameras),
        channel: there.channel.clone(),
        text_only: there.text_only,
    }
}
