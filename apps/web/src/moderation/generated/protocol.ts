// Generated from the Rust types by crates/hushfire-server/examples/typescript.rs. Don't edit.

/**
 * `POST /api/moderation/cases/{case}/actions`.
 */
export type Acting = { 
/**
 * What to do: one of [`CaseView::measures`].
 */
kind: MeasureKind, 
/**
 * For a ban or a mute, how many days it lasts. Without it a ban is for good, and a mute is refused.
 */
days?: number, 
/**
 * The message to take down: one of [`CaseView::messages`].
 */
message?: string, 
/**
 * Which rule it's under. The case's own, if it's left out.
 */
rule?: Category, 
/**
 * Why. The person it's done to is told this, except for a note.
 */
reason: Words, };

/**
 * Someone who says they're older than their account does. Only the instance's team is shown it, and never the month and
 * year of birth.
 */
export type AgeRequest = { 
/**
 * Their account.
 */
account: string, 
/**
 * The name on their profile, if they have one.
 */
name: string | null, 
/**
 * The band their account has: `13-15`, `16-17` or `18+`.
 */
from: string, 
/**
 * The band they say they're in. It can be the same, for someone who'd leave it sooner.
 */
to: string, 
/**
 * When the account was made, in seconds since 1970.
 */
made: number, 
/**
 * When they asked, in seconds since 1970.
 */
asked: number, };

/**
 * `POST /api/moderation/ages/{account}`.
 */
export type Agreeing = { 
/**
 * Whether they're as old as they say.
 */
agree: boolean, 
/**
 * Why. They're told this.
 */
reason: Words, };

/**
 * `POST /api/moderation/cases/{case}/name`.
 */
export type AllowingName = { 
/**
 * Whether anyone can use the name here from now on, whatever the lists say.
 */
allow: boolean, 
/**
 * Why. Only the team sees this.
 */
reason: Words, };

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
 * An appeal in the queue.
 */
export type AppealRow = { 
/**
 * What it's against, as the person was told it.
 */
statement: Statement, 
/**
 * What they say.
 */
words: Words, 
/**
 * How to reply to them, if they asked for a reply.
 */
contact: Words | null, 
/**
 * When it should be decided by.
 */
due: number, 
/**
 * Whether someone else has to decide it, because whoever asks took the action or decided about it before.
 */
someone_else: boolean, };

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
 * `POST /api/actions/{action}/appeal`.
 */
export type Appealing = { 
/**
 * Why it was wrong. At most [`Words::MOST`] characters.
 */
words: Words, 
/**
 * How to reply to them, if they want a reply.
 */
contact?: Words, };

/**
 * Whom a case can be reported to outside the instance.
 */
export type Authority = "ncmec" | "nca" | "police" | "other";

/**
 * `POST /api/spaces/{space}/bans` and `POST /api/groups/{group}/bans`: bans a member from a place, with no
 * report of them.
 */
export type Banning = { 
/**
 * Which of the space's members.
 */
member: string, 
/**
 * How many days it lasts. Left out, it's for good.
 */
days?: number, 
/**
 * Which rule it's under.
 */
rule: Category, 
/**
 * Why. They're told this.
 */
reason: Words, };

/**
 * A moderator's reason, for anything that needs only that.
 */
export type Because = { 
/**
 * Why. At most [`Because::MOST`] characters.
 */
reason: Words, };

/**
 * `GET /api/account/blocks`: someone the account has blocked. It doesn't say which account they
 * are, which would link them across rooms where they use different names.
 */
export type Block = { 
/**
 * The block's id, to undo it by.
 */
id: string, 
/**
 * What they were called where it was done.
 */
name: string, 
/**
 * When, in seconds since 1970.
 */
made: number, };

/**
 * A space or a group with a queue.
 */
export type CasePlace = { 
/**
 * Its id.
 */
id: string, 
/**
 * What it's called.
 */
name: string, 
/**
 * Whether it's a group.
 */
group: boolean, };

/**
 * A case in the queue. What it says is read one case at a time, because that's logged.
 */
export type CaseRow = { 
/**
 * Its id, which is its first report's.
 */
id: string, 
/**
 * What's wrong, by its most urgent report.
 */
category: Category, 
/**
 * Whether it goes ahead of the rest.
 */
urgent: boolean, 
/**
 * How many reports it has.
 */
reports: number, 
/**
 * When the first was made.
 */
opened: number, 
/**
 * When it should have been looked at by.
 */
due: number, 
/**
 * How far it has got.
 */
status: Status, 
/**
 * Whether whoever asks has claimed it.
 */
mine: boolean, 
/**
 * The space or group whose queue it's in, or nothing for the instance's.
 */
place: CasePlace | null, };

/**
 * `GET /api/moderation/cases/{case}`: everything a moderator needs to decide a case.
 */
export type CaseView = { 
/**
 * As in the queue.
 */
row: CaseRow, 
/**
 * The space or group whoever asks handles it for. Nothing for the instance's team.
 */
acting_for: CasePlace | null, 
/**
 * Its reports, the first first.
 */
reports: Array<ReportView>, 
/**
 * The room it happened in, if it was in one.
 */
room: string | null, 
/**
 * The name or pronouns the check found, if that's what it's about.
 */
name: CheckedName | null, 
/**
 * What can be done now, besides closing it.
 */
measures: Array<MeasureKind>, 
/**
 * The reported messages nobody has taken down yet, in the order they were sent.
 */
messages: Array<string>, 
/**
 * What was done before to the person it's about, and in this case, the latest first.
 */
history: Array<PastAction>, 
/**
 * How many other cases there have been about them, and how many of those needed no action.
 */
others: number, 
/**
 * See [`others`](Self::others).
 */
dismissed: number, 
/**
 * Whether it's kept whatever its age.
 */
hold: boolean, 
/**
 * Whom it's been reported to outside, the latest first. Nothing unless whoever asks is an
 * operator, who may report it.
 */
referrals: Array<Referral> | null, 
/**
 * What reporters were told, once it's closed.
 */
decision: ReportDecision | null, };

/**
 * What a report says is wrong (safety.md section 4).
 */
export type Category = "abuse" | "identity-harassment" | "child-safety" | "threats" | "intimate-images" | "spam" | "cheating" | "underage" | "content-policy" | "other";

/**
 * The part of a report's evidence the check wrote.
 */
export type Checked = { 
/**
 * What the check found.
 */
outcome: Outcome, 
/**
 * What it is.
 */
part: Part, 
/**
 * It.
 */
text: string, };

/**
 * A name or pronouns the check flagged or refused, and whether a moderator has allowed it since.
 */
export type CheckedName = { 
/**
 * What the check found.
 */
checked: Checked, 
/**
 * Whether it's allowed here now, whatever the lists say.
 */
allowed: boolean, };

/**
 * `POST /api/moderation/appeals/{action}`.
 */
export type Deciding = { 
/**
 * Whether to undo the action.
 */
overturn: boolean, 
/**
 * Why. The person who appealed is told this.
 */
reason: Words, };

/**
 * `GET /api/moderation`: what's waiting for the instance's team, the most urgent first. It leaves
 * out anything whoever asks may not handle, and says nothing of it.
 */
export type Desk = { 
/**
 * The role of whoever asks.
 */
role: Role, 
/**
 * Cases that aren't closed.
 */
cases: Array<CaseRow>, 
/**
 * Cases with the people who moderate a space or a group, whose names are with them. The team can take
 * any of them over.
 */
elsewhere: Array<CaseRow>, 
/**
 * Closed cases kept whatever their age, the last closed first. Only operators are shown them.
 */
held: Array<CaseRow>, 
/**
 * Appeals nobody has decided, the oldest first.
 */
appeals: Array<AppealRow>, 
/**
 * People who say they're older than their account does, the first to ask first.
 */
ages: Array<AgeRequest>, };

/**
 * `POST /api/moderation/cases/{case}/record`: the whole game, as its Narrator sees it.
 */
export type FullRecord = { 
/**
 * The game.
 */
screen: import("@hushfire/engine").ViewUpdate, };

/**
 * `POST /api/moderation/cases/{case}/hold`.
 */
export type Holding = { 
/**
 * Whether the case is kept whatever its age.
 */
hold: boolean, 
/**
 * Why.
 */
reason: Words, };

/**
 * `POST /api/moderation/cases/{case}/names`: what whoever a case is about goes by, then what they did, the
 * latest first.
 */
export type KnownNames = { 
/**
 * Them.
 */
names: Array<PastName>, };

/**
 * The kinds of [`Measure`].
 */
export type MeasureKind = "note" | "warning" | "mute-chat" | "mute-voice" | "remove-voice" | "remove-from-game" | "ban" | "protective-hold" | "remove-message" | "hide-listing" | "hide-host" | "hide-setup" | "unpublish-pack" | "force-rename" | "lock-room" | "remove-photo";

/**
 * A refusal.
 */
export type ModerationRefusal = { 
/**
 * Why.
 */
reason: ModerationRefused, };

/**
 * Why something about moderation was refused.
 */
export type ModerationRefused = "signed-out" | "not-allowed" | "not-found" | "not-yours" | "settled" | "not-offered" | "no-reason" | "too-long" | "not-yet" | "still-playing" | "gone" | "someone-else" | "too-late" | "already-appealed" | "wrong-origin" | "unavailable";

/**
 * What the check found, as it's kept with a report.
 */
export type Outcome = "flagged" | "refused";

/**
 * Which of the things someone gives when they introduce themself.
 */
export type Part = "name" | "pronouns";

/**
 * Something done to someone before.
 */
export type PastAction = { 
/**
 * Its id.
 */
id: string, 
/**
 * What was done.
 */
kind: MeasureKind, 
/**
 * What the space or group it counts in is called, if it's one.
 */
place: string | null, 
/**
 * Why, in the moderator's words.
 */
reason: Words, 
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
 * Whether it was in this case.
 */
here: boolean, 
/**
 * Whether it can be ended now.
 */
active: boolean, };

/**
 * A name someone goes by, or did.
 */
export type PastName = { 
/**
 * It.
 */
name: string, 
/**
 * The space it's for, or nothing for their profile.
 */
place: string | null, 
/**
 * When they stopped going by it, if they have.
 */
until: number | null, };

/**
 * `GET /api/spaces/{space}/moderation` or `GET /api/groups/{group}/moderation`: what's waiting for whoever
 * moderates it. It leaves out anything whoever asks is part of, and says nothing of it.
 */
export type PlaceDesk = { 
/**
 * The place.
 */
place: CasePlace, 
/**
 * Its cases that aren't closed, with a space's groups' among them.
 */
cases: Array<CaseRow>, 
/**
 * Appeals nobody has decided against what its moderators did, with its groups' among them.
 */
appeals: Array<AppealRow>, };

/**
 * Whom a case was reported to outside the instance.
 */
export type Referral = { 
/**
 * Whom.
 */
to: Authority, 
/**
 * What they call it, once they've said.
 */
reference: string | null, 
/**
 * When it was reported.
 */
at: number, };

/**
 * `POST /api/moderation/cases/{case}/referrals`.
 */
export type Referring = { 
/**
 * Whom it was reported to.
 */
to: Authority, 
/**
 * What they call it. It goes in the audit log, so it can't have anyone's name in it.
 */
reference?: string, 
/**
 * When. Now, if it's left out.
 */
at?: number, };

/**
 * What reporters are told was decided.
 */
export type ReportDecision = { 
/**
 * Whether anything was done.
 */
acted: boolean, 
/**
 * Why, in the moderator's words.
 */
reason: Words, 
/**
 * When.
 */
at: number, };

/**
 * `GET /api/reports/{report}`: how a report stands, for whoever made it.
 */
export type ReportProgress = { 
/**
 * Its id.
 */
id: string, 
/**
 * What they said was wrong.
 */
category: Category, 
/**
 * When it was made.
 */
made: number, 
/**
 * What was decided, once it has been.
 */
decision: ReportDecision | null, };

/**
 * One report in a case. Its `Debug` hides the evidence, so it can't reach the server's logs.
 */
export type ReportView = { 
/**
 * When it was made.
 */
made: number, 
/**
 * What's wrong.
 */
category: Category, 
/**
 * What the reporter wrote.
 */
words: Words, 
/**
 * What the reporter could see (ADR 0045).
 */
evidence: unknown, 
/**
 * The id to ask for the photo that was reported with, if there was one.
 */
photo: string | null, };

/**
 * The role someone acted in, which the audit log keeps as it was at the time.
 */
export type Role = "narrator" | "moderator" | "admin" | "operator" | "auditor";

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
 * `GET /api/moderation/words`: words an operator chose, for one language.
 */
export type StatementWords = { 
/**
 * What's done, or nothing for anything done under the rule.
 */
kind: MeasureKind | null, 
/**
 * The rule it's done under.
 */
rule: Category, 
/**
 * The words.
 */
words: string, };

/**
 * How far a report has got.
 */
export type Status = "open" | "claimed" | "closed";

/**
 * What someone wrote. Its `Debug` hides it, so it can't reach the server's logs.
 */
export type Words = string;
