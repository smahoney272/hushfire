// Generated from the Rust types by crates/hushfire-server/examples/typescript.rs. Don't edit.

/**
 * What someone said to a game's question.
 */
export type Answered = { 
/**
 * The question, as they saw it.
 */
question: string, 
/**
 * Their answer.
 */
answer: string, };

/**
 * Who a room is for. Every room has one, chosen when it's opened, and it never changes, so
 * nobody is ever sent out of a room in a way that would show their age.
 */
export type Audience = "mixed" | "adults-only" | "teens-only";

/**
 * What someone who had a seat in a game did.
 */
export type Became = "came" | "gave-up" | "absent";

/**
 * A search's calendar link, when it's made. The server can't show it again.
 */
export type CalendarLink = { 
/**
 * Where it is on this instance.
 */
path: string, };

/**
 * Something that makes a game easier to play for someone.
 */
export type Comfort = "text-only" | "captions" | "no-video" | "extra-time" | "screen-reader" | "step-free";

/**
 * What a game costs. Nobody pays here: whoever runs it takes the money on a page of their own.
 */
export type Cost = { 
/**
 * How much, in their own words, such as `£4`.
 */
price: string, 
/**
 * Where to pay, as an address that starts with `https://`.
 */
page: string, };

/**
 * Some of the listings someone can see, in the order they asked for.
 */
export type Directory = { 
/**
 * Them.
 */
listings: Array<Found>, 
/**
 * What to ask for the ones after these with, unless that's all of them.
 */
next: string | null, };

/**
 * Whom a game suits.
 */
export type Experience = "any" | "new" | "played";

/**
 * `POST /api/listings/{listing}/featured`: whether the space or group a listed game is in features it.
 */
export type Features = { 
/**
 * Whether it does.
 */
on: boolean, };

/**
 * Something someone follows, as only they see it.
 */
export type Follow = { 
/**
 * Its id.
 */
id: string, 
/**
 * The space.
 */
space: string, 
/**
 * What the person is called there, if it's only their games.
 */
person: string | null, };

/**
 * What someone can follow at a listed game.
 */
export type FollowWhat = "person" | "space";

/**
 * `POST /api/listings/{listing}/follow`: follows one of those, or stops.
 */
export type Following = { 
/**
 * Which.
 */
what: FollowWhat, 
/**
 * Whether they follow it from now on.
 */
on: boolean, };

/**
 * A listing that was found.
 */
export type Found = { 
/**
 * It.
 */
listing: ListingView, 
/**
 * Why it's where it is. Empty if nothing puts it nearer the top, or they're in order of when they start.
 */
why: Array<Reason>, };

/**
 * A link on a host's page.
 */
export type HostLink = { 
/**
 * Where it goes.
 */
url: string, 
/**
 * Whether it can be followed from here. Where people under 18 can be, only links to sites the instance lists can, unless
 * its settings let them all.
 */
opens: boolean, };

/**
 * `GET /api/listings/{listing}/host`: whoever runs a listed game, in its space.
 */
export type HostView = { 
/**
 * What they're called there.
 */
name: string, 
/**
 * The space.
 */
space: string, 
/**
 * Whether it's whoever's looking.
 */
mine: boolean, 
/**
 * Whether the space trusts them to run its games.
 */
trusted: boolean, 
/**
 * What people have thanked them for, as it's shown on their games.
 */
kudos: Array<KudosCount>, 
/**
 * What they wrote.
 */
about: string, 
/**
 * Their links.
 */
links: Array<HostLink>, 
/**
 * The games they list there that whoever's looking may see, the soonest first.
 */
games: Array<ListingView>, };

/**
 * What someone who runs games in a space writes about themselves there.
 */
export type HostWords = { 
/**
 * About them, and the games they run.
 */
about: string, 
/**
 * Where else to find them, such as a stream. Each is a whole `https` address.
 */
links: Array<string>, };

/**
 * Who can be invited to a listed game, for whoever runs it.
 */
export type Invitations = { 
/**
 * The members of the space who haven't asked for a seat or been asked, by name.
 */
people: Array<Invitee>, 
/**
 * The secret in the game's link, if it has one.
 */
invite: string | null, };

/**
 * A member of a space who can be invited to a game there.
 */
export type Invitee = { 
/**
 * Which member they are, in this space alone.
 */
id: string, 
/**
 * What they're called there.
 */
name: string, };

/**
 * Inviting a member of the space to a listed game.
 */
export type InvitingTo = { 
/**
 * Which member.
 */
member: string, };

/**
 * `POST /api/spaces/{space}/templates`: keeping one, or sharing it in the space.
 */
export type KeepingTemplate = { 
/**
 * What to call it.
 */
name: string, 
/**
 * What a listing made from it says.
 */
says: Saying, 
/**
 * How many weeks apart that's played, if it repeats.
 */
weeks: number | null, 
/**
 * Who can start from it.
 */
keeps: Keeps, };

/**
 * Who can start a listing from a template.
 */
export type Keeps = "mine" | "space" | "everyone";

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
 * `POST /api/spaces/{space}/late-hours`: when it's late to give up a seat in a game listed there.
 */
export type LateHours = { 
/**
 * How many hours before the start: 2, 6, 12, 24 or 48.
 */
hours: number, };

/**
 * Making or stopping the link to a listed game.
 */
export type LinkTo = { 
/**
 * Whether there's to be a new link, or none.
 */
open: boolean, };

/**
 * A listing that was made.
 */
export type Listed = { 
/**
 * Its id.
 */
id: string, };

/**
 * Listing a game, or changing what one says.
 */
export type Listing = { 
/**
 * When it starts, in seconds since 1970.
 */
starts_at: number, 
/**
 * What it says.
 */
says: Saying, 
/**
 * Where people meet, if they meet in person. Only those who have a seat or stand by are shown it.
 */
address?: string, 
/**
 * How it repeats, if it does. It's only for a new one.
 */
repeats?: Repeats, 
/**
 * Whether the sessions after it change too, when it's one that repeats.
 */
later?: boolean, 
/**
 * The template it was filled in from, if it was. It's only for a new one, and only whoever lists it learns from it.
 */
template?: string, };

/**
 * A listing, as someone it's for sees it. They may not be in its space, so it has no ids of people or places.
 */
export type ListingView = { 
/**
 * Its id.
 */
id: string, 
/**
 * When it starts, in seconds since 1970.
 */
starts_at: number, 
/**
 * What it says.
 */
says: Saying, 
/**
 * Whether the address to pay at works as a link for whoever's looking. Otherwise it's only shown.
 */
page_opens: boolean, 
/**
 * The same for the address it's streamed at.
 */
stream_opens: boolean, 
/**
 * Whether it's being streamed about now, by when it started and how long it was to last.
 */
live: boolean, 
/**
 * Whether the space or group it's in features it.
 */
featured: boolean, 
/**
 * Whether whoever's looking can change that.
 */
features: boolean, 
/**
 * What whoever runs it is called in the space.
 */
by: string, 
/**
 * What people have thanked them for, as round numbers.
 */
kudos: Array<KudosCount>, 
/**
 * Whether the space says that it trusts them to run its games.
 */
trusted: boolean, 
/**
 * What whoever's looking follows here. Nobody else is told.
 */
follows: Array<FollowWhat>, 
/**
 * The space.
 */
space: string, 
/**
 * The group in it, unless only the people in that know it's there.
 */
group: string | null, 
/**
 * Who it's for.
 */
audience: Audience, 
/**
 * Whether it's theirs, to change or take down.
 */
mine: boolean, 
/**
 * How many seats are free, with nobody in line for them.
 */
free: number, 
/**
 * How many people wait for one.
 */
waiting: number, 
/**
 * How many of those in line stand by.
 */
standby: number, 
/**
 * How it takes whoever's looking: at once, or by asking. It's one of those two.
 */
way: Taking, 
/**
 * Their own seat, if they have one, asked or wait.
 */
seat: SeatState | null, 
/**
 * Where they are on the waitlist, from 1, if they're on it.
 */
turn: number | null, 
/**
 * How long the seat they're offered is kept for them, in seconds since 1970.
 */
until: number | null, 
/**
 * Whether they stand by.
 */
stands_by: boolean, 
/**
 * Whether they've said they're still coming, if they have a seat and are being asked.
 */
still_coming: boolean | null, 
/**
 * When their seat goes to someone else if they don't say so, in seconds since 1970. It's there only while they're
 * asked and haven't answered.
 */
answer_by: number | null, 
/**
 * Whether giving up their seat now would go on their record.
 */
late_to_leave: boolean, 
/**
 * How many hours before the start that begins.
 */
late_hours: number, 
/**
 * How many weeks apart it's played, if it repeats.
 */
weeks: number | null, 
/**
 * Whether whoever's looking is a regular, who's kept a seat in each session.
 */
regular: boolean, 
/**
 * What they asked to be called there.
 */
called: string | null, 
/**
 * The game's room, once it's open, if they play or stand by.
 */
room: string | null, 
/**
 * Where people meet, if they play or stand by and it's in person.
 */
address: string | null, };

/**
 * Whether a space's games can be listed.
 */
export type ListsGames = { 
/**
 * Whether they can.
 */
on: boolean, };

/**
 * `GET /api/news/choices`: what they chose, and where it goes.
 */
export type NewsByEmail = { 
/**
 * Whether the instance can send email at all.
 */
sends: boolean, 
/**
 * Their address, if they have one.
 */
address: string | null, 
/**
 * Whether they sign in with Discord, so its bot could write to them. Nothing, if the instance has no bot.
 */
discord: boolean | null, 
/**
 * Whether Discord has stopped the bot writing to them since they chose that.
 */
refused: boolean, 
/**
 * What they chose.
 */
choices: NewsChoices, };

/**
 * `POST /api/news/choices`: what someone wants to hear of when they aren't here, and when.
 */
export type NewsChoices = { 
/**
 * How soon for each kind of thing.
 */
paces: Paces, 
/**
 * When to send nothing, if ever.
 */
quiet: QuietHours | null, 
/**
 * Their time zone, such as `Europe/London`. One the server doesn't know becomes `UTC`.
 */
zone: string, 
/**
 * Where to send it.
 */
way: NewsWay, };

/**
 * One thing that happened. It's gone once it's no longer true.
 */
export type NewsItem = { 
/**
 * Another one if the same happens again.
 */
id: string, 
/**
 * What happened.
 */
kind: NewsKind, 
/**
 * When.
 */
at: number, 
/**
 * Whether they've seen it.
 */
seen: boolean, 
/**
 * The game, unless it was taken down.
 */
game: ListingView | null, 
/**
 * What a space's moderators and a member wrote to each other, if it's news of that.
 */
thread: string | null, 
/**
 * What a game that was taken down was called, whom news of a friend is about, or the space or member who wrote.
 */
title: string | null, 
/**
 * When a game that was taken down was to start.
 */
starts_at: number | null, 
/**
 * How many people are asking for a seat in a game they run.
 */
asking: number, };

/**
 * What happened.
 */
export type NewsKind = "offered" | "invited" | "accepted" | "waitlisted" | "refused" | "missed" | "asked" | "check" | "soon" | "moved" | "removed" | "listed" | "found" | "befriend" | "befriended" | "messaged" | "team-wrote" | "team-answered";

/**
 * Where someone's news goes when they aren't in the app.
 */
export type NewsWay = "email" | "discord";

/**
 * Which listings come first.
 */
export type Order = "fit" | "soonest";

/**
 * `GET /api/spaces/{space}/host`: that, for whoever wrote it.
 */
export type OwnHostWords = { 
/**
 * What they wrote.
 */
words: HostWords, 
/**
 * Whether a moderator hid it. It's shown again once they change it.
 */
hidden: boolean, };

/**
 * Someone's own record. Nobody else is shown its games.
 */
export type OwnRecord = { 
/**
 * What whoever runs a game they take a seat in is shown.
 */
record: Record, 
/**
 * Each game it's made of, the latest first.
 */
games: Array<RecordedGame>, };

/**
 * How soon someone hears of something by email.
 */
export type Pace = "at-once" | "daily" | "never";

/**
 * How soon someone hears of each kind of thing by email.
 */
export type Paces = { 
/**
 * A seat came free for them, or they ran out of time to take or keep one.
 */
seats: Pace, 
/**
 * What became of a seat they asked for.
 */
answers: Pace, 
/**
 * Someone invited them.
 */
invitations: Pace, 
/**
 * Someone asked for a seat in a game they run.
 */
asking: Pace, 
/**
 * Their game is within a day, or within the hour.
 */
reminders: Pace, 
/**
 * Their game moved or was taken down.
 */
changes: Pace, 
/**
 * A new game from someone or somewhere they follow, or that a saved search finds.
 */
games: Pace, 
/**
 * Someone asks to be friends, or says yes.
 */
friends: Pace, 
/**
 * Someone wrote to them.
 */
messages: Pace, };

/**
 * How many listed games someone has come to in the last six months, as a band and never as a count.
 */
export type Practice = "new" | "some" | "experienced";

/**
 * The hours in which nothing is sent, by their own clock.
 */
export type QuietHours = { 
/**
 * The hour they start at, from 0 to 23.
 */
from: number, 
/**
 * The hour they end at. It can be the next day.
 */
until: number, };

/**
 * Something that puts a listing nearer the top. These are all there are, and nothing about whoever's looking is
 * among them but what they sent.
 */
export type Reason = "seats" | "language" | "day" | "week" | "hour";

/**
 * Whether someone came to the listed games they had a seat in, over the last six months.
 */
export type Record = { 
/**
 * How many they came to.
 */
experience: Practice, 
/**
 * How many times they gave up a seat in the last day before the start.
 */
gave_up: number, 
/**
 * How many times they didn't come.
 */
absent: number, };

/**
 * A game on someone's record.
 */
export type RecordedGame = { 
/**
 * Which game it was.
 */
game: string, 
/**
 * When it started, in seconds since 1970.
 */
starts_at: number, 
/**
 * What they did.
 */
became: Became, };

/**
 * Someone who's kept a seat in each session, as whoever runs the games sees them.
 */
export type Regular = { 
/**
 * Which regular. It isn't the account's id, and says nothing about them.
 */
id: string, 
/**
 * What they asked to be called.
 */
called: string, };

/**
 * How a listed game repeats.
 */
export type Repeats = { 
/**
 * How many weeks apart, from 1 to 4.
 */
weeks: number, 
/**
 * The time zone whose clock it keeps to, such as `Europe/London`. One the server doesn't know becomes `UTC`.
 */
zone: string, };

/**
 * A search someone saved, as only they see it.
 */
export type SavedSearch = { 
/**
 * Its id.
 */
id: string, 
/**
 * What they call it.
 */
name: string, 
/**
 * What they want.
 */
wanted: Wanted, 
/**
 * How many games have been listed since they last looked, up to 50.
 */
new: number, 
/**
 * Whether it has a calendar link.
 */
linked: boolean, 
/**
 * Whether new games it finds are in their news.
 */
tells: boolean, };

/**
 * Saving a search.
 */
export type Saving = { 
/**
 * What to call it.
 */
name: string, 
/**
 * What they want. Times in seconds are left out, since they're soon over.
 */
wanted: Wanted, 
/**
 * How far ahead of UTC their clock is, in minutes.
 */
utc_offset: number, };

/**
 * What whoever runs a game says about it.
 */
export type Saying = { 
/**
 * What it's called.
 */
title: string, 
/**
 * What to expect, in a few sentences.
 */
about: string, 
/**
 * The town or part of a city it's played in, if people meet in person. Never the address, which only whoever's
 * playing is to know.
 */
area?: string, 
/**
 * What it costs, if it isn't free to play.
 */
cost?: Cost, 
/**
 * Where people can watch it as it's played, as an address that starts with `https://`, if it's streamed.
 */
stream?: string, 
/**
 * The game, by its id.
 */
game: string, 
/**
 * About how long it lasts, in minutes.
 */
minutes: number, 
/**
 * How many can play, besides whoever runs it.
 */
seats: number, 
/**
 * Whether it has a Narrator. Without one the rules run it.
 */
narrated: boolean, 
/**
 * How people talk.
 */
talking: Talking, 
/**
 * Whom it suits.
 */
experience: Experience, 
/**
 * How it takes players.
 */
taking: Taking, 
/**
 * The language it's played in, as a tag such as `en` or `pt-BR`.
 */
language: string, 
/**
 * What makes it easier to play.
 */
comforts: Array<Comfort>, 
/**
 * What it asks whoever wants a seat. Nobody has to answer.
 */
questions: Array<string>, 
/**
 * How many of those waiting can stand by: come at the start, in case someone who has a seat doesn't.
 */
standby: number, 
/**
 * Whether someone with a seat can still come once it has started.
 */
late: boolean, 
/**
 * Whether the seat of someone who doesn't say they're still coming goes to someone else.
 */
lets_go: boolean, };

/**
 * Looking for a game.
 */
export type Search = { 
/**
 * What they want.
 */
wanted: Wanted, 
/**
 * Which to put first.
 */
order: Order, 
/**
 * The language they're using the app in.
 */
language: string, 
/**
 * How far ahead of UTC their clock is, in minutes.
 */
utc_offset: number, 
/**
 * What an answer gave to ask for the ones after it with.
 */
after: string | null, };

/**
 * `POST /api/searches/{search}/tells`: whether new games a search finds are in their news.
 */
export type SearchTells = { 
/**
 * Whether they are.
 */
on: boolean, };

/**
 * What became of someone's seat in a listed game.
 */
export type SeatState = "asked" | "playing" | "refused" | "waiting" | "offered" | "missed" | "invited" | "declined";

/**
 * Someone who has a seat, waits for one or asked for one, as whoever runs the game sees them.
 */
export type SeatView = { 
/**
 * The seat's id. It isn't theirs, and says nothing about them.
 */
id: string, 
/**
 * What to call them.
 */
called: string, 
/**
 * What they wrote.
 */
note: string, 
/**
 * What they said to its questions.
 */
answers: Array<Answered>, 
/**
 * Whether they have it, wait for one or asked for it.
 */
state: SeatState, 
/**
 * Whether they stand by.
 */
standby: boolean, 
/**
 * Whether they're a regular, if it repeats.
 */
regular: boolean, 
/**
 * Whether they've said they're still coming, if they have a seat and are being asked.
 */
still_coming: boolean | null, 
/**
 * Whether they came, if they have a seat and the game has started.
 */
turnout: Turnout | null, 
/**
 * Whether they've come to other games, unless they're only invited.
 */
record: Record | null, 
/**
 * How long the one they're offered is kept for them, in seconds since 1970.
 */
until: number | null, };

/**
 * `POST /api/news/seen`: someone has seen these.
 */
export type SeenNews = { 
/**
 * Which.
 */
ids: string[], };

/**
 * `GET /api/series`: a game someone runs that repeats.
 */
export type SeriesView = { 
/**
 * Its id.
 */
id: string, 
/**
 * What its next session is called.
 */
title: string, 
/**
 * The language that's in.
 */
language: string, 
/**
 * The space.
 */
space: string, 
/**
 * How many weeks apart.
 */
weeks: number, 
/**
 * Its sessions that are listed now, the soonest first.
 */
listings: Array<string>, 
/**
 * When the soonest starts, in seconds since 1970.
 */
next: number | null, 
/**
 * Who's kept a seat in each of its sessions.
 */
regulars: Array<Regular>, 
/**
 * Why the next one couldn't be listed, if it couldn't.
 */
stuck: SpaceRefused | null, 
/**
 * Whether a moderator hid one of them, so no more are listed.
 */
hidden: boolean, };

/**
 * Why something about a space or a group wasn't done.
 */
export type SpaceRefused = "signed-out" | "wrong-origin" | "not-found" | "not-in-space" | "not-allowed" | "kept-out" | "banned-here" | "banned" | "bad-name" | "name-blocked" | "impersonates" | "bad-days" | "name-taken" | "name-changed" | "under-18" | "too-many-spaces" | "operators-only" | "bad-audience" | "not-a-member" | "last-owner" | "full" | "too-many-groups" | "no-such-role" | "too-many-roles" | "role-name-taken" | "held-by-minor" | "follows-discord" | "not-vetted" | "needs-role" | "pack-changed" | "pack-too-large" | "bad-setup" | "setup-name-taken" | "too-many-setups" | "lists-no-games" | "bad-listing" | "bad-host-words" | "bad-game-note" | "bad-hours" | "too-many-listings" | "new-to-listing" | "in-person-for-adults" | "bad-area" | "no-paid-games" | "not-for-sale" | "bad-cost" | "no-streams" | "bad-stream" | "stream-set" | "too-many-featured" | "bad-member-note" | "too-many-notes" | "price-set" | "discord-refused" | "discord-closed" | "has-seat" | "no-free-seat" | "already-asked" | "offer-over" | "no-standby" | "too-many-templates" | "too-many-leagues" | "too-many-regulars" | "too-many-seats" | "new-to-seats" | "seats-taken" | "bad-note" | "note-blocked" | "bad-address" | "bad-search" | "too-many-searches" | "too-many-follows" | "cant-befriend" | "too-many-friends" | "asked-too-many" | "new-account" | "too-many" | "unavailable";

/**
 * Whether they have the seat, wait for one or have asked for it.
 */
export type Taken = { 
/**
 * Which.
 */
seat: SeatState, };

/**
 * How a listing takes players.
 */
export type Taking = "instant" | "request" | "members" | "invited";

/**
 * Taking a seat, or asking for one.
 */
export type TakingSeat = { 
/**
 * What to call them there.
 */
called: string, 
/**
 * What they'd like whoever runs the game to know. Nobody else is shown it.
 */
note: string, 
/**
 * What they said to its questions, if anything. Nobody else is shown that either.
 */
answers: Array<Answered>, };

/**
 * How people talk in a game.
 */
export type Talking = "voice" | "text" | "either";

/**
 * What someone says in a game they list, kept to start another from.
 */
export type Template = { 
/**
 * Its id.
 */
id: string, 
/**
 * What whoever kept it calls it.
 */
name: string, 
/**
 * What a listing made from it says.
 */
says: Saying, 
/**
 * How many weeks apart that's played, if it repeats.
 */
weeks: number | null, 
/**
 * Who can use it.
 */
keeps: Keeps, 
/**
 * What whoever shared it in the space is called there, if they're still in it. Who published one isn't said.
 */
by: string | null, 
/**
 * Whether whoever's looking kept it.
 */
mine: boolean, 
/**
 * Whether whoever's looking can delete it.
 */
removes: boolean, 
/**
 * Whether a moderator hid it from everyone else.
 */
hidden: boolean, };

/**
 * `GET /api/account/templates`: how the games someone listed from a template went, for them alone.
 */
export type TemplateRan = { 
/**
 * What it's called.
 */
name: string, 
/**
 * The game it's for, by its id.
 */
game: string, 
/**
 * The fingerprint to fetch its words by, unless its pack came with the app.
 */
pack: string | null, 
/**
 * How many games they listed from it that have started.
 */
listed: number, 
/**
 * How many seats those had.
 */
seats: number, 
/**
 * How many of them were taken.
 */
taken: number, 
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
absent: number, 
/**
 * How many games a side won, or nobody did.
 */
decided: number, 
/**
 * Who won those, the most often first.
 */
won: Array<TemplateWon>, };

/**
 * How many games a side won.
 */
export type TemplateWon = { 
/**
 * The side, by its id, or nothing for games nobody won.
 */
side: string | null, 
/**
 * How many.
 */
games: number, };

/**
 * `GET /api/spaces/{space}/templates`: what a listing can be started from there.
 */
export type Templates = { 
/**
 * Whether people can publish theirs here.
 */
publishes: boolean, 
/**
 * Their own, then those shared in the space, by name, then those published for everyone, the last first.
 */
templates: Array<Template>, };

/**
 * Whether someone who has a seat came, once the game has started.
 */
export type Turnout = "here" | "absent" | "excused";

/**
 * Saying whether it counts that someone didn't come.
 */
export type TurnoutCounts = { 
/**
 * Whether it does.
 */
counts: boolean, };

/**
 * What someone wants of a game. A listing has to be everything that's given. It's kept only if
 * they save it.
 */
export type Wanted = { 
/**
 * Words in its title or description, or its game's or place's name. Each can be the start of one.
 */
words: string, 
/**
 * The game, by its id.
 */
game: string | null, 
/**
 * Whether it has to have a free seat.
 */
free: boolean, 
/**
 * Whether it costs something, rather than nothing.
 */
costs: boolean | null, 
/**
 * Whether people meet in person, rather than online.
 */
in_person: boolean | null, 
/**
 * The days it can start on.
 */
when: When | null, 
/**
 * The earliest it can start, in seconds since 1970.
 */
from: number | null, 
/**
 * It has to start before this, in seconds since 1970.
 */
until: number | null, 
/**
 * The longest it can last, in minutes.
 */
minutes: number | null, 
/**
 * Whether it has a Narrator.
 */
narrated: boolean | null, 
/**
 * How they want to talk. A game where people talk as they like is both ways.
 */
talking: Talking | null, 
/**
 * Whether they're new to it. A game for anyone suits everyone.
 */
experience: Experience | null, 
/**
 * How it takes players.
 */
taking: Taking | null, 
/**
 * The language it's played in. Where it's spoken makes no difference.
 */
language: string | null, 
/**
 * What has to make it easier to play.
 */
comforts: Array<Comfort>, 
/**
 * Whom it's for.
 */
audience: Audience | null, };

/**
 * When a game should start, by whole days on someone's own clock.
 */
export type When = "soon" | "today" | "tomorrow" | "week" | "weekend";
