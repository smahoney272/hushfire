//! The view: what a screen draws.
//!
//! Every viewer gets the same public [`Table`]. A player also gets [`You`], and the Narrator gets
//! [`Narrator`]. The types for players have no field for hidden information.

use serde::{Deserialize, Serialize};

use super::back::WentBack;
use super::phone::PhoneUse;
use super::prompt::{Answer, Prompt};
use super::reveal::Reveal;
use super::text::{Detail, Text};
use crate::deciding::Decision;
use crate::id::{BatchIndex, DeadlineId, Fact, Name, PhaseId, SeatId};
use crate::layers::Subject;
use crate::timing::PhaseTiming;

/// Everything one viewer's screen draws, apart from the story log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct View {
    /// What everyone can see. The same for every viewer.
    pub table: Table,
    /// What only this player may know. Players only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub you: Option<You>,
    /// The whole truth. The Narrator only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub narrator: Option<Narrator>,
    /// What the host can do now, in a game with no Narrator. It holds public facts only, so it's the same for every
    /// viewer, but only the host's answers are taken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub host: Option<Host>,
    /// How the game really went, once it's over and revealed. The same for every viewer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub reveal: Option<Reveal>,
}

/// What the host of a game with no Narrator can do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Host {
    /// What they can do now.
    pub prompts: Vec<Prompt>,
}

/// The public table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Table {
    /// Whether the game is being played.
    pub status: Status,
    /// The current phase.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub phase: Option<PhaseId>,
    /// The day number, from 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub day: Option<u32>,
    /// Where the night is, while it's night.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub night: Option<Night>,
    /// Every seat, in table order.
    pub seats: Vec<Seat>,
    /// The published role list.
    pub roles: Vec<Name>,
    /// The deadlines that are set.
    pub deadlines: Vec<Deadline>,
    /// Why the game is paused, while it is: `asked`, or a reason such as `narrator-away`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub paused: Option<Name>,
    /// The vote in progress, or the last one this phase.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub vote: Option<Vote>,
    /// Who the day's execution would fall on now, where a game decides that at the end of the day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub leading: Option<Leading>,
    /// How many are ready to move on, where players can end the phase early.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub ready: Option<Readiness>,
    /// Counts that mean something when they reach a step, such as missions passed. Everyone sees
    /// where each stands.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Vec<Track>>"))]
    pub tracks: Vec<Track>,
    /// The winning team, once there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub winner: Option<Name>,
}

/// Where a public count stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Track {
    /// Its name.
    pub name: Name,
    /// Where it stands, from nothing.
    pub at: u32,
    /// The numbers that mean something, lowest first. The last is its end. Empty if it has none.
    pub steps: Vec<u32>,
}

/// Whether the game is being played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// It hasn't started.
    NotStarted,
    /// It's being played.
    Playing,
    /// It's over.
    Ended,
}

/// Where the night is. The shape of a night is public, whoever is awake.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Night {
    /// The night, from 1.
    pub number: u32,
    /// The open slot, from 1.
    pub slot: u32,
    /// How many slots tonight has.
    pub slots: u32,
    /// The roles the slot is for, whether or not anyone holds them.
    pub roles: Vec<Name>,
    /// Whether the Narrator is preparing the night, with nobody awake.
    pub planning: bool,
}

/// A seat as everyone sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Seat {
    /// The seat.
    pub seat: SeatId,
    /// Whether it's publicly alive. A death counts once it's announced.
    pub alive: bool,
    /// Short notes, such as "1 vote left".
    pub badges: Vec<Text>,
    /// Facts announced about it, such as its role.
    pub revealed: Vec<FactValue>,
}

/// A fact and its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct FactValue {
    /// Which fact.
    pub fact: Fact,
    /// Its value.
    pub value: Detail,
}

/// A deadline. The authority knows when it ends, and sends that beside the view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Deadline {
    /// Which deadline.
    pub id: DeadlineId,
    /// Its whole length in seconds, extensions included.
    pub seconds: u32,
    /// Whether it's paused, on its own or with the whole game.
    pub paused: bool,
}

/// A vote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Vote {
    /// Who it's on, if it's on one player.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub nominee: Option<SeatId>,
    /// Who nominated them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub by: Option<SeatId>,
    /// Who may vote, in the order they vote in.
    pub voters: Vec<SeatId>,
    /// Whose turn it is, when seats vote one at a time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub turn: Option<SeatId>,
    /// Who has voted, and how if that's public.
    pub ballots: Vec<Ballot>,
    /// How many public ballots each pick has so far, or the final totals once the vote closes.
    pub totals: Vec<Total>,
    /// What passing takes, such as `more-than-half`.
    pub rule: Name,
    /// How many votes that is now, where it's a fixed number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub needed: Option<u32>,
    /// Whether it's still open.
    pub open: bool,
}

/// One seat's ballot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Ballot {
    /// Who voted.
    pub seat: SeatId,
    /// How they voted, if it's public.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub pick: Option<Pick>,
}

/// What a ballot can be for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Pick {
    /// For the nominee.
    Yes,
    /// Against the nominee.
    No,
    /// Nobody, or no opinion.
    Skip,
    /// This seat.
    Seat(SeatId),
}

/// How many votes a pick has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Total {
    /// The pick.
    pub pick: Pick,
    /// Its votes.
    pub votes: u32,
}

/// Who the day's execution would fall on now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Leading {
    /// The seats with the most votes. More than one is a tie.
    pub seats: Vec<SeatId>,
    /// Their votes.
    pub votes: u32,
}

/// How many players are ready to move on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Readiness {
    /// How many are ready.
    pub ready: u32,
    /// How many it takes.
    pub needed: u32,
    /// Who they are, where the game shows it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<SeatId>>", optional))]
    pub seats: Vec<SeatId>,
}

/// What one player alone may know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct You {
    /// Their seat.
    pub seat: SeatId,
    /// What they've been told privately, in order.
    pub told: Vec<Told>,
    /// What they can do now.
    pub prompts: Vec<Prompt>,
    /// What the Narrator does by hand rather than on their phone, at a real table. The same for everyone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<PhoneUse>>", optional))]
    pub by_hand: Vec<PhoneUse>,
}

/// Something a player was told, as they were told it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Told {
    /// What it's about.
    pub about: Subject,
    /// Which fact.
    pub fact: Fact,
    /// The value they were given, which may not be true.
    pub value: Detail,
}

/// The whole truth, for the Narrator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Narrator {
    /// Every seat's truth, in table order.
    pub seats: Vec<NarratorSeat>,
    /// What's happening tonight, while it's night.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub night: Option<Checklist>,
    /// Results waiting to be released.
    pub waiting: Vec<Waiting>,
    /// Things to check, such as a deal that breaks the setup's rules.
    pub warnings: Vec<Text>,
    /// What the Narrator can do now.
    pub prompts: Vec<Prompt>,
    /// How each phase whose timer can change is timed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<PhaseTiming>>", optional))]
    pub timers: Vec<PhaseTiming>,
    /// Who decides what each ability tells players, where more than one answer can be allowed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Decision>>", optional))]
    pub decisions: Vec<Decision>,
    /// What the Narrator's corrections left to put right at the table, if they made any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub back: Option<WentBack>,
}

/// One seat's truth.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct NarratorSeat {
    /// The seat.
    pub seat: SeatId,
    /// Its true facts.
    pub facts: Vec<FactValue>,
    /// What it appears as to abilities, where that differs.
    pub appears: Vec<FactValue>,
    /// Everything it has been told privately, with the truth beside it.
    pub told: Vec<ToldTruth>,
    /// How much longer they have to answer, in percent.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<u16>", optional))]
    pub extra_time: u16,
    /// Exactly the section that player receives.
    pub you: You,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_zero(percent: &u16) -> bool {
    *percent == 0
}

/// Something a seat was told, and whether it was true.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ToldTruth {
    /// What the seat was told.
    pub told: Told,
    /// The true value.
    pub truth: Detail,
    /// Whether what they were told is true.
    pub correct: bool,
    /// Who or what chose it: `truth`, `appearance`, `facilitator`, `random` or a policy's name.
    pub chosen_by: Name,
}

/// The night from the Narrator's side.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Checklist {
    /// Tonight's slots, in order.
    pub slots: Vec<ChecklistSlot>,
    /// Who is awake in the open slot.
    pub awake: Vec<Awake>,
    /// Whether roles choose at the same time where they can, from the next night on. Missing if
    /// none of them could.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub parallel: Option<bool>,
    /// What the night does by itself and what it leaves to the Narrator, which they can change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub automation: Option<NightAutomation>,
}

/// What a night leaves to the Narrator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct NightAutomation {
    /// Whether each night opens with a step for them to prepare it, from the next night on.
    pub plans: bool,
    /// How everyone learns who died in the night.
    pub deaths: DeathNews,
}

/// How everyone learns who died in the night.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum DeathNews {
    /// At dawn, by itself.
    #[default]
    Told,
    /// At dawn, once the Narrator has seen who it is and said so.
    Checked,
    /// Whenever the Narrator tells them.
    ByHand,
}

/// One of tonight's slots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ChecklistSlot {
    /// The roles that wake in it.
    pub roles: Vec<Name>,
    /// Whether it's for the Narrator to prepare.
    pub planning: bool,
    /// Where it stands.
    pub state: SlotState,
}

/// Where a slot stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum SlotState {
    /// It's over.
    Done,
    /// It's open now.
    Open,
    /// It's still to come.
    ToCome,
}

/// A seat that's awake.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Awake {
    /// The seat.
    pub seat: SeatId,
    /// The role it woke for. Missing for a seat woken only so every phone looks the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub role: Option<Name>,
    /// What it chose. Missing while it hasn't.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub chose: Option<Answer>,
}

/// A result waiting to be released.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Waiting {
    /// Who will be told. Missing when everyone will be.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub seat: Option<SeatId>,
    /// What they'll be told.
    pub told: Told,
    /// The true value, where it's one seat's result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub truth: Option<Detail>,
    /// When it's released: `slot-end` or `dawn`.
    pub release: Name,
}

/// One line of the story log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Line {
    /// What happened.
    pub text: Text,
    /// For the Narrator: the seats it was told to, when it wasn't public. Worded as they saw it.
    /// Empty on every other screen.
    pub to: Vec<SeatId>,
    /// For the Narrator: the step it was part of, to go back to. Missing on every other screen, and where there's no going back
    /// to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(type = "number", optional))]
    pub step: Option<BatchIndex>,
}
