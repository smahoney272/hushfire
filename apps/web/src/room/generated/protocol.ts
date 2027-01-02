// Generated from the Rust types by crates/hushfire-server/examples/typescript.rs. Don't edit.

/**
 * The answer to opening or joining a room. It has no `Debug`, so a key can't be logged.
 */
export type Admission = { 
/**
 * The room, as in its invite link.
 */
room: string, 
/**
 * This device's key. Whoever has it is this person, so it's shown to nobody.
 */
key: string, };

/**
 * Something that helps a player keep track of a game, which a room can be opened without
 * ([ADR 0098](../../../../docs/adr/0098-rooms-without-aids.md)).
 */
export type Aid = "notes" | "claims";

/**
 * What was decided about an appeal.
 */
export type AppealDecision = { 
/**
 * Whether the action was undone.
 */
overturned: boolean, 
/**
 * Why.
 */
reason: Words, 
/**
 * When.
 */
at: number, 
/**
 * Whether it was decided by someone who had acted or decided before, because nobody else could.
 */
same_person: boolean, };

/**
 * How an appeal stands, as whoever made it sees it.
 */
export type AppealView = { 
/**
 * When it was made.
 */
made: number, 
/**
 * Whether whoever moderates the space or the group decides it, and not the instance's team.
 */
in_place: boolean, 
/**
 * What was decided, once it has been.
 */
decision: AppealDecision | null, };

/**
 * An arrow from one seat to another.
 */
export type Arrow = { 
/**
 * Where it starts.
 */
from: SeatId, 
/**
 * Where it points.
 */
to: SeatId, };

/**
 * Who a room is for. Every room has one, chosen when it's opened, and it never changes, so
 * nobody is ever sent out of a room in a way that would show their age.
 */
export type Audience = "mixed" | "adults-only" | "teens-only";

/**
 * Why someone wasn't blocked.
 */
export type BlockRefused = "guest" | "no-account" | "not-here" | "unavailable";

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
 * Where a setup's players may have their cameras on ([ADR 0183](../../../../../docs/adr/0183-at-the-online-table.md)).
 * Everyone is told before the game starts.
 */
export type CameraUse = { 
/**
 * Whether they're off in the square.
 */
not_in_square?: boolean, 
/**
 * Whether they're off in side rooms.
 */
not_in_side_rooms?: boolean, 
/**
 * Whether they all pause while the Narrator talks to anyone in private.
 */
paused_for_private_talk?: boolean, };

/**
 * The cameras in a room's voice. Everyone in the room is told the same.
 */
export type Cameras = { 
/**
 * Whose are on.
 */
on: Array<PersonId>, 
/**
 * Who may sign. They can have their camera on whatever the rules for the others, and everyone's shown them large.
 */
signs?: Array<PersonId>, 
/**
 * Whether they all sleep for now, as they do while nobody can talk in the square, or for a private talk if the setup says.
 */
asleep?: boolean, };

/**
 * A caption, to someone who can hear whoever said it. The server keeps no copy.
 */
export type Caption = { 
/**
 * Who said it.
 */
person: PersonId, 
/**
 * Which of their phrases it is.
 */
phrase: number, 
/**
 * The words so far.
 */
words: Words, 
/**
 * Whether they said it in private.
 */
private?: boolean, 
/**
 * Once it's all said, what shows that this person was sent it.
 */
proof?: CaptionProof, };

/**
 * What someone in voice asks of its captions ([ADR 0169](../../../../../docs/adr/0169-live-captions.md)).
 */
export type CaptionAsk = { "make": boolean } | { "read": boolean } | "wish" | { "say": { 
/**
 * Which phrase, by its number. More of the same one replaces what was sent.
 */
phrase: number, 
/**
 * The words so far.
 */
words: Words, 
/**
 * Whether that's all of it.
 */
over: boolean, 
/**
 * Which track their microphone went to while they said it.
 */
mic: Mic, 
/**
 * Who could have that track then. Nobody else is sent it, wherever they've all gone since.
 */
to: Array<PersonId>, } };

/**
 * What shows that someone was sent a caption, for them to give back with a report.
 */
export type CaptionProof = { 
/**
 * When, in seconds since 1970.
 */
at: number, 
/**
 * The server's mark, which only it can make.
 */
mark: string, };

/**
 * Who makes captions in a room's voice. Everyone in the room is told the same.
 */
export type Captions = { 
/**
 * Whose devices make them.
 */
made_by: Array<PersonId>, 
/**
 * Whether someone has said they'd like captions.
 */
wished?: boolean, };

/**
 * What a report says is wrong (safety.md section 4).
 */
export type Category = "abuse" | "identity-harassment" | "child-safety" | "threats" | "intimate-images" | "spam" | "cheating" | "underage" | "content-policy" | "other";

/**
 * A text channel in a room.
 */
export type Channel = { 
/**
 * Its name in the game's pack, whose word for it is `channel-<id>`. The room's own channel, for the
 * lobby and once a game is over, has none, and nor has a private talk.
 */
id?: string, 
/**
 * Whose private line with the Narrator it is, in a channel that has them.
 */
line?: SeatId, 
/**
 * The players the Narrator is talking to together, in order, if it's a private talk
 * ([ADR 0094](../../../../../docs/adr/0094-private-talks.md)).
 */
among?: Array<SeatId>, };

/**
 * The chat as someone sees it.
 */
export type Chat = { 
/**
 * The channels they can read.
 */
channels: Array<OpenChannel>, 
/**
 * Who the Narrator has stopped writing where other players read. Only the Narrator is told of anyone
 * but themself.
 */
muted: Array<PersonId>, 
/**
 * Whether a moderator has stopped them writing anywhere. Nobody else is told.
 */
silenced: boolean, 
/**
 * The rules chosen for it.
 */
rules: ChatRules, 
/**
 * Whether messages are always checked here, because minors can join.
 */
always_filtered: boolean, 
/**
 * The roles they can claim: every one the game could have, while they've a seat in it.
 */
claims: Array<string>, 
/**
 * What they can write to be read once someone's dead.
 */
pages?: Array<OwnPage>, 
/**
 * The latest messages they can read in each channel, the oldest first.
 */
messages: Array<ChatMessage>, 
/**
 * The channels with [earlier](super::RoomRequest::Earlier) ones.
 */
more: Array<Channel>, };

/**
 * A message, as someone sees it.
 */
export type ChatMessage = { 
/**
 * Its id, which is random and says nothing about any other.
 */
id: string, 
/**
 * Where it was written.
 */
channel: Channel, 
/**
 * Who wrote it, or nothing if its readers aren't told.
 */
from?: Writer, 
/**
 * Whether it's whoever this is for.
 */
yours: boolean, 
/**
 * In a side room, what everyone else who was there is called, but for any who have left the room
 * this is in. For a whisper, whoever it was with.
 */
with?: Array<string>, 
/**
 * Whose death it was found with, if it's a will or a note.
 */
found?: FoundWith, 
/**
 * When it was sent, in seconds since 1970.
 */
at: number, 
/**
 * Whether whoever wrote it has changed it since.
 */
edited?: boolean, 
/**
 * How many more seconds whoever this is for can change it, if it's theirs and they can.
 */
editable?: number, 
/**
 * What it says.
 */
says: Says, 
/**
 * The reactions to it.
 */
reactions?: Array<Reacted>, };

/**
 * What whoever runs the room has chosen for its chat. Everyone in it is told
 * ([ADR 0086](../../../../../docs/adr/0086-chat-rules.md)).
 */
export type ChatRules = { 
/**
 * Slow mode: how many seconds each person waits between messages other players can read, or
 * nothing for no wait.
 */
slow?: number, 
/**
 * Whether messages are checked with the word list for names.
 */
filter: boolean, };

/**
 * Why a device isn't in a room any more.
 */
export type Closed = "not-found" | "removed" | "ended" | "not-watched" | "elsewhere" | "refused" | "replaced" | "moderated";

/**
 * What a moderator put right, and why.
 */
export type Corrected = { 
/**
 * What.
 */
what: Correction, 
/**
 * Why, in their words.
 */
why: string, };

/**
 * Something a moderator can put right in a game the rules run. None of it needs anything hidden.
 */
export type Correction = { "back-to": When } | { "set-alive": { 
/**
 * Who.
 */
seat: SeatId, 
/**
 * Whether they're alive.
 */
alive: boolean, } };

/**
 * What someone asks about talking on Discord.
 */
export type DiscordAsk = "servers" | { "use": { 
/**
 * The server's id.
 */
server: Snowflake, 
/**
 * Whether only those the bot moves can see the channels there.
 */
players_only?: boolean, } } | "stop" | "join" | "leave";

/**
 * Where a room talks on Discord.
 */
export type DiscordPlace = { 
/**
 * What the server is called.
 */
server: string, 
/**
 * Opens the channel that everyone should be in now.
 */
link: string, 
/**
 * Whether that's the one where nobody can speak.
 */
night?: boolean, };

/**
 * Why someone can't talk on Discord here.
 */
export type DiscordRefused = "no-discord" | "not-allowed" | "new-account" | "taken-away";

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
 * The Discord servers a room could use, for whoever [asked](DiscordAsk::Servers).
 */
export type DiscordServers = { 
/**
 * Those they manage that the bot is in, or nothing if Discord doesn't say.
 */
servers: Array<DiscordServer> | null, 
/**
 * Where they add the bot to another.
 */
invite: string, };

/**
 * A room's talk on Discord. Everyone in the room is told the same, but for `limits`.
 */
export type DiscordTalk = { 
/**
 * Where it is, if it's on Discord.
 */
place?: DiscordPlace, 
/**
 * Those the bot moves.
 */
people?: Array<VoicePerson>, 
/**
 * Whether the bot couldn't do the last thing it tried, so people may have to move by themselves.
 */
failing?: boolean, 
/**
 * Whom the Narrator lets do less. Only whoever runs the game is told, though everyone on Discord can see who's kept from
 * speaking there.
 */
limits?: Array<VoiceLimit>, };

/**
 * How people get into a side room.
 */
export type Door = "open" | "knock" | "closed";

/**
 * Who can come into a room.
 */
export type Entry = "link" | "matched";

/**
 * Who sees a camera that's on and awake.
 */
export type Film = "square" | "private";

/**
 * Whose death a message was found with.
 */
export type FoundWith = { 
/**
 * Who died.
 */
seat: SeatId, 
/**
 * What it is. Only the Narrator is told that a will is a forgery.
 */
page: WillPage, };

/**
 * Why who runs the game wasn't changed.
 */
export type HandRefused = "not-allowed" | "not-here" | "still-here" | "playing" | "cant-host" | "too-many" | "teaching";

/**
 * What to call someone.
 */
export type Introduction = { 
/**
 * What to call them.
 */
name: string, 
/**
 * Their pronouns, if they want to give them.
 */
pronouns?: string, };

/**
 * Why someone can't open or join a room.
 */
export type JoinError = "bad-name" | "name-blocked" | "pronouns-blocked" | "impersonates" | "name-changed" | "name-taken" | "name-in-space" | "full" | "not-found" | "bad-date" | "bad-audience" | "bad-game" | "game-for-adults" | "refused" | "not-open" | "banned" | "locked" | "already-here" | "audience" | "members-only" | "no-seat" | "not-yet" | "cant-host" | "no-league" | "unavailable" | "too-many" | "bad-proof" | "wrong-code";

/**
 * The body of a request to join a room. It has no `Debug`, because it holds a month and year of
 * birth.
 */
export type Joining = { 
/**
 * What to call them.
 */
who: Introduction, 
/**
 * When they were born, from the age screen. Only their age band is kept. Signed-in accounts
 * may leave it out, and their account's age band is used.
 */
born?: Born, };

/**
 * Someone knocking.
 */
export type Knock = { 
/**
 * Who.
 */
seat: SeatId, 
/**
 * Whether they've been told "just a moment".
 */
waiting: boolean, };

/**
 * An answer to someone who's knocking.
 */
export type KnockAnswer = "let-in" | "wait" | "turn-away";

/**
 * Something to thank someone for after a game. There's nothing bad among them: that's what reports are for.
 */
export type Kudo = "welcoming" | "good-teacher" | "good-sport" | "great-narrator";

/**
 * Who is in the lobby.
 */
export type Lobby = { 
/**
 * Who this device is.
 */
you: PersonId, 
/**
 * Who runs the game.
 */
narrator: LobbyPerson, 
/**
 * Everyone else, in the order they'll sit.
 */
players: Array<LobbyPerson>, 
/**
 * Who's standing by, in case someone who should play doesn't come. Only a listed game has any.
 */
standby?: Array<LobbyPerson>, 
/**
 * The fewest players a game takes.
 */
least: number, 
/**
 * The most players a game takes. None can play one whose pack has gone from here.
 */
most: number, 
/**
 * The game the room plays, by its id in the games' catalog, such as `werewolf`.
 */
game: string, 
/**
 * The fingerprint its pack is fetched by, unless it comes with the app
 * ([ADR 0099](../../../../docs/adr/0099-storing-packs.md)).
 */
pack?: string, 
/**
 * A version of its pack that plays differently, which only whoever runs the games is told of, to choose. The room
 * plays the one it has until they do ([ADR 0011](../../../../docs/adr/0011-pack-versioning.md)).
 */
newer?: NewerPack, 
/**
 * Who the room is for.
 */
audience: Audience, 
/**
 * The space or group it's in, whose members are the only people who can join.
 */
place?: LobbyPlace, 
/**
 * What the league its games count in is called ([ADR 0145](../../../../docs/adr/0145-leagues.md)).
 */
league?: string, 
/**
 * Who can see how its games went once they're over, if it's in a space
 * ([ADR 0152](../../../../docs/adr/0152-recaps.md)).
 */
recaps?: Recaps, 
/**
 * Who can come into a room that's in no space or group.
 */
entry?: Entry, 
/**
 * Whether this device can fill empty seats with simulated players: only the Narrator's, and
 * only in a development build.
 */
fill?: boolean, 
/**
 * Whether the rules run its games. `narrator` is their host then, who's among the players too.
 */
rules?: boolean, 
/**
 * Whether whoever leads is learning to run games, and can't start one until someone who may run them there runs it
 * with them. Only they're told ([ADR 0181](../../../../docs/adr/0181-looking-after-a-space.md)).
 */
needs_another?: boolean, 
/**
 * The rule changes its games are played with, by their identifiers in the game's pack
 * ([ADR 0080](../../../../docs/adr/0080-game-modifiers.md)).
 */
modifiers?: Array<Name>, 
/**
 * What's changed of its game's setup ([ADR 0102](../../../../docs/adr/0102-setups-of-your-own.md)). Everyone is told,
 * as they are of the roles there can be.
 */
changes?: import("@hushfire/engine/board").SetupChanges, 
/**
 * Whether players are a little less likely to be on the team they were last on here, or in another
 * room of the same space or group ([ADR 0084](../../../../docs/adr/0084-spreading-teams-around.md)).
 */
spread_teams?: boolean, 
/**
 * Whether players choose where they sit ([ADR 0183](../../../../docs/adr/0183-at-the-online-table.md)).
 */
choose_seats?: boolean, 
/**
 * The aids its players do without ([ADR 0098](../../../../docs/adr/0098-rooms-without-aids.md)).
 */
without?: Array<Aid>, 
/**
 * What limits how its players talk in private, or lets the Narrator read it, if anything does.
 */
private_talk?: PrivateTalk, 
/**
 * What whoever this is for would rather be dealt, if they play. Nobody is told anyone else's.
 */
wish?: import("@hushfire/engine/board").Wish, };

/**
 * Someone in the lobby.
 */
export type LobbyPerson = { 
/**
 * Their number in this room.
 */
id: PersonId, 
/**
 * Their name.
 */
name: string, 
/**
 * Their pronouns, if they gave any.
 */
pronouns?: string, 
/**
 * The picture they came in with, or nothing for the one made from their name.
 */
picture?: string, 
/**
 * The id of the photo they came in with, if whoever this is for may see it (ADR 0060). The picture is
 * what to show without it.
 */
photo?: string, 
/**
 * Whether they're connected now.
 */
connected: boolean, };

/**
 * The space or group a room is in, as the people in it are told.
 */
export type LobbyPlace = { 
/**
 * What it's called.
 */
name: string, 
/**
 * Whether it's a group.
 */
group: boolean, 
/**
 * Whether it's the room of a listed game, which takes only those who have a seat in that or stand by for it.
 */
listed: boolean, };

/**
 * Who locked a room.
 */
export type Lock = "narrator" | "moderator";

/**
 * What someone watching points out on their own overlays, for the people watching their stream
 * ([ADR 0167](../../../../../docs/adr/0167-more-for-a-show.md)).
 */
export type Marks = { 
/**
 * The seats that stand out.
 */
seats: Array<SeatId>, 
/**
 * Arrows from one seat to another.
 */
arrows: Array<Arrow>, };

/**
 * The kinds of [`Measure`].
 */
export type MeasureKind = "note" | "warning" | "mute-chat" | "mute-voice" | "remove-voice" | "remove-from-game" | "ban" | "protective-hold" | "remove-message" | "hide-listing" | "hide-host" | "hide-setup" | "unpublish-pack" | "force-rename" | "lock-room" | "remove-photo";

/**
 * Which of their two tracks someone's microphone goes to.
 */
export type Mic = "off" | "square" | "private";

/**
 * A pack-defined identifier, such as a phase, module, fact or event name.
 *
 * Lower-case ASCII letters and digits, joined by single hyphens, at most [`MAX_NAME_LEN`] bytes:
 * `night`, `nominate-and-vote`, `holds-token`. The restriction keeps free text out of events.
 *
 * Names that come from packs or the network are checked with [`Name::new`]. Names fixed in code,
 * such as a module's own identifier, use [`name!`](crate::name), which checks them when the
 * crate compiles and needs no error handling.
 */
export type Name = string;

/**
 * The players next to someone, who they can whisper to.
 */
export type Neighbours = { 
/**
 * Where they sit.
 */
seats: Array<SeatId>, 
/**
 * Who among them this person has turned down for the rest of the game. They aren't told.
 */
refusing: Array<SeatId>, };

/**
 * A version of a game's pack that plays differently from the one a room has.
 */
export type NewerPack = { 
/**
 * Its fingerprint.
 */
pack: string, 
/**
 * The version the room has.
 */
from: string, 
/**
 * The version this is.
 */
to: string, 
/**
 * What plays differently.
 */
changes: Array<PackChange>, };

/**
 * A channel someone can read.
 */
export type OpenChannel = { 
/**
 * Which.
 */
channel: Channel, 
/**
 * Who reads what's written in it.
 */
read_by: ReadBy, 
/**
 * Whether they can write in it now.
 */
write: boolean, 
/**
 * Whether the others in it aren't told their name when they write. The Narrator is.
 */
unnamed: boolean, 
/**
 * For whispers, who they can whisper to now.
 */
neighbours?: Neighbours, 
/**
 * For side rooms and whispers, whether the Narrator reads them. They usually can't.
 */
overheard?: boolean, 
/**
 * Whether they can't hear or read anything in it for now, because of something in the game.
 */
deaf?: boolean, 
/**
 * Whether it's turned on, where this person can turn it on or off. Only the Narrator is told of one
 * that's off ([ADR 0090](../../../../../docs/adr/0090-turning-channels-off.md)).
 */
on?: boolean, };

/**
 * The body of a request to open a room. It has no `Debug`, because it holds a month and year of
 * birth.
 */
export type Opening = { 
/**
 * What to call them.
 */
who: Introduction, 
/**
 * When they were born, from the age screen. Only their age band is kept. Signed-in accounts
 * may leave it out, and their account's age band is used.
 */
born?: Born, 
/**
 * Who the room is for. Left out, it's the instance's default for guest rooms. It can't be
 * changed once the room is open.
 */
audience?: Audience, 
/**
 * The space or group to open it in, whose audience it has. Left out, it's a private room, for
 * anyone who has its link.
 */
place?: RoomPlace, 
/**
 * The league its games count in, one of the space's. It can't be changed once the room is open
 * ([ADR 0145](../../../../docs/adr/0145-leagues.md)).
 */
league?: string, 
/**
 * The game the room plays: one the instance offers. Left out, it's the first the instance
 * offers. It can't be changed once the room is open.
 */
game?: string, 
/**
 * Whether the rules run its games, with whoever opens the room as a host who plays. Only a game that can be played
 * without a Narrator ([ADR 0071](../../../../docs/adr/0071-rooms-without-a-narrator.md)).
 */
rules?: boolean, 
/**
 * The rule changes its games are played with: ones the game offers, that go together. They can't be
 * changed once the room is open ([ADR 0080](../../../../docs/adr/0080-game-modifiers.md)).
 */
modifiers?: Array<Name>, 
/**
 * What's changed of its game's setup. It can't be changed once the room is open. An in-person game's
 * phones are told of its ([ADR 0102](../../../../docs/adr/0102-setups-of-your-own.md)).
 */
changes?: import("@hushfire/engine/board").SetupChanges, 
/**
 * Whether players are a little less likely to be on the team they were last on. An in-person game
 * ignores it ([ADR 0084](../../../../docs/adr/0084-spreading-teams-around.md)).
 */
spread_teams?: boolean, 
/**
 * The aids its players do without. They can't be changed once the room is open
 * ([ADR 0098](../../../../docs/adr/0098-rooms-without-aids.md)).
 */
without?: Array<Aid>, 
/**
 * Set to relay an in-person game run on the Narrator's device, instead of the server running
 * one ([ADR 0037](../../../../docs/adr/0037-in-person-relay-and-backup.md)).
 */
relay?: Restoring, };

/**
 * A page someone can write, as only they see it.
 */
export type OwnPage = { 
/**
 * Which.
 */
page: WillPage, 
/**
 * What it says so far.
 */
words: Words, };

/**
 * Something that plays differently in a version of a pack.
 */
export type PackChange = { 
/**
 * What kind of thing.
 */
what: PackChanged, 
/**
 * The message in the pack's text that names it, if it's one role's or modifier's.
 */
named?: string, };

/**
 * What kind of thing plays differently.
 */
export type PackChanged = "changed" | "removed" | "rules";

/**
 * Someone in a room. The number says only the order people joined in.
 */
export type PersonId = number;

/**
 * A phase in a [`PhasePlan`](crate::plan::PhasePlan), such as `night` or `day`.
 */
export type PhaseId = Name;

/**
 * How players talk in private in a game, in side rooms and whispers
 * ([ADR 0095](../../../../../docs/adr/0095-limits-on-private-talk.md)). Everyone is told before it starts.
 */
export type PrivateTalk = { 
/**
 * The most talks in side rooms each player can have in a day.
 */
a_day?: number, 
/**
 * The most seconds a talk in a side room lasts.
 */
seconds?: number, 
/**
 * Whether there's none while a vote is open.
 */
not_while_voting?: boolean, 
/**
 * Whether the Narrator reads it.
 */
narrator_reads?: boolean, };

/**
 * The body of a request to wait for enough people to play a game the rules run.
 */
export type QuickPlay = { 
/**
 * The game, by its id.
 */
game: string, 
/**
 * Whom to play among.
 */
audience: Audience, 
/**
 * The language to play in, as a tag such as `en` or `pt-BR`. Where it's spoken doesn't count.
 */
language: string, };

/**
 * One of the reactions to a message, as someone sees it.
 */
export type Reacted = { 
/**
 * Which.
 */
reaction: Reaction, 
/**
 * How many people marked it so.
 */
count: number, 
/**
 * Whether whoever this is for did.
 */
yours: boolean, 
/**
 * What the others are called, but for any who have left or whose names they aren't told.
 */
names: Array<string>, };

/**
 * What someone can mark a message with ([ADR 0088](../../../../../docs/adr/0088-reactions.md)).
 */
export type Reaction = "agree" | "disagree" | "laugh" | "surprise" | "suspect" | "love";

/**
 * Who reads what's written in a channel.
 */
export type ReadBy = "everyone" | "members" | "side-room" | "whisper" | "talk";

/**
 * Who can see how the games in a space went, once they're over.
 */
export type Recaps = "nobody" | "players" | "members" | "anyone";

/**
 * A refusal to open or join a room.
 */
export type Refusal = { 
/**
 * Why.
 */
reason: JoinError, };

/**
 * An update for whoever holds a seat, or for everyone waiting when `seat` is left out.
 */
export type RelayedUpdate = { 
/**
 * The seat.
 */
seat?: SeatId, 
/**
 * The update, built on the board.
 */
update: import("@hushfire/engine").ViewUpdate, };

/**
 * What a board sends phones, and where its game is.
 */
export type Relaying = { 
/**
 * Updates for one viewer each.
 */
updates: Array<RelayedUpdate>, 
/**
 * The seats in the game now, in table order.
 */
seats: Array<SeatId>, 
/**
 * Whether it's night, when who connects and drops isn't shown.
 */
night: boolean, 
/**
 * When each running deadline ends.
 */
deadlines: import("@hushfire/engine").DeadlineEnd[], };

/**
 * Who took a message down.
 */
export type RemovedBy = "writer" | "narrator" | "moderator";

/**
 * Why a report wasn't kept.
 */
export type ReportRefused = "no-words" | "too-long" | "not-here" | "too-many" | "not-refused" | "unavailable";

/**
 * Whom someone in a room reports, blocks or mutes.
 */
export type Reported = { "person": PersonId } | { "seat": SeatId };

/**
 * The answer to restoring an in-person game. It has no `Debug`, so a key can't be logged.
 */
export type Restored = { 
/**
 * The Narrator's new key. The old one no longer works. The backup is fetched with it.
 */
key: string, };

/**
 * The proof that comes from an in-person game's backup code. It has no `Debug`, because whoever
 * has it can restore the game.
 */
export type Restoring = { 
/**
 * 32 bytes in hexadecimal. The server keeps only its SHA-256.
 */
proof: string, };

/**
 * What a room tells a browser, besides the game.
 */
export type RoomMessage = { "lobby": Lobby } | { "waiting": { 
/**
 * Them, in the order they came.
 */
people: Array<LobbyPerson>, } } | { "narrators": { 
/**
 * Who this device is.
 */
you: PersonId, 
/**
 * The lead, then any co-Narrators. Where the rules run the game, its host.
 */
people: Array<LobbyPerson>, 
/**
 * Whether the rules run the game, so that whoever is named only hosts it.
 */
rules?: boolean, 
/**
 * Who's Narrator 1, then who's Narrator 2, in a game with two while two people or more run it
 * ([ADR 0184](../../../../docs/adr/0184-two-people-as-the-two-narrators.md)).
 */
two?: Array<PersonId>, } } | { "asks": { 
/**
 * Their seats.
 */
seats: Array<SeatId>, 
/**
 * How many have to ask.
 */
needed: number, 
/**
 * How many more times this person can ask to pause in this game.
 */
left: number, } } | { "offered": { 
/**
 * The seats.
 */
seats: Array<SeatId>, } } | { "puts-right": { 
/**
 * The days and nights they can go back to, or nothing if they can't put anything right.
 */
begun: Array<When> | null, } } | { "corrected": Corrected } | { "handed": { 
/**
 * The request's reference.
 */
reference: number, 
/**
 * Why it was refused, if it was.
 */
refused?: HandRefused, } } | { "decided": { 
/**
 * Who.
 */
by: PersonId, } } | { "closed": { 
/**
 * Why.
 */
reason: Closed, 
/**
 * What a moderator did, if that's why.
 */
statement?: Statement, } } | { "told": { 
/**
 * What a moderator did.
 */
statement: Statement, } } | { "locked": { 
/**
 * Who locked it, or nobody if it's open.
 */
by: Lock | null, } } | { "narrator": { 
/**
 * Whether it is.
 */
connected: boolean, } } | { "answer": { 
/**
 * The number to reply with.
 */
to: number, 
/**
 * The seat it was given for.
 */
seat: SeatId, 
/**
 * The answer.
 */
answer: import("@hushfire/engine").PromptAnswer, } } | { "reported": { 
/**
 * The reference the report was made with.
 */
reference: number, 
/**
 * Why it wasn't kept, or nothing if it was.
 */
refused?: ReportRefused, 
/**
 * The report's id, if it was kept. Whoever has it can see what was decided.
 */
report?: string, } } | { "blocked": { 
/**
 * The reference it was asked with.
 */
reference: number, 
/**
 * Why it wasn't done, or nothing if it was.
 */
refused?: BlockRefused, } } | { "thanked": { 
/**
 * The reference it was asked with.
 */
reference: number, 
/**
 * Why it wasn't kept, or nothing if it was.
 */
refused?: ThankRefused, } } | { "renamed": { 
/**
 * The reference it was asked with.
 */
reference: number, 
/**
 * Why it can't be used, or nothing if it's theirs now.
 */
refused?: JoinError, } } | { "chat": Chat } | { "side-rooms": SideRooms | null } | { "watching": Watching | null } | { "voice": Voice } | { "caption": Caption } | { "voice-pass": VoicePass } | { "voice-refused": { 
/**
 * Why.
 */
reason: VoiceRefused, } } | { "discord": DiscordTalk } | { "discord-servers": DiscordServers } | { "discord-refused": { 
/**
 * Why.
 */
reason: DiscordRefused, } } | { "whispering": { 
/**
 * Who is.
 */
from: SeatId, 
/**
 * Who to.
 */
to: SeatId, } } | { "channels": { 
/**
 * The channels they can read.
 */
channels: Array<OpenChannel>, 
/**
 * As in [`Chat::muted`].
 */
muted: Array<PersonId>, 
/**
 * As in [`Chat::silenced`].
 */
silenced: boolean, 
/**
 * As in [`Chat::rules`].
 */
rules: ChatRules, 
/**
 * As in [`Chat::claims`].
 */
claims: Array<string>, 
/**
 * As in [`Chat::pages`].
 */
pages?: Array<OwnPage>, } } | { "message": ChatMessage } | { "edited": ChatMessage } | { "reacted": { 
/**
 * Its id.
 */
message: string, 
/**
 * All of them now.
 */
reactions: Array<Reacted>, } } | { "unsaid": { 
/**
 * Its id.
 */
message: string, 
/**
 * Who took it down.
 */
by: RemovedBy, } } | { "earlier": { 
/**
 * The channel.
 */
channel: Channel, 
/**
 * Them, the oldest first.
 */
messages: Array<ChatMessage>, 
/**
 * Whether there are more before these.
 */
more: boolean, } } | { "sent": { 
/**
 * The reference it was sent with.
 */
reference: number, 
/**
 * Why it wasn't sent, or nothing if it was.
 */
refused?: SayRefused, } } | { "catch-up": { 
/**
 * The seat, or `None` for the public view.
 */
seat?: SeatId, } };

/**
 * A space or a group to open a room in, by its id.
 */
export type RoomPlace = { "space": string } | { "group": string };

/**
 * What a browser asks of the room.
 */
export type RoomRequest = { "enter": { 
/**
 * The key given to this device when it joined.
 */
key: string, } } | { "enter-signed-in": { 
/**
 * From `POST /api/auth/ticket`. It works once.
 */
ticket: string, } } | "start" | { "play-version": { 
/**
 * Its fingerprint. If there's one after it by now, they're told of that instead.
 */
pack: string, } } | { "fill": { 
/**
 * How many to add, as far as the room has seats.
 */
players: number, } } | { "move": { 
/**
 * Who.
 */
person: PersonId, 
/**
 * Their new place, counting from 0.
 */
to: number, } } | "shuffle" | { "choose-seats": { 
/**
 * Whether they can.
 */
on: boolean, } } | { "stand-in": { 
/**
 * Who.
 */
person: PersonId, } } | { "remove": { 
/**
 * Who.
 */
person: PersonId, } } | { "send-out": { 
/**
 * Who.
 */
who: Reported, } } | "leave" | { "act": { 
/**
 * The screen's own reference, repeated in the reply.
 */
reference: number, 
/**
 * What to do.
 */
action: import("@hushfire/engine/board").Action, } } | { "seat": { 
/**
 * The screen's own reference, repeated in the reply.
 */
reference: number, 
/**
 * Who.
 */
person: PersonId, 
/**
 * The seat theirs sits after, going clockwise, or `None` to sit first.
 */
after: SeatId | null, } } | { "replace": { 
/**
 * The screen's own reference, repeated in the reply.
 */
reference: number, 
/**
 * Who.
 */
person: PersonId, 
/**
 * The seat.
 */
seat: SeatId, } } | { "help": { 
/**
 * The screen's own reference, repeated in the answer.
 */
reference: number, 
/**
 * Who.
 */
person: PersonId, 
/**
 * Whether they help from now on.
 */
helps: boolean, } } | { "hand-over": { 
/**
 * The screen's own reference, repeated in the answer.
 */
reference: number, 
/**
 * Who leads from now on.
 */
to: Reported, } } | { "play-narrator": { 
/**
 * The screen's own reference, repeated in the answer.
 */
reference: number, 
/**
 * Who.
 */
person: PersonId, 
/**
 * Which.
 */
narrator: WhichNarrator, } } | { "ask-pause": { 
/**
 * The screen's own reference, repeated in the reply.
 */
reference: number, 
/**
 * Whether they'd have it paused.
 */
paused: boolean, 
/**
 * Whether they ask, or take it back.
 */
asks: boolean, } } | { "take-seat": { 
/**
 * The screen's own reference, repeated in the reply.
 */
reference: number, 
/**
 * The seat.
 */
seat: SeatId, } } | { "put-right": { 
/**
 * The screen's own reference, repeated in the reply.
 */
reference: number, 
/**
 * What.
 */
what: Correction, 
/**
 * Why, for everyone to read.
 */
why: string, } } | "lobby" | "close" | { "relay": Relaying } | { "replied": { 
/**
 * The number the answer was passed with.
 */
to: number, 
/**
 * What became of it.
 */
outcome: import("@hushfire/engine").Outcome, } } | { "give": { 
/**
 * The screen's own reference, repeated in the reply.
 */
reference: number, 
/**
 * Who.
 */
person: PersonId, 
/**
 * The seat.
 */
seat: SeatId | null, } } | { "report": { 
/**
 * The screen's own reference, repeated in the answer.
 */
reference: number, 
/**
 * Whom.
 */
about: Reported, 
/**
 * What's wrong.
 */
category: Category, 
/**
 * What happened, in the reporter's words, if they want to say. At most
 * [`Words::MOST_IN_A_ROOM`] characters.
 */
words: Words, 
/**
 * Whom they heard talking lately, in a room with voice.
 */
heard?: Array<Spoke>, 
/**
 * The captions they were sent that they chose to show whoever reads this.
 */
captions?: Array<Caption>, } } | { "report-message": { 
/**
 * The screen's own reference, repeated in the answer.
 */
reference: number, 
/**
 * Which.
 */
message: string, 
/**
 * What's wrong.
 */
category: Category, 
/**
 * As in [`Report`](Self::Report).
 */
words: Words, } } | { "block": { 
/**
 * The screen's own reference, repeated in the answer.
 */
reference: number, 
/**
 * Whom.
 */
about: Reported, } } | { "thank": { 
/**
 * The client's reference for it.
 */
reference: number, 
/**
 * Whom they thank.
 */
about: Reported, 
/**
 * What for.
 */
kudos: Array<Kudo>, } } | { "seen": { 
/**
 * The warning's id.
 */
action: string, } } | { "rename": { 
/**
 * The screen's own reference, repeated in the answer.
 */
reference: number, 
/**
 * What to call them now.
 */
who: Introduction, } } | { "lock": { 
/**
 * Whether to lock it.
 */
locked: boolean, } } | { "wish": import("@hushfire/engine/board").Wish } | { "say": { 
/**
 * The screen's own reference, repeated in the answer.
 */
reference: number, 
/**
 * Where.
 */
channel: Channel, 
/**
 * What they say. At most [`MOST_WORDS`] characters.
 */
words: Words, 
/**
 * The role they claim, if they claim one. It needs no words.
 */
claim?: string, 
/**
 * Who it's to, for a whisper.
 */
to?: SeatId, } } | { "keep": { 
/**
 * The screen's own reference, repeated in the answer.
 */
reference: number, 
/**
 * Which page.
 */
page: WillPage, 
/**
 * What it says. At most [`MOST_WORDS`] characters.
 */
words: Words, } } | { "edit": { 
/**
 * The screen's own reference, repeated in the answer.
 */
reference: number, 
/**
 * The message's id.
 */
message: string, 
/**
 * What it says now. At most [`MOST_WORDS`] characters.
 */
words: Words, } } | { "react": { 
/**
 * The message's id.
 */
message: string, 
/**
 * Which.
 */
reaction: Reaction, 
/**
 * Whether to mark it.
 */
on: boolean, } } | { "talk": { 
/**
 * Who with.
 */
seats: Array<SeatId>, 
/**
 * Whether it's to go on.
 */
on: boolean, } } | { "side": SideAsk } | { "watching": WatchAsk } | { "voice": VoiceAsk } | { "discord": DiscordAsk } | { "unsay": { 
/**
 * The message's id.
 */
message: string, } } | { "earlier": { 
/**
 * The channel.
 */
channel: Channel, 
/**
 * The id of the oldest message they have.
 */
before: string, } } | { "mute": { 
/**
 * Whom.
 */
about: Reported, 
/**
 * Whether to stop them.
 */
muted: boolean, } } | { "set-chat-rules": ChatRules };

/**
 * Why a message wasn't sent.
 */
export type SayRefused = "no-words" | "too-long" | "blocked-word" | "closed" | "muted" | "silenced" | "too-fast" | "too-late" | "slow-mode" | "unavailable";

/**
 * What a message says.
 */
export type Says = { "words": { 
/**
 * As they were written, but for spaces.
 */
words: Words, 
/**
 * The links in them that work here, each as it's written in them. Any other stays plain text.
 */
links: Array<string>, 
/**
 * The role it claims, if it claims one ([ADR 0089](../../../../../docs/adr/0089-claiming-a-role.md)).
 */
claim?: string, } } | { "removed": RemovedBy };

/**
 * A seat at the table. The log refers to seats, never to people
 * ([ADR 0014](../../../docs/adr/0014-seats-and-retention.md)).
 */
export type SeatId = number;

/**
 * What someone does about side rooms. One that can't be done now does nothing.
 */
export type SideAsk = { "start": { 
/**
 * Who.
 */
with: Array<SeatId>, } } | { "ask": { 
/**
 * Who.
 */
seat: SeatId, } } | { "enter": { 
/**
 * Its number.
 */
room: number, } } | { "decline": { 
/**
 * Its number.
 */
room: number, } } | "leave" | { "set-door": { 
/**
 * What to.
 */
door: Door, } } | { "answer": { 
/**
 * Who.
 */
seat: SeatId, 
/**
 * What.
 */
answer: KnockAnswer, } } | { "refuse": { 
/**
 * Who.
 */
seat: SeatId, 
/**
 * Whether they're turned down from now on.
 */
on: boolean, } } | "call-back" | { "send-back": { 
/**
 * Who.
 */
seat: SeatId, } } | { "ask-into": { 
/**
 * Its number.
 */
room: number, 
/**
 * Who.
 */
seat: SeatId, } } | { "close": { 
/**
 * Its number, or nothing for all of them.
 */
room?: number, } };

/**
 * A side room, as someone sees it.
 */
export type SideRoom = { 
/**
 * Its number. No two in a game have the same one.
 */
number: number, 
/**
 * Who's in it, whoever has been there longest first. They can change the door.
 */
seats: Array<SeatId>, 
/**
 * How others get in.
 */
door: Door, 
/**
 * Whether its time is nearly up. Only those in it are told.
 */
ending?: boolean, 
/**
 * How they stand with it, if they've anything to do with it.
 */
you?: Standing, 
/**
 * Who's been asked in and hasn't answered. Only those in it are told.
 */
asked?: Array<SeatId>, 
/**
 * Who's knocking, whoever knocked first first. Only those in it are told.
 */
knocks?: Array<Knock>, };

/**
 * The side rooms, as someone sees them.
 */
export type SideRooms = { 
/**
 * Who else they could ask into one now. It's empty if they can't be in one themself.
 */
others: Array<SeatId>, 
/**
 * Every one there is, in the order they were started.
 */
rooms: Array<SideRoom>, 
/**
 * Which players could go into one now, for the Narrator while there is one.
 */
free?: Array<SeatId>, 
/**
 * Whether everyone has been called back, and goes in a moment.
 */
closing?: boolean, 
/**
 * What limits them, if anything does.
 */
limits?: PrivateTalk, 
/**
 * How many more talks they can go into today, if that's limited and they play.
 */
left?: number, 
/**
 * Who has talked with whom, latest last, as everyone could see at the time.
 */
talked?: Array<Talked>, 
/**
 * Who they've turned down for the rest of the game. Nobody else is told.
 */
refusing?: Array<SeatId>, };

/**
 * One of Discord's ids. It's only ever digits, so it can go in an address.
 */
export type Snowflake = string;

/**
 * A stretch of someone talking, as another person's app heard it, sent with a report
 * ([ADR 0108](../../../../../docs/adr/0108-who-spoke-when.md)).
 */
export type Spoke = { 
/**
 * Who.
 */
person: PersonId, 
/**
 * How many seconds ago they started.
 */
from: number, 
/**
 * How many seconds ago they stopped.
 */
to: number, };

/**
 * How someone stands with a side room.
 */
export type Standing = "inside" | "asked" | "knocked" | "waiting" | "turned-away";

/**
 * What someone is told when something is done to them or their account: a statement of reasons
 * ([safety.md section 5](../../../../docs/design/safety.md#5-moderation)). It never says who
 * reported them, or which moderator did it.
 */
export type Statement = { 
/**
 * Names it, and lets whoever has it appeal. Nobody can guess it.
 */
action: string, 
/**
 * What was done.
 */
kind: MeasureKind, 
/**
 * Whether it's only in one room, rather than everywhere here.
 */
in_room: boolean, 
/**
 * The space or group it applies in, if it's one.
 */
place: StatementPlace | null, 
/**
 * Which rule it was under.
 */
rule: Category | null, 
/**
 * Why, in the moderator's words.
 */
reason: Words, 
/**
 * The name they were called, if they had to choose another.
 */
called: string | null, 
/**
 * Whether an automatic check brought it to a moderator, such as the name check.
 */
flagged: boolean, 
/**
 * Whether an automatic check did it, and no person.
 */
automatic: boolean, 
/**
 * When.
 */
given: number, 
/**
 * When it ends by itself, if it does.
 */
ends: number | null, 
/**
 * When it was ended early, if it was.
 */
lifted: number | null, 
/**
 * The last moment to appeal, or to appeal again if that's what's next.
 */
appeal_by: number, 
/**
 * Whether they can appeal now.
 */
can_appeal: boolean, 
/**
 * The appeals made, the first first. There's a second only against a ban from a space.
 */
appeals: Array<AppealView>, };

/**
 * Where something was done, as whoever it was done to is told.
 */
export type StatementPlace = { 
/**
 * What it's called, or nothing if it has been deleted.
 */
name: string | null, 
/**
 * Whether it's a group.
 */
group: boolean, };

/**
 * A side room that people talked in, once it's over.
 */
export type Talked = { 
/**
 * The day, if the game counts them.
 */
day?: number, 
/**
 * Everyone who was in it with someone else, whoever came first first.
 */
seats: Array<SeatId>, 
/**
 * How long there were at least two of them.
 */
seconds: number, };

/**
 * Why someone's thanks weren't kept.
 */
export type ThankRefused = "guest" | "no-account" | "not-now" | "unavailable";

/**
 * How someone watching is shown the whole truth.
 */
export type Truth = "delayed" | "live";

/**
 * The room's voice, as someone in the room is told.
 */
export type Voice = { 
/**
 * Everyone in it. Where they are, or whether they're talking to anyone, isn't said.
 */
people: Array<VoicePerson>, 
/**
 * What their own app does, if they're in it.
 */
route?: VoiceRoute, 
/**
 * The rules for it.
 */
rules: VoiceRules, 
/**
 * Everyone's cameras, if the safety settings allow them here.
 */
cameras?: Cameras, 
/**
 * Where the setup being played has them off or pauses them, if it says.
 */
setup?: CameraUse, 
/**
 * What they may do in it themself.
 */
may: VoiceMay, 
/**
 * Whom the Narrator has limited. Only whoever runs the game is told.
 */
limits?: Array<VoiceLimit>, 
/**
 * Who makes captions.
 */
captions?: Captions, };

/**
 * What someone asks of the room's voice.
 */
export type VoiceAsk = "join" | "leave" | { "go": { 
/**
 * Which channel, or none for the square.
 */
to?: Channel, } } | { "let": { 
/**
 * Whom.
 */
about: Reported, 
/**
 * What they may do.
 */
may: VoiceMay, } } | { "camera": { 
/**
 * Whether it's on.
 */
on: boolean, } } | { "sign": { 
/**
 * Who.
 */
about: Reported, 
/**
 * Whether they may.
 */
on: boolean, } } | { "set-rules": VoiceRules } | { "captions": CaptionAsk };

/**
 * Someone who may not do everything in voice.
 */
export type VoiceLimit = { 
/**
 * Who.
 */
person: PersonId, 
/**
 * What they're called.
 */
name: string, 
/**
 * What they may do.
 */
may: VoiceMay, };

/**
 * What someone may do in voice.
 */
export type VoiceMay = "talk" | "listen" | "nothing";

/**
 * What lets one app into the room's voice, for a minute. After that the voice server keeps it up to date.
 */
export type VoicePass = { 
/**
 * Where the voice server is.
 */
url: string, 
/**
 * What it asks for.
 */
token: string, };

/**
 * Someone in voice.
 */
export type VoicePerson = { 
/**
 * Their number in the room, which the voice server knows them by.
 */
id: PersonId, 
/**
 * What they're called.
 */
name: string, 
/**
 * The seat they hold, if they do.
 */
seat?: SeatId, };

/**
 * Why someone can't come into voice.
 */
export type VoiceRefused = "not-here" | "not-allowed" | "new-account" | "taken-away";

/**
 * What one person's app does with voice.
 */
export type VoiceRoute = { 
/**
 * Where their microphone goes.
 */
mic: Mic, 
/**
 * Who may have their track for the square.
 */
square: Array<PersonId>, 
/**
 * Who may have their private track.
 */
private: Array<PersonId>, 
/**
 * Whose tracks for the square they listen to.
 */
from_square: Array<PersonId>, 
/**
 * Whose private tracks they listen to.
 */
from_private: Array<PersonId>, 
/**
 * Who may have their camera's picture, if it sends now.
 */
camera?: Film, 
/**
 * Whose cameras they see.
 */
from_cameras?: Array<PersonId>, 
/**
 * The channel they're talking in, if it isn't the square.
 */
channel?: Channel, 
/**
 * Whether that channel is only for writing, so nobody talks aloud in it. It isn't said why.
 */
text_only?: boolean, };

/**
 * The rules someone has chosen for a room's voice. Everyone in it is told.
 */
export type VoiceRules = { 
/**
 * Whether everyone holds a button or a key to talk. Each person's own app does it.
 */
hold: boolean, 
/**
 * Whether people can have their cameras on in the square, where the safety settings let them.
 */
cameras: boolean, 
/**
 * Whether people in a side room can see each other, where the safety settings let them. The square doesn't see them
 * meanwhile ([ADR 0164](../../../../../docs/adr/0164-cameras-in-side-rooms.md)).
 */
side_cameras?: boolean, };

/**
 * How waiting to play is going.
 */
export type WaitingToPlay = { 
/**
 * The game, by its id.
 */
game: string, 
/**
 * Whom it's among.
 */
audience: Audience, 
/**
 * The language, without where it's spoken.
 */
language: string, 
/**
 * How many there are so far, them included.
 */
people: number, 
/**
 * The fewest the game takes.
 */
least: number, 
/**
 * Whether they've been put together, so they can go to the room.
 */
ready: boolean, 
/**
 * The room, once one of them has gone to it.
 */
room: string | null, };

/**
 * What someone asks about watching a room. Whoever leads it asks all but the last three.
 */
export type WatchAsk = "open" | "close" | { "remove": { 
/**
 * Whom.
 */
person: PersonId, } } | { "set-rules": WatchRules } | { "show": { 
/**
 * Whom.
 */
person: PersonId, 
/**
 * How, or nothing to stop.
 */
truth: Truth | null, } } | { "follow": { 
/**
 * The player's seat, or nothing to go back.
 */
seat: SeatId | null, } } | { "let": { 
/**
 * Whom.
 */
person: PersonId, 
/**
 * Whether they may.
 */
may: boolean, } } | { "mark": Marks };

/**
 * Who watches a room, and from where, for whoever runs it.
 */
export type WatchDesk = { 
/**
 * The end of the link to watch from.
 */
link: string, 
/**
 * Everyone who's come to watch and not left, connected or not.
 */
people: Array<LobbyPerson>, 
/**
 * Those of them who are shown more than the table.
 */
shown?: Array<Watcher>, 
/**
 * Whom the truth couldn't be shown to on a delay when that was last asked, because the game can't be broadcast.
 */
refused?: PersonId, };

/**
 * How people watching can see more than the table. A game starts with none of it.
 */
export type WatchRules = { 
/**
 * Whether they can ask a player to let them see what that player sees.
 */
follow: boolean, 
/**
 * Whether they see it as it happens, instead of after the delay.
 */
live: boolean, 
/**
 * How long the delay is, in minutes.
 */
minutes: number, };

/**
 * Someone watching who's shown more than the table.
 */
export type Watcher = { 
/**
 * Who.
 */
person: PersonId, 
/**
 * What they're shown.
 */
watches: Watches, };

/**
 * What someone watching is shown besides the table.
 */
export type Watches = { "follows": SeatId } | { "truth": Truth };

/**
 * A room that people can watch, as someone in it is told.
 */
export type Watching = { 
/**
 * How many are watching now.
 */
count: number, 
/**
 * Whether they're one of them.
 */
you?: boolean, 
/**
 * Whether they may put the game on a stream through the overlays. It's said only to someone watching, as `you` is.
 */
streams?: boolean, 
/**
 * How those watching can see more than the table, or nothing where they never can.
 */
rules?: WatchRules, 
/**
 * Whether anyone watching is shown the whole truth. Everyone is told, but not who.
 */
truth?: boolean, 
/**
 * What they're shown besides the table, if they're watching.
 */
shown?: Watches, 
/**
 * What they point out, if they're watching. Nobody else is told.
 */
marks?: Marks, 
/**
 * Whose answer they're waiting for, if they've asked to follow someone.
 */
asked?: SeatId, 
/**
 * Who has asked to see what they see.
 */
asks?: Array<LobbyPerson>, 
/**
 * Who sees what they see.
 */
followers?: Array<LobbyPerson>, 
/**
 * What only whoever runs the room is told.
 */
desk?: WatchDesk, };

/**
 * A point in the game.
 */
export type When = { 
/**
 * The phase.
 */
phase: PhaseId, 
/**
 * Which one it was, from 1. Missing if the game only had one.
 */
number?: number, };

/**
 * One of the two Narrators in a game where players choose which to ask.
 */
export type WhichNarrator = "narrator-1" | "narrator-2";

/**
 * Something a player writes to be read once someone's dead
 * ([ADR 0186](../../../../../docs/adr/0186-wills-and-deafening.md)).
 */
export type WillPage = "will" | "note" | "forgery";

/**
 * What someone wrote. Its `Debug` hides it, so it can't reach the server's logs.
 */
export type Words = string;

/**
 * Who wrote a message.
 */
export type Writer = { 
/**
 * Their number.
 */
person: PersonId, 
/**
 * What they're called now, or nothing if they've left.
 */
name?: string, 
/**
 * The seat they had when they wrote it, if they had one.
 */
seat?: SeatId, 
/**
 * Whether they ran the game when they wrote it.
 */
narrator?: boolean, };
