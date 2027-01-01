// Generated from the Rust types by crates/hushfire-games/examples/typescript.rs. Don't edit.

/**
 * The version of the screen format. The older side of a connection updates.
 */
export const SCREEN_FORMAT = 2;

/**
 * Something that helps a player keep track of a game, which a room can be opened without
 * ([ADR 0098](../../../../docs/adr/0098-rooms-without-aids.md)).
 */
export type Aid = "notes" | "claims";

/**
 * An answer to a prompt.
 */
export type Answer = { "seats": Array<SeatId> } | { "options": Array<Name> } | { "yes-no": boolean } | "acknowledge" | { "text": string } | { "written": string } | "pass";

/**
 * A seat that's awake.
 */
export type Awake = { 
/**
 * The seat.
 */
seat: SeatId, 
/**
 * The role it woke for. Missing for a seat woken only so every phone looks the same.
 */
role?: Name, 
/**
 * What it chose. Missing while it hasn't.
 */
chose?: Answer, };

/**
 * One seat's ballot.
 */
export type Ballot = { 
/**
 * Who voted.
 */
seat: SeatId, 
/**
 * How they voted, if it's public.
 */
pick?: Pick, };

/**
 * The night from the Narrator's side.
 */
export type Checklist = { 
/**
 * Tonight's slots, in order.
 */
slots: Array<ChecklistSlot>, 
/**
 * Who is awake in the open slot.
 */
awake: Array<Awake>, 
/**
 * Whether roles choose at the same time where they can, from the next night on. Missing if
 * none of them could.
 */
parallel?: boolean, 
/**
 * What the night does by itself and what it leaves to the Narrator, which they can change.
 */
automation?: NightAutomation, };

/**
 * One of tonight's slots.
 */
export type ChecklistSlot = { 
/**
 * The roles that wake in it.
 */
roles: Array<Name>, 
/**
 * Whether it's for the Narrator to prepare.
 */
planning: boolean, 
/**
 * Where it stands.
 */
state: SlotState, };

/**
 * One option in a list.
 */
export type Choice = { 
/**
 * What an answer calls it.
 */
id: Name, 
/**
 * Its wording.
 */
wording: Text, };

/**
 * A deadline. The authority knows when it ends, and sends that beside the view.
 */
export type Deadline = { 
/**
 * Which deadline.
 */
id: DeadlineId, 
/**
 * Its whole length in seconds, extensions included.
 */
seconds: number, 
/**
 * Whether it's paused, on its own or with the whole game.
 */
paused: boolean, };

/**
 * When a deadline ends.
 */
export type DeadlineEnd = { 
/**
 * Which deadline.
 */
id: DeadlineId, 
/**
 * When it ends, in whole seconds since 1970.
 */
endsAt: number, };

/**
 * A deadline the authority fires, such as `day-timer`.
 */
export type DeadlineId = Name;

/**
 * How everyone learns who died in the night.
 */
export type DeathNews = "told" | "checked" | "by-hand";

/**
 * Who or what chooses between the answers an ability may give.
 */
export type Decider = "narrator" | "random" | "true-when-allowed" | "most-misleading";

/**
 * Who decides for one ability, for the Narrator's screen.
 */
export type Decision = { 
/**
 * The ability.
 */
ability: Name, 
/**
 * The roles that have it, or none for one of the game's own.
 */
roles: Array<Name>, 
/**
 * Who decides now.
 */
by: Decider, 
/**
 * Where that comes from.
 */
from: Layer, 
/**
 * Everyone and everything that could, the usual one first.
 */
choices: Array<Decider>, };

/**
 * Something a player did in secret.
 */
export type Deed = { 
/**
 * When.
 */
when: When, 
/**
 * What, in the module's words.
 */
what: Text, };

/**
 * A value as screens receive it. Numbers are at most 32 bits, so they're exact in JavaScript.
 */
export type Detail = "nothing" | { "yes-no": boolean } | { "number": number } | { "name": Name } | { "seat": SeatId } | { "free-text": string } | { "list": Array<Detail> } | { "map": { [key in Name]: Detail } };

/**
 * Something one player did in secret.
 */
export type DidSeat = { 
/**
 * Who did it.
 */
seat: SeatId, 
/**
 * What, in the module's words.
 */
what: Text, };

/**
 * A kind of fact about a seat or the game, such as `role` or `alive`.
 */
export type Fact = Name;

/**
 * A fact and its value.
 */
export type FactValue = { 
/**
 * Which fact.
 */
fact: Fact, 
/**
 * Its value.
 */
value: Detail, };

/**
 * A message from a screen.
 */
export type FromScreen = { "hello": { 
/**
 * The screen's format version.
 */
format: number, 
/**
 * The last update it has, if it's reconnecting.
 */
have?: Place, } } | { "answer": { 
/**
 * The screen's own reference, repeated in the reply.
 */
reference: number, 
/**
 * The answer.
 */
answer: PromptAnswer, } };

/**
 * Something that happened to a seat.
 */
export type Happened = { 
/**
 * When.
 */
when: When, 
/**
 * What.
 */
what: What, };

/**
 * What the host of a game with no Narrator can do.
 */
export type Host = { 
/**
 * What they can do now.
 */
prompts: Array<Prompt>, };

/**
 * Which layer a phase's timing comes from.
 */
export type Layer = "pack" | "setup" | "game";

/**
 * Who the day's execution would fall on now.
 */
export type Leading = { 
/**
 * The seats with the most votes. More than one is a tie.
 */
seats: Array<SeatId>, 
/**
 * Their votes.
 */
votes: number, };

/**
 * One line of the story log.
 */
export type Line = { 
/**
 * What happened.
 */
text: Text, 
/**
 * For the Narrator: the seats it was told to, when it wasn't public. Worded as they saw it.
 * Empty on every other screen.
 */
to: Array<SeatId>, 
/**
 * For the Narrator: the step it was part of, to go back to. Missing on every other screen, and where there's no going back
 * to it.
 */
step?: number, };

/**
 * Something that happened, and what it changed.
 */
export type Moment = { 
/**
 * When it was.
 */
when?: When, 
/**
 * The table as everyone then saw it, if it had changed. It has no deadlines or pauses.
 */
table?: Table, 
/**
 * What everyone was told.
 */
lines: Array<Line>, 
/**
 * What players were told privately, beside the truth.
 */
told: Array<ToldSeat>, 
/**
 * What players did in secret.
 */
did: Array<DidSeat>, 
/**
 * How every seat really was, if that had changed. Missing until every role has been given out.
 */
truth?: Array<TrueSeat>, };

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
 * The whole truth, for the Narrator.
 */
export type Narrator = { 
/**
 * Every seat's truth, in table order.
 */
seats: Array<NarratorSeat>, 
/**
 * What's happening tonight, while it's night.
 */
night?: Checklist, 
/**
 * Results waiting to be released.
 */
waiting: Array<Waiting>, 
/**
 * Things to check, such as a deal that breaks the setup's rules.
 */
warnings: Array<Text>, 
/**
 * What the Narrator can do now.
 */
prompts: Array<Prompt>, 
/**
 * How each phase whose timer can change is timed.
 */
timers?: Array<PhaseTiming>, 
/**
 * Who decides what each ability tells players, where more than one answer can be allowed.
 */
decisions?: Array<Decision>, 
/**
 * What the Narrator's corrections left to put right at the table, if they made any.
 */
back?: WentBack, };

/**
 * One seat's truth.
 */
export type NarratorSeat = { 
/**
 * The seat.
 */
seat: SeatId, 
/**
 * Its true facts.
 */
facts: Array<FactValue>, 
/**
 * What it appears as to abilities, where that differs.
 */
appears: Array<FactValue>, 
/**
 * Everything it has been told privately, with the truth beside it.
 */
told: Array<ToldTruth>, 
/**
 * How much longer they have to answer, in percent.
 */
extraTime?: number, 
/**
 * Exactly the section that player receives.
 */
you: You, };

/**
 * Where the night is. The shape of a night is public, whoever is awake.
 */
export type Night = { 
/**
 * The night, from 1.
 */
number: number, 
/**
 * The open slot, from 1.
 */
slot: number, 
/**
 * How many slots tonight has.
 */
slots: number, 
/**
 * The roles the slot is for, whether or not anyone holds them.
 */
roles: Array<Name>, 
/**
 * Whether the Narrator is preparing the night, with nobody awake.
 */
planning: boolean, };

/**
 * What a night leaves to the Narrator.
 */
export type NightAutomation = { 
/**
 * Whether each night opens with a step for them to prepare it, from the next night on.
 */
plans: boolean, 
/**
 * How everyone learns who died in the night.
 */
deaths: DeathNews, };

/**
 * What became of an answer.
 */
export type Outcome = "accepted" | { "refused": { 
/**
 * Why, worded by the message `refused-<reason>`. It says nothing the sender couldn't
 * already know.
 */
reason: Name, } };

/**
 * Someone at the table.
 */
export type Person = { 
/**
 * Their seat.
 */
seat: SeatId, 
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
 * Whether they're shown as connected.
 */
connected: boolean, };

/**
 * A phase in a [`PhasePlan`](crate::plan::PhasePlan), such as `night` or `day`.
 */
export type PhaseId = Name;

/**
 * One phase's timing, for the Narrator's screen.
 */
export type PhaseTiming = { 
/**
 * The phase.
 */
phase: PhaseId, 
/**
 * How it's timed now.
 */
timing: Timing, 
/**
 * Where that comes from.
 */
from: Layer, 
/**
 * The shortest limit it can have.
 */
least: number, 
/**
 * The longest.
 */
most: number, 
/**
 * The limit to suggest where there's none.
 */
usual: number, };

/**
 * Something players' phones can be used for.
 */
export type PhoneUse = "roles" | "abilities" | "information" | "voting";

/**
 * What a ballot can be for.
 */
export type Pick = "yes" | "no" | "skip" | { "seat": SeatId };

/**
 * A point on one viewer's own timeline.
 */
export type Place = { 
/**
 * Which telling of the story. It changes when a correction changes lines the viewer had. It's
 * a random value, so it doesn't say how many corrections there were.
 */
edition: number, 
/**
 * How many updates this viewer has had in this edition. It counts only what they could see
 * change.
 */
step: number, };

/**
 * Something a viewer can do.
 */
export type Prompt = { 
/**
 * Its identifier.
 */
id: PromptId, 
/**
 * Its mechanic, such as `vote` or `last-shot`.
 */
label: Name, 
/**
 * What it asks.
 */
wording: Text, 
/**
 * Things to weigh up before answering. Only the Narrator's prompts have any, and they never
 * stop an answer.
 */
hints?: Array<Text>, 
/**
 * What kind of answer it takes.
 */
kind: PromptKind, 
/**
 * The wording for passing, if passing is allowed.
 */
pass?: Text, 
/**
 * The answer as it stands.
 */
current?: Answer, 
/**
 * Whether the answer can still be changed once given.
 */
canChange: boolean, 
/**
 * An answer filled in for the viewer, such as a random draw the Narrator may keep or change.
 * It isn't given until they send it. A screen shows the current answer instead, if there's
 * one.
 */
suggested?: Answer, 
/**
 * Who chooses together, if this isn't one seat's own choice.
 */
together?: Together, 
/**
 * The deadline it's answered by, if it has one.
 */
deadline?: DeadlineId, 
/**
 * Whether the game is waiting for it.
 */
standing: Standing, };

/**
 * An answer to a prompt.
 */
export type PromptAnswer = { 
/**
 * Which prompt.
 */
prompt: PromptId, 
/**
 * The seat the Narrator answers for, to answer a prompt in that seat's section.
 */
forSeat?: SeatId, 
/**
 * The answer.
 */
answer: Answer, };

/**
 * A prompt's identifier, which its answer names.
 *
 * It's built only from what the viewer can already see, such as the night and slot number, and
 * it differs each time something is asked, so a late answer can't count for a later prompt.
 */
export type PromptId = string;

/**
 * The five kinds of prompt.
 */
export type PromptKind = { "choose-seats": { 
/**
 * The seats to pick from.
 */
choices: Array<SeatId>, 
/**
 * The fewest to pick.
 */
least: number, 
/**
 * The most to pick.
 */
most: number, } } | { "choose-options": { 
/**
 * The options to pick from.
 */
choices: Array<Choice>, 
/**
 * The fewest to pick.
 */
least: number, 
/**
 * The most to pick.
 */
most: number, } } | "yes-no" | "acknowledge" | { "write": { 
/**
 * The most characters.
 */
most: number, } };

/**
 * Something that didn't come from the rules alone.
 */
export type PutRight = { 
/**
 * When. Missing before the first phase.
 */
when?: When, 
/**
 * What.
 */
what: Text, };

/**
 * How many players are ready to move on.
 */
export type Readiness = { 
/**
 * How many are ready.
 */
ready: number, 
/**
 * How many it takes.
 */
needed: number, 
/**
 * Who they are, where the game shows it.
 */
seats?: Array<SeatId>, };

/**
 * How the game really went. The same for every viewer.
 */
export type Reveal = { 
/**
 * Every seat the game had: those at the table in its order, then those that left.
 */
seats: Array<RevealedSeat>, 
/**
 * What was put right by hand, in order.
 */
putRight?: Array<PutRight>, };

/**
 * One seat's part in the game.
 */
export type RevealedSeat = { 
/**
 * The seat.
 */
seat: SeatId, 
/**
 * Its role and side at the end.
 */
facts: Array<FactValue>, 
/**
 * What happened to it, in order.
 */
story: Array<Happened>, 
/**
 * What its player did in secret, in order, such as harming a mission.
 */
did?: Array<Deed>, };

/**
 * What the room knows and the engine doesn't. The engine knows only seats.
 */
export type Room = { 
/**
 * Who sits where.
 */
people: Array<Person>, 
/**
 * When each running deadline ends.
 */
deadlines: Array<DeadlineEnd>, 
/**
 * The authority's time now, in whole seconds since 1970, so the screen can correct its clock.
 */
now: number, 
/**
 * The game being played, by its id, such as `werewolf`, so the screen can word it. Left out,
 * it's Folk Werewolf.
 */
game?: string, 
/**
 * The fingerprint its pack is fetched by, unless it comes with the app
 * ([ADR 0099](../../../../docs/adr/0099-storing-packs.md)).
 */
pack?: string, 
/**
 * Which of the room's games it is, so what a screen keeps for one isn't shown in the next. Left out
 * where the room's games aren't told apart.
 */
number?: number, 
/**
 * The rule changes it's played with, by their identifiers in the game's pack.
 */
modifiers?: Array<Name>, 
/**
 * The roles its setup would have that nobody can be dealt, so its role sheet leaves them out
 * ([ADR 0102](../../../../docs/adr/0102-setups-of-your-own.md)).
 */
leftOut?: Array<Name>, 
/**
 * The aids its players do without, so their screens leave them out.
 */
without?: Array<Aid>, };

/**
 * A seat as everyone sees it.
 */
export type Seat = { 
/**
 * The seat.
 */
seat: SeatId, 
/**
 * Whether it's publicly alive. A death counts once it's announced.
 */
alive: boolean, 
/**
 * Short notes, such as "1 vote left".
 */
badges: Array<Text>, 
/**
 * Facts announced about it, such as its role.
 */
revealed: Array<FactValue>, };

/**
 * A seat at the table. The log refers to seats, never to people
 * ([ADR 0014](../../../docs/adr/0014-seats-and-retention.md)).
 */
export type SeatId = number;

/**
 * One side of a connection.
 */
export type Side = "screen" | "authority";

/**
 * Where a slot stands.
 */
export type SlotState = "done" | "open" | "to-come";

/**
 * Whether a prompt holds the game up.
 */
export type Standing = "asked" | "offered";

/**
 * Whether the game is being played.
 */
export type Status = "not-started" | "playing" | "ended";

/**
 * What a fact is about.
 */
export type Subject = "game" | { "seat": SeatId };

/**
 * The public table.
 */
export type Table = { 
/**
 * Whether the game is being played.
 */
status: Status, 
/**
 * The current phase.
 */
phase?: PhaseId, 
/**
 * The day number, from 1.
 */
day?: number, 
/**
 * Where the night is, while it's night.
 */
night?: Night, 
/**
 * Every seat, in table order.
 */
seats: Array<Seat>, 
/**
 * The published role list.
 */
roles: Array<Name>, 
/**
 * The deadlines that are set.
 */
deadlines: Array<Deadline>, 
/**
 * Why the game is paused, while it is: `asked`, or a reason such as `narrator-away`.
 */
paused?: Name, 
/**
 * The vote in progress, or the last one this phase.
 */
vote?: Vote, 
/**
 * Who the day's execution would fall on now, where a game decides that at the end of the day.
 */
leading?: Leading, 
/**
 * How many are ready to move on, where players can end the phase early.
 */
ready?: Readiness, 
/**
 * Counts that mean something when they reach a step, such as missions passed. Everyone sees
 * where each stands.
 */
tracks?: Array<Track>, 
/**
 * The winning team, once there is one.
 */
winner?: Name, };

/**
 * One piece of wording: which message, and its details.
 */
export type Text = { 
/**
 * The message's key.
 */
key: string, 
/**
 * The key to use when nothing is written for `key`. Lets a pack word one case specially.
 */
fallback?: string, 
/**
 * The message's details.
 */
details: { [key in Name]: Detail }, };

/**
 * What happens when a phase's time runs out.
 */
export type TimeUp = "go-on" | "wait";

/**
 * How a phase is timed.
 */
export type Timing = { 
/**
 * How long each wait in it is, or `None` for as long as it takes.
 */
seconds: number | null, 
/**
 * What happens when that runs out.
 */
then: TimeUp, };

/**
 * A message to a screen.
 */
export type ToScreen = { "view": ViewUpdate } | { "room": Room } | { "reply": { 
/**
 * The screen's reference.
 */
reference: number, 
/**
 * What became of it.
 */
outcome: Outcome, } } | { "update": { 
/**
 * Which side must update.
 */
who: Side, } };

/**
 * A choice several seats make together.
 */
export type Together = { 
/**
 * Everyone choosing, the viewer included.
 */
seats: Array<SeatId>, 
/**
 * Who made the choice as it stands.
 */
by?: SeatId, };

/**
 * Something a player was told, as they were told it.
 */
export type Told = { 
/**
 * What it's about.
 */
about: Subject, 
/**
 * Which fact.
 */
fact: Fact, 
/**
 * The value they were given, which may not be true.
 */
value: Detail, };

/**
 * Something one player was told.
 */
export type ToldSeat = { 
/**
 * Who was told.
 */
seat: SeatId, 
/**
 * What, beside the truth.
 */
what: ToldTruth, };

/**
 * Something a seat was told, and whether it was true.
 */
export type ToldTruth = { 
/**
 * What the seat was told.
 */
told: Told, 
/**
 * The true value.
 */
truth: Detail, 
/**
 * Whether what they were told is true.
 */
correct: boolean, 
/**
 * Who or what chose it: `truth`, `appearance`, `facilitator`, `random` or a policy's name.
 */
chosenBy: Name, };

/**
 * How many votes a pick has.
 */
export type Total = { 
/**
 * The pick.
 */
pick: Pick, 
/**
 * Its votes.
 */
votes: number, };

/**
 * Where a public count stands.
 */
export type Track = { 
/**
 * Its name.
 */
name: Name, 
/**
 * Where it stands, from nothing.
 */
at: number, 
/**
 * The numbers that mean something, lowest first. The last is its end. Empty if it has none.
 */
steps: Array<number>, };

/**
 * How a seat really was.
 */
export type TrueSeat = { 
/**
 * The seat.
 */
seat: SeatId, 
/**
 * Whether it was alive, whatever the table had been told.
 */
alive: boolean, 
/**
 * Its role and side.
 */
facts: Array<FactValue>, };

/**
 * Everything one viewer's screen draws, apart from the story log.
 */
export type View = { 
/**
 * What everyone can see. The same for every viewer.
 */
table: Table, 
/**
 * What only this player may know. Players only.
 */
you?: You, 
/**
 * The whole truth. The Narrator only.
 */
narrator?: Narrator, 
/**
 * What the host can do now, in a game with no Narrator. It holds public facts only, so it's the same for every
 * viewer, but only the host's answers are taken.
 */
host?: Host, 
/**
 * How the game really went, once it's over and revealed. The same for every viewer.
 */
reveal?: Reveal, };

/**
 * An update to one viewer's screen.
 */
export type ViewUpdate = { 
/**
 * The format version.
 */
format: number, 
/**
 * Where this puts the viewer.
 */
place: Place, 
/**
 * The whole view.
 */
view: View, 
/**
 * How many story lines come before the ones sent. 0 replaces the whole story.
 */
linesBefore: number, 
/**
 * The story lines from there on.
 */
lines: Array<Line>, 
/**
 * The words of the free text this view and these lines mention, by identifier in decimal.
 * The authority adds them with [`ViewUpdate::add_texts`]. A text that's no longer kept is
 * left out, and the screen says so where it's mentioned.
 */
texts?: { [key in string]: string }, };

/**
 * A vote.
 */
export type Vote = { 
/**
 * Who it's on, if it's on one player.
 */
nominee?: SeatId, 
/**
 * Who nominated them.
 */
by?: SeatId, 
/**
 * Who may vote, in the order they vote in.
 */
voters: Array<SeatId>, 
/**
 * Whose turn it is, when seats vote one at a time.
 */
turn?: SeatId, 
/**
 * Who has voted, and how if that's public.
 */
ballots: Array<Ballot>, 
/**
 * How many public ballots each pick has so far, or the final totals once the vote closes.
 */
totals: Array<Total>, 
/**
 * What passing takes, such as `more-than-half`.
 */
rule: Name, 
/**
 * How many votes that is now, where it's a fixed number.
 */
needed?: number, 
/**
 * Whether it's still open.
 */
open: boolean, };

/**
 * A result waiting to be released.
 */
export type Waiting = { 
/**
 * Who will be told. Missing when everyone will be.
 */
seat?: SeatId, 
/**
 * What they'll be told.
 */
told: Told, 
/**
 * The true value, where it's one seat's result.
 */
truth?: Detail, 
/**
 * When it's released: `slot-end` or `dawn`.
 */
release: Name, };

/**
 * What the Narrator's corrections left to put right.
 */
export type WentBack = { 
/**
 * Which correction was the last, so a screen can tell a new one.
 */
at: number, 
/**
 * How many of the steps it undid could still be put back.
 */
again: number, 
/**
 * What was said that no longer stands, to the table and then to each seat. It gets shorter as the same things are said
 * again.
 */
said: Array<Withdrawn>, };

/**
 * What happened to a seat.
 */
export type What = { "told": ToldTruth } | { "became": FactValue } | { "died": { 
/**
 * When the table was told. Missing if it never was.
 */
announced?: When, } } | "returned";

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
 * Something said that no longer stands.
 */
export type Withdrawn = { 
/**
 * Who was told. Missing when everyone was.
 */
seat?: SeatId, 
/**
 * What, as they saw it.
 */
text: Text, 
/**
 * The correction that undid it.
 */
by: number, };

/**
 * What one player alone may know.
 */
export type You = { 
/**
 * Their seat.
 */
seat: SeatId, 
/**
 * What they've been told privately, in order.
 */
told: Array<Told>, 
/**
 * What they can do now.
 */
prompts: Array<Prompt>, 
/**
 * What the Narrator does by hand rather than on their phone, at a real table. The same for everyone.
 */
byHand?: Array<PhoneUse>, };
