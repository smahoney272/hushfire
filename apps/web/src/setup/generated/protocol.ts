// Generated from the Rust types by crates/hushfire-server/examples/typescript.rs. Don't edit.

/**
 * The audiences rooms can be for.
 */
export type Audiences = Array<"mixed" | "adults-only" | "teens-only">;

/**
 * Who can send someone a direct message.
 */
export type DirectMessages = "everyone" | "members" | "friends" | "off";

/**
 * `POST /api/setup/finish`: opens the instance.
 */
export type FinishingSetup = { 
/**
 * The preset to use. The instance file's settings stay in force if it's left out.
 */
preset?: Preset, 
/**
 * The version of the settings they were looking at.
 */
version: number, 
/**
 * Whether they've been shown what this loosens, and agreed.
 */
loosen: boolean, };

/**
 * Who can ask someone to be friends.
 */
export type FriendRequests = "everyone" | "members" | "off";

/**
 * The youngest anyone can be to play on an instance. It can't go below 13, and it goes up only at
 * the edge of a band, since only bands are known.
 */
export type MinimumAge = 13 | 16 | 18;

/**
 * Who can see the profile of someone under 18.
 */
export type MinorProfiles = "everyone" | "members";

/**
 * Which words names, pronouns and other text can't have (ADR 0048). Slurs are blocked under either.
 */
export type NameRules = "standard" | "strict";

/**
 * Whether something is allowed at all.
 */
export type Permit = "allowed" | "off";

/**
 * Where adults see the photos other adults put on their profiles (ADR 0060). Nobody under 18 can have one, or
 * is ever shown one, whichever this is.
 */
export type Photos = "everywhere" | "adults-only-places" | "off";

/**
 * A starting point for an instance's settings.
 */
export type Preset = "flagship" | "adults-only" | "strict-for-minors";

/**
 * A preset, and what choosing it does.
 */
export type PresetChoice = { 
/**
 * Which.
 */
preset: Preset, 
/**
 * Its settings.
 */
settings: SafetySettings, 
/**
 * The settings it makes looser than those in force, by their names in [`SafetySettings`].
 */
loosens: Array<keyof SafetySettings>, };

/**
 * Who can talk aloud in private during a game. Text stays open to them, and can be reported.
 */
export type PrivateVoice = "everyone" | "not-across-ages" | "off";

/**
 * Whether an adult reported for child safety is kept from contacting minors until the report has
 * been looked at.
 */
export type ProtectiveHold = "off" | "on";

/**
 * What an instance chose.
 */
export type SafetySettings = { 
/**
 * The youngest anyone can be.
 */
minimum_age: MinimumAge, 
/**
 * Who rooms can be for.
 */
audiences: Audiences, 
/**
 * Who can send someone a direct message.
 */
direct_messages: DirectMessages, 
/**
 * Who can ask someone to be friends.
 */
friend_requests: FriendRequests, 
/**
 * Whether an adult and someone under 18 can contact each other outside games. A moderator
 * always can, as one.
 */
minors_and_adults: Permit, 
/**
 * Whether someone under 18 can be contacted outside games by a stranger of any age.
 */
minors_and_strangers: Permit, 
/**
 * Whether people under 18 can be suggested to others.
 */
minors_suggested: Permit, 
/**
 * Who can see the profile of someone under 18.
 */
minor_profiles: MinorProfiles, 
/**
 * Who can talk aloud in private during a game.
 */
private_voice: PrivateVoice, 
/**
 * How old an account must be to talk aloud in a publicly listed game.
 */
voice_wait: VoiceWait, 
/**
 * Where players can turn on their cameras.
 */
video: Video, 
/**
 * Where adults see each other's own photos.
 */
photos: Photos, 
/**
 * Which words names and other text can't have.
 */
names: NameRules, 
/**
 * Whether links work in chat that people under 18 can read, and whether they can send links in
 * direct messages. A link on the instance's list always works in chat.
 */
minor_links: Permit, 
/**
 * Whether games that cost money can be listed where people under 18 can join.
 */
minor_paid: Permit, 
/**
 * Whether a game with someone under 18 seated can be broadcast through the streaming tools.
 */
minors_broadcast: Permit, 
/**
 * Whether whoever can see the profile of someone under 18 can see the games they've played.
 */
minor_histories: Permit, 
/**
 * Whether a child-safety report holds the adult it's about at once.
 */
protective_hold: ProtectiveHold, 
/**
 * Which adults can help run teens-only spaces.
 */
teens_only_staff: TeensOnlyStaff, };

/**
 * `GET /api/setup/choices`: what the operator chooses between.
 */
export type SetupChoices = { 
/**
 * The version of the settings in force, to send back with the choice.
 */
version: number, 
/**
 * The settings in force, from the instance file.
 */
now: SafetySettings, 
/**
 * The presets to choose instead.
 */
presets: Array<PresetChoice>, };

/**
 * `POST /api/setup/code`.
 */
export type SetupCode = { 
/**
 * The code, as typed.
 */
code: string, };

/**
 * `GET /api/setup`: whether the instance is open, and how far whoever asks has got in opening it.
 * Anyone can ask.
 */
export type SetupProgress = { 
/**
 * Whether it's open. Until it is, nobody can make a room, or an account without the code.
 */
open: boolean, 
/**
 * Whether this browser has given a code that works.
 */
code_given: boolean, 
/**
 * Whether they're signed in to an operator's account.
 */
operator: boolean, };

/**
 * The body of a refusal.
 */
export type SetupRefusal = { 
/**
 * Why.
 */
reason: SetupRefused, };

/**
 * Why a step of setting up wasn't taken.
 */
export type SetupRefused = "wrong-code" | "too-many" | "signed-out" | "not-allowed" | "already-open" | "loosens" | "stale" | "wrong-origin" | "unavailable";

/**
 * Which adults can help run teens-only spaces, and so be in them (ADR 0062).
 */
export type TeensOnlyStaff = "any-adult" | "vetted" | "vetted-team";

/**
 * Where players can turn on their cameras.
 */
export type Video = "everywhere" | "adults-only-rooms" | "off";

/**
 * How many hours old an account must be to talk aloud in a publicly listed game.
 */
export type VoiceWait = number;
