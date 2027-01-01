// Generated from the Rust types by crates/hushfire-server/examples/typescript.rs. Don't edit.

/**
 * `POST /api/messages`: whom to write to.
 */
export type Addressing = { "friend": string } | { "played": string } | { "member": { 
/**
 * The space.
 */
space: string, 
/**
 * Which member.
 */
member: string, } };

/**
 * Who can ask someone to be friends. It never lets in anyone the settings here don't.
 */
export type Askers = "everyone" | "members" | "nobody";

/**
 * Who a room is for. Every room has one, chosen when it's opened, and it never changes, so
 * nobody is ever sent out of a room in a way that would show their age.
 */
export type Audience = "mixed" | "adults-only" | "teens-only";

/**
 * Someone banned from a space or a group, for whoever moderates it.
 */
export type BanView = { 
/**
 * The ban, to end it by.
 */
action: string, 
/**
 * What they're called in the space, unless they've left it.
 */
name: string | null, 
/**
 * Why, as they were told.
 */
reason: Words, 
/**
 * When it was given.
 */
given: number, 
/**
 * When it ends by itself, if it does.
 */
ends: number | null, };

/**
 * `POST /api/friends/ask`: whom to ask.
 */
export type Befriending = { "played": string } | { "member": { 
/**
 * The space.
 */
space: string, 
/**
 * Which member.
 */
member: string, } };

/**
 * Something a custom role can let people do. Deleting a place, and choosing who has which role, always take
 * a built-in one.
 */
export type Can = "run-games" | "run-beside" | "moderate" | "manage-members" | "change-settings" | "add-groups" | "add-packs" | "read-log";

/**
 * `POST /api/groups/{group}/joining`: changes how people get in.
 */
export type ChangingJoining = { 
/**
 * How.
 */
joining: Joining, };

/**
 * Something to mark in a video of a game: a phase beginning, or its reveal.
 */
export type Chapter = { 
/**
 * The phase, or nothing for the reveal.
 */
when: import("@hushfire/engine").When | null, 
/**
 * When it was, in seconds since 1970.
 */
at: number, };

/**
 * `POST /api/spaces/{space}/recaps`: changes that. Going back to nobody deletes those there are.
 */
export type ChooseRecaps = { 
/**
 * Who.
 */
who: Recaps, };

/**
 * `POST /api/spaces/{space}/discord`: posts its games to a channel.
 */
export type ChoosingChannel = { 
/**
 * The server.
 */
server: Snowflake, 
/**
 * The channel.
 */
channel: Snowflake, };

/**
 * `POST /api/spaces/{space}/discord-roles`: has roles follow a server's, in place of any that did.
 */
export type ChoosingRoles = { 
/**
 * The server.
 */
server: Snowflake, 
/**
 * Which role there gives which here. Each of the space's can be here once.
 */
pairs: Array<RolePair>, };

/**
 * `GET /api/spaces/{space}/coming`: a listed game in a space, as its own page shows it to someone in it.
 */
export type ComingGame = { 
/**
 * The listing's id.
 */
id: string, 
/**
 * What it's called.
 */
title: string, 
/**
 * The language that's in.
 */
language: string, 
/**
 * When it starts, in seconds since 1970.
 */
starts_at: number, 
/**
 * What whoever runs it is called there.
 */
by: string, 
/**
 * The group it's in, unless only the people in that know it's there.
 */
group: string | null, 
/**
 * How many seats are free.
 */
free: number, 
/**
 * Whether it's being streamed about now.
 */
live: boolean, 
/**
 * Whether the space or group features it.
 */
featured: boolean, };

/**
 * One of someone's conversations, as only they see it.
 */
export type Conversation = { 
/**
 * Its id, which only the two of them have.
 */
id: string, 
/**
 * What the other was called where they met, or the space whose moderators wrote.
 */
name: string, 
/**
 * Whether it's with a space's moderators.
 */
team: boolean, 
/**
 * Whether it waits for them to choose to answer.
 */
waiting: boolean, 
/**
 * Whether there's something in it they haven't read.
 */
unread: boolean, 
/**
 * The last message, unless it was taken back.
 */
last: string | null, 
/**
 * Whether the last message is theirs.
 */
mine: boolean, 
/**
 * When it was sent, in seconds since 1970.
 */
at: number, };

/**
 * `GET /api/messages/{conversation}`: a conversation and its messages.
 */
export type ConversationView = { 
/**
 * What the other was called where they met.
 */
name: string, 
/**
 * Whether it waits for them to choose to answer.
 */
waiting: boolean, 
/**
 * The messages, the first sent first.
 */
messages: Array<DirectMessage>, 
/**
 * Whether there are earlier ones.
 */
earlier: boolean, };

/**
 * A role a space made.
 */
export type CustomRoleView = { 
/**
 * Its id.
 */
id: string, 
/**
 * What it's called.
 */
name: string, 
/**
 * What it lets people do.
 */
can: Array<Can>, };

/**
 * `POST /api/spaces/{space}/custom-roles`: makes a role, or `/{role}` after that, changes it.
 */
export type DefiningRole = { 
/**
 * What to call it.
 */
name: string, 
/**
 * What it lets people do.
 */
can: Array<Can>, };

/**
 * How someone describes their own experience. Nothing checks it, and nothing is decided by it.
 */
export type Describes = "new" | "some" | "plenty";

/**
 * A direct message.
 */
export type DirectMessage = { 
/**
 * Its id.
 */
id: string, 
/**
 * Whether whoever asks wrote it.
 */
mine: boolean, 
/**
 * What it says, or nothing if its writer took it back.
 */
words: string | null, 
/**
 * The links in it that work, as they're written.
 */
links: Array<string>, 
/**
 * When it was sent, in seconds since 1970.
 */
at: number, };

/**
 * A text channel of a Discord server.
 */
export type DiscordChannel = { 
/**
 * Its id.
 */
id: Snowflake, 
/**
 * What it's called.
 */
name: string, 
/**
 * Whether Discord shows it only to those who've said they're adults.
 */
adults: boolean, };

/**
 * A role on a Discord server.
 */
export type DiscordRole = { 
/**
 * Its id.
 */
id: Snowflake, 
/**
 * What it's called.
 */
name: string, };

/**
 * `GET /api/spaces/{space}/discord-roles`: for everyone in it.
 */
export type DiscordRolesView = { 
/**
 * What they follow, if they do.
 */
on: RolesFrom | null, 
/**
 * Whether this person's roles do.
 */
mine: boolean, 
/**
 * Whether this person signs in with Discord, which it takes.
 */
signs_in: boolean, 
/**
 * How it's set up. Only for whoever changes the space's roles.
 */
set_up: RolesSetUp | null, };

/**
 * A Discord server.
 */
export type DiscordServer = { 
/**
 * Its id.
 */
id: Snowflake, 
/**
 * What it's called there.
 */
name: string, };

/**
 * What someone lets another see of them.
 */
export type Doing = { 
/**
 * That they're in an online game. It's false too for someone who doesn't show it.
 */
in_game: boolean, 
/**
 * The friends both have, as whoever looks knows them, if both of the others show it.
 */
in_common: Array<string>, };

/**
 * `POST /api/spaces/{space}/discord-roles/mine`: whether this person's roles follow.
 */
export type FollowingDiscord = { 
/**
 * Whether they do.
 */
on: boolean, };

/**
 * `POST /api/invites/{invite}`: joins what a link leads to.
 */
export type FollowingInvite = { 
/**
 * What to be called in a space. In a group, people have the name they have in its space.
 */
name: string | null, };

/**
 * A role in a space that can follow one on Discord.
 */
export type FollowingRole = "narrator" | { "custom": string };

/**
 * A friend, and what they let their friends see.
 */
export type Friend = { 
/**
 * Which of theirs this is. It says nothing of who the person is elsewhere.
 */
id: string, 
/**
 * What the person was called where they met.
 */
name: string, 
/**
 * Since when, or when they last played, in seconds since 1970.
 */
since: number, 
/**
 * That they're in an online game. It's false too for someone who doesn't show it.
 */
in_game: boolean, 
/**
 * The friends both have, as whoever looks knows them, if both of the others show it.
 */
in_common: Array<string>, };

/**
 * Someone's friends and those who'd be, as only they see them.
 */
export type FriendsView = { 
/**
 * Their friends, by name.
 */
friends: Array<Friend>, 
/**
 * Those who asked them, the latest first.
 */
asking: Array<Known>, 
/**
 * Those they asked who haven't said yes. It's the same if one said no.
 */
asked: Array<Known>, 
/**
 * Those they played with in the last 30 days and could ask, the latest first.
 */
played: Array<Known>, 
/**
 * Whether they can write to their friends here.
 */
writes_to_friends: boolean, 
/**
 * Whether they can write to people they only played with.
 */
writes_to_played: boolean, };

/**
 * How often a game was played with one setup, or with none that's in the directory.
 */
export type GameCounted = { 
/**
 * The game, by its id.
 */
game: string, 
/**
 * The fingerprint to fetch its words by, unless its pack came with the app.
 */
pack: string | null, 
/**
 * What its setup is called.
 */
setup: string | null, 
/**
 * How many times.
 */
games: number, };

/**
 * A game someone has played, by name alone.
 */
export type GamePlayed = { 
/**
 * The game, by its id.
 */
game: string, 
/**
 * The fingerprint to fetch its words by, unless its pack came with the app.
 */
pack: string | null, };

/**
 * `GET /api/spaces/{space}/games`: a game played in a space or one of its groups, for a member who may see how it went.
 */
export type GameThere = { 
/**
 * Which game this is.
 */
id: string, 
/**
 * The game, by its id.
 */
game: string, 
/**
 * The fingerprint to fetch its words by, unless its pack came with the app.
 */
pack: string | null, 
/**
 * The group it was in, if it was in one.
 */
group: string | null, 
/**
 * How many played.
 */
players: number, 
/**
 * When it started, in seconds since 1970.
 */
started_at: number, 
/**
 * How long it lasted, in minutes.
 */
minutes: number, };

/**
 * `POST /api/spaces/{space}/give-custom`, or a group's: gives a member a role the space made, or takes it away.
 */
export type GivingCustomRole = { 
/**
 * Which member.
 */
member: string, 
/**
 * Which role.
 */
role: string, 
/**
 * Whether they have it now.
 */
has: boolean, };

/**
 * `POST /api/spaces/{space}/roles`: gives a member a role or takes it away.
 */
export type GivingRole = { 
/**
 * Which member.
 */
member: string, 
/**
 * Which role.
 */
role: SpaceRole, 
/**
 * Whether they have it now.
 */
has: boolean, };

/**
 * A group, for someone in its space who can see that it's there.
 */
export type GroupInSpace = { 
/**
 * Its id.
 */
id: string, 
/**
 * What it's called.
 */
name: string, 
/**
 * How people get in.
 */
joining: Joining, 
/**
 * How many people are in it.
 */
members: number, 
/**
 * Whether they're one of them.
 */
joined: boolean, };

/**
 * `GET /api/groups/{group}`: a group, for the people in it and whoever has a role in its space.
 */
export type GroupView = { 
/**
 * Its id.
 */
id: string, 
/**
 * What it's called.
 */
name: string, 
/**
 * The space it's in.
 */
space: string, 
/**
 * What that's called.
 */
space_name: string, 
/**
 * Who the space is for, or nobody if the instance no longer offers that.
 */
audience: Audience | null, 
/**
 * How people get in.
 */
joining: Joining, 
/**
 * Which of the space's members is asking.
 */
me: string, 
/**
 * Whether they can let people in and take them out.
 */
manages_members: boolean, 
/**
 * Whether they can change its name and how people get in.
 */
changes_settings: boolean, 
/**
 * Whether they can delete it.
 */
deletes: boolean, 
/**
 * The roles they can give and take away in it.
 */
gives: Array<SpaceRole>, 
/**
 * The same for the roles the space made, by their ids.
 */
gives_custom: Array<string>, 
/**
 * What its space calls its roles, and the ones it made.
 */
roles: PlaceRoles, 
/**
 * The secret in the link that lets people in. Only for whoever lets people in.
 */
invite: string | null, 
/**
 * Everyone in it but those banned, the first joined first, as the space has them.
 */
members: Array<MemberView>, 
/**
 * How many cases and appeals are waiting for them, if they deal with its reports.
 */
reports: number | null, 
/**
 * Who is banned from it, the latest first, if they deal with its reports.
 */
bans: Array<BanView> | null, 
/**
 * Whether they can read its part of the audit log.
 */
reads_log: boolean, 
/**
 * Whether they can run games in it, and list them.
 */
runs_games: boolean, 
/**
 * Whether they can open rooms in it. Someone who can't run games needs someone who can beside them to start one.
 */
opens_rooms: boolean, 
/**
 * Whether games in it can be listed for everyone.
 */
lists_games: boolean, 
/**
 * Whether those are in the instance's feed too, which anyone can read without an account.
 */
in_feed: boolean, 
/**
 * Whether they're posted to a channel on Discord. Nothing, if they can't be.
 */
on_discord: boolean | null, 
/**
 * The games of the space's own packs, by id, besides everyone's.
 */
games: Array<string>, 
/**
 * The fingerprints to fetch those packs by.
 */
packs: Array<string>, 
/**
 * Its rooms with someone in them now, the first opened first.
 */
rooms: Array<RoomInPlace>, };

/**
 * `GET /api/invites/{invite}`: what a link leads to.
 */
export type InviteView = { 
/**
 * The space.
 */
space: string, 
/**
 * What it's called.
 */
name: string, 
/**
 * The group in it, if the link is a group's.
 */
group: InvitedGroup | null, 
/**
 * Whether they're in it already.
 */
joined: boolean, };

/**
 * The group a link leads to.
 */
export type InvitedGroup = { 
/**
 * Its id.
 */
id: string, 
/**
 * What it's called.
 */
name: string, };

/**
 * `POST /api/spaces/{space}/invite`: makes a new link, which stops the last one, or stops it only.
 */
export type Inviting = { 
/**
 * Whether there's a link now.
 */
open: boolean, };

/**
 * How people get into a group. Everyone in it is in its space first.
 */
export type Joining = "open" | "by-link";

/**
 * `POST /api/spaces/{space}/keeping`: how many days a space keeps things for. Nothing is as long as the instance does.
 */
export type KeepsFor = { 
/**
 * What's written in its rooms, and between members and its moderators.
 */
chat: number | null, 
/**
 * How its games went. A summary stays.
 */
games: number | null, };

/**
 * `POST /api/account/games`: whether someone's games are kept. Turning it off takes them out of every one so far.
 */
export type KeepsGames = { 
/**
 * Whether they are.
 */
keeps: boolean, };

/**
 * Someone they know, by the name they know them as.
 */
export type Known = { 
/**
 * Which of theirs this is. It says nothing of who the person is elsewhere.
 */
id: string, 
/**
 * What the person was called where they met.
 */
name: string, 
/**
 * Since when, or when they last played, in seconds since 1970.
 */
since: number, };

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
 * One of them.
 */
export type LeagueView = { 
/**
 * Its id.
 */
id: string, 
/**
 * What it's called.
 */
name: string, 
/**
 * The season being played.
 */
season: number, 
/**
 * Whether the member asking has joined it.
 */
joined: boolean, 
/**
 * Its seasons, the one being played first.
 */
seasons: Array<Season>, };

/**
 * `GET /api/spaces/{space}/leagues`, and the same for a group: the leagues the space runs, for its members.
 */
export type Leagues = { 
/**
 * Whether they can start and delete them, and start their next seasons.
 */
manages: boolean, 
/**
 * The most it can have.
 */
most: number, 
/**
 * Its leagues, the first made first.
 */
leagues: Array<LeagueView>, };

/**
 * `POST /api/spaces/{space}/groups`: makes a group.
 */
export type MakingGroup = { 
/**
 * What to call it.
 */
name: string, 
/**
 * How people get in.
 */
joining: Joining, };

/**
 * `POST /api/spaces/{space}/leagues`: starts one.
 */
export type MakingLeague = { 
/**
 * What to call it.
 */
name: string, };

/**
 * `POST /api/spaces`: makes a space.
 */
export type MakingSpace = { 
/**
 * What to call it.
 */
name: string, 
/**
 * Who it's for.
 */
audience: Audience, 
/**
 * What its owner is called there.
 */
called: string, };

/**
 * What one of a space's moderators noted about a member, which only its moderators read.
 */
export type MemberNote = { 
/**
 * Its id.
 */
id: string, 
/**
 * What it says.
 */
words: string, 
/**
 * What whoever wrote it is called there, if they're still in the space.
 */
by: string | null, 
/**
 * When it was written, in seconds since 1970.
 */
at: number, };

/**
 * Someone in a space, as the others see them: never their account or their age.
 */
export type MemberView = { 
/**
 * Which member they are, in this space alone.
 */
id: string, 
/**
 * What they're called there.
 */
name: string, 
/**
 * Their pronouns, if they show them to the people they share spaces with.
 */
pronouns: string | null, 
/**
 * Their picture, or nothing for the one made from their name.
 */
picture: string | null, 
/**
 * The id of their photo, if they have one and whoever asks may see it. The picture is what to show
 * without it.
 */
photo: string | null, 
/**
 * Their built-in roles.
 */
roles: Array<SpaceRole>, 
/**
 * The ids of their roles that the space made.
 */
custom: Array<string>, 
/**
 * Whether this is an adult that a teens-only space isn't open to yet, or any more. Only whoever manages its
 * members is told of one.
 */
kept_out: boolean, };

/**
 * The answer when something wasn't done.
 */
export type MessageRefusal = { 
/**
 * Why.
 */
reason: MessageRefused, };

/**
 * Why something about messages wasn't done.
 */
export type MessageRefused = "signed-out" | "not-found" | "cant-message" | "you-chose" | "not-here" | "no-links" | "no-words" | "too-long" | "blocked-word" | "muted" | "in-game" | "no-answer-yet" | "too-many" | "too-fast" | "unavailable";

/**
 * One of them.
 */
export type MySpace = { 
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
members: number, };

/**
 * `GET /api/spaces`: the signed-in account's spaces.
 */
export type MySpaces = { 
/**
 * The ones it's in, the first joined first. Its personal space isn't one of them.
 */
spaces: Array<MySpace>, 
/**
 * Why it can't make another, if it can't.
 */
cant_make: SpaceRefused | null, };

/**
 * What a space calls a built-in role.
 */
export type NamedRole = { 
/**
 * Which.
 */
role: SpaceRole, 
/**
 * It.
 */
name: string, };

/**
 * A new name, for the space or for whoever asks.
 */
export type Naming = { 
/**
 * It.
 */
name: string, };

/**
 * `POST /api/spaces/{space}/role-names`: what to call a built-in role.
 */
export type NamingRole = { 
/**
 * Which.
 */
role: SpaceRole, 
/**
 * It, or nothing for what the app calls it.
 */
name: string | null, };

/**
 * `POST /api/spaces/{space}/leagues/{league}/season`: starts its next season.
 */
export type NextSeason = { 
/**
 * The season that's over. Nothing changes if another has begun since.
 */
after: number, };

/**
 * `POST /api/spaces/{space}/members/{member}/notes`: something to note about a member.
 */
export type Noting = { 
/**
 * What to note, in at most 500 characters.
 */
words: string, };

/**
 * `GET /api/spaces/{space}/discord`: where its listed games are posted on Discord. Only for those who
 * change its settings.
 */
export type OnDiscord = { 
/**
 * Where they're posted.
 */
on: PostedTo | null, 
/**
 * Where to add the bot to a server.
 */
invite: string, };

/**
 * The conversation that was opened.
 */
export type Opened = { 
/**
 * Its id.
 */
id: string, };

/**
 * `GET /api/account/shown`: what someone chose, and what comes of it.
 */
export type OwnShown = { 
/**
 * What they chose.
 */
shows: Shows, 
/**
 * Every game their page could name.
 */
games: Array<GamePlayed>, 
/**
 * Their page, as a friend sees it.
 */
page: PersonView, 
/**
 * Whether the rules here keep the games someone their age has played to themself.
 */
games_kept_back: boolean, };

/**
 * Someone's profile page, as someone who knows them sees it.
 *
 * It never says how many games they've played, how often they won, what they were, who with or when.
 */
export type PersonView = { 
/**
 * What whoever's looking knows them as.
 */
name: string, 
/**
 * Their pronouns, if they're shown them.
 */
pronouns: string | null, 
/**
 * The picture they chose, or nothing for the one made from their name.
 */
picture: Picture | null, 
/**
 * The id of their photo, if they've one and whoever's looking is shown photos in the space they share.
 */
photo: string | null, 
/**
 * How they describe their own experience.
 */
describes: Describes | null, 
/**
 * The games they've played, or nothing if that isn't shown. It doesn't say why.
 */
games: Array<GamePlayed>, 
/**
 * What people have thanked them for, rounded down.
 */
kudos: Array<KudosCount>, 
/**
 * Whether they come to games they've a seat in, if they show it and there's anything to go by.
 */
reliable: Reliable | null, };

/**
 * One of the pictures the app draws. Each is an object or an animal that says nothing about a game.
 */
export type Picture = "acorn" | "boat" | "cat" | "comet" | "fish" | "kite" | "leaf" | "mountain" | "mushroom" | "owl" | "snail" | "teapot";

/**
 * The roles in a space, which its groups have too.
 */
export type PlaceRoles = { 
/**
 * The built-in ones it has a name of its own for.
 */
named: Array<NamedRole>, 
/**
 * The ones it made, the first made first.
 */
custom: Array<CustomRoleView>, };

/**
 * The channel games are posted to.
 */
export type PostedTo = { 
/**
 * What its server is called.
 */
server: string, 
/**
 * What it's called.
 */
channel: string, 
/**
 * Whether Discord didn't let the bot post there the last time.
 */
refused: boolean, };

/**
 * `GET` and `POST /api/account/reach`: who can reach someone, and who sees what they do. Only they see it.
 */
export type Reach = { 
/**
 * Who can write to them, and so whom they can write to.
 */
messages: Writers, 
/**
 * Who can ask to be friends.
 */
requests: Askers, 
/**
 * Who sees that they're in a game. Never which.
 */
status: Seers, 
/**
 * Who sees the friends they have in common.
 */
friends: Seers, };

/**
 * `POST /api/messages/{conversation}/read`: the last message they've seen.
 */
export type Reading = { 
/**
 * Which.
 */
to: string, };

/**
 * What a Narrator wrote about a game they ran, for whoever can look back on it.
 */
export type RecapNote = { 
/**
 * Its id.
 */
id: string, 
/**
 * What they wrote.
 */
words: string, 
/**
 * Whether whoever's looking wrote it.
 */
mine: boolean, 
/**
 * Whether a moderator hid it from everyone else.
 */
hidden: boolean, };

/**
 * How a game went, for someone who may see it.
 */
export type RecapView = { 
/**
 * The game, by its id.
 */
game: string, 
/**
 * The fingerprint to fetch its words by, unless its pack came with the app.
 */
pack: string | null, 
/**
 * When it started, in seconds since 1970.
 */
started_at: number, 
/**
 * How long it lasted, in minutes.
 */
minutes: number, 
/**
 * What whoever's looking calls the player in each seat, by the seat's number. Nothing for anyone they don't know, or
 * who has taken themself out of it.
 */
names: Array<string | null>, 
/**
 * The seat of whoever's looking, if they played.
 */
you: number | null, 
/**
 * Whether whoever's looking ran it.
 */
ran: boolean, 
/**
 * Its link, if they were in it and it can be shared.
 */
sharing: Sharing | null, 
/**
 * What its Narrators wrote about it since.
 */
notes: Array<RecapNote>, 
/**
 * The whole game, as everyone in it was shown it once it was over.
 */
went: import("@hushfire/engine").ViewUpdate, };

/**
 * Who can see how the games in a space went, once they're over.
 */
export type Recaps = "nobody" | "players" | "members" | "anyone";

/**
 * Whether someone comes to listed games they've a seat in, over six months.
 */
export type Reliable = { 
/**
 * How many times they gave up a seat late.
 */
gave_up: number, 
/**
 * How many times they didn't come.
 */
absent: number, };

/**
 * `POST /api/spaces/{space}/remove`: takes a member out.
 */
export type RemovingMember = { 
/**
 * Which member.
 */
member: string, };

/**
 * A role on Discord and the one it's to give.
 */
export type RolePair = { 
/**
 * The space's.
 */
role: FollowingRole, 
/**
 * Discord's.
 */
from: Snowflake, };

/**
 * A role on Discord and the one it gives.
 */
export type RolePairView = { 
/**
 * The space's.
 */
role: FollowingRole, 
/**
 * Discord's.
 */
from: DiscordRole, };

/**
 * The Discord server a space's roles follow.
 */
export type RolesFrom = { 
/**
 * What it's called.
 */
server: string, 
/**
 * The space's roles that someone there can get.
 */
roles: Array<FollowingRole>, };

/**
 * How a space's roles follow a Discord server's.
 */
export type RolesSetUp = { 
/**
 * Which role there gives which here.
 */
pairs: Array<RolePairView>, 
/**
 * The space's roles that can follow one.
 */
can: Array<FollowingRole>, 
/**
 * Whether Discord didn't tell the bot the last time.
 */
shut_out: boolean, 
/**
 * Where to add the bot to a server.
 */
invite: string, };

/**
 * A room in a space or a group, for someone who can join it.
 */
export type RoomInPlace = { 
/**
 * Its id, which its link has.
 */
id: string, 
/**
 * The game it plays, by its id in the games' catalog.
 */
game: string, 
/**
 * What its Narrator is called in it.
 */
narrator: string, 
/**
 * How many players are in it.
 */
players: number, 
/**
 * Whether a game is being played.
 */
playing: boolean, 
/**
 * Whether they're in it already.
 */
here: boolean, };

/**
 * How everyone stands in one season of a league.
 */
export type Season = { 
/**
 * Which season.
 */
season: number, 
/**
 * Those with the most points first.
 */
people: Array<Standing>, };

/**
 * Who sees something about someone.
 */
export type Seers = "members" | "friends" | "nobody";

/**
 * `POST /api/messages/{conversation}/send`.
 */
export type Sending = { 
/**
 * What it says.
 */
words: string, };

/**
 * `GET /api/recaps/{link}`: how a game went, for anyone with its link. It names nobody.
 */
export type SharedRecap = { 
/**
 * The game, by its id.
 */
game: string, 
/**
 * The fingerprint to fetch its words by, unless its pack came with the app.
 */
pack: string | null, 
/**
 * When it started, in seconds since 1970.
 */
started_at: number, 
/**
 * How long it lasted, in minutes.
 */
minutes: number, 
/**
 * The whole game, as everyone in it was shown it once it was over.
 */
went: import("@hushfire/engine").ViewUpdate, };

/**
 * How a game that can be shared is, for someone who was in it.
 */
export type Sharing = { 
/**
 * The secret in its link, if it has one now.
 */
link: string | null, };

/**
 * `POST /api/account/games/{game}/share`: makes its link, or turns it off.
 */
export type SharingGame = { 
/**
 * Whether anyone with its link can see how it went.
 */
shared: boolean, };

/**
 * `POST /api/account/shown`: what someone lets others see on their profile page.
 */
export type Shows = { 
/**
 * Whether it says which games they've played.
 */
games: boolean, 
/**
 * The games it leaves out, by id.
 */
hidden: Array<string>, 
/**
 * Whether it, and any game they list, say what people have thanked them for.
 */
kudos: boolean, 
/**
 * How they describe their own experience.
 */
describes: Describes | null, 
/**
 * Whether it says if they come to games they've a seat in.
 */
record: boolean, };

/**
 * One of Discord's ids. It's only ever digits, so it can go in an address.
 */
export type Snowflake = string;

/**
 * What was made or joined.
 */
export type SpaceEntered = { 
/**
 * The space.
 */
space: string, 
/**
 * The group in it, if that's what it was.
 */
group: string | null, };

/**
 * Why, as the app is told.
 */
export type SpaceRefusal = { 
/**
 * It.
 */
reason: SpaceRefused, };

/**
 * Why something about a space or a group wasn't done.
 */
export type SpaceRefused = "signed-out" | "wrong-origin" | "not-found" | "not-in-space" | "not-allowed" | "kept-out" | "banned-here" | "banned" | "bad-name" | "name-blocked" | "impersonates" | "bad-days" | "name-taken" | "name-changed" | "under-18" | "too-many-spaces" | "operators-only" | "bad-audience" | "not-a-member" | "last-owner" | "full" | "too-many-groups" | "no-such-role" | "too-many-roles" | "role-name-taken" | "held-by-minor" | "follows-discord" | "not-vetted" | "needs-role" | "pack-changed" | "pack-too-large" | "bad-setup" | "setup-name-taken" | "too-many-setups" | "lists-no-games" | "bad-listing" | "bad-host-words" | "bad-game-note" | "bad-hours" | "too-many-listings" | "new-to-listing" | "in-person-for-adults" | "bad-area" | "no-paid-games" | "not-for-sale" | "bad-cost" | "no-streams" | "bad-stream" | "stream-set" | "too-many-featured" | "bad-member-note" | "too-many-notes" | "price-set" | "discord-refused" | "discord-closed" | "has-seat" | "no-free-seat" | "already-asked" | "offer-over" | "no-standby" | "too-many-templates" | "too-many-leagues" | "too-many-regulars" | "too-many-seats" | "new-to-seats" | "seats-taken" | "bad-note" | "note-blocked" | "bad-address" | "bad-search" | "too-many-searches" | "too-many-follows" | "cant-befriend" | "too-many-friends" | "asked-too-many" | "new-account" | "too-many" | "unavailable";

/**
 * A role someone has in a space or a group. Being a member isn't one: it's what they all have, and it
 * doesn't reach the groups below.
 */
export type SpaceRole = "owner" | "admin" | "moderator" | "trusted-narrator" | "narrator";

/**
 * `GET /api/spaces/{space}/stats`: what a space's games add up to, for whoever moderates it. It names nobody
 * ([ADR 0154](../../../../docs/adr/0154-space-stats.md)).
 */
export type SpaceStats = { 
/**
 * How many games were played in each of the last 12 weeks, this one first.
 */
weeks: Array<number>, 
/**
 * The games and setups played most in those weeks.
 */
games: Array<GameCounted>, 
/**
 * How many people are in the space.
 */
members: number, 
/**
 * How many of them joined in the last 30 days.
 */
joined: number, 
/**
 * How many of them were in a game there in the last 30 days, of those who keep their games. Nothing if that's
 * fewer than five.
 */
active: number | null, 
/**
 * How many people came to its listed games. Nothing if there were fewer than five seats.
 */
turnout: TurnedOut | null, };

/**
 * `GET /api/spaces/{space}`: a space, for one of its members.
 */
export type SpaceView = { 
/**
 * Its id.
 */
id: string, 
/**
 * What it's called.
 */
name: string, 
/**
 * Who it's for, or nobody if the instance no longer offers that.
 */
audience: Audience | null, 
/**
 * Which member is asking.
 */
me: string, 
/**
 * Whether they can let people in and take them out.
 */
manages_members: boolean, 
/**
 * Whether they can change its name.
 */
changes_settings: boolean, 
/**
 * Whether they can delete it.
 */
deletes: boolean, 
/**
 * The roles they can give and take away.
 */
gives: Array<SpaceRole>, 
/**
 * The same for the roles the space made, by their ids.
 */
gives_custom: Array<string>, 
/**
 * Whether they can make, change and name those.
 */
changes_roles: boolean, 
/**
 * What it calls its roles, and the ones it made.
 */
roles: PlaceRoles, 
/**
 * The secret in the link that lets people in. Only for whoever lets people in.
 */
invite: string | null, 
/**
 * Everyone in it but those banned, the first joined first.
 */
members: Array<MemberView>, 
/**
 * How many cases and appeals are waiting for them, if they deal with its reports.
 */
reports: number | null, 
/**
 * Who is banned from it, the latest first, if they deal with its reports.
 */
bans: Array<BanView> | null, 
/**
 * Whether they can read its part of the audit log.
 */
reads_log: boolean, 
/**
 * Whether they write to its members as one of its moderators.
 */
writes_as_team: boolean, 
/**
 * Whether they can run games in it, and list them.
 */
runs_games: boolean, 
/**
 * Whether they can open rooms in it. Someone who can't run games needs someone who can beside them to start one.
 */
opens_rooms: boolean, 
/**
 * Whether games in it can be listed for everyone.
 */
lists_games: boolean, 
/**
 * Whether those are in the instance's feed too, which anyone can read without an account.
 */
in_feed: boolean, 
/**
 * Whether they're posted to a channel on Discord. Nothing, if they can't be.
 */
on_discord: boolean | null, 
/**
 * Whether its roles follow those of a Discord server. Nothing, if they can't.
 */
discord_roles: boolean | null, 
/**
 * How many hours before one it's late to give up a seat.
 */
late_hours: number, 
/**
 * Who can see how its games went.
 */
recaps: Recaps, 
/**
 * How long it keeps things, if that's less than the instance does.
 */
keeps: KeepsFor, 
/**
 * The games of the space's own packs, by id, besides everyone's.
 */
games: Array<string>, 
/**
 * The fingerprints to fetch those packs by.
 */
packs: Array<string>, 
/**
 * Whether they can add packs to it, and take them out.
 */
adds_packs: boolean, 
/**
 * Its rooms with someone in them now, the first opened first. Its groups' are with each group.
 */
rooms: Array<RoomInPlace>, 
/**
 * Whether they can add a group.
 */
adds_groups: boolean, 
/**
 * The groups they can see, the first made first.
 */
groups: Array<GroupInSpace>, };

/**
 * How one player stands.
 */
export type Standing = { 
/**
 * Their place, from 1. Players with as many points share one.
 */
place: number, 
/**
 * What they're called in the space.
 */
name: string, 
/**
 * Whether it's the member asking.
 */
me: boolean, 
/**
 * One for each game they played, and two more for each they won.
 */
points: number, 
/**
 * How many games they played.
 */
games: number, 
/**
 * How many of those they won.
 */
wins: number, };

/**
 * A message between a space's moderators and a member.
 */
export type TeamMessage = { 
/**
 * Its id.
 */
id: string, 
/**
 * Whether it's from the moderators.
 */
from_team: boolean, 
/**
 * Whether whoever asks wrote it.
 */
mine: boolean, 
/**
 * Which moderator wrote it. Only the other moderators are told, while the writer is in the space.
 */
by: string | null, 
/**
 * What it says, or nothing if its writer took it back.
 */
words: string | null, 
/**
 * When it was sent, in seconds since 1970.
 */
at: number, };

/**
 * What a space's moderators and a member have written to each other, as the moderators list it.
 */
export type TeamThread = { 
/**
 * Its id.
 */
id: string, 
/**
 * What the member is called there, or nothing if they've left.
 */
member: string | null, 
/**
 * Whether the member has written something that none of the moderators has read.
 */
unread: boolean, 
/**
 * The last message, unless it was taken back.
 */
last: string | null, 
/**
 * Whether the last message is the moderators'.
 */
from_team: boolean, 
/**
 * When it was sent, in seconds since 1970.
 */
at: number, };

/**
 * `GET /api/team-messages/{thread}`: what a space's moderators and a member have written to each other.
 */
export type TeamThreadView = { 
/**
 * Whether whoever asks is one of the moderators, and not the member.
 */
team: boolean, 
/**
 * The space's id.
 */
scope: string, 
/**
 * What the space is called.
 */
space: string, 
/**
 * What the member is called there, or nothing if they've left.
 */
member: string | null, 
/**
 * The messages, the first sent first.
 */
messages: Array<TeamMessage>, 
/**
 * Whether there are earlier ones.
 */
earlier: boolean, };

/**
 * What became of the seats in listed games.
 */
export type TurnedOut = { 
/**
 * How many times someone came.
 */
came: number, 
/**
 * How many times someone gave up their seat late.
 */
gave_up: number, 
/**
 * How many times someone didn't come.
 */
absent: number, };

/**
 * What someone wrote. Its `Debug` hides it, so it can't reach the server's logs.
 */
export type Words = string;

/**
 * Who can write to someone. It never lets in anyone the settings here don't.
 */
export type Writers = "everyone" | "members" | "friends" | "nobody";

/**
 * `POST /api/account/games/{game}/note`: writing one, or changing it. With no words, it's taken out.
 */
export type WritesNote = { 
/**
 * What they write.
 */
words: string, };

/**
 * `POST /api/spaces/{space}/team-messages`: whom its moderators write to.
 */
export type WritingTo = { 
/**
 * Which member.
 */
member: string, };

/**
 * What someone ended a game as.
 */
export type YourEnd = { 
/**
 * Their role, in a game that has them.
 */
role: string | null, 
/**
 * Their side.
 */
side: string | null, 
/**
 * Whether they won.
 */
won: boolean, };

/**
 * A game that's over, as it went for someone who was in it.
 */
export type YourGame = { 
/**
 * What to ask to be taken out of it with. It's theirs alone, so it can't be compared with anyone else's.
 */
id: string, 
/**
 * The game, by its id.
 */
game: string, 
/**
 * The fingerprint to fetch its words by, unless its pack came with the app.
 */
pack: string | null, 
/**
 * The rule changes it was played with.
 */
modifiers: Array<string>, 
/**
 * What its setup is called, if that's in the directory.
 */
setup: string | null, 
/**
 * How many played.
 */
players: number, 
/**
 * Whether it had a Narrator.
 */
narrated: boolean, 
/**
 * When it started, in seconds since 1970.
 */
started_at: number, 
/**
 * How long it lasted, in minutes.
 */
minutes: number, 
/**
 * The sides that won, by id. None if nobody did, or if it was won on points.
 */
sides: Array<string>, 
/**
 * Whether nobody won.
 */
drawn: boolean, 
/**
 * What they ended as, unless they ran it.
 */
ended: YourEnd | null, 
/**
 * Whether they can look back on how it went.
 */
recap: boolean, 
/**
 * Who else was in it, by their places in the list of people.
 */
with: Array<number>, };

/**
 * `GET /api/account/games`: the games someone has played or run, for them alone.
 */
export type YourGames = { 
/**
 * Whether their games are kept.
 */
keeps: boolean, 
/**
 * The games, the latest first.
 */
games: Array<YourGame>, 
/**
 * Those they've played with who are friends or in a space they share, as they know them. A game says which by their
 * place in this list.
 */
people: Array<string>, };
