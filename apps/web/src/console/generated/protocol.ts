// Generated from the Rust types by crates/hushfire-server/examples/typescript.rs. Don't edit.

/**
 * Something an operator has to say to everyone.
 */
export type Announcement = { 
/**
 * New each time, so an app can tell whether its person has hidden it.
 */
id: string, 
/**
 * What they say, as plain text on one line.
 */
words: string, 
/**
 * When it ends by itself, in seconds since 1970, if it does.
 */
ends: number | null, };

/**
 * `POST /api/console/announcement`: what to tell everyone.
 */
export type Announcing = { 
/**
 * What to say, or nothing, to remove what's there.
 */
words: string | null, 
/**
 * How many hours to say it for, or until it's removed.
 */
hours: number | null, };

/**
 * `POST /api/console/team`: a change to the team.
 */
export type Appointing = { 
/**
 * Their account's id or email address.
 */
who: string, 
/**
 * Their role from now on. `None` takes them out of the team.
 */
role: TeamRole | null, };

/**
 * The audiences rooms can be for.
 */
export type Audiences = Array<"mixed" | "adults-only" | "teens-only">;

/**
 * What an audit entry says was done. Each feature that must be audited adds its own.
 */
export type Audited = "action-taken" | "name-allowed" | "action-lifted" | "safety-changed" | "game-changed" | "pack-installed" | "pack-removed" | "pack-asked" | "publisher-trusted" | "publisher-untrusted" | "pack-wanted" | "pack-refused" | "setup-removed" | "template-removed" | "league-made" | "league-season" | "league-removed" | "member-written" | "listing-removed" | "listing-games-changed" | "discord-roles-changed" | "recaps-changed" | "keeping-changed" | "announced" | "restart-planned" | "log-read" | "evidence-read" | "record-read" | "names-read" | "case-closed" | "case-moved" | "appeal-moved" | "evidence-exported" | "case-referred" | "hold-changed" | "appeal-decided" | "team-changed" | "safeguarding-changed" | "vetting-changed" | "instance-opened" | "place-made" | "place-renamed" | "joining-changed" | "place-deleted" | "role-changed" | "role-made" | "role-edited" | "role-deleted" | "role-renamed" | "member-removed" | "member-noted" | "member-note-removed" | "lock-changed" | "narrators-changed" | "game-corrected" | "voice-limited" | "chat-muted" | "person-removed" | "deletion-asked" | "age-corrected" | "age-agreed" | "age-refused" | "country-changed" | "statement-changed";

/**
 * Whom a case can be reported to outside the instance.
 */
export type Authority = "ncmec" | "nca" | "police" | "other";

/**
 * Someone who could own a space.
 */
export type CandidateView = { 
/**
 * Which member they are.
 */
member: string, 
/**
 * What they're called there.
 */
name: string, 
/**
 * The most they can do there now, if they have a role.
 */
role: SpaceRole | null, };

/**
 * What a report says is wrong (safety.md section 4).
 */
export type Category = "abuse" | "identity-harassment" | "child-safety" | "threats" | "intimate-images" | "spam" | "cheating" | "underage" | "content-policy" | "other";

/**
 * `POST /api/console/countries`: changes what's stricter in one country.
 */
export type ChangingCountry = { 
/**
 * The version they were looking at.
 */
version: number, 
/**
 * Which country, by its ISO 3166-1 alpha-2 code.
 */
country: Country, 
/**
 * Everything that's stricter there. With nothing, it has the instance's settings.
 */
settings: Tightening, 
/**
 * Whether they've been shown what this loosens, and agreed.
 */
loosen: boolean, };

/**
 * `POST /api/console/safety`: changes the settings.
 */
export type ChangingSafety = { 
/**
 * The version they were looking at.
 */
version: number, 
/**
 * Every setting, changed or not. Read by [`whole`], which refuses to guess one that's missing.
 */
settings: SafetySettings, 
/**
 * Whether they've been shown what this loosens, and agreed.
 */
loosen: boolean, };

/**
 * `POST /api/console/words`: changes the words moderators can start a statement of reasons from.
 */
export type ChangingWords = { 
/**
 * The language they're in, as the app calls it.
 */
language: string, 
/**
 * What's done, or nothing for anything done under the rule.
 */
kind: MeasureKind | null, 
/**
 * The rule it's done under.
 */
rule: Category, 
/**
 * The words, or nothing to go back to the app's own.
 */
words: string | null, };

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
 * `GET /api/console/countries`: the countries whose people have stricter settings, to change them.
 */
export type ConsoleCountries = { 
/**
 * Their version, to send back with a change.
 */
version: number, 
/**
 * Whether the instance can tell which country a new account is in. Without a place database it can't, and only
 * people who say where they are have one.
 */
looks_up: boolean, 
/**
 * The settings everyone else has.
 */
settings: SafetySettings, 
/**
 * What's stricter in each country, by its code.
 */
countries: { [key in Country]: Tightening }, };

/**
 * The body of a refusal.
 */
export type ConsoleRefusal = { 
/**
 * Why.
 */
reason: ConsoleRefused, 
/**
 * What the change loosens, by name in [`SafetySettings`], if that's why.
 */
loosens: Array<keyof SafetySettings>, };

/**
 * Why the console wouldn't do something.
 */
export type ConsoleRefused = "signed-out" | "not-allowed" | "loosens" | "stale" | "out-of-date" | "no-audience" | "no-account" | "operator-by-command" | "under-18" | "has-owner" | "cant-own" | "pack-changed" | "pack-too-large" | "no-reason" | "no-games" | "no-words" | "too-long" | "teens-only" | "unvetted-staff" | "checklist-in-use" | "bad-hours" | "bad-date" | "mixed-adults" | "wrong-origin" | "unavailable";

/**
 * `GET /api/console/safeguarding`: what teens-only spaces need.
 */
export type ConsoleSafeguarding = { 
/**
 * What's filled in, which the Safety settings page shows too.
 */
checklist: Checklist, 
/**
 * Whether that's enough to offer them.
 */
ready: boolean, 
/**
 * Whether the instance offers them now.
 */
offered: boolean, 
/**
 * The adults recorded as checked.
 */
vetted: Array<VettedRow>, };

/**
 * `GET /api/console/safety`: the safety settings, to change them.
 */
export type ConsoleSafety = { 
/**
 * Their version, to send back with a change.
 */
version: number, 
/**
 * Whether they're still the instance file's. Once one is changed here, the file has no say.
 */
from_file: boolean, 
/**
 * The settings in force.
 */
settings: SafetySettings, 
/**
 * Places to start from.
 */
presets: Array<PresetSettings>, };

/**
 * A rough country, as an ISO 3166-1 alpha-2 code such as `GB`. It's one of the facts a safety
 * decision is made from (safety.md section 3), and `None` leaves it to the instance's default.
 */
export type Country = string;

/**
 * `GET /api/console`: how the instance is doing. Only totals: never who's here, or where.
 */
export type Dashboard = { 
/**
 * Which version the server is.
 */
version: string, 
/**
 * Whether Valkey answers. If the database didn't, there'd be no dashboard.
 */
valkey: boolean, 
/**
 * Whether the SMTP server answers and lets the instance in, or nothing if it has none.
 */
mail: boolean | null, 
/**
 * How much it's being used.
 */
usage: Usage, 
/**
 * Urgent reports nobody has claimed.
 */
urgent: Waiting, 
/**
 * Other reports nobody has claimed.
 */
reports: Waiting, 
/**
 * How many cases someone has claimed and not closed.
 */
claimed: number, 
/**
 * Appeals nobody has decided.
 */
appeals: Waiting, 
/**
 * How many spaces have no owner.
 */
ownerless: number, 
/**
 * How many packs spaces have asked to have offered to everyone.
 */
packs: number, };

/**
 * Who can send someone a direct message.
 */
export type DirectMessages = "everyone" | "members" | "friends" | "off";

/**
 * `POST /api/console/safeguarding`: the whole checklist.
 */
export type FillingIn = { 
/**
 * The safeguarding lead and how to reach them, or nothing.
 */
lead: string, 
/**
 * Within how many hours someone looks at an urgent report.
 */
response_hours: number | null, 
/**
 * Whether to go without the rest.
 */
waived: boolean, 
/**
 * Whether they've been told what waiving it means, and agreed.
 */
agreed: boolean, };

/**
 * Who can ask someone to be friends.
 */
export type FriendRequests = "everyone" | "members" | "off";

/**
 * A game the instance has, and whether people can start it. `GET /api/console/games` lists
 * them all, and `POST` sends the ones to change.
 */
export type GameOffer = { 
/**
 * Its id in the games' catalog, such as `werewolf`.
 */
game: string, 
/**
 * Whether people can start it.
 */
offered: boolean, };

/**
 * `POST /api/console/spaces/{space}/owner`: who owns it from now on.
 */
export type GivingOwner = { 
/**
 * Which member.
 */
member: string, };

/**
 * One entry.
 */
export type LogEntry = { 
/**
 * Its number.
 */
number: number, 
/**
 * When, in seconds since 1970.
 */
at: number, 
/**
 * What it says. `None` if it's about a case the reader is part of.
 */
says: LogSays | null, };

/**
 * `GET /api/console/log`: part of the audit log, latest first.
 */
export type LogPage = { 
/**
 * The entries.
 */
entries: Array<LogEntry>, 
/**
 * What to ask for entries before, if there are any.
 */
earlier: number | null, };

/**
 * Someone in an entry.
 */
export type LogPerson = { 
/**
 * Their account, unless they were a guest.
 */
account: string | null, 
/**
 * Their email address, if they're in the team now.
 */
address: string | null, 
/**
 * What they're called in the space, in a space's part of the log, if they're still in it.
 */
name: string | null, 
/**
 * Their number in the room they were a guest in.
 */
guest: PersonId | null, 
/**
 * The role they did it in.
 */
role: Role | null, };

/**
 * What an entry says.
 */
export type LogSays = { 
/**
 * What was done.
 */
action: Audited, 
/**
 * What the group it was done in is called, in a space's part of the log, if it's still there.
 */
group: string | null, 
/**
 * Who did it. `None` for the server itself.
 */
by: LogPerson | null, 
/**
 * To whom.
 */
target: LogPerson | null, 
/**
 * To what, such as a setting's name.
 */
thing: string | null, 
/**
 * How it was.
 */
before: unknown, 
/**
 * How it became.
 */
after: unknown, 
/**
 * Why.
 */
reason: string | null, 
/**
 * The case it was part of.
 */
report: string | null, };

/**
 * The kinds of [`Measure`].
 */
export type MeasureKind = "note" | "warning" | "mute-chat" | "mute-voice" | "remove-voice" | "remove-from-game" | "ban" | "protective-hold" | "remove-message" | "hide-listing" | "hide-host" | "hide-setup" | "unpublish-pack" | "force-rename" | "lock-room" | "remove-photo";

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
 * How many of something there were in a month.
 */
export type MonthCount = { 
/**
 * The month, such as `2026-12`.
 */
month: string, 
/**
 * How many.
 */
amount: number, } & ({ "counted": "report", 
/**
 * What they were about.
 */
category: Category, 
/**
 * Whether something was done.
 */
acted: boolean, } | { "counted": "flag", 
/**
 * Whether something was done.
 */
acted: boolean, } | { "counted": "hours" } | { "counted": "action", 
/**
 * What was done.
 */
kind: MeasureKind, 
/**
 * The rule it was done under.
 */
rule: Category, 
/**
 * Whether an automatic check did it.
 */
automatic: boolean, } | { "counted": "appeal", 
/**
 * Whether the decision was undone.
 */
overturned: boolean, 
/**
 * Whether it was the second, to the instance's team about what a space decided.
 */
second: boolean, } | { "counted": "referral", 
/**
 * To whom.
 */
authority: Authority, });

/**
 * Which words names, pronouns and other text can't have (ADR 0048). Slurs are blocked under either.
 */
export type NameRules = "standard" | "strict";

/**
 * What everyone is told.
 */
export type Notices = { 
/**
 * What the operator has to say.
 */
announcement: Announcement | null, 
/**
 * A restart they've planned.
 */
restart: Restart | null, };

/**
 * `GET /api/console/spaces`: a space with no owner, because every one deleted their account, is banned or isn't vetted.
 */
export type OwnerlessSpace = { 
/**
 * Its id.
 */
id: string, 
/**
 * What it's called.
 */
name: string, 
/**
 * How many people are in it.
 */
members: number, 
/**
 * Whether it has an owner, who's banned.
 */
owner_banned: boolean, 
/**
 * Whether it's a teens-only space whose owner may no longer run one.
 */
owner_not_vetted: boolean, 
/**
 * Who could own it, those who can do the most there first.
 */
candidates: Array<CandidateView>, };

/**
 * Whether something is allowed at all.
 */
export type Permit = "allowed" | "off";

/**
 * Someone in a room. The number says only the order people joined in.
 */
export type PersonId = number;

/**
 * Where adults see the photos other adults put on their profiles (ADR 0060). Nobody under 18 can have one, or
 * is ever shown one, whichever this is.
 */
export type Photos = "everywhere" | "adults-only-places" | "off";

/**
 * `GET /api/spaces/{space}/log` or `GET /api/groups/{group}/log`: part of a space's or a group's part of the
 * audit log, latest first.
 */
export type PlaceLog = { 
/**
 * What the space or group is called.
 */
name: string, 
/**
 * Whether it's a group.
 */
group: boolean, 
/**
 * The entries.
 */
page: LogPage, };

/**
 * `POST /api/console/restart`: when the operator will restart the server.
 */
export type PlanningRestart = { 
/**
 * In how many minutes, or none, to call it off.
 */
minutes: number | null, };

/**
 * A starting point for an instance's settings.
 */
export type Preset = "flagship" | "adults-only" | "strict-for-minors";

/**
 * A preset and its settings.
 */
export type PresetSettings = { 
/**
 * Which.
 */
preset: Preset, 
/**
 * Its settings.
 */
settings: SafetySettings, };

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
 * `GET /api/console/publishers`: someone whose packs don't wait for an operator.
 */
export type PublisherRow = { 
/**
 * Their account.
 */
account: string, 
/**
 * An email address to know them by, if they have one.
 */
address: string | null, };

/**
 * A restart an operator has planned.
 */
export type Restart = { 
/**
 * New each time it's planned.
 */
id: string, 
/**
 * How long until it, in seconds, so nobody's clock has to be right. 0 once it's due.
 */
seconds: number, };

/**
 * The role someone acted in, which the audit log keeps as it was at the time.
 */
export type Role = "narrator" | "moderator" | "admin" | "operator" | "auditor";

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
 * A role someone has in a space or a group. Being a member isn't one: it's what they all have, and it
 * doesn't reach the groups below.
 */
export type SpaceRole = "owner" | "admin" | "moderator" | "trusted-narrator" | "narrator";

/**
 * A role the console can give.
 */
export type TeamRole = "moderator" | "auditor";

/**
 * Someone in the instance's team.
 */
export type TeamRow = { 
/**
 * Their account.
 */
account: string, 
/**
 * Their role.
 */
role: Role, 
/**
 * An email address to know them by, if they have one.
 */
address: string | null, };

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
 * `POST /api/console/publishers`: trusts someone's packs, or stops.
 */
export type Trusting = { 
/**
 * Their account's id or email address.
 */
who: string, 
/**
 * Whether they're trusted from now on.
 */
trusted: boolean, };

/**
 * `GET /api/console/update`: whether there's a newer release.
 */
export type UpdateCheck = { "state": "off" } | { "state": "unknown" } | { "state": "current" } | { "state": "newer", 
/**
 * Which.
 */
version: string, 
/**
 * Whether a security problem has been fixed since the version this server runs.
 */
security: boolean, 
/**
 * Where to read what's in it.
 */
notes: string | null, };

/**
 * How much rooms are being used.
 */
export type Usage = { 
/**
 * How many people are connected, each counted once in a room. Simulated players aren't.
 */
people: number, 
/**
 * How many games are being played, online or at a real table with phones.
 */
games: number, };

/**
 * An adult an operator has recorded as checked.
 */
export type VettedRow = { 
/**
 * Their account.
 */
account: string, 
/**
 * An email address to know them by, if they have one.
 */
address: string | null, 
/**
 * When the check was done, such as `2026-12-24`.
 */
checked_on: string, 
/**
 * Whether they're an operator or a moderator of the instance.
 */
in_team: boolean, };

/**
 * `POST /api/console/vetted`: records that someone was checked.
 */
export type Vetting = { 
/**
 * Their email address or their account's id.
 */
who: string, 
/**
 * When it was done, such as `2026-12-24`, or nothing if it no longer counts.
 */
checked_on: string | null, };

/**
 * Where players can turn on their cameras.
 */
export type Video = "everywhere" | "adults-only-rooms" | "off";

/**
 * How many hours old an account must be to talk aloud in a publicly listed game.
 */
export type VoiceWait = number;

/**
 * How many of something are waiting, and for how long.
 */
export type Waiting = { 
/**
 * How many.
 */
waiting: number, 
/**
 * How many should have been dealt with by now.
 */
late: number, 
/**
 * When the oldest came in, in seconds since 1970.
 */
oldest: number | null, };
