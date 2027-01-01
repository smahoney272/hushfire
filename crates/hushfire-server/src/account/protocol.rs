//! What the app and the server say to each other about accounts and signing in. Every time is in
//! seconds since 1970, in UTC.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::moderation::Role;
use crate::safety::{Born, Country, UnknownValue};

/// `POST /api/auth/email`: send a code to this address, to sign in or to sign up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct EmailRequest {
    /// Where to send it.
    pub address: String,
}

/// The answer to an [`EmailRequest`]. It's the same whether or not the address has an account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct EmailSent {
    /// Which message the code is in, to send back with it.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub challenge: Uuid,
}

/// `POST /api/auth/email/verify`: the code from an email, typed or from its link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct EmailCode {
    /// Which message it came in.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub challenge: Uuid,
    /// The code. Case, spaces and dashes don't matter.
    pub code: String,
}

/// What a right code leads to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case", tag = "outcome")]
pub enum Verified {
    /// Signed in to the account the address belongs to. The session is in a cookie.
    SignedIn(SignedIn),
    /// The address has no account yet. Sending [`SignUp`] with this makes one.
    NewAccount {
        /// Proves the address was confirmed. It works once, for 15 minutes.
        signup: String,
    },
}

/// `POST /api/auth/signup`: makes an account for a confirmed address or Discord account. It has no
/// `Debug`, because it holds a month and year of birth.
#[expect(
    missing_debug_implementations,
    reason = "someone's month and year of birth must not reach the server's logs"
)]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct SignUp {
    /// From [`Verified::NewAccount`].
    pub signup: String,
    /// The month and year of birth, from the age screen. Kept, so the age band rolls over on
    /// birthdays, and never shown.
    pub born: Born,
}

/// The start of a passkey ceremony: options for the browser's `navigator.credentials`, and which
/// ceremony to send its answer back for. It works once, for five minutes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PasskeyChallenge {
    /// Names the ceremony, to send back with the answer.
    pub ceremony: String,
    /// `{ publicKey }` for `navigator.credentials.create` or `.get`, with binary values in
    /// unpadded base64url.
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub options: serde_json::Value,
}

/// `POST /api/auth/passkey/verify`: the browser's answer to a sign-in ceremony.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct PasskeyAnswer {
    /// From [`PasskeyChallenge`].
    pub ceremony: String,
    /// The `PublicKeyCredential`, as JSON with binary values in unpadded base64url.
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub credential: serde_json::Value,
}

/// `POST /api/auth/passkey/signup`: starts making an account whose only way in is a passkey, once
/// the person has given their age. It has no `Debug`, because it holds a month and year of birth.
#[expect(
    missing_debug_implementations,
    reason = "someone's month and year of birth must not reach the server's logs"
)]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct PasskeySignUp {
    /// The month and year of birth, from the age screen.
    pub born: Born,
}

/// The browser's answer to a ceremony that makes a passkey: for a new account, or to add one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct NewPasskey {
    /// From [`PasskeyChallenge`].
    pub ceremony: String,
    /// The `PublicKeyCredential`, as JSON with binary values in unpadded base64url.
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub credential: serde_json::Value,
    /// What its owner calls it, such as "My phone". One to 64 characters.
    pub name: String,
}

/// Where to send the browser to sign in with Discord. It comes back to `/sign-in/discord`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DiscordStart {
    /// Discord's own page, which asks the person to let this site know who they are there.
    pub url: String,
}

/// `POST /api/auth/discord/verify`: what Discord sent the browser back with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct DiscordCode {
    /// The `code` from the address Discord sent the browser back to.
    pub code: String,
    /// The `state` from the same address.
    pub state: String,
}

/// What coming back from Discord led to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case", tag = "outcome")]
pub enum DiscordVerified {
    /// Signed in to the account the Discord account belongs to. The session is in a cookie.
    SignedIn(SignedIn),
    /// The Discord account has no account here yet. Sending [`SignUp`] with this makes one.
    NewAccount {
        /// Proves who the person is on Discord. It works once, for 15 minutes.
        signup: String,
    },
    /// The Discord account was added to the signed-in account.
    Added(AccountView),
}

/// `POST /api/auth/recovery`: signs in with a recovery code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct RecoveryCode {
    /// The code. Case, spaces and dashes don't matter.
    pub code: String,
}

/// Signed in. The session is in a cookie the app's script can't read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SignedIn {
    /// The account.
    pub account: AccountView,
    /// The account was waiting to be deleted, and signing in has cancelled that.
    pub deletion_cancelled: bool,
    /// New recovery codes, shown once, when an account without email is made.
    pub recovery_codes: Option<Vec<String>>,
}

/// An older age an account's owner has asked for. Only they're sent this.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AgeAsked {
    /// Why a moderator didn't agree. It's waiting for one if there's nothing here.
    pub refused: Option<String>,
}

/// What `POST /api/account/age` answers. Only the account's owner is sent this.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AgeCorrected {
    /// The account as it is now, unless they can't have one here.
    pub account: Option<AccountView>,
    /// The decision that closed it, if they can't. It can be appealed.
    #[cfg_attr(feature = "ts", ts(type = "string | null"))]
    pub decision: Option<Uuid>,
}

/// `GET /api/account`: the signed-in account, as its owner sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AccountView {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// Its age band: `13-15`, `16-17` or `18+`.
    pub age_band: String,
    /// The older age its owner has asked for, if a moderator hasn't agreed to one.
    pub age_asked: Option<AgeAsked>,
    /// Its rough country, on an instance that keeps one or has stricter settings for some.
    pub country: Option<CountryKept>,
    /// Its ways in, oldest first.
    pub methods: Vec<MethodView>,
    /// How many recovery codes are still unused.
    pub recovery_codes_left: u32,
    /// Its role in the instance's team, if it has one: `moderator` or `operator`.
    pub team: Option<Role>,
    /// Whether it's banned. It can still sign in, to see why, appeal, and take or delete its data.
    pub banned: bool,
    /// How many things moderators did to it that its owner hasn't seen.
    pub unseen: u32,
    /// What it's called unless it chooses otherwise somewhere, its pronouns and its picture.
    pub profile: ProfileView,
    /// The id of the photo on its profile, if it has one.
    #[cfg_attr(feature = "ts", ts(type = "string | null"))]
    pub photo: Option<Uuid>,
}

/// The rough country an account has. Only its owner is sent it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CountryKept {
    /// Its ISO 3166-1 alpha-2 code, such as `GB`, if one's known.
    pub code: Option<Country>,
}

/// `POST /api/account/country`: corrects an account's rough country.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct ChoosingCountry {
    /// Its ISO 3166-1 alpha-2 code, or none to keep nothing.
    pub country: Option<Country>,
}

/// `PUT /api/account/profile`: what an account is called unless it chooses otherwise somewhere, its pronouns
/// and its picture. Only its owner is sent this.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct ProfileView {
    /// The name rooms and spaces offer them first, if they've chosen one.
    pub name: Option<String>,
    /// Their pronouns, if they give any.
    pub pronouns: Option<String>,
    /// Who's shown the pronouns.
    pub pronouns_for: PronounsFor,
    /// The picture they chose, or nothing for the one made from their name.
    pub picture: Option<Picture>,
}

/// Who's shown an account's pronouns.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum PronounsFor {
    /// Everyone they play with.
    #[default]
    Everyone,
    /// People in the spaces they're in.
    Spaces,
    /// Nobody, until they write them somewhere themselves.
    Nobody,
}

impl PronounsFor {
    /// As it's stored.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Everyone => "everyone",
            Self::Spaces => "spaces",
            Self::Nobody => "nobody",
        }
    }

    /// Reads a stored value.
    ///
    /// # Errors
    ///
    /// Returns [`UnknownValue`] if it isn't one.
    pub fn parse(stored: &str) -> Result<Self, UnknownValue> {
        [Self::Everyone, Self::Spaces, Self::Nobody]
            .into_iter()
            .find(|value| value.as_str() == stored)
            .ok_or_else(|| UnknownValue(stored.to_owned()))
    }
}

/// One of the pictures the app draws. Each is an object or an animal that says nothing about a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
#[expect(missing_docs, reason = "each is a picture of what it's called")]
pub enum Picture {
    Acorn,
    Boat,
    Cat,
    Comet,
    Fish,
    Kite,
    Leaf,
    Mountain,
    Mushroom,
    Owl,
    Snail,
    Teapot,
}

impl Picture {
    /// Every picture.
    pub const ALL: [Self; 12] = [
        Self::Acorn,
        Self::Boat,
        Self::Cat,
        Self::Comet,
        Self::Fish,
        Self::Kite,
        Self::Leaf,
        Self::Mountain,
        Self::Mushroom,
        Self::Owl,
        Self::Snail,
        Self::Teapot,
    ];

    /// As it's stored, and as a room says it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Acorn => "acorn",
            Self::Boat => "boat",
            Self::Cat => "cat",
            Self::Comet => "comet",
            Self::Fish => "fish",
            Self::Kite => "kite",
            Self::Leaf => "leaf",
            Self::Mountain => "mountain",
            Self::Mushroom => "mushroom",
            Self::Owl => "owl",
            Self::Snail => "snail",
            Self::Teapot => "teapot",
        }
    }

    /// Reads a stored value.
    ///
    /// # Errors
    ///
    /// Returns [`UnknownValue`] if it isn't one.
    pub fn parse(stored: &str) -> Result<Self, UnknownValue> {
        Self::ALL
            .into_iter()
            .find(|picture| picture.as_str() == stored)
            .ok_or_else(|| UnknownValue(stored.to_owned()))
    }
}

/// One way into an account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MethodView {
    /// Its id, to remove it.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// `email`, `passkey` or `discord`.
    pub kind: String,
    /// What it's shown as: the address, for email, and the name, for a passkey or Discord.
    pub label: String,
    /// When it was added.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub added: i64,
    /// When it was last used to sign in.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub last_used: Option<i64>,
}

/// `GET /api/account/sessions`: where the account is signed in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SessionView {
    /// Its id, to end it.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// `phone`, `tablet`, `computer` or `unknown`.
    pub device: String,
    /// Roughly where it was last used from, in English, such as "Leeds, United Kingdom", if the
    /// instance can tell.
    pub place: Option<String>,
    /// When it began.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub created: i64,
    /// When it was last used.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub last_used: i64,
    /// Whether it's the one asking.
    pub current: bool,
}

/// `POST /api/account/recovery-codes`: a new set, replacing any old ones. Shown once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RecoveryCodes {
    /// Ten codes, each good once.
    pub codes: Vec<String>,
}

/// `POST /api/account/deletion`: the account is signed out everywhere and hidden, and is deleted
/// when the wait is over unless someone signs in first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DeletionStarted {
    /// When it will be deleted.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub due: i64,
}

/// `POST /api/auth/ticket`: signs in one WebSocket connection. Send it as the connection's first
/// message, within 30 seconds. It works once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Ticket {
    /// The ticket.
    pub ticket: String,
}

/// `GET /api/account/rooms`: a room the account is in, as [`KeepSeat`] made it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AccountRoom {
    /// The room, as in its invite link.
    pub room: String,
    /// What the account is called there.
    pub name: String,
}

/// `POST /api/account/rooms/{room}`: whoever has this key in the room is the signed-in account
/// from now on. It has no `Debug`, so a key can't be logged.
#[expect(
    missing_debug_implementations,
    reason = "it holds a key, which must not reach the server's logs"
)]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct KeepSeat {
    /// The key the device was given when it joined the room.
    pub key: String,
}

/// Why an account request was refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AccountRefusal {
    /// What went wrong.
    pub reason: AccountRefused,
    /// For a wrong code, how many tries it has left.
    pub tries_left: Option<u8>,
}

/// What went wrong with an account request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum AccountRefused {
    /// That isn't an email address.
    BadAddress,
    /// That code isn't right. It may have tries left.
    WrongCode,
    /// The code has run out, been used, or had too many tries. Ask for a new one.
    CodeExpired,
    /// The sign-up has run out or was used. Start again.
    SignupExpired,
    /// That isn't a month and year of birth.
    BadDate,
    /// This instance doesn't allow accounts for someone of that age.
    Refused,
    /// The instance isn't set up yet, so nobody can make an account without its setup code.
    NotOpen,
    /// That recovery code isn't right, or was used.
    WrongRecoveryCode,
    /// Too many codes asked for or tried. Wait a while.
    TooMany,
    /// The connection has made too many accounts in the past day.
    TooManyAccounts,
    /// Not signed in, or the session has ended.
    SignedOut,
    /// The request didn't come from this instance's own page.
    WrongOrigin,
    /// That address is already a way into an account.
    AlreadyUsed,
    /// The account has no such sign-in method or session, or there's no such room or person in it.
    NotFound,
    /// That's the account's only way in, so it can't be removed.
    LastMethod,
    /// This instance doesn't offer that way to sign in.
    NotOffered,
    /// The passkey couldn't be checked, or the browser's answer wasn't one. Try again.
    PasskeyFailed,
    /// The passkey ceremony took too long, or was used. Start again.
    PasskeyExpired,
    /// That passkey isn't a way into any account here. It may have been removed.
    PasskeyUnknown,
    /// A passkey's name must be 1 to 64 characters.
    BadName,
    /// A profile's name or pronouns can't be shown, or are too long.
    BadProfile,
    /// A setup's name has to be 1 to 40 characters, or it changes more than a setup can.
    BadSetup,
    /// The account keeps as many setups as it can.
    TooManySetups,
    /// They'd be under 18, and they run the instance. Someone else has to first.
    RunsInstance,
    /// The name has a word that isn't allowed here, or one a moderator has to look at first.
    NameBlocked,
    /// The pronouns do.
    PronounsBlocked,
    /// The name could pass for the Narrator or someone on the team.
    Impersonates,
    /// A moderator had them change that name.
    NameChanged,
    /// Discord didn't confirm who the person is there. Try again.
    DiscordFailed,
    /// Signing in with Discord took too long, or began in another browser. Start again.
    DiscordExpired,
    /// That place in the room belongs to another account.
    SeatTaken,
    /// The account is already in the room, as someone else.
    AlreadySeated,
    /// The account can't have a place in that room. It never says why: there's a block between it
    /// and someone in the room.
    NotThisRoom,
    /// The account is banned here, so it can't play.
    Banned,
    /// That isn't a photo the server can open.
    BadPhoto,
    /// That file is too large.
    PhotoTooLarge,
    /// A moderator took that photo down.
    PhotoTakenDown,
    /// Something went wrong on the server. Try again.
    Unavailable,
}

/// Something to thank someone for after a game. There's nothing bad among them: that's what reports are for.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, sqlx::Type,
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
#[sqlx(type_name = "text", rename_all = "kebab-case")]
pub enum Kudo {
    /// They made people feel welcome.
    Welcoming,
    /// They explained the game well.
    GoodTeacher,
    /// They won or lost with grace.
    GoodSport,
    /// They ran the game well.
    GreatNarrator,
}

/// How many people thanked someone for something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct KudosCount {
    /// What for.
    pub kind: Kudo,
    /// How many people did. Others are told a round number that it's at least.
    pub count: u32,
}
