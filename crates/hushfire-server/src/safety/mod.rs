//! Who may do what ([safety.md](../../../../docs/design/safety.md), sections 1 to 3).
//!
//! Every safety question goes through one engine, [`Policy`]
//! ([ADR 0029](../../../../docs/adr/0029-one-policy-engine.md)): a feature asks a [`Question`] and
//! does what the [`Decision`] says. It never compares ages or looks at a block itself. The rules
//! are [`SafetySettings`], which each instance owns and spaces and groups can only tighten.
//!
//! [`Rules`] keeps the instance's settings in the database. Nothing else here does I/O, or reads a
//! clock except in [`Month::now`].

mod ages;
mod page;
mod policy;
mod rules;
pub mod safeguarding;
mod settings;

pub use ages::{
    Age, AgeBand, AgeError, AgeGiven, Audience, Born, Country, MinimumAge, Month, NotAMinimumAge,
    UnknownValue,
};
pub use page::{Departure, Direction, SafetyPage};
pub use policy::{
    Capacity, Countries, Decision, Game, NotOffered, Other, Person, Policy, Question, Refusal,
    Rule, Safer, Tie,
};
pub use rules::{ChangeError, Rules, RulesError, Stored, StoredCountries};
pub(crate) use rules::{settings_now, stricter_somewhere};
pub use settings::{
    Audiences, Change, DirectMessages, Effective, FriendRequests, InvalidSettings, Level,
    MinorProfiles, NameRules, Permit, Photos, Preset, PrivateVoice, ProtectiveHold, SafetySettings,
    Setting, TeensOnlyStaff, Tightening, Video, VoiceWait,
};
