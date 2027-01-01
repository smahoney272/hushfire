//! What the app and the server say to each other about moderation. Every time is in seconds since
//! 1970, in UTC.
//!
//! None of what holds people's words or evidence has a `Debug` that shows them.

use hushfire_engine::screen::message::ViewUpdate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{Authority, Category, MeasureKind, Role, Status};
use crate::names::store::Checked;
use crate::room::protocol::Words;

/// What someone is told when something is done to them or their account: a statement of reasons
/// ([safety.md section 5](../../../../docs/design/safety.md#5-moderation)). It never says who
/// reported them, or which moderator did it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a separate thing the page says or offers"
)]
pub struct Statement {
    /// Names it, and lets whoever has it appeal. Nobody can guess it.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub action: Uuid,
    /// What was done.
    pub kind: MeasureKind,
    /// Whether it's only in one room, rather than everywhere here.
    pub in_room: bool,
    /// The space or group it applies in, if it's one.
    pub place: Option<StatementPlace>,
    /// Which rule it was under.
    pub rule: Option<Category>,
    /// Why, in the moderator's words.
    pub reason: Words,
    /// The name they were called, if they had to choose another.
    pub called: Option<String>,
    /// Whether an automatic check brought it to a moderator, such as the name check.
    pub flagged: bool,
    /// Whether an automatic check did it, and no person.
    pub automatic: bool,
    /// When.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub given: i64,
    /// When it ends by itself, if it does.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub ends: Option<i64>,
    /// When it was ended early, if it was.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub lifted: Option<i64>,
    /// The last moment to appeal, or to appeal again if that's what's next.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub appeal_by: i64,
    /// Whether they can appeal now.
    pub can_appeal: bool,
    /// The appeals made, the first first. There's a second only against a ban from a space.
    pub appeals: Vec<AppealView>,
}

impl Statement {
    /// Which appeal would come next, the first or the second, if there can be another. What a space decided
    /// about a ban can be appealed once more, to the instance's team.
    #[must_use]
    pub fn next_appeal(&self) -> Option<i16> {
        let from_space = self.place.as_ref().is_some_and(|place| !place.group);
        match self.appeals.as_slice() {
            [] => Some(1),
            [first] => {
                let refused = first.decision.as_ref().is_some_and(|d| !d.overturned);
                let again =
                    self.kind == MeasureKind::Ban && from_space && first.in_place && refused;
                again.then_some(2)
            }
            _ => None,
        }
    }
}

/// Where something was done, as whoever it was done to is told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct StatementPlace {
    /// What it's called, or nothing if it has been deleted.
    pub name: Option<String>,
    /// Whether it's a group.
    pub group: bool,
}

/// How an appeal stands, as whoever made it sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AppealView {
    /// When it was made.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub made: i64,
    /// Whether whoever moderates the space or the group decides it, and not the instance's team.
    pub in_place: bool,
    /// What was decided, once it has been.
    pub decision: Option<AppealDecision>,
}

/// What was decided about an appeal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AppealDecision {
    /// Whether the action was undone.
    pub overturned: bool,
    /// Why.
    pub reason: Words,
    /// When.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at: i64,
    /// Whether it was decided by someone who had acted or decided before, because nobody else could.
    pub same_person: bool,
}

/// `POST /api/actions/{action}/appeal`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Appealing {
    /// Why it was wrong. At most [`Words::MOST`] characters.
    pub words: Words,
    /// How to reply to them, if they want a reply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub contact: Option<Words>,
}

/// `GET /api/reports/{report}`: how a report stands, for whoever made it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ReportProgress {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What they said was wrong.
    pub category: Category,
    /// When it was made.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub made: i64,
    /// What was decided, once it has been.
    pub decision: Option<ReportDecision>,
}

/// What reporters are told was decided.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ReportDecision {
    /// Whether anything was done.
    pub acted: bool,
    /// Why, in the moderator's words.
    pub reason: Words,
    /// When.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at: i64,
}

/// `GET /api/moderation`: what's waiting for the instance's team, the most urgent first. It leaves
/// out anything whoever asks may not handle, and says nothing of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Desk {
    /// The role of whoever asks.
    pub role: Role,
    /// Cases that aren't closed.
    pub cases: Vec<CaseRow>,
    /// Cases with the people who moderate a space or a group, whose names are with them. The team can take
    /// any of them over.
    pub elsewhere: Vec<CaseRow>,
    /// Closed cases kept whatever their age, the last closed first. Only operators are shown them.
    pub held: Vec<CaseRow>,
    /// Appeals nobody has decided, the oldest first.
    pub appeals: Vec<AppealRow>,
    /// People who say they're older than their account does, the first to ask first.
    pub ages: Vec<AgeRequest>,
}

/// Someone who says they're older than their account does. Only the instance's team is shown it, and never the month and
/// year of birth.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AgeRequest {
    /// Their account.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub account: Uuid,
    /// The name on their profile, if they have one.
    pub name: Option<String>,
    /// The band their account has: `13-15`, `16-17` or `18+`.
    pub from: String,
    /// The band they say they're in. It can be the same, for someone who'd leave it sooner.
    pub to: String,
    /// When the account was made, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub made: i64,
    /// When they asked, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub asked: i64,
}

/// `GET /api/spaces/{space}/moderation` or `GET /api/groups/{group}/moderation`: what's waiting for whoever
/// moderates it. It leaves out anything whoever asks is part of, and says nothing of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PlaceDesk {
    /// The place.
    pub place: CasePlace,
    /// Its cases that aren't closed, with a space's groups' among them.
    pub cases: Vec<CaseRow>,
    /// Appeals nobody has decided against what its moderators did, with its groups' among them.
    pub appeals: Vec<AppealRow>,
}

/// A space or a group with a queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CasePlace {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What it's called.
    pub name: String,
    /// Whether it's a group.
    pub group: bool,
}

/// A case in the queue. What it says is read one case at a time, because that's logged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CaseRow {
    /// Its id, which is its first report's.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What's wrong, by its most urgent report.
    pub category: Category,
    /// Whether it goes ahead of the rest.
    pub urgent: bool,
    /// How many reports it has.
    pub reports: u32,
    /// When the first was made.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub opened: i64,
    /// When it should have been looked at by.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub due: i64,
    /// How far it has got.
    pub status: Status,
    /// Whether whoever asks has claimed it.
    pub mine: bool,
    /// The space or group whose queue it's in, or nothing for the instance's.
    pub place: Option<CasePlace>,
}

/// An appeal in the queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AppealRow {
    /// What it's against, as the person was told it.
    pub statement: Statement,
    /// What they say.
    pub words: Words,
    /// How to reply to them, if they asked for a reply.
    pub contact: Option<Words>,
    /// When it should be decided by.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub due: i64,
    /// Whether someone else has to decide it, because whoever asks took the action or decided about it before.
    pub someone_else: bool,
}

/// `GET /api/moderation/cases/{case}`: everything a moderator needs to decide a case.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CaseView {
    /// As in the queue.
    pub row: CaseRow,
    /// The space or group whoever asks handles it for. Nothing for the instance's team.
    pub acting_for: Option<CasePlace>,
    /// Its reports, the first first.
    pub reports: Vec<ReportView>,
    /// The room it happened in, if it was in one.
    pub room: Option<String>,
    /// The name or pronouns the check found, if that's what it's about.
    pub name: Option<CheckedName>,
    /// What can be done now, besides closing it.
    pub measures: Vec<MeasureKind>,
    /// The reported messages nobody has taken down yet, in the order they were sent.
    #[cfg_attr(feature = "ts", ts(type = "Array<string>"))]
    pub messages: Vec<Uuid>,
    /// What was done before to the person it's about, and in this case, the latest first.
    pub history: Vec<PastAction>,
    /// How many other cases there have been about them, and how many of those needed no action.
    pub others: u32,
    /// See [`others`](Self::others).
    pub dismissed: u32,
    /// Whether it's kept whatever its age.
    pub hold: bool,
    /// Whom it's been reported to outside, the latest first. Nothing unless whoever asks is an
    /// operator, who may report it.
    pub referrals: Option<Vec<Referral>>,
    /// What reporters were told, once it's closed.
    pub decision: Option<ReportDecision>,
}

/// A name or pronouns the check flagged or refused, and whether a moderator has allowed it since.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CheckedName {
    /// What the check found.
    pub checked: Checked,
    /// Whether it's allowed here now, whatever the lists say.
    pub allowed: bool,
}

/// `POST /api/moderation/cases/{case}/names`: what whoever a case is about goes by, then what they did, the
/// latest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct KnownNames {
    /// Them.
    pub names: Vec<PastName>,
}

/// A name someone goes by, or did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PastName {
    /// It.
    pub name: String,
    /// The space it's for, or nothing for their profile.
    pub place: Option<String>,
    /// When they stopped going by it, if they have.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub until: Option<i64>,
}

/// `POST /api/moderation/cases/{case}/name`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct AllowingName {
    /// Whether anyone can use the name here from now on, whatever the lists say.
    pub allow: bool,
    /// Why. Only the team sees this.
    pub reason: Words,
}

/// One report in a case. Its `Debug` hides the evidence, so it can't reach the server's logs.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ReportView {
    /// When it was made.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub made: i64,
    /// What's wrong.
    pub category: Category,
    /// What the reporter wrote.
    pub words: Words,
    /// What the reporter could see (ADR 0045).
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub evidence: serde_json::Value,
    /// The id to ask for the photo that was reported with, if there was one.
    #[cfg_attr(feature = "ts", ts(type = "string | null"))]
    pub photo: Option<Uuid>,
}

impl std::fmt::Debug for ReportView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ReportView(…)")
    }
}

/// Something done to someone before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PastAction {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What was done.
    pub kind: MeasureKind,
    /// What the space or group it counts in is called, if it's one.
    pub place: Option<String>,
    /// Why, in the moderator's words.
    pub reason: Words,
    /// When.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub given: i64,
    /// When it ends by itself, if it does.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub ends: Option<i64>,
    /// When it was ended early, if it was.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub lifted: Option<i64>,
    /// Whether it was in this case.
    pub here: bool,
    /// Whether it can be ended now.
    pub active: bool,
}

/// `POST /api/moderation/cases/{case}/actions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Acting {
    /// What to do: one of [`CaseView::measures`].
    pub kind: MeasureKind,
    /// For a ban or a mute, how many days it lasts. Without it a ban is for good, and a mute is refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub days: Option<u16>,
    /// The message to take down: one of [`CaseView::messages`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(type = "string", optional))]
    pub message: Option<Uuid>,
    /// Which rule it's under. The case's own, if it's left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub rule: Option<Category>,
    /// Why. The person it's done to is told this, except for a note.
    pub reason: Words,
}

/// `POST /api/spaces/{space}/bans` and `POST /api/groups/{group}/bans`: bans a member from a place, with no
/// report of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Banning {
    /// Which of the space's members.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub member: Uuid,
    /// How many days it lasts. Left out, it's for good.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub days: Option<u16>,
    /// Which rule it's under.
    pub rule: Category,
    /// Why. They're told this.
    pub reason: Words,
}

/// Someone banned from a space or a group, for whoever moderates it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BanView {
    /// The ban, to end it by.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub action: Uuid,
    /// What they're called in the space, unless they've left it.
    pub name: Option<String>,
    /// Why, as they were told.
    pub reason: Words,
    /// When it was given.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub given: i64,
    /// When it ends by itself, if it does.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub ends: Option<i64>,
}

/// A moderator's reason, for anything that needs only that.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Because {
    /// Why. At most [`Because::MOST`] characters.
    pub reason: Words,
}

impl Because {
    /// The most characters a reason can have.
    pub const MOST: usize = 1000;
}

/// `POST /api/moderation/cases/{case}/hold`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Holding {
    /// Whether the case is kept whatever its age.
    pub hold: bool,
    /// Why.
    pub reason: Words,
}

/// Whom a case was reported to outside the instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Referral {
    /// Whom.
    pub to: Authority,
    /// What they call it, once they've said.
    pub reference: Option<String>,
    /// When it was reported.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at: i64,
}

/// `POST /api/moderation/cases/{case}/referrals`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Referring {
    /// Whom it was reported to.
    pub to: Authority,
    /// What they call it. It goes in the audit log, so it can't have anyone's name in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub reference: Option<String>,
    /// When. Now, if it's left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "number"))]
    pub at: Option<i64>,
}

/// `POST /api/moderation/appeals/{action}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Deciding {
    /// Whether to undo the action.
    pub overturn: bool,
    /// Why. The person who appealed is told this.
    pub reason: Words,
}

/// `POST /api/moderation/ages/{account}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Agreeing {
    /// Whether they're as old as they say.
    pub agree: bool,
    /// Why. They're told this.
    pub reason: Words,
}

/// `POST /api/moderation/cases/{case}/record`: the whole game, as its Narrator sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct FullRecord {
    /// The game.
    #[cfg_attr(feature = "ts", ts(type = "import(\"@hushfire/engine\").ViewUpdate"))]
    pub screen: Box<ViewUpdate>,
}

/// Why something about moderation was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum ModerationRefused {
    /// Not signed in, or the session has ended.
    SignedOut,
    /// Not in the instance's team, or not in a role that can do this.
    NotAllowed,
    /// There's no such thing, or whoever asks may not handle it. It doesn't say which.
    NotFound,
    /// Claim it first, or someone else has.
    NotYours,
    /// It's been closed or decided already.
    Settled,
    /// That can't be done in this case.
    NotOffered,
    /// It needs a reason.
    NoReason,
    /// It's too long.
    TooLong,
    /// That time hasn't come yet.
    NotYet,
    /// The game is still being played.
    StillPlaying,
    /// The room, and the game's record with it, has been deleted.
    Gone,
    /// Someone else has to decide this appeal.
    SomeoneElse,
    /// It's too late to appeal.
    TooLate,
    /// It's been appealed already.
    AlreadyAppealed,
    /// The request didn't come from this instance's own page.
    WrongOrigin,
    /// Something went wrong on the server. Try again.
    Unavailable,
}

/// A refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ModerationRefusal {
    /// Why.
    pub reason: ModerationRefused,
}

/// `GET /api/account/blocks`: someone the account has blocked. It doesn't say which account they
/// are, which would link them across rooms where they use different names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Block {
    /// The block's id, to undo it by.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What they were called where it was done.
    pub name: String,
    /// When, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub made: i64,
}
