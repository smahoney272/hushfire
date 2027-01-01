// Generated from the Rust types by crates/hushfire-server/examples/typescript.rs. Don't edit.

/**
 * Who a room is for. Every room has one, chosen when it's opened, and it never changes, so
 * nobody is ever sent out of a room in a way that would show their age.
 */
export type Audience = "mixed" | "adults-only" | "teens-only";

/**
 * The audiences rooms can be for.
 */
export type Audiences = Array<"mixed" | "adults-only" | "teens-only">;

/**
 * What the operator has filled in. Anyone can read it.
 */
export type Checklist = { 
/**
 * Who answers for young people's safety here.
 */
lead: string | null, 
/**
 * Within how many hours someone looks at an urgent report.
 */
response_hours: number | null, 
/**
 * Whether the operator chose to go without the rest.
 */
waived: boolean, };

/**
 * A rough country, as an ISO 3166-1 alpha-2 code such as `GB`. It's one of the facts a safety
 * decision is made from (safety.md section 3), and `None` leaves it to the instance's default.
 */
export type Country = string;

/**
 * A setting that isn't Hushfire's default.
 */
export type Departure = { 
/**
 * Which, by its name in [`SafetySettings`].
 */
setting: keyof SafetySettings, 
/**
 * Which way it differs.
 */
direction: Direction, };

/**
 * Who can send someone a direct message.
 */
export type DirectMessages = "everyone" | "members" | "friends" | "off";

/**
 * Which way a setting differs from the default.
 */
export type Direction = "stricter" | "looser";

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
 * Who can talk aloud in private during a game. Text stays open to them, and can be reported.
 */
export type PrivateVoice = "everyone" | "not-across-ages" | "off";

/**
 * Whether an adult reported for child safety is kept from contacting minors until the report has
 * been looked at.
 */
export type ProtectiveHold = "off" | "on";

/**
 * `GET /api/safety`.
 */
export type SafetyPage = { 
/**
 * The settings in force on the instance.
 */
settings: SafetySettings, 
/**
 * Hushfire's defaults.
 */
defaults: SafetySettings, 
/**
 * Each setting that isn't the default.
 */
departures: Array<Departure>, 
/**
 * What the operator has filled in to look after young people.
 */
safeguarding: Checklist, 
/**
 * What's stricter for the people from some countries, by its code.
 */
countries: { [key in Country]: Tightening }, };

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
 * Which adults can help run teens-only spaces, and so be in them (ADR 0062).
 */
export type TeensOnlyStaff = "any-adult" | "vetted" | "vetted-team";

/**
 * What a space or a group asks for on top. `None` leaves a setting as it is above, and
 * anything looser than that changes nothing.
 * One that isn't known is an error when it's read, so a rule is never dropped.
 */
export type Tightening = { 
/**
 * The youngest anyone can be.
 */
minimum_age?: MinimumAge, 
/**
 * Who rooms can be for.
 */
audiences?: Audiences, 
/**
 * Who can send someone a direct message.
 */
direct_messages?: DirectMessages, 
/**
 * Who can ask someone to be friends.
 */
friend_requests?: FriendRequests, 
/**
 * Whether an adult and someone under 18 can contact each other outside games. A moderator
 * always can, as one.
 */
minors_and_adults?: Permit, 
/**
 * Whether someone under 18 can be contacted outside games by a stranger of any age.
 */
minors_and_strangers?: Permit, 
/**
 * Whether people under 18 can be suggested to others.
 */
minors_suggested?: Permit, 
/**
 * Who can see the profile of someone under 18.
 */
minor_profiles?: MinorProfiles, 
/**
 * Who can talk aloud in private during a game.
 */
private_voice?: PrivateVoice, 
/**
 * How old an account must be to talk aloud in a publicly listed game.
 */
voice_wait?: VoiceWait, 
/**
 * Where players can turn on their cameras.
 */
video?: Video, 
/**
 * Where adults see each other's own photos.
 */
photos?: Photos, 
/**
 * Which words names and other text can't have.
 */
names?: NameRules, 
/**
 * Whether links work in chat that people under 18 can read, and whether they can send links in
 * direct messages. A link on the instance's list always works in chat.
 */
minor_links?: Permit, 
/**
 * Whether games that cost money can be listed where people under 18 can join.
 */
minor_paid?: Permit, 
/**
 * Whether a game with someone under 18 seated can be broadcast through the streaming tools.
 */
minors_broadcast?: Permit, 
/**
 * Whether whoever can see the profile of someone under 18 can see the games they've played.
 */
minor_histories?: Permit, 
/**
 * Whether a child-safety report holds the adult it's about at once.
 */
protective_hold?: ProtectiveHold, 
/**
 * Which adults can help run teens-only spaces.
 */
teens_only_staff?: TeensOnlyStaff, };

/**
 * Where players can turn on their cameras.
 */
export type Video = "everywhere" | "adults-only-rooms" | "off";

/**
 * How many hours old an account must be to talk aloud in a publicly listed game.
 */
export type VoiceWait = number;
