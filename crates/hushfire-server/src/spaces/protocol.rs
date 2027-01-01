//! What the app and the server say to each other about spaces and groups.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::custom::Can;
use super::{Joining, SpaceRole};
use crate::moderation::protocol::BanView;
use crate::played::protocol::Recaps;
use crate::room::store::Found;
use crate::safety::Audience;

/// `GET /api/spaces`: the signed-in account's spaces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MySpaces {
    /// The ones it's in, the first joined first. Its personal space isn't one of them.
    pub spaces: Vec<MySpace>,
    /// Why it can't make another, if it can't.
    pub cant_make: Option<SpaceRefused>,
}

/// One of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MySpace {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What it's called.
    pub name: String,
    /// How many people are in it.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub members: i64,
}

/// `POST /api/spaces`: makes a space.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct MakingSpace {
    /// What to call it.
    pub name: String,
    /// Who it's for.
    pub audience: Audience,
    /// What its owner is called there.
    pub called: String,
}

/// What was made or joined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SpaceEntered {
    /// The space.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub space: Uuid,
    /// The group in it, if that's what it was.
    #[cfg_attr(feature = "ts", ts(type = "string | null"))]
    pub group: Option<Uuid>,
}

/// `GET /api/spaces/{space}`: a space, for one of its members.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each says whether to show a part of the page"
)]
pub struct SpaceView {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What it's called.
    pub name: String,
    /// Who it's for, or nobody if the instance no longer offers that.
    pub audience: Option<Audience>,
    /// Which member is asking.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub me: Uuid,
    /// Whether they can let people in and take them out.
    pub manages_members: bool,
    /// Whether they can change its name.
    pub changes_settings: bool,
    /// Whether they can delete it.
    pub deletes: bool,
    /// The roles they can give and take away.
    pub gives: Vec<SpaceRole>,
    /// The same for the roles the space made, by their ids.
    #[cfg_attr(feature = "ts", ts(type = "Array<string>"))]
    pub gives_custom: Vec<Uuid>,
    /// Whether they can make, change and name those.
    pub changes_roles: bool,
    /// What it calls its roles, and the ones it made.
    pub roles: PlaceRoles,
    /// The secret in the link that lets people in. Only for whoever lets people in.
    pub invite: Option<String>,
    /// Everyone in it but those banned, the first joined first.
    pub members: Vec<MemberView>,
    /// How many cases and appeals are waiting for them, if they deal with its reports.
    pub reports: Option<u32>,
    /// Who is banned from it, the latest first, if they deal with its reports.
    pub bans: Option<Vec<BanView>>,
    /// Whether they can read its part of the audit log.
    pub reads_log: bool,
    /// Whether they write to its members as one of its moderators.
    pub writes_as_team: bool,
    /// Whether they can run games in it, and list them.
    pub runs_games: bool,
    /// Whether they can open rooms in it. Someone who can't run games needs someone who can beside them to start one.
    pub opens_rooms: bool,
    /// Whether games in it can be listed for everyone.
    pub lists_games: bool,
    /// Whether those are in the instance's feed too, which anyone can read without an account.
    pub in_feed: bool,
    /// Whether they're posted to a channel on Discord. Nothing, if they can't be.
    pub on_discord: Option<bool>,
    /// Whether its roles follow those of a Discord server. Nothing, if they can't.
    pub discord_roles: Option<bool>,
    /// How many hours before one it's late to give up a seat.
    pub late_hours: i16,
    /// Who can see how its games went.
    pub recaps: Recaps,
    /// How long it keeps things, if that's less than the instance does.
    pub keeps: KeepsFor,
    /// The games of the space's own packs, by id, besides everyone's.
    pub games: Vec<String>,
    /// The fingerprints to fetch those packs by.
    pub packs: Vec<String>,
    /// Whether they can add packs to it, and take them out.
    pub adds_packs: bool,
    /// Its rooms with someone in them now, the first opened first. Its groups' are with each group.
    pub rooms: Vec<RoomInPlace>,
    /// Whether they can add a group.
    pub adds_groups: bool,
    /// The groups they can see, the first made first.
    pub groups: Vec<GroupInSpace>,
}

/// `POST /api/spaces/{space}/keeping`: how many days a space keeps things for. Nothing is as long as the instance does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::FromRow)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct KeepsFor {
    /// What's written in its rooms, and between members and its moderators.
    pub chat: Option<i16>,
    /// How its games went. A summary stays.
    pub games: Option<i16>,
}

/// `GET /api/spaces/{space}/leagues`, and the same for a group: the leagues the space runs, for its members.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Leagues {
    /// Whether they can start and delete them, and start their next seasons.
    pub manages: bool,
    /// The most it can have.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub most: i64,
    /// Its leagues, the first made first.
    pub leagues: Vec<LeagueView>,
}

/// One of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LeagueView {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What it's called.
    pub name: String,
    /// The season being played.
    pub season: i32,
    /// Whether the member asking has joined it.
    pub joined: bool,
    /// Its seasons, the one being played first.
    pub seasons: Vec<Season>,
}

/// How everyone stands in one season of a league.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Season {
    /// Which season.
    pub season: i32,
    /// Those with the most points first.
    pub people: Vec<Standing>,
}

/// How one player stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Standing {
    /// Their place, from 1. Players with as many points share one.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub place: usize,
    /// What they're called in the space.
    pub name: String,
    /// Whether it's the member asking.
    pub me: bool,
    /// One for each game they played, and two more for each they won.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub points: i64,
    /// How many games they played.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub games: i64,
    /// How many of those they won.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub wins: i64,
}

/// `POST /api/spaces/{space}/leagues`: starts one.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct MakingLeague {
    /// What to call it.
    pub name: String,
}

/// `POST /api/spaces/{space}/leagues/{league}/season`: starts its next season.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct NextSeason {
    /// The season that's over. Nothing changes if another has begun since.
    pub after: i32,
}

/// A room in a space or a group, for someone who can join it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RoomInPlace {
    /// Its id, which its link has.
    pub id: String,
    /// The game it plays, by its id in the games' catalog.
    pub game: String,
    /// What its Narrator is called in it.
    pub narrator: String,
    /// How many players are in it.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub players: i64,
    /// Whether a game is being played.
    pub playing: bool,
    /// Whether they're in it already.
    pub here: bool,
}

impl From<Found> for RoomInPlace {
    fn from(found: Found) -> Self {
        Self {
            id: found.id,
            game: found.plays,
            narrator: found.narrator,
            players: found.players,
            playing: found.playing,
            here: found.here,
        }
    }
}

/// A group, for someone in its space who can see that it's there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct GroupInSpace {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What it's called.
    pub name: String,
    /// How people get in.
    pub joining: Joining,
    /// How many people are in it.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub members: i64,
    /// Whether they're one of them.
    pub joined: bool,
}

/// `POST /api/spaces/{space}/groups`: makes a group.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct MakingGroup {
    /// What to call it.
    pub name: String,
    /// How people get in.
    pub joining: Joining,
}

/// `POST /api/groups/{group}/joining`: changes how people get in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct ChangingJoining {
    /// How.
    pub joining: Joining,
}

/// `GET /api/groups/{group}`: a group, for the people in it and whoever has a role in its space.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each says whether to show a part of the page"
)]
pub struct GroupView {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What it's called.
    pub name: String,
    /// The space it's in.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub space: Uuid,
    /// What that's called.
    pub space_name: String,
    /// Who the space is for, or nobody if the instance no longer offers that.
    pub audience: Option<Audience>,
    /// How people get in.
    pub joining: Joining,
    /// Which of the space's members is asking.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub me: Uuid,
    /// Whether they can let people in and take them out.
    pub manages_members: bool,
    /// Whether they can change its name and how people get in.
    pub changes_settings: bool,
    /// Whether they can delete it.
    pub deletes: bool,
    /// The roles they can give and take away in it.
    pub gives: Vec<SpaceRole>,
    /// The same for the roles the space made, by their ids.
    #[cfg_attr(feature = "ts", ts(type = "Array<string>"))]
    pub gives_custom: Vec<Uuid>,
    /// What its space calls its roles, and the ones it made.
    pub roles: PlaceRoles,
    /// The secret in the link that lets people in. Only for whoever lets people in.
    pub invite: Option<String>,
    /// Everyone in it but those banned, the first joined first, as the space has them.
    pub members: Vec<MemberView>,
    /// How many cases and appeals are waiting for them, if they deal with its reports.
    pub reports: Option<u32>,
    /// Who is banned from it, the latest first, if they deal with its reports.
    pub bans: Option<Vec<BanView>>,
    /// Whether they can read its part of the audit log.
    pub reads_log: bool,
    /// Whether they can run games in it, and list them.
    pub runs_games: bool,
    /// Whether they can open rooms in it. Someone who can't run games needs someone who can beside them to start one.
    pub opens_rooms: bool,
    /// Whether games in it can be listed for everyone.
    pub lists_games: bool,
    /// Whether those are in the instance's feed too, which anyone can read without an account.
    pub in_feed: bool,
    /// Whether they're posted to a channel on Discord. Nothing, if they can't be.
    pub on_discord: Option<bool>,
    /// The games of the space's own packs, by id, besides everyone's.
    pub games: Vec<String>,
    /// The fingerprints to fetch those packs by.
    pub packs: Vec<String>,
    /// Its rooms with someone in them now, the first opened first.
    pub rooms: Vec<RoomInPlace>,
}

/// Someone in a space, as the others see them: never their account or their age.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MemberView {
    /// Which member they are, in this space alone.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What they're called there.
    pub name: String,
    /// Their pronouns, if they show them to the people they share spaces with.
    pub pronouns: Option<String>,
    /// Their picture, or nothing for the one made from their name.
    pub picture: Option<String>,
    /// The id of their photo, if they have one and whoever asks may see it. The picture is what to show
    /// without it.
    #[cfg_attr(feature = "ts", ts(type = "string | null"))]
    pub photo: Option<Uuid>,
    /// Their built-in roles.
    pub roles: Vec<SpaceRole>,
    /// The ids of their roles that the space made.
    #[cfg_attr(feature = "ts", ts(type = "Array<string>"))]
    pub custom: Vec<Uuid>,
    /// Whether this is an adult that a teens-only space isn't open to yet, or any more. Only whoever manages its
    /// members is told of one.
    pub kept_out: bool,
}

/// The roles in a space, which its groups have too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PlaceRoles {
    /// The built-in ones it has a name of its own for.
    pub named: Vec<NamedRole>,
    /// The ones it made, the first made first.
    pub custom: Vec<CustomRoleView>,
}

/// What a space calls a built-in role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct NamedRole {
    /// Which.
    pub role: SpaceRole,
    /// It.
    pub name: String,
}

/// A role a space made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CustomRoleView {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What it's called.
    pub name: String,
    /// What it lets people do.
    #[cfg_attr(feature = "ts", ts(as = "Vec<Can>"))]
    pub can: BTreeSet<Can>,
}

/// `POST /api/spaces/{space}/custom-roles`: makes a role, or `/{role}` after that, changes it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct DefiningRole {
    /// What to call it.
    pub name: String,
    /// What it lets people do.
    #[cfg_attr(feature = "ts", ts(as = "Vec<Can>"))]
    pub can: BTreeSet<Can>,
}

/// `POST /api/spaces/{space}/role-names`: what to call a built-in role.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct NamingRole {
    /// Which.
    pub role: SpaceRole,
    /// It, or nothing for what the app calls it.
    pub name: Option<String>,
}

/// `POST /api/spaces/{space}/give-custom`, or a group's: gives a member a role the space made, or takes it away.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct GivingCustomRole {
    /// Which member.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub member: Uuid,
    /// Which role.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub role: Uuid,
    /// Whether they have it now.
    pub has: bool,
}

/// A new name, for the space or for whoever asks.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Naming {
    /// It.
    pub name: String,
}

/// `POST /api/spaces/{space}/invite`: makes a new link, which stops the last one, or stops it only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Inviting {
    /// Whether there's a link now.
    pub open: bool,
}

/// `POST /api/spaces/{space}/roles`: gives a member a role or takes it away.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct GivingRole {
    /// Which member.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub member: Uuid,
    /// Which role.
    pub role: SpaceRole,
    /// Whether they have it now.
    pub has: bool,
}

/// `POST /api/spaces/{space}/remove`: takes a member out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct RemovingMember {
    /// Which member.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub member: Uuid,
}

/// `POST /api/invites/{invite}`: joins what a link leads to.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct FollowingInvite {
    /// What to be called in a space. In a group, people have the name they have in its space.
    pub name: Option<String>,
}

/// `GET /api/invites/{invite}`: what a link leads to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct InviteView {
    /// The space.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub space: Uuid,
    /// What it's called.
    pub name: String,
    /// The group in it, if the link is a group's.
    pub group: Option<InvitedGroup>,
    /// Whether they're in it already.
    pub joined: bool,
}

/// The group a link leads to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct InvitedGroup {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What it's called.
    pub name: String,
}

/// Why something about a space or a group wasn't done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum SpaceRefused {
    /// They aren't signed in.
    SignedOut,
    /// The request came from another site.
    WrongOrigin,
    /// There's no such space, group or link, or they aren't in it. Which isn't said.
    NotFound,
    /// The link is a group's, and they aren't in its space.
    NotInSpace,
    /// Their roles don't let them.
    NotAllowed,
    /// The space's rules, or the instance's, don't let them in.
    KeptOut,
    /// They're banned from this space or group.
    BannedHere,
    /// Their account is banned.
    Banned,
    /// It can't be a name.
    BadName,
    /// It has a word that isn't allowed here.
    NameBlocked,
    /// It says they're someone they aren't.
    Impersonates,
    /// It isn't from 1 to 365 days.
    BadDays,
    /// Someone there is called that, or something that looks like it.
    NameTaken,
    /// A moderator had them stop using it.
    NameChanged,
    /// It takes an adult.
    #[serde(rename = "under-18")]
    #[cfg_attr(feature = "ts", ts(rename = "under-18"))]
    Under18,
    /// They own as many spaces as they can.
    TooManySpaces,
    /// Only the instance's operators make spaces here.
    OperatorsOnly,
    /// Spaces here can't be for that audience.
    BadAudience,
    /// The person isn't in the space.
    NotAMember,
    /// The space has to keep an owner.
    LastOwner,
    /// The space has as many people as it can.
    Full,
    /// The space has as many groups as it can.
    TooManyGroups,
    /// The space has no such role.
    NoSuchRole,
    /// The space has as many roles of its own as it can.
    TooManyRoles,
    /// Another role there is called that.
    RoleNameTaken,
    /// Someone under 18 has the role, and it would take an adult.
    HeldByMinor,
    /// The role follows one on Discord, so it can only be for running games.
    FollowsDiscord,
    /// The space is for teens only, and an adult has to be vetted to help run it.
    NotVetted,
    /// The same, and they've been vetted. An owner has to give them a role before they can come in.
    NeedsRole,
    /// The file isn't the pack that was checked, or something has changed since.
    PackChanged,
    /// The file is larger than a pack can be.
    PackTooLarge,
    /// It isn't a setup that can be played there.
    BadSetup,
    /// Someone else shared one there with that name.
    SetupNameTaken,
    /// The space has as many as it can.
    TooManySetups,
    /// The space doesn't list its games for everyone.
    ListsNoGames,
    /// It isn't something a listing can say.
    BadListing,
    /// What a host wrote about themselves is too long, or has something that isn't a link among its links.
    BadHostWords,
    /// What they wrote about a game is too long, or has a word that isn't allowed here.
    BadGameNote,
    /// Quiet hours have to start and end at different hours of the day.
    BadHours,
    /// They have as many games listed as they can.
    TooManyListings,
    /// The same, until they've played a few listed games or the space trusts them to run its games.
    NewToListing,
    /// Games people meet in person for are listed only where everyone is an adult.
    InPersonForAdults,
    /// It isn't the name of an area, or it's an address.
    BadArea,
    /// Games that cost money aren't listed there, because people under 18 can join.
    NoPaidGames,
    /// The licence of the game's pack doesn't let anyone charge for it.
    NotForSale,
    /// It isn't a price and an address to pay at.
    BadCost,
    /// Games aren't streamed there, because people under 18 can join.
    NoStreams,
    /// It isn't an address to watch at.
    BadStream,
    /// Someone has a seat already, so it can't start to be streamed.
    StreamSet,
    /// The place features as many games as it can.
    TooManyFeatured,
    /// What they noted about a member is empty or too long.
    BadMemberNote,
    /// There's as much noted about the member as there can be.
    TooManyNotes,
    /// Someone has a seat already, so it can't start to cost something or cost something else.
    PriceSet,
    /// Discord doesn't let the bot post in that channel.
    DiscordRefused,
    /// Discord doesn't let the bot write to them, or they don't sign in with it.
    DiscordClosed,
    /// They have a seat in that game, or asked for one.
    HasSeat,
    /// Every seat in that game is taken.
    NoFreeSeat,
    /// They've been invited to that game already, or have asked for a seat in it.
    AlreadyAsked,
    /// The seat they were offered isn't kept for them any more.
    OfferOver,
    /// They aren't in line for a seat, or enough people stand by already.
    NoStandby,
    /// They've kept as many games to list again as they can, or the space shares as many as it can.
    TooManyTemplates,
    /// The space has as many leagues as it can.
    TooManyLeagues,
    /// The game has as many regulars as seats.
    TooManyRegulars,
    /// They have as many seats in games to come as they can.
    TooManySeats,
    /// The same, until they've played a few listed games.
    NewToSeats,
    /// More people have a seat than that.
    SeatsTaken,
    /// It's too long, or has something in it that can't be shown.
    BadNote,
    /// It has a word that isn't allowed there.
    NoteBlocked,
    /// It's too long for an address, or the game isn't in person.
    BadAddress,
    /// It can't be saved: its name can't be used, or it asks for too much.
    BadSearch,
    /// They've saved as many searches as they can.
    TooManySearches,
    /// They follow as much as they can.
    TooManyFollows,
    /// They can't ask this person to be friends. It could be a setting, an age or a block, and it isn't said which.
    CantBefriend,
    /// They have as many friends as they can.
    TooManyFriends,
    /// They've asked as many people to be friends today as they can.
    AskedTooMany,
    /// Their account is too new.
    NewAccount,
    /// This connection has done that too much lately.
    TooMany,
    /// The database or Valkey can't be reached.
    Unavailable,
}

/// Why, as the app is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SpaceRefusal {
    /// It.
    pub reason: SpaceRefused,
}

/// `GET /api/spaces/{space}/coming`: a listed game in a space, as its own page shows it to someone in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ComingGame {
    /// The listing's id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What it's called.
    pub title: String,
    /// The language that's in.
    pub language: String,
    /// When it starts, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub starts_at: i64,
    /// What whoever runs it is called there.
    pub by: String,
    /// The group it's in, unless only the people in that know it's there.
    pub group: Option<String>,
    /// How many seats are free.
    pub free: u8,
    /// Whether it's being streamed about now.
    pub live: bool,
    /// Whether the space or group features it.
    pub featured: bool,
}

/// `POST /api/spaces/{space}/members/{member}/notes`: something to note about a member.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Noting {
    /// What to note, in at most 500 characters.
    pub words: String,
}

/// What one of a space's moderators noted about a member, which only its moderators read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MemberNote {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What it says.
    pub words: String,
    /// What whoever wrote it is called there, if they're still in the space.
    pub by: Option<String>,
    /// When it was written, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at: i64,
}
