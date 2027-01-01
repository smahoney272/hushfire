// Generated from the Rust types by crates/hushfire-server/examples/typescript.rs. Don't edit.

/**
 * Why an account request was refused.
 */
export type AccountRefusal = { 
/**
 * What went wrong.
 */
reason: AccountRefused, 
/**
 * For a wrong code, how many tries it has left.
 */
tries_left: number | null, };

/**
 * What went wrong with an account request.
 */
export type AccountRefused = "bad-address" | "wrong-code" | "code-expired" | "signup-expired" | "bad-date" | "refused" | "not-open" | "wrong-recovery-code" | "too-many" | "too-many-accounts" | "signed-out" | "wrong-origin" | "already-used" | "not-found" | "last-method" | "not-offered" | "passkey-failed" | "passkey-expired" | "passkey-unknown" | "bad-name" | "bad-profile" | "bad-setup" | "too-many-setups" | "runs-instance" | "name-blocked" | "pronouns-blocked" | "impersonates" | "name-changed" | "discord-failed" | "discord-expired" | "seat-taken" | "already-seated" | "not-this-room" | "banned" | "bad-photo" | "photo-too-large" | "photo-taken-down" | "unavailable";

/**
 * `GET /api/account/rooms`: a room the account is in, as [`KeepSeat`] made it.
 */
export type AccountRoom = { 
/**
 * The room, as in its invite link.
 */
room: string, 
/**
 * What the account is called there.
 */
name: string, };

/**
 * `GET /api/account`: the signed-in account, as its owner sees it.
 */
export type AccountView = { 
/**
 * Its id.
 */
id: string, 
/**
 * Its age band: `13-15`, `16-17` or `18+`.
 */
age_band: string, 
/**
 * The older age its owner has asked for, if a moderator hasn't agreed to one.
 */
age_asked: AgeAsked | null, 
/**
 * Its rough country, on an instance that keeps one or has stricter settings for some.
 */
country: CountryKept | null, 
/**
 * Its ways in, oldest first.
 */
methods: Array<MethodView>, 
/**
 * How many recovery codes are still unused.
 */
recovery_codes_left: number, 
/**
 * Its role in the instance's team, if it has one: `moderator` or `operator`.
 */
team: Role | null, 
/**
 * Whether it's banned. It can still sign in, to see why, appeal, and take or delete its data.
 */
banned: boolean, 
/**
 * How many things moderators did to it that its owner hasn't seen.
 */
unseen: number, 
/**
 * What it's called unless it chooses otherwise somewhere, its pronouns and its picture.
 */
profile: ProfileView, 
/**
 * The id of the photo on its profile, if it has one.
 */
photo: string | null, };

/**
 * An older age an account's owner has asked for. Only they're sent this.
 */
export type AgeAsked = { 
/**
 * Why a moderator didn't agree. It's waiting for one if there's nothing here.
 */
refused: string | null, };

/**
 * What `POST /api/account/age` answers. Only the account's owner is sent this.
 */
export type AgeCorrected = { 
/**
 * The account as it is now, unless they can't have one here.
 */
account: AccountView | null, 
/**
 * The decision that closed it, if they can't. It can be appealed.
 */
decision: string | null, };

/**
 * A month and year of birth, as given on the age screen. It has no `Debug`, so it can't be
 * logged by accident.
 */
export type Born = { 
/**
 * The year, such as 2001.
 */
year: number, 
/**
 * The month, from 1 for January to 12.
 */
month: number, };

/**
 * `POST /api/account/country`: corrects an account's rough country.
 */
export type ChoosingCountry = { 
/**
 * Its ISO 3166-1 alpha-2 code, or none to keep nothing.
 */
country: Country | null, };

/**
 * A rough country, as an ISO 3166-1 alpha-2 code such as `GB`. It's one of the facts a safety
 * decision is made from (safety.md section 3), and `None` leaves it to the instance's default.
 */
export type Country = string;

/**
 * The rough country an account has. Only its owner is sent it.
 */
export type CountryKept = { 
/**
 * Its ISO 3166-1 alpha-2 code, such as `GB`, if one's known.
 */
code: Country | null, };

/**
 * `POST /api/account/deletion`: the account is signed out everywhere and hidden, and is deleted
 * when the wait is over unless someone signs in first.
 */
export type DeletionStarted = { 
/**
 * When it will be deleted.
 */
due: number, };

/**
 * `POST /api/auth/discord/verify`: what Discord sent the browser back with.
 */
export type DiscordCode = { 
/**
 * The `code` from the address Discord sent the browser back to.
 */
code: string, 
/**
 * The `state` from the same address.
 */
state: string, };

/**
 * Where to send the browser to sign in with Discord. It comes back to `/sign-in/discord`.
 */
export type DiscordStart = { 
/**
 * Discord's own page, which asks the person to let this site know who they are there.
 */
url: string, };

/**
 * What coming back from Discord led to.
 */
export type DiscordVerified = { "outcome": "signed-in" } & SignedIn | { "outcome": "new-account", 
/**
 * Proves who the person is on Discord. It works once, for 15 minutes.
 */
signup: string, } | { "outcome": "added" } & AccountView;

/**
 * `POST /api/auth/email/verify`: the code from an email, typed or from its link.
 */
export type EmailCode = { 
/**
 * Which message it came in.
 */
challenge: string, 
/**
 * The code. Case, spaces and dashes don't matter.
 */
code: string, };

/**
 * `POST /api/auth/email`: send a code to this address, to sign in or to sign up.
 */
export type EmailRequest = { 
/**
 * Where to send it.
 */
address: string, };

/**
 * The answer to an [`EmailRequest`]. It's the same whether or not the address has an account.
 */
export type EmailSent = { 
/**
 * Which message the code is in, to send back with it.
 */
challenge: string, };

/**
 * `POST /api/account/rooms/{room}`: whoever has this key in the room is the signed-in account
 * from now on. It has no `Debug`, so a key can't be logged.
 */
export type KeepSeat = { 
/**
 * The key the device was given when it joined the room.
 */
key: string, };

/**
 * Something to thank someone for after a game. There's nothing bad among them: that's what reports are for.
 */
export type Kudo = "welcoming" | "good-teacher" | "good-sport" | "great-narrator";

/**
 * How many people thanked someone for something.
 */
export type KudosCount = { 
/**
 * What for.
 */
kind: Kudo, 
/**
 * How many people did. Others are told a round number that it's at least.
 */
count: number, };

/**
 * One way into an account.
 */
export type MethodView = { 
/**
 * Its id, to remove it.
 */
id: string, 
/**
 * `email`, `passkey` or `discord`.
 */
kind: string, 
/**
 * What it's shown as: the address, for email, and the name, for a passkey or Discord.
 */
label: string, 
/**
 * When it was added.
 */
added: number, 
/**
 * When it was last used to sign in.
 */
last_used: number | null, };

/**
 * The browser's answer to a ceremony that makes a passkey: for a new account, or to add one.
 */
export type NewPasskey = { 
/**
 * From [`PasskeyChallenge`].
 */
ceremony: string, 
/**
 * The `PublicKeyCredential`, as JSON with binary values in unpadded base64url.
 */
credential: unknown, 
/**
 * What its owner calls it, such as "My phone". One to 64 characters.
 */
name: string, };

/**
 * `POST /api/auth/passkey/verify`: the browser's answer to a sign-in ceremony.
 */
export type PasskeyAnswer = { 
/**
 * From [`PasskeyChallenge`].
 */
ceremony: string, 
/**
 * The `PublicKeyCredential`, as JSON with binary values in unpadded base64url.
 */
credential: unknown, };

/**
 * The start of a passkey ceremony: options for the browser's `navigator.credentials`, and which
 * ceremony to send its answer back for. It works once, for five minutes.
 */
export type PasskeyChallenge = { 
/**
 * Names the ceremony, to send back with the answer.
 */
ceremony: string, 
/**
 * `{ publicKey }` for `navigator.credentials.create` or `.get`, with binary values in
 * unpadded base64url.
 */
options: unknown, };

/**
 * `POST /api/auth/passkey/signup`: starts making an account whose only way in is a passkey, once
 * the person has given their age. It has no `Debug`, because it holds a month and year of birth.
 */
export type PasskeySignUp = { 
/**
 * The month and year of birth, from the age screen.
 */
born: Born, };

/**
 * One of the pictures the app draws. Each is an object or an animal that says nothing about a game.
 */
export type Picture = "acorn" | "boat" | "cat" | "comet" | "fish" | "kite" | "leaf" | "mountain" | "mushroom" | "owl" | "snail" | "teapot";

/**
 * `PUT /api/account/profile`: what an account is called unless it chooses otherwise somewhere, its pronouns
 * and its picture. Only its owner is sent this.
 */
export type ProfileView = { 
/**
 * The name rooms and spaces offer them first, if they've chosen one.
 */
name: string | null, 
/**
 * Their pronouns, if they give any.
 */
pronouns: string | null, 
/**
 * Who's shown the pronouns.
 */
pronouns_for: PronounsFor, 
/**
 * The picture they chose, or nothing for the one made from their name.
 */
picture: Picture | null, };

/**
 * Who's shown an account's pronouns.
 */
export type PronounsFor = "everyone" | "spaces" | "nobody";

/**
 * `POST /api/auth/recovery`: signs in with a recovery code.
 */
export type RecoveryCode = { 
/**
 * The code. Case, spaces and dashes don't matter.
 */
code: string, };

/**
 * `POST /api/account/recovery-codes`: a new set, replacing any old ones. Shown once.
 */
export type RecoveryCodes = { 
/**
 * Ten codes, each good once.
 */
codes: Array<string>, };

/**
 * The role someone acted in, which the audit log keeps as it was at the time.
 */
export type Role = "narrator" | "moderator" | "admin" | "operator" | "auditor";

/**
 * `GET /api/account/sessions`: where the account is signed in.
 */
export type SessionView = { 
/**
 * Its id, to end it.
 */
id: string, 
/**
 * `phone`, `tablet`, `computer` or `unknown`.
 */
device: string, 
/**
 * Roughly where it was last used from, in English, such as "Leeds, United Kingdom", if the
 * instance can tell.
 */
place: string | null, 
/**
 * When it began.
 */
created: number, 
/**
 * When it was last used.
 */
last_used: number, 
/**
 * Whether it's the one asking.
 */
current: boolean, };

/**
 * `POST /api/auth/signup`: makes an account for a confirmed address or Discord account. It has no
 * `Debug`, because it holds a month and year of birth.
 */
export type SignUp = { 
/**
 * From [`Verified::NewAccount`].
 */
signup: string, 
/**
 * The month and year of birth, from the age screen. Kept, so the age band rolls over on
 * birthdays, and never shown.
 */
born: Born, };

/**
 * Signed in. The session is in a cookie the app's script can't read.
 */
export type SignedIn = { 
/**
 * The account.
 */
account: AccountView, 
/**
 * The account was waiting to be deleted, and signing in has cancelled that.
 */
deletion_cancelled: boolean, 
/**
 * New recovery codes, shown once, when an account without email is made.
 */
recovery_codes: Array<string> | null, };

/**
 * `POST /api/auth/ticket`: signs in one WebSocket connection. Send it as the connection's first
 * message, within 30 seconds. It works once.
 */
export type Ticket = { 
/**
 * The ticket.
 */
ticket: string, };

/**
 * What a right code leads to.
 */
export type Verified = { "outcome": "signed-in" } & SignedIn | { "outcome": "new-account", 
/**
 * Proves the address was confirmed. It works once, for 15 minutes.
 */
signup: string, };
