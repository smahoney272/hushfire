//! The safety settings: one typed choice for each thing the engine decides, and how a space and
//! then a group tighten what the instance chose
//! ([ADR 0028](../../../../docs/adr/0028-instances-own-safety-rules.md)).
//!
//! Each type knows which of two values is stricter, so a level below the instance can only ever
//! make things stricter: there's no check to forget. The two fixed protections aren't here.
//! [`MinimumAge`] can't go below 13, and blocks have no setting.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::ages::{Audience, MinimumAge};

/// A choice where one of any two values is the stricter, or together they make one that is.
trait Strict: Copy + Eq {
    /// The stricter of the two, which allows nothing that either refuses.
    #[must_use]
    fn tightened(self, by: Self) -> Self;
}

/// For choices listed from the loosest to the strictest.
macro_rules! loosest_first {
    ($($name:ty),+ $(,)?) => {
        $(impl Strict for $name {
            fn tightened(self, by: Self) -> Self {
                self.max(by)
            }
        })+
    };
}

loosest_first!(
    MinimumAge,
    DirectMessages,
    FriendRequests,
    Permit,
    MinorProfiles,
    PrivateVoice,
    VoiceWait,
    Video,
    Photos,
    NameRules,
    ProtectiveHold,
    TeensOnlyStaff,
);

/// Who can send someone a direct message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum DirectMessages {
    /// Anyone. A stranger's message waits in a request inbox.
    Everyone,
    /// Friends, and people in a space they're both in.
    Members,
    /// Friends only.
    Friends,
    /// Nobody.
    Off,
}

/// Who can ask someone to be friends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum FriendRequests {
    /// Anyone.
    Everyone,
    /// People in a space they're both in.
    Members,
    /// Nobody.
    Off,
}

/// Whether something is allowed at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Permit {
    /// It is.
    Allowed,
    /// It isn't.
    Off,
}

/// Who can see the profile of someone under 18.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum MinorProfiles {
    /// Anyone.
    Everyone,
    /// Friends, and people in a space they're both in.
    Members,
}

/// Who can talk aloud in private during a game. Text stays open to them, and can be reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum PrivateVoice {
    /// Any two players.
    Everyone,
    /// Any two but an adult and someone under 18.
    NotAcrossAges,
    /// Nobody.
    Off,
}

/// Where players can turn on their cameras.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Video {
    /// In any room.
    Everywhere,
    /// In rooms for adults only.
    AdultsOnlyRooms,
    /// Nowhere.
    Off,
}

/// Where adults see the photos other adults put on their profiles (ADR 0060). Nobody under 18 can have one, or
/// is ever shown one, whichever this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Photos {
    /// Anywhere.
    Everywhere,
    /// In rooms, spaces and groups for adults only.
    AdultsOnlyPlaces,
    /// Nowhere. Nobody can upload one either.
    Off,
}

/// Which words names, pronouns and other text can't have (ADR 0048). Slurs are blocked under either.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum NameRules {
    /// Swearing is allowed.
    Standard,
    /// Sexual words and swearing aren't. Rooms for teens only always have these.
    Strict,
}

/// Whether an adult reported for child safety is kept from contacting minors until the report has
/// been looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum ProtectiveHold {
    /// They aren't.
    Off,
    /// They are, at once. They can still play.
    On,
}

/// Which adults can help run teens-only spaces, and so be in them (ADR 0062).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum TeensOnlyStaff {
    /// Any adult an owner gives a role. Only where the operator has waived the checklist.
    AnyAdult,
    /// Those an operator has recorded as checked.
    Vetted,
    /// Those of them who are operators or moderators of the instance.
    VettedTeam,
}

/// How many hours old an account must be to talk aloud in a publicly listed game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct VoiceWait(pub u16);

/// The audiences rooms can be for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(as = "Vec<Audience>"))]
#[serde(from = "Vec<Audience>", into = "Vec<Audience>")]
pub struct Audiences {
    mixed: bool,
    adults_only: bool,
    teens_only: bool,
}

impl Audiences {
    /// Whether rooms can be for this one.
    #[must_use]
    pub const fn offers(self, audience: Audience) -> bool {
        match audience {
            Audience::Mixed => self.mixed,
            Audience::AdultsOnly => self.adults_only,
            Audience::TeensOnly => self.teens_only,
        }
    }
}

impl From<Vec<Audience>> for Audiences {
    fn from(audiences: Vec<Audience>) -> Self {
        audiences.into_iter().collect()
    }
}

impl From<Audiences> for Vec<Audience> {
    fn from(audiences: Audiences) -> Self {
        [Audience::Mixed, Audience::AdultsOnly, Audience::TeensOnly]
            .into_iter()
            .filter(|a| audiences.offers(*a))
            .collect()
    }
}

impl FromIterator<Audience> for Audiences {
    fn from_iter<T: IntoIterator<Item = Audience>>(audiences: T) -> Self {
        let mut offered = Self {
            mixed: false,
            adults_only: false,
            teens_only: false,
        };
        for audience in audiences {
            match audience {
                Audience::Mixed => offered.mixed = true,
                Audience::AdultsOnly => offered.adults_only = true,
                Audience::TeensOnly => offered.teens_only = true,
            }
        }
        offered
    }
}

impl Strict for Audiences {
    /// Only what both offer.
    fn tightened(self, by: Self) -> Self {
        Self {
            mixed: self.mixed && by.mixed,
            adults_only: self.adults_only && by.adults_only,
            teens_only: self.teens_only && by.teens_only,
        }
    }
}

/// Where a rule was set, or where it applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    /// The whole instance.
    Instance,
    /// A space.
    Space,
    /// A group within a space.
    Group,
    /// One room.
    Room,
}

/// A setting as it stands somewhere, and which level made it so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Setting<T> {
    /// What it is.
    pub value: T,
    /// The level nearest the instance that is this strict.
    pub set_at: Level,
}

/// Every setting, named once, so a new one can't be left out of how levels combine.
macro_rules! settings {
    ($($(#[$doc:meta])* $name:ident: $kind:ty,)+) => {
        /// What an instance chose.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
        #[serde(default)]
        pub struct SafetySettings { $($(#[$doc])* pub $name: $kind,)+ }

        /// What a space or a group asks for on top. `None` leaves a setting as it is above, and
        /// anything looser than that changes nothing.
        /// One that isn't known is an error when it's read, so a rule is never dropped.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
        #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
        #[serde(default, deny_unknown_fields)]
        pub struct Tightening {
            $(
                $(#[$doc])*
                #[serde(skip_serializing_if = "Option::is_none")]
                #[cfg_attr(feature = "ts", ts(optional))]
                pub $name: Option<$kind>,
            )+
        }

        /// The settings as they stand somewhere, once every level above has had its say.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct Effective { $($(#[$doc])* pub $name: Setting<$kind>,)+ }

        impl SafetySettings {
            /// What's different in `to`, setting by setting.
            ///
            /// # Errors
            ///
            /// Returns an error if a value can't be written as JSON.
            pub fn changes_to(&self, to: &Self) -> Result<Vec<Change>, serde_json::Error> {
                let mut changes = Vec::new();
                $(if self.$name != to.$name {
                    changes.push(Change {
                        setting: stringify!($name),
                        before: serde_json::to_value(self.$name)?,
                        after: serde_json::to_value(to.$name)?,
                        loosened: to.$name.tightened(self.$name) != to.$name,
                    });
                })+
                Ok(changes)
            }
        }

        impl Tightening {
            /// Only what this makes stricter than `above` now, which may have caught up with some of it.
            #[must_use]
            pub fn beyond(&self, above: &Effective) -> Self {
                Self {
                    $($name: self
                        .$name
                        .map(|by| above.$name.value.tightened(by))
                        .filter(|now| *now != above.$name.value),)+
                }
            }

            /// What's different in `to`, setting by setting, for a place below `above`. A value of
            /// null is one that leaves the setting as it is above.
            ///
            /// # Errors
            ///
            /// Returns an error if a value can't be written as JSON.
            pub fn changes_to(
                &self,
                to: &Self,
                above: &Effective,
            ) -> Result<Vec<Change>, serde_json::Error> {
                let mut changes = Vec::new();
                $(if self.$name != to.$name {
                    let top = above.$name.value;
                    let was = self.$name.map_or(top, |by| top.tightened(by));
                    let now = to.$name.map_or(top, |by| top.tightened(by));
                    changes.push(Change {
                        setting: stringify!($name),
                        before: serde_json::to_value(self.$name)?,
                        after: serde_json::to_value(to.$name)?,
                        loosened: now.tightened(was) != now,
                    });
                })+
                Ok(changes)
            }
        }

        impl Effective {
            /// As the instance set them.
            #[must_use]
            pub const fn instance(settings: SafetySettings) -> Self {
                Self {
                    $($name: Setting { value: settings.$name, set_at: Level::Instance },)+
                }
            }

            /// As they stand a level down, which can only be stricter.
            #[must_use]
            pub fn tightened(self, by: &Tightening, at: Level) -> Self {
                Self { $($name: tighten(self.$name, by.$name, at),)+ }
            }

            /// Only the choices, without where they were made.
            #[must_use]
            pub const fn values(&self) -> SafetySettings {
                SafetySettings { $($name: self.$name.value,)+ }
            }
        }
    };
}

/// A setting as it stands a level down.
fn tighten<T: Strict>(above: Setting<T>, by: Option<T>, at: Level) -> Setting<T> {
    let value = by.map_or(above.value, |by| above.value.tightened(by));
    if value == above.value {
        above
    } else {
        Setting { value, set_at: at }
    }
}

settings! {
    /// The youngest anyone can be.
    minimum_age: MinimumAge,
    /// Who rooms can be for.
    audiences: Audiences,
    /// Who can send someone a direct message.
    direct_messages: DirectMessages,
    /// Who can ask someone to be friends.
    friend_requests: FriendRequests,
    /// Whether an adult and someone under 18 can contact each other outside games. A moderator
    /// always can, as one.
    minors_and_adults: Permit,
    /// Whether someone under 18 can be contacted outside games by a stranger of any age.
    minors_and_strangers: Permit,
    /// Whether people under 18 can be suggested to others.
    minors_suggested: Permit,
    /// Who can see the profile of someone under 18.
    minor_profiles: MinorProfiles,
    /// Who can talk aloud in private during a game.
    private_voice: PrivateVoice,
    /// How old an account must be to talk aloud in a publicly listed game.
    voice_wait: VoiceWait,
    /// Where players can turn on their cameras.
    video: Video,
    /// Where adults see each other's own photos.
    photos: Photos,
    /// Which words names and other text can't have.
    names: NameRules,
    /// Whether links work in chat that people under 18 can read, and whether they can send links in
    /// direct messages. A link on the instance's list always works in chat.
    minor_links: Permit,
    /// Whether games that cost money can be listed where people under 18 can join.
    minor_paid: Permit,
    /// Whether a game with someone under 18 seated can be broadcast through the streaming tools.
    minors_broadcast: Permit,
    /// Whether whoever can see the profile of someone under 18 can see the games they've played.
    minor_histories: Permit,
    /// Whether a child-safety report holds the adult it's about at once.
    protective_hold: ProtectiveHold,
    /// Which adults can help run teens-only spaces.
    teens_only_staff: TeensOnlyStaff,
}

impl Tightening {
    /// Whether everything it asks for is about a person, so it can be asked of the people from one country
    /// ([ADR 0175](../../../../docs/adr/0175-stricter-settings-by-country.md)). The rest are about a place, where people
    /// from everywhere are together.
    #[must_use]
    pub const fn is_about_people(&self) -> bool {
        let Self {
            minimum_age: _,
            direct_messages: _,
            friend_requests: _,
            minors_and_adults: _,
            minors_and_strangers: _,
            minors_suggested: _,
            minor_profiles: _,
            private_voice: _,
            voice_wait: _,
            video: _,
            minors_broadcast: _,
            minor_histories: _,
            audiences,
            photos,
            names,
            minor_links,
            minor_paid,
            protective_hold,
            teens_only_staff,
        } = self;
        audiences.is_none()
            && photos.is_none()
            && names.is_none()
            && minor_links.is_none()
            && minor_paid.is_none()
            && protective_hold.is_none()
            && teens_only_staff.is_none()
    }
}

/// A setting that's different, as the audit log has it.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    /// Which, by its name in [`SafetySettings`].
    pub setting: &'static str,
    /// What it was.
    pub before: Value,
    /// What it is now.
    pub after: Value,
    /// Whether it now allows anything it didn't.
    pub loosened: bool,
}

/// Settings that can't be in force together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InvalidSettings {
    /// Rooms couldn't be for anyone.
    #[error("must offer at least one audience")]
    NoAudience,
    /// The safeguarding checklist isn't done, or this place can't change to teens only or from it.
    #[error("teens-only needs the safeguarding checklist, which an operator fills in in the app")]
    TeensOnly,
    /// Adults who aren't vetted, where the checklist isn't waived.
    #[error("only an instance that waived the safeguarding checklist can do without vetting")]
    UnvettedStaff,
    /// Rooms for under-18s, on an instance for adults.
    #[error("mixed and teens-only rooms are for under-18s, which minimum_age 18 doesn't allow")]
    MixedAdults,
    /// A setting about a place, asked of one country's people.
    #[error("only settings about people can be stricter for a country")]
    NotByCountry,
}

impl SafetySettings {
    /// Checks that these can be in force together.
    ///
    /// # Errors
    ///
    /// Returns the first reason they can't.
    pub fn check(&self) -> Result<(), InvalidSettings> {
        let offers = |audience| self.audiences.offers(audience);
        let teens = offers(Audience::TeensOnly);
        if !offers(Audience::Mixed) && !offers(Audience::AdultsOnly) && !teens {
            return Err(InvalidSettings::NoAudience);
        }
        if self.minimum_age == MinimumAge::Eighteen && (offers(Audience::Mixed) || teens) {
            return Err(InvalidSettings::MixedAdults);
        }
        Ok(())
    }
}

impl Default for SafetySettings {
    fn default() -> Self {
        Preset::Flagship.settings()
    }
}

/// A starting point for an instance's settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Preset {
    /// Hushfire's defaults, which the flagship runs.
    #[default]
    Flagship,
    /// A community where everyone is 18 or over.
    AdultsOnly,
    /// A community of mostly minors: every setting as strict as the flagship's or stricter.
    StrictForMinors,
}

impl Preset {
    /// Every preset.
    pub const ALL: [Self; 3] = [Self::Flagship, Self::AdultsOnly, Self::StrictForMinors];

    /// Its settings.
    #[must_use]
    pub fn settings(self) -> SafetySettings {
        let flagship = SafetySettings {
            minimum_age: MinimumAge::Thirteen,
            audiences: [Audience::Mixed, Audience::AdultsOnly]
                .into_iter()
                .collect(),
            direct_messages: DirectMessages::Members,
            friend_requests: FriendRequests::Everyone,
            minors_and_adults: Permit::Off,
            minors_and_strangers: Permit::Off,
            minors_suggested: Permit::Off,
            minor_profiles: MinorProfiles::Members,
            private_voice: PrivateVoice::NotAcrossAges,
            voice_wait: VoiceWait(24),
            video: Video::AdultsOnlyRooms,
            photos: Photos::Everywhere,
            names: NameRules::Standard,
            minor_links: Permit::Off,
            minor_paid: Permit::Allowed,
            minors_broadcast: Permit::Off,
            minor_histories: Permit::Off,
            protective_hold: ProtectiveHold::On,
            teens_only_staff: TeensOnlyStaff::Vetted,
        };
        match self {
            Self::Flagship => flagship,
            Self::AdultsOnly => SafetySettings {
                minimum_age: MinimumAge::Eighteen,
                audiences: [Audience::AdultsOnly].into_iter().collect(),
                ..flagship
            },
            Self::StrictForMinors => SafetySettings {
                direct_messages: DirectMessages::Friends,
                friend_requests: FriendRequests::Members,
                private_voice: PrivateVoice::Off,
                voice_wait: VoiceWait(72),
                video: Video::Off,
                photos: Photos::AdultsOnlyPlaces,
                names: NameRules::Strict,
                minor_paid: Permit::Off,
                ..flagship
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_can_be_in_force() {
        for preset in Preset::ALL {
            assert_eq!(preset.settings().check(), Ok(()), "{preset:?}");
        }
    }

    #[test]
    fn a_level_below_tightens_and_is_named_only_if_it_did() {
        let instance = Effective::instance(SafetySettings::default());
        let space = Tightening {
            direct_messages: Some(DirectMessages::Friends),
            // Looser than the instance's, so it changes nothing.
            video: Some(Video::Everywhere),
            // The same, so it's still the instance's.
            private_voice: Some(PrivateVoice::NotAcrossAges),
            audiences: Some([Audience::Mixed, Audience::TeensOnly].into_iter().collect()),
            ..Tightening::default()
        };
        let group = Tightening {
            direct_messages: Some(DirectMessages::Everyone),
            voice_wait: Some(VoiceWait(48)),
            ..Tightening::default()
        };
        let there = instance
            .tightened(&space, Level::Space)
            .tightened(&group, Level::Group);
        let set = |value, set_at| Setting { value, set_at };
        assert_eq!(
            there.direct_messages,
            set(DirectMessages::Friends, Level::Space)
        );
        assert_eq!(there.video, instance.video);
        assert_eq!(there.private_voice, instance.private_voice);
        assert_eq!(there.voice_wait.set_at, Level::Group);
        assert_eq!(there.voice_wait.value, VoiceWait(48));
        let offered = there.audiences.value;
        assert!(offered.offers(Audience::Mixed));
        assert!(!offered.offers(Audience::AdultsOnly));
        assert!(
            !offered.offers(Audience::TeensOnly),
            "a space can't add one"
        );
        assert_eq!(there.friend_requests, instance.friend_requests);
    }

    #[test]
    fn the_strict_preset_loosens_nothing() {
        let flagship = Preset::Flagship.settings();
        let strict = Preset::StrictForMinors.settings();
        let by = Tightening {
            minimum_age: Some(flagship.minimum_age),
            audiences: Some(flagship.audiences),
            direct_messages: Some(flagship.direct_messages),
            friend_requests: Some(flagship.friend_requests),
            minors_and_adults: Some(flagship.minors_and_adults),
            minors_and_strangers: Some(flagship.minors_and_strangers),
            minors_suggested: Some(flagship.minors_suggested),
            minor_profiles: Some(flagship.minor_profiles),
            private_voice: Some(flagship.private_voice),
            voice_wait: Some(flagship.voice_wait),
            video: Some(flagship.video),
            photos: Some(flagship.photos),
            names: Some(flagship.names),
            minor_links: Some(flagship.minor_links),
            minor_paid: Some(flagship.minor_paid),
            minors_broadcast: Some(flagship.minors_broadcast),
            minor_histories: Some(flagship.minor_histories),
            protective_hold: Some(flagship.protective_hold),
            teens_only_staff: Some(flagship.teens_only_staff),
        };
        let together = Effective::instance(strict).tightened(&by, Level::Space);
        assert_eq!(together.values(), strict);
        assert_ne!(strict, flagship);
    }
}
