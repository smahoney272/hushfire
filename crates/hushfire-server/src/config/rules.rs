//! Who may play, and how: sign-in methods, rooms and safety rules.

use serde::{Deserialize, Serialize};

use crate::safety::{Audience, MinimumAge, Photos, Preset, SafetySettings};

/// Accounts and how people sign in.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct AccountsConfig {
    /// The ways people sign in. With none, there are no accounts, and everyone plays as a guest.
    pub methods: Vec<SignInMethod>,
}

impl AccountsConfig {
    /// Whether the instance has accounts at all.
    #[must_use]
    pub fn on(&self) -> bool {
        !self.methods.is_empty()
    }

    /// Whether people can sign in this way.
    #[must_use]
    pub fn offers(&self, method: SignInMethod) -> bool {
        self.methods.contains(&method)
    }
}

/// A way to sign in, each turned on by the operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignInMethod {
    /// A code and a link sent by email.
    Email,
    /// A passkey: the device's screen lock, or a security key.
    Passkey,
    /// A Discord account, through Discord's own sign-in page.
    Discord,
}

impl SignInMethod {
    /// As the database stores it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Email => "email",
            Self::Passkey => "passkey",
            Self::Discord => "discord",
        }
    }
}

/// Playing online.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct RoomsConfig {
    /// Who can play online.
    pub online: OnlineRooms,
    /// How many days a room is kept after it was last used. Then it's deleted, names included.
    pub keep_days: u16,
    /// How many days what people write is kept for, in rooms and to each other. A space can keep it for less.
    pub keep_chat_days: u16,
    /// How many days how a game went is kept for, if anyone under 18 could be in it. Its summary stays.
    pub keep_minors_games_days: u16,
    /// Who a new guest room is for, unless whoever opens it chooses another the instance offers.
    pub audience: Audience,
    /// Whether anyone can read which games are listed, without an account. Each space chooses whether its own are among
    /// them.
    pub feed: bool,
}

impl Default for RoomsConfig {
    fn default() -> Self {
        Self {
            online: OnlineRooms::Off,
            keep_days: 30,
            keep_chat_days: 30,
            keep_minors_games_days: 90,
            audience: Audience::Mixed,
            feed: false,
        }
    }
}

/// Who may play, by age. Hushfire ships these defaults, and each instance can change them, except
/// that nobody under 13 can ever play ([safety.md section 1](../../../../docs/design/safety.md)).
///
/// The file only starts these off. Once someone changes them in the app, the database's are in
/// force ([`crate::safety::Rules`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "SafetyFile")]
pub struct SafetyConfig {
    /// Where every setting the file doesn't name comes from.
    #[serde(skip_serializing)]
    pub preset: Preset,
    /// The youngest anyone can be to play here: 13, 16 or 18.
    pub minimum_age: MinimumAge,
    /// Who rooms may be for. Teens only is turned on in the app instead, after the safeguarding
    /// checklist.
    pub audiences: Vec<Audience>,
    /// Whether adults can put a photo of their own on their profile.
    pub photos: bool,
}

/// `[safety]` as it's written.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields, default)]
struct SafetyFile {
    preset: Preset,
    minimum_age: Option<MinimumAge>,
    audiences: Option<Vec<Audience>>,
}

impl From<SafetyFile> for SafetyConfig {
    fn from(file: SafetyFile) -> Self {
        let preset = Self::of(file.preset);
        Self {
            preset: file.preset,
            minimum_age: file.minimum_age.unwrap_or(preset.minimum_age),
            audiences: file.audiences.unwrap_or(preset.audiences),
            photos: preset.photos,
        }
    }
}

impl SafetyConfig {
    /// A preset as it is.
    #[must_use]
    pub fn of(preset: Preset) -> Self {
        let settings = preset.settings();
        Self {
            preset,
            minimum_age: settings.minimum_age,
            audiences: settings.audiences.into(),
            photos: settings.photos != Photos::Off,
        }
    }

    /// Every setting the file asks for.
    #[must_use]
    pub fn settings(&self) -> SafetySettings {
        SafetySettings {
            minimum_age: self.minimum_age,
            audiences: self.audiences.iter().copied().collect(),
            ..self.preset.settings()
        }
    }
}

impl Default for SafetyConfig {
    fn default() -> Self {
        Self::of(Preset::default())
    }
}

/// Who can play online.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnlineRooms {
    /// Nobody. The server has no rooms.
    Off,
    /// Anyone can open a room, and anyone sent its link can join. Everyone gives their age first,
    /// and the room's audience and the `[safety]` rules decide who is let in.
    InviteOnly,
    /// The same, and spaces can list games for everyone with an account.
    Public,
}
