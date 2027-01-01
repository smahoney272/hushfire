//! What a room says about its voice ([ADR 0106](../../../../../docs/adr/0106-two-tracks-each.md)).

use hushfire_engine::id::SeatId;
use serde::{Deserialize, Serialize};

use super::{Channel, PersonId, Reported, Words};

/// What someone asks of the room's voice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum VoiceAsk {
    /// To come into voice, or back to it. A [pass](VoicePass) answers it.
    Join,
    /// To leave it.
    Leave,
    /// The Narrator goes to talk with those in a channel, or back to the square.
    Go {
        /// Which channel, or none for the square.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        to: Option<Channel>,
    },
    /// The Narrator lets someone do more or less here
    /// ([ADR 0107](../../../../../docs/adr/0107-controls-over-voice.md)).
    Let {
        /// Whom.
        about: Reported,
        /// What they may do.
        may: VoiceMay,
    },
    /// To turn their camera on or off ([ADR 0157](../../../../../docs/adr/0157-cameras.md)).
    Camera {
        /// Whether it's on.
        on: bool,
    },
    /// Whoever runs the game or leads the room lets someone sign on camera, or not any more
    /// ([ADR 0162](../../../../../docs/adr/0162-signing-on-camera.md)).
    Sign {
        /// Who.
        about: Reported,
        /// Whether they may.
        on: bool,
    },
    /// Whoever leads the room changes the rules for voice.
    SetRules(VoiceRules),
    /// To do with live captions.
    Captions(CaptionAsk),
}

/// What someone in voice asks of its captions ([ADR 0169](../../../../../docs/adr/0169-live-captions.md)).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum CaptionAsk {
    /// Their own device makes captions of what they say, or doesn't any more. Everyone in the room is told.
    Make(bool),
    /// To be sent the captions of those they hear, or not any more. Nobody is told.
    Read(bool),
    /// To have everyone told that someone here would like captions, and not who.
    Wish,
    /// What their device heard them say.
    Say {
        /// Which phrase, by its number. More of the same one replaces what was sent.
        phrase: u32,
        /// The words so far.
        words: Words,
        /// Whether that's all of it.
        over: bool,
        /// Which track their microphone went to while they said it.
        mic: Mic,
        /// Who could have that track then. Nobody else is sent it, wherever they've all gone since.
        to: Vec<PersonId>,
    },
}

/// A caption, to someone who can hear whoever said it. The server keeps no copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Caption {
    /// Who said it.
    pub person: PersonId,
    /// Which of their phrases it is.
    pub phrase: u32,
    /// The words so far.
    pub words: Words,
    /// Whether they said it in private.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub private: bool,
    /// Once it's all said, what shows that this person was sent it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub proof: Option<CaptionProof>,
}

/// What shows that someone was sent a caption, for them to give back with a report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CaptionProof {
    /// When, in seconds since 1970.
    pub at: u32,
    /// The server's mark, which only it can make.
    pub mark: String,
}

/// Who makes captions in a room's voice. Everyone in the room is told the same.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Captions {
    /// Whose devices make them.
    pub made_by: Vec<PersonId>,
    /// Whether someone has said they'd like captions.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub wished: bool,
}

impl Captions {
    /// Whether there's nothing to say.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.made_by.is_empty() && !self.wished
    }
}

/// A stretch of someone talking, as another person's app heard it, sent with a report
/// ([ADR 0108](../../../../../docs/adr/0108-who-spoke-when.md)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Spoke {
    /// Who.
    pub person: PersonId,
    /// How many seconds ago they started.
    pub from: u16,
    /// How many seconds ago they stopped.
    pub to: u16,
}

/// What someone may do in voice.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum VoiceMay {
    /// Talk and listen.
    #[default]
    Talk,
    /// Only listen, but for the Narrator's own private talk with them.
    Listen,
    /// Not come into it, until the game is over.
    Nothing,
}

/// The rules someone has chosen for a room's voice. Everyone in it is told.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct VoiceRules {
    /// Whether everyone holds a button or a key to talk. Each person's own app does it.
    pub hold: bool,
    /// Whether people can have their cameras on in the square, where the safety settings let them.
    #[serde(default)]
    pub cameras: bool,
    /// Whether people in a side room can see each other, where the safety settings let them. The square doesn't see them
    /// meanwhile ([ADR 0164](../../../../../docs/adr/0164-cameras-in-side-rooms.md)).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub side_cameras: bool,
}

impl VoiceRules {
    /// Whether people can have their cameras on anywhere.
    #[must_use]
    pub const fn has_cameras(&self) -> bool {
        self.cameras || self.side_cameras
    }

    /// These rules as far as a setup allows them.
    #[must_use]
    pub const fn within(self, setup: CameraUse) -> Self {
        Self {
            hold: self.hold,
            cameras: self.cameras && !setup.not_in_square,
            side_cameras: self.side_cameras && !setup.not_in_side_rooms,
        }
    }
}

/// Someone who may not do everything in voice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct VoiceLimit {
    /// Who.
    pub person: PersonId,
    /// What they're called.
    pub name: String,
    /// What they may do.
    pub may: VoiceMay,
}

/// What lets one app into the room's voice, for a minute. After that the voice server keeps it up to date.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct VoicePass {
    /// Where the voice server is.
    pub url: String,
    /// What it asks for.
    pub token: String,
}

impl std::fmt::Debug for VoicePass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut pass = f.debug_struct("VoicePass");
        pass.field("url", &self.url).finish_non_exhaustive()
    }
}

/// Why someone can't come into voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum VoiceRefused {
    /// The room has no voice, or they only watch it.
    NotHere,
    /// The rules don't let them talk aloud here.
    NotAllowed,
    /// It's a listed game, and their account is too new to talk aloud with strangers.
    NewAccount,
    /// The Narrator or a moderator has taken their voice away.
    TakenAway,
}

/// The room's voice, as someone in the room is told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Voice {
    /// Everyone in it. Where they are, or whether they're talking to anyone, isn't said.
    pub people: Vec<VoicePerson>,
    /// What their own app does, if they're in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub route: Option<VoiceRoute>,
    /// The rules for it.
    pub rules: VoiceRules,
    /// Everyone's cameras, if the safety settings allow them here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cameras: Option<Cameras>,
    /// Where the setup being played has them off or pauses them, if it says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub setup: Option<CameraUse>,
    /// What they may do in it themself.
    pub may: VoiceMay,
    /// Whom the Narrator has limited. Only whoever runs the game is told.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<VoiceLimit>>", optional))]
    pub limits: Vec<VoiceLimit>,
    /// Who makes captions.
    #[serde(default, skip_serializing_if = "Captions::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Captions>", optional))]
    pub captions: Captions,
}

/// Where a setup's players may have their cameras on ([ADR 0183](../../../../../docs/adr/0183-at-the-online-table.md)).
/// Everyone is told before the game starts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CameraUse {
    /// Whether they're off in the square.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub not_in_square: bool,
    /// Whether they're off in side rooms.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub not_in_side_rooms: bool,
    /// Whether they all pause while the Narrator talks to anyone in private.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub paused_for_private_talk: bool,
}

/// The cameras in a room's voice. Everyone in the room is told the same.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Cameras {
    /// Whose are on.
    pub on: Vec<PersonId>,
    /// Who may sign. They can have their camera on whatever the rules for the others, and everyone's shown them large.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<PersonId>>", optional))]
    pub signs: Vec<PersonId>,
    /// Whether they all sleep for now, as they do while nobody can talk in the square, or for a private talk if the setup says.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub asleep: bool,
}

/// Someone in voice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct VoicePerson {
    /// Their number in the room, which the voice server knows them by.
    pub id: PersonId,
    /// What they're called.
    pub name: String,
    /// The seat they hold, if they do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub seat: Option<SeatId>,
}

/// Which of their two tracks someone's microphone goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Mic {
    /// Neither.
    Off,
    /// The one for the square.
    Square,
    /// The private one.
    Private,
}

/// Who sees a camera that's on and awake.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Film {
    /// Those who may have this person's track for the square.
    Square,
    /// Those who may have their private track.
    Private,
}

/// What one person's app does with voice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct VoiceRoute {
    /// Where their microphone goes.
    pub mic: Mic,
    /// Who may have their track for the square.
    pub square: Vec<PersonId>,
    /// Who may have their private track.
    pub private: Vec<PersonId>,
    /// Whose tracks for the square they listen to.
    pub from_square: Vec<PersonId>,
    /// Whose private tracks they listen to.
    pub from_private: Vec<PersonId>,
    /// Who may have their camera's picture, if it sends now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub camera: Option<Film>,
    /// Whose cameras they see.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<PersonId>>", optional))]
    pub from_cameras: Vec<PersonId>,
    /// The channel they're talking in, if it isn't the square.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub channel: Option<Channel>,
    /// Whether that channel is only for writing, so nobody talks aloud in it. It isn't said why.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub text_only: bool,
}
