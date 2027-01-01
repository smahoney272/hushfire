//! The policy engine: who may do what, decided in one place
//! ([ADR 0029](../../../../docs/adr/0029-one-policy-engine.md)).
//!
//! A feature gathers the facts, asks a [`Question`], and does what the [`Decision`] says.
//!
//! **What a refusal gives away.** A [`Refusal`] names a rule only when anybody asking the same
//! thing would hear the same. If it turned on the other person's age, or on a block, it's
//! [`Refusal::Private`], which looks the same for both. So the public rules are asked first: if a
//! stranger can't message anyone here, a blocked stranger hears that too, not something that tells
//! them they're blocked. A block still beats every setting, because nothing after it can allow what
//! it refuses.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::ages::{Age, AgeBand, Audience, Country};
use super::settings::{
    DirectMessages, Effective, FriendRequests, Level, MinorProfiles, NameRules, Permit, Photos,
    PrivateVoice, SafetySettings, Setting, Tightening, Video,
};
use crate::config::PublicConfig;

/// Someone asking to do something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Person {
    /// Their age, and how it was given.
    pub age: Age,
    /// How many whole hours ago their account was made. `None` for a guest.
    pub account_hours: Option<u32>,
    /// Whether their account is banned from the instance.
    pub banned: bool,
    /// Whether a protective hold keeps their account from contacting minors outside games, while a
    /// child-safety report is reviewed.
    pub held: bool,
    /// Their account's rough country, if it has one. A guest has none.
    pub country: Option<Country>,
}

impl Person {
    /// Someone with no account, or for whom it makes no difference.
    #[must_use]
    pub const fn guest(age: Age) -> Self {
        Self {
            age,
            account_hours: None,
            banned: false,
            held: false,
            country: None,
        }
    }
}

/// The other person, when a question is about two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Other {
    /// Their age band.
    pub band: AgeBand,
    /// How the two know each other.
    pub tie: Tie,
    /// Whether either has blocked the other. It doesn't matter which, and can't be asked.
    pub blocked: bool,
    /// Their account's rough country, if it has one.
    pub country: Option<Country>,
}

/// How two people know each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tie {
    /// They don't.
    Strangers,
    /// They're both in some space.
    ShareSpace,
    /// They're friends.
    Friends,
}

/// Whether someone is acting for themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Capacity {
    /// They are.
    Themselves,
    /// They're a moderator, acting as one. What they do is marked so, and goes in the audit log.
    Moderator,
}

/// How a game's players came to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Game {
    /// By invite, so they already know someone there.
    Invited,
    /// From a public listing.
    Listed,
}

/// Something a feature asks before doing it. To add one, give it a rule in [`Policy::decide`],
/// a setting if operators should choose, and a row in the tests' tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    /// Make an account.
    MakeAccount,
    /// Play as their account: keep a place in a room, or come back to one.
    Play,
    /// Be in a room: open it, join it, take a seat, or come back to its lobby.
    EnterRoom {
        /// Who the room is for.
        audience: Audience,
    },
    /// Be in a room with someone who's already in it.
    ShareRoom {
        /// Whom.
        with: Other,
    },
    /// Talk aloud to everyone in a game's room.
    Speak {
        /// How the game's players came to it.
        game: Game,
    },
    /// Hear someone who talks aloud.
    Hear {
        /// Whom.
        from: Other,
    },
    /// Talk to one other player privately in a game, in writing.
    Whisper {
        /// Whom.
        to: Other,
    },
    /// Talk to one other player privately in a game, aloud.
    WhisperAloud {
        /// Whom.
        to: Other,
    },
    /// Turn on their camera.
    ShowVideo {
        /// Who the room is for.
        audience: Audience,
    },
    /// Send a direct message, outside any game.
    Message {
        /// Whom.
        to: Other,
        /// Whether it's as a moderator.
        capacity: Capacity,
    },
    /// Ask someone to be friends.
    Befriend {
        /// Whom.
        whom: Other,
    },
    /// Have someone suggested to them, such as a player to befriend.
    BeSuggested {
        /// Whom.
        whom: Other,
    },
    /// See someone's profile.
    SeeProfile {
        /// Whose.
        of: Other,
    },
    /// List a game for people who aren't in its space.
    ListGame {
        /// Who the space is for.
        audience: Audience,
    },
    /// See a game someone listed, in order to join it.
    SeeListing {
        /// Who runs it.
        by: Other,
        /// Who the space is for.
        audience: Audience,
    },
    /// See the games someone has played.
    SeeHistory {
        /// Whose.
        of: Other,
    },
    /// See that someone is in a game, or which friends they have in common.
    SeeDoing {
        /// Whose.
        of: Other,
    },
    /// Put a link in a chat other people read.
    PostLink {
        /// Who the room or space is for.
        audience: Audience,
        /// Whether the link is on the instance's list of ones that always work.
        listed: bool,
    },
    /// Put a link in a direct message.
    MessageLink {
        /// Whom it's to.
        to: Other,
    },
    /// Show a game to an audience outside it, through the streaming tools.
    Broadcast {
        /// The band of the youngest person seated.
        youngest: AgeBand,
    },
}

impl Question {
    /// The other person it's about, if there is one.
    const fn other(self) -> Option<Other> {
        match self {
            Self::ShareRoom { with: other }
            | Self::Hear { from: other }
            | Self::Whisper { to: other }
            | Self::WhisperAloud { to: other }
            | Self::Message { to: other, .. }
            | Self::Befriend { whom: other }
            | Self::BeSuggested { whom: other }
            | Self::SeeProfile { of: other }
            | Self::SeeListing { by: other, .. }
            | Self::SeeHistory { of: other }
            | Self::SeeDoing { of: other }
            | Self::MessageLink { to: other } => Some(other),
            Self::MakeAccount
            | Self::Play
            | Self::EnterRoom { .. }
            | Self::Speak { .. }
            | Self::ShowVideo { .. }
            | Self::ListGame { .. }
            | Self::PostLink { .. }
            | Self::Broadcast { .. } => None,
        }
    }
}

/// What the engine says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use = "a decision has to be followed"]
pub enum Decision {
    /// Go ahead.
    Allow,
    /// Go ahead, but only this way.
    Safer(Safer),
    /// Don't.
    Refuse(Refusal),
}

/// A safer way to do something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Safer {
    /// The message waits until the person it's for chooses to read it.
    RequestInbox,
    /// In writing, which can be reported. The screen says only that voice isn't available here.
    TextOnly,
    /// The link is shown as text that can't be clicked.
    PlainText,
}

/// Why not, as far as the person asking may know.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refusal {
    /// A rule here says no, whoever the other person is.
    Rule {
        /// Which.
        rule: Rule,
        /// Where it was set.
        level: Level,
    },
    /// Shown only as "You can't do this". It turned on the other person's age or a block, and
    /// nothing says which.
    Private,
}

/// The rules a refusal can name. None says how old anyone is, or that anyone blocked them, so
/// there's no way to put that in a public refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rule {
    /// The youngest anyone can be here.
    MinimumAge,
    /// Who the room is for.
    Audience,
    /// Who can send direct messages.
    DirectMessages,
    /// Who can ask to be friends.
    FriendRequests,
    /// New accounts can't talk aloud in listed games yet.
    VoiceWait,
    /// Where cameras can be on.
    Video,
    /// People under 18 can't send links in direct messages. It's named only to them.
    MinorLinks,
    /// People under 18 can't list games. It's named only to them.
    MinorListings,
    /// New accounts can't list games yet.
    ListingWait,
    /// Their account is banned. They're told why, and how to appeal.
    Banned,
}

/// The audience asked for isn't one offered here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("rooms here can't be for that audience")]
pub struct NotOffered;

/// What an operator asks for on top for the people from some countries
/// ([ADR 0175](../../../../docs/adr/0175-stricter-settings-by-country.md)).
pub type Countries = BTreeMap<Country, Tightening>;

/// The rules as they stand somewhere: the instance's, or a space's or group's within it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    settings: Effective,
    guest_rooms: Audience,
    countries: Arc<Countries>,
}

impl Policy {
    /// The rules an instance file sets.
    #[must_use]
    pub fn new(config: &PublicConfig) -> Self {
        let settings = Effective::instance(config.safety.settings());
        Self::of(settings, config.rooms.audience)
    }

    /// The rules these settings make, with guest rooms for `guest_rooms` unless asked otherwise.
    #[must_use]
    pub fn of(settings: Effective, guest_rooms: Audience) -> Self {
        Self {
            settings,
            guest_rooms,
            countries: Arc::default(),
        }
    }

    /// The same rules, stricter for the people from some countries.
    #[must_use]
    pub fn with_countries(self, countries: Arc<Countries>) -> Self {
        Self { countries, ..self }
    }

    /// The rules for someone from a country, which are the same or stricter.
    #[must_use]
    pub fn in_country(&self, country: Option<Country>) -> Self {
        let mut theirs = self.clone();
        if let Some(by) = country.and_then(|country| self.countries.get(&country)) {
            theirs.settings = self.settings.tightened(by, Level::Instance);
        }
        theirs
    }

    /// The settings these rules come from.
    #[must_use]
    pub const fn settings(&self) -> SafetySettings {
        self.settings.values()
    }

    /// What's stricter for the people from some countries.
    pub(super) fn countries(&self) -> Arc<Countries> {
        Arc::clone(&self.countries)
    }

    /// Who a new guest room is for if nobody says: the usual audience, or if that's no longer
    /// offered, one that is.
    #[must_use]
    pub fn usual_room(&self) -> Audience {
        let offered = self.settings.audiences.value;
        if offered.offers(self.guest_rooms) {
            return self.guest_rooms;
        }
        Vec::from(offered)
            .first()
            .copied()
            .unwrap_or(self.guest_rooms)
    }

    /// Whether someone may do something. What either person's country is stricter about holds for both of them.
    pub fn decide(&self, who: Person, question: Question) -> Decision {
        let mine = self.in_country(who.country);
        let answer = mine.answer(who, question);
        let other = question.other().and_then(|other| other.country);
        let Some(theirs) = other.and_then(|country| self.countries.get(&country)) else {
            return answer;
        };
        if matches!(answer, Decision::Refuse(_)) {
            return answer;
        }
        // How old someone has to be here is about them, wherever the other person is.
        let theirs = Tightening {
            minimum_age: None,
            ..*theirs
        };
        let both = Self {
            settings: mine.settings.tightened(&theirs, Level::Instance),
            ..mine
        };
        match both.answer(who, question) {
            // It turned on where the other person is, so nothing says which rule it was.
            Decision::Refuse(_) => Decision::Refuse(Refusal::Private),
            allowed => allowed,
        }
    }

    /// The same by these settings alone.
    fn answer(&self, who: Person, question: Question) -> Decision {
        // A ban stops everything there is to do with anyone else, whatever the settings.
        if who.banned {
            return Decision::Refuse(Refusal::Rule {
                rule: Rule::Banned,
                level: Level::Instance,
            });
        }
        let answer = match question {
            Question::MakeAccount => self.old_enough(who),
            Question::Play => Ok(()),
            Question::EnterRoom { audience } => self
                .old_enough(who)
                .and_then(|()| in_audience(who, audience)),
            Question::Speak { game } => self.speak(who, game),
            Question::ShareRoom { with: other }
            | Question::Hear { from: other }
            | Question::Whisper { to: other } => unblocked(other),
            Question::WhisperAloud { to } => {
                return match unblocked(to) {
                    Err(refusal) => Decision::Refuse(refusal),
                    Ok(()) if self.private_voice(who, to) => Decision::Allow,
                    Ok(()) => Decision::Safer(Safer::TextOnly),
                };
            }
            Question::ShowVideo { audience } => self.video(audience),
            Question::Message {
                to,
                capacity: Capacity::Themselves,
            } => return self.message(who, to),
            // The settings are for members. A moderator has to be able to reach someone.
            Question::Message {
                to,
                capacity: Capacity::Moderator,
            } => unblocked(to).and_then(|()| not_held(who, to)),
            Question::Befriend { whom } => self
                .friend_requests(whom)
                .and_then(|()| self.contact(who, whom)),
            Question::BeSuggested { whom } => unblocked(whom).and_then(|()| self.suggested(whom)),
            Question::ListGame { audience } => self.list_game(who, audience),
            Question::SeeListing { by, audience } => self
                .old_enough(who)
                .and_then(|()| in_audience(who, audience))
                .and_then(|()| unblocked(by)),
            Question::SeeProfile { of } => unblocked(of).and_then(|()| self.profile(of)),
            Question::SeeHistory { of } => unblocked(of)
                .and_then(|()| self.profile(of))
                .and_then(|()| self.history(of)),
            // It says when someone's about, so it's for those who may be in touch with them.
            Question::SeeDoing { of } => self.contact(who, of),
            Question::PostLink { audience, listed } => {
                return if listed || self.links_work(audience) {
                    Decision::Allow
                } else {
                    Decision::Safer(Safer::PlainText)
                };
            }
            Question::MessageLink { to } => match self.send_links(who) {
                Ok(()) => return self.message(who, to),
                refused => refused,
            },
            Question::Broadcast { youngest } => self.broadcast(youngest),
        };
        answer.map_or_else(Decision::Refuse, |()| Decision::Allow)
    }

    /// Whether someone may be in a room for `audience`: [`Question::EnterRoom`], which has no safer
    /// form.
    ///
    /// # Errors
    ///
    /// Returns why not.
    pub fn enter_room(&self, who: Person, audience: Audience) -> Result<(), Refusal> {
        match self.decide(who, Question::EnterRoom { audience }) {
            Decision::Allow => Ok(()),
            Decision::Refuse(refusal) => Err(refusal),
            Decision::Safer(_) => Err(Refusal::Private),
        }
    }

    /// The same in a space or a group, for someone who's in it already or may run it. That's all that lets an
    /// adult into a teens-only one, which this doesn't check.
    ///
    /// # Errors
    ///
    /// Returns why not.
    pub fn enter_place(&self, who: Person, audience: Audience) -> Result<(), Refusal> {
        self.enter_room(who, Self::audience_within(who, audience))
    }

    /// The audience to ask about for someone who's let into a place for `audience`. An adult who's let into one for teens
    /// only helps run it, so the rule that keeps adults out isn't for them. Whether they're let in has to be checked first.
    #[must_use]
    pub fn audience_within(who: Person, audience: Audience) -> Audience {
        if audience == Audience::TeensOnly && who.age.band == AgeBand::Adult {
            Audience::Mixed
        } else {
            audience
        }
    }

    /// Which words names and other text can't have in a room for `audience`. One for teens only has
    /// the strict rules, whatever the instance chose.
    #[must_use]
    pub fn name_rules(&self, audience: Audience) -> NameRules {
        match audience {
            Audience::TeensOnly => NameRules::Strict,
            Audience::Mixed | Audience::AdultsOnly => self.settings.names.value,
        }
    }

    /// Whether a game that costs money can be listed for `audience`.
    #[must_use]
    pub fn lists_paid(&self, audience: Audience) -> bool {
        audience == Audience::AdultsOnly || self.settings.minor_paid.value == Permit::Allowed
    }

    /// Whether a game for this audience can be listed with where it's streamed. Whoever takes a seat may be under 18 unless
    /// it's for adults only.
    #[must_use]
    pub fn lists_streams(&self, audience: Audience) -> bool {
        audience == Audience::AdultsOnly || self.settings.minors_broadcast.value == Permit::Allowed
    }

    /// The audience of a new guest room: the one asked for, or the usual one.
    ///
    /// # Errors
    ///
    /// Returns [`NotOffered`] if rooms here can't be for it.
    pub fn guest_room(&self, asked: Option<Audience>) -> Result<Audience, NotOffered> {
        let audience = asked.unwrap_or_else(|| self.usual_room());
        // A private room has nobody vetted to look after it, so teens only is for spaces.
        let offered =
            self.settings.audiences.value.offers(audience) && audience != Audience::TeensOnly;
        offered.then_some(audience).ok_or(NotOffered)
    }

    /// The audience of a new room in a space or a group for `audience`.
    ///
    /// # Errors
    ///
    /// Returns [`NotOffered`] if the instance doesn't offer it any more.
    pub fn place_room(&self, audience: Audience) -> Result<Audience, NotOffered> {
        let offered = self.settings.audiences.value.offers(audience);
        offered.then_some(audience).ok_or(NotOffered)
    }

    fn old_enough(&self, who: Person) -> Result<(), Refusal> {
        let minimum = self.settings.minimum_age;
        rule(
            minimum.value.admits(who.age.band),
            Rule::MinimumAge,
            minimum,
        )
    }

    fn speak(&self, who: Person, game: Game) -> Result<(), Refusal> {
        let wait = self.settings.voice_wait;
        let known = match game {
            Game::Invited => true,
            Game::Listed => who
                .account_hours
                .is_some_and(|h| h >= u32::from(wait.value.0)),
        };
        rule(known, Rule::VoiceWait, wait)
    }

    /// A listing puts whoever runs the game in front of strangers, so a minor is no easier to find by one than by
    /// being suggested.
    fn list_game(&self, who: Person, audience: Audience) -> Result<(), Refusal> {
        let (wait, minors) = (self.settings.voice_wait, self.settings.minors_suggested);
        let known = who
            .account_hours
            .is_some_and(|h| h >= u32::from(wait.value.0));
        in_audience(who, audience)
            .and_then(|()| {
                let allowed = !is_minor(who.age.band) || minors.value == Permit::Allowed;
                rule(allowed, Rule::MinorListings, minors)
            })
            .and_then(|()| rule(known, Rule::ListingWait, wait))
            // Someone held can still list one no minor would see.
            .and_then(|()| private(!who.held || audience == Audience::AdultsOnly))
    }

    fn video(&self, audience: Audience) -> Result<(), Refusal> {
        let video = self.settings.video;
        let on = match video.value {
            Video::Everywhere => true,
            Video::AdultsOnlyRooms => audience == Audience::AdultsOnly,
            Video::Off => false,
        };
        rule(on, Rule::Video, video)
    }

    /// Whether people can put photos of their own on their profiles.
    #[must_use]
    pub fn has_photos(&self) -> bool {
        self.settings.photos.value != Photos::Off
    }

    /// Whether someone of this age is shown other people's photos in a room, space or group for `audience`.
    #[must_use]
    pub fn shows_photos(&self, to: AgeBand, audience: Audience) -> bool {
        !is_minor(to)
            && match self.settings.photos.value {
                Photos::Everywhere => true,
                Photos::AdultsOnlyPlaces => audience == Audience::AdultsOnly,
                Photos::Off => false,
            }
    }

    fn message(&self, who: Person, to: Other) -> Decision {
        let messages = self.settings.direct_messages;
        let open = match messages.value {
            DirectMessages::Everyone => true,
            DirectMessages::Members => to.tie != Tie::Strangers,
            DirectMessages::Friends => to.tie == Tie::Friends,
            DirectMessages::Off => false,
        };
        let answer =
            rule(open, Rule::DirectMessages, messages).and_then(|()| self.contact(who, to));
        match answer {
            Err(refusal) => Decision::Refuse(refusal),
            Ok(()) if to.tie == Tie::Strangers => Decision::Safer(Safer::RequestInbox),
            Ok(()) => Decision::Allow,
        }
    }

    fn friend_requests(&self, whom: Other) -> Result<(), Refusal> {
        let requests = self.settings.friend_requests;
        let open = match requests.value {
            FriendRequests::Everyone => true,
            FriendRequests::Members => whom.tie != Tie::Strangers,
            FriendRequests::Off => false,
        };
        rule(open, Rule::FriendRequests, requests)
    }

    /// Whether two people may be in touch outside games, by their ages and any block. The reason is
    /// always private.
    fn contact(&self, who: Person, other: Other) -> Result<(), Refusal> {
        unblocked(other)?;
        not_held(who, other)?;
        let settings = &self.settings;
        let (one, two) = (is_minor(who.age.band), is_minor(other.band));
        let across = one != two && settings.minors_and_adults.value == Permit::Off;
        let stranger = (one || two)
            && other.tie == Tie::Strangers
            && settings.minors_and_strangers.value == Permit::Off;
        private(!across && !stranger)
    }

    fn private_voice(&self, who: Person, to: Other) -> bool {
        match self.settings.private_voice.value {
            PrivateVoice::Everyone => true,
            PrivateVoice::NotAcrossAges => is_minor(who.age.band) == is_minor(to.band),
            PrivateVoice::Off => false,
        }
    }

    fn suggested(&self, whom: Other) -> Result<(), Refusal> {
        private(!is_minor(whom.band) || self.settings.minors_suggested.value == Permit::Allowed)
    }

    fn profile(&self, of: Other) -> Result<(), Refusal> {
        let open = match self.settings.minor_profiles.value {
            MinorProfiles::Everyone => true,
            MinorProfiles::Members => of.tie != Tie::Strangers,
        };
        private(!is_minor(of.band) || open)
    }

    fn history(&self, of: Other) -> Result<(), Refusal> {
        private(!is_minor(of.band) || self.settings.minor_histories.value == Permit::Allowed)
    }

    /// Whether any link works in a chat for `audience`, listed or not.
    fn links_work(&self, audience: Audience) -> bool {
        audience == Audience::AdultsOnly || self.settings.minor_links.value == Permit::Allowed
    }

    /// Whether someone can send links at all. It turns only on their own age, so it can be named.
    fn send_links(&self, who: Person) -> Result<(), Refusal> {
        let links = self.settings.minor_links;
        let allowed = !is_minor(who.age.band) || links.value == Permit::Allowed;
        rule(allowed, Rule::MinorLinks, links)
    }

    fn broadcast(&self, youngest: AgeBand) -> Result<(), Refusal> {
        private(!is_minor(youngest) || self.settings.minors_broadcast.value == Permit::Allowed)
    }
}

const fn is_minor(band: AgeBand) -> bool {
    !matches!(band, AgeBand::Adult)
}

/// Goes on if a setting allows it, or names the rule and where it was set.
const fn rule<T: Copy>(allowed: bool, rule: Rule, setting: Setting<T>) -> Result<(), Refusal> {
    if allowed {
        Ok(())
    } else {
        let level = setting.set_at;
        Err(Refusal::Rule { rule, level })
    }
}

/// Goes on, or says no without saying why.
const fn private(allowed: bool) -> Result<(), Refusal> {
    if allowed {
        Ok(())
    } else {
        Err(Refusal::Private)
    }
}

/// Blocks always work: no setting is asked.
const fn unblocked(other: Other) -> Result<(), Refusal> {
    private(!other.blocked)
}

/// A protective hold keeps someone from minors, whatever the settings and whoever they are.
const fn not_held(who: Person, other: Other) -> Result<(), Refusal> {
    private(!who.held || !is_minor(other.band))
}

const fn in_audience(who: Person, audience: Audience) -> Result<(), Refusal> {
    if audience.admits(who.age.band) {
        Ok(())
    } else {
        Err(Refusal::Rule {
            rule: Rule::Audience,
            level: Level::Room,
        })
    }
}
