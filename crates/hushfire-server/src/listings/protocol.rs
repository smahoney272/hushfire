//! What the app sends and is told about listings.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::account::protocol::KudosCount;
use crate::discord::api::Snowflake;
use crate::safety::Audience;
use crate::spaces::protocol::SpaceRefused;

/// How people talk in a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Talking {
    /// Aloud.
    Voice,
    /// In writing, and nobody talks aloud.
    Text,
    /// Each person as they like.
    Either,
}

/// Whom a game suits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Experience {
    /// Anyone.
    Any,
    /// People who are new to it, who'll be taught.
    New,
    /// People who've played it before.
    Played,
}

/// How a listing takes players.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
#[sqlx(type_name = "text", rename_all = "kebab-case")]
pub enum Taking {
    /// Whoever takes a free seat has it.
    Instant,
    /// Whoever runs it says yes or no.
    Request,
    /// Someone in the space who takes a free seat has it, and whoever runs it says yes or no to everyone else.
    Members,
    /// Only people who were invited are shown it, and one who takes a free seat has it.
    Invited,
}

/// Something that makes a game easier to play for someone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Comfort {
    /// The whole game can be played by typing.
    TextOnly,
    /// Speech is written out as people talk.
    Captions,
    /// Nobody is on camera.
    NoVideo,
    /// Longer to answer, for whoever asks.
    ExtraTime,
    /// Someone there plays with a screen reader.
    ScreenReader,
    /// Nobody needs to climb a step to get in, to the table or to a toilet.
    StepFree,
}

/// What a game costs. Nobody pays here: whoever runs it takes the money on a page of their own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Cost {
    /// How much, in their own words, such as `£4`.
    pub price: String,
    /// Where to pay, as an address that starts with `https://`.
    pub page: String,
}

/// What whoever runs a game says about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Saying {
    /// What it's called.
    pub title: String,
    /// What to expect, in a few sentences.
    pub about: String,
    /// The town or part of a city it's played in, if people meet in person. Never the address, which only whoever's
    /// playing is to know.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub area: Option<String>,
    /// What it costs, if it isn't free to play.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cost: Option<Cost>,
    /// Where people can watch it as it's played, as an address that starts with `https://`, if it's streamed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub stream: Option<String>,
    /// The game, by its id.
    pub game: String,
    /// About how long it lasts, in minutes.
    pub minutes: u16,
    /// How many can play, besides whoever runs it.
    pub seats: u8,
    /// Whether it has a Narrator. Without one the rules run it.
    pub narrated: bool,
    /// How people talk.
    pub talking: Talking,
    /// Whom it suits.
    pub experience: Experience,
    /// How it takes players.
    pub taking: Taking,
    /// The language it's played in, as a tag such as `en` or `pt-BR`.
    pub language: String,
    /// What makes it easier to play.
    #[cfg_attr(feature = "ts", ts(as = "Vec<Comfort>"))]
    pub comforts: BTreeSet<Comfort>,
    /// What it asks whoever wants a seat. Nobody has to answer.
    #[serde(default)]
    pub questions: Vec<String>,
    /// How many of those waiting can stand by: come at the start, in case someone who has a seat doesn't.
    #[serde(default)]
    pub standby: u8,
    /// Whether someone with a seat can still come once it has started.
    #[serde(default)]
    pub late: bool,
    /// Whether the seat of someone who doesn't say they're still coming goes to someone else.
    #[serde(default)]
    pub lets_go: bool,
}

/// Listing a game, or changing what one says.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Listing {
    /// When it starts, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub starts_at: i64,
    /// What it says.
    pub says: Saying,
    /// Where people meet, if they meet in person. Only those who have a seat or stand by are shown it.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub address: Option<String>,
    /// How it repeats, if it does. It's only for a new one.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub repeats: Option<Repeats>,
    /// Whether the sessions after it change too, when it's one that repeats.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<bool>"))]
    pub later: bool,
    /// The template it was filled in from, if it was. It's only for a new one, and only whoever lists it learns from it.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional, type = "string"))]
    pub template: Option<Uuid>,
}

/// How a listed game repeats.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Repeats {
    /// How many weeks apart, from 1 to 4.
    pub weeks: u8,
    /// The time zone whose clock it keeps to, such as `Europe/London`. One the server doesn't know becomes `UTC`.
    pub zone: String,
}

/// Someone who's kept a seat in each session, as whoever runs the games sees them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Regular {
    /// Which regular. It isn't the account's id, and says nothing about them.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What they asked to be called.
    pub called: String,
}

/// `GET /api/series`: a game someone runs that repeats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SeriesView {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What its next session is called.
    pub title: String,
    /// The language that's in.
    pub language: String,
    /// The space.
    pub space: String,
    /// How many weeks apart.
    pub weeks: u8,
    /// Its sessions that are listed now, the soonest first.
    #[cfg_attr(feature = "ts", ts(type = "Array<string>"))]
    pub listings: Vec<Uuid>,
    /// When the soonest starts, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub next: Option<i64>,
    /// Who's kept a seat in each of its sessions.
    pub regulars: Vec<Regular>,
    /// Why the next one couldn't be listed, if it couldn't.
    pub stuck: Option<SpaceRefused>,
    /// Whether a moderator hid one of them, so no more are listed.
    pub hidden: bool,
}

/// What someone says in a game they list, kept to start another from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Template {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What whoever kept it calls it.
    pub name: String,
    /// What a listing made from it says.
    pub says: Saying,
    /// How many weeks apart that's played, if it repeats.
    pub weeks: Option<u8>,
    /// Who can use it.
    pub keeps: Keeps,
    /// What whoever shared it in the space is called there, if they're still in it. Who published one isn't said.
    pub by: Option<String>,
    /// Whether whoever's looking kept it.
    pub mine: bool,
    /// Whether whoever's looking can delete it.
    pub removes: bool,
    /// Whether a moderator hid it from everyone else.
    pub hidden: bool,
}

/// `GET /api/account/templates`: how the games someone listed from a template went, for them alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TemplateRan {
    /// What it's called.
    pub name: String,
    /// The game it's for, by its id.
    pub game: String,
    /// The fingerprint to fetch its words by, unless its pack came with the app.
    pub pack: Option<String>,
    /// How many games they listed from it that have started.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub listed: i64,
    /// How many seats those had.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub seats: i64,
    /// How many of them were taken.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub taken: i64,
    /// How many times someone came.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub came: i64,
    /// How many times someone gave up their seat late.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub gave_up: i64,
    /// How many times someone didn't come.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub absent: i64,
    /// How many games a side won, or nobody did.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub decided: i64,
    /// Who won those, the most often first.
    pub won: Vec<TemplateWon>,
}

/// How many games a side won.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TemplateWon {
    /// The side, by its id, or nothing for games nobody won.
    pub side: Option<String>,
    /// How many.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub games: i64,
}

/// Who can start a listing from a template.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Keeps {
    /// Only whoever kept it.
    Mine,
    /// Whoever runs games in the space.
    Space,
    /// Whoever runs games anywhere here.
    Everyone,
}

/// `GET /api/spaces/{space}/templates`: what a listing can be started from there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Templates {
    /// Whether people can publish theirs here.
    pub publishes: bool,
    /// Their own, then those shared in the space, by name, then those published for everyone, the last first.
    pub templates: Vec<Template>,
}

/// `POST /api/spaces/{space}/templates`: keeping one, or sharing it in the space.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct KeepingTemplate {
    /// What to call it.
    pub name: String,
    /// What a listing made from it says.
    pub says: Saying,
    /// How many weeks apart that's played, if it repeats.
    pub weeks: Option<u8>,
    /// Who can start from it.
    pub keeps: Keeps,
}

/// A listing that was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Listed {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
}

/// Whether a space's games can be listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ListsGames {
    /// Whether they can.
    pub on: bool,
}

/// `POST /api/listings/{listing}/featured`: whether the space or group a listed game is in features it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Features {
    /// Whether it does.
    pub on: bool,
}

/// `POST /api/spaces/{space}/late-hours`: when it's late to give up a seat in a game listed there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LateHours {
    /// How many hours before the start: 2, 6, 12, 24 or 48.
    pub hours: i16,
}

/// A listing, as someone it's for sees it. They may not be in its space, so it has no ids of people or places.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a fact of its own that the page shows"
)]
pub struct ListingView {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// When it starts, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub starts_at: i64,
    /// What it says.
    pub says: Saying,
    /// Whether the address to pay at works as a link for whoever's looking. Otherwise it's only shown.
    pub page_opens: bool,
    /// The same for the address it's streamed at.
    pub stream_opens: bool,
    /// Whether it's being streamed about now, by when it started and how long it was to last.
    pub live: bool,
    /// Whether the space or group it's in features it.
    pub featured: bool,
    /// Whether whoever's looking can change that.
    pub features: bool,
    /// What whoever runs it is called in the space.
    pub by: String,
    /// What people have thanked them for, as round numbers.
    pub kudos: Vec<KudosCount>,
    /// Whether the space says that it trusts them to run its games.
    pub trusted: bool,
    /// What whoever's looking follows here. Nobody else is told.
    pub follows: Vec<FollowWhat>,
    /// The space.
    pub space: String,
    /// The group in it, unless only the people in that know it's there.
    pub group: Option<String>,
    /// Who it's for.
    pub audience: Audience,
    /// Whether it's theirs, to change or take down.
    pub mine: bool,
    /// How many seats are free, with nobody in line for them.
    pub free: u8,
    /// How many people wait for one.
    pub waiting: u32,
    /// How many of those in line stand by.
    pub standby: u32,
    /// How it takes whoever's looking: at once, or by asking. It's one of those two.
    pub way: Taking,
    /// Their own seat, if they have one, asked or wait.
    pub seat: Option<SeatState>,
    /// Where they are on the waitlist, from 1, if they're on it.
    pub turn: Option<u32>,
    /// How long the seat they're offered is kept for them, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub until: Option<i64>,
    /// Whether they stand by.
    pub stands_by: bool,
    /// Whether they've said they're still coming, if they have a seat and are being asked.
    pub still_coming: Option<bool>,
    /// When their seat goes to someone else if they don't say so, in seconds since 1970. It's there only while they're
    /// asked and haven't answered.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub answer_by: Option<i64>,
    /// Whether giving up their seat now would go on their record.
    pub late_to_leave: bool,
    /// How many hours before the start that begins.
    pub late_hours: i16,
    /// How many weeks apart it's played, if it repeats.
    pub weeks: Option<u8>,
    /// Whether whoever's looking is a regular, who's kept a seat in each session.
    pub regular: bool,
    /// What they asked to be called there.
    pub called: Option<String>,
    /// The game's room, once it's open, if they play or stand by.
    pub room: Option<String>,
    /// Where people meet, if they play or stand by and it's in person.
    pub address: Option<String>,
}

/// When a game should start, by whole days on someone's own clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum When {
    /// In the next 15 minutes.
    Soon,
    /// Today.
    Today,
    /// Tomorrow.
    Tomorrow,
    /// Today or in the six days after it.
    Week,
    /// This Saturday or Sunday, or the next ones once Sunday is over.
    Weekend,
}

/// What someone wants of a game. A listing has to be everything that's given. It's kept only if
/// they save it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(default)]
pub struct Wanted {
    /// Words in its title or description, or its game's or place's name. Each can be the start of one.
    pub words: String,
    /// The game, by its id.
    pub game: Option<String>,
    /// Whether it has to have a free seat.
    pub free: bool,
    /// Whether it costs something, rather than nothing.
    pub costs: Option<bool>,
    /// Whether people meet in person, rather than online.
    pub in_person: Option<bool>,
    /// The days it can start on.
    pub when: Option<When>,
    /// The earliest it can start, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub from: Option<i64>,
    /// It has to start before this, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub until: Option<i64>,
    /// The longest it can last, in minutes.
    pub minutes: Option<u16>,
    /// Whether it has a Narrator.
    pub narrated: Option<bool>,
    /// How they want to talk. A game where people talk as they like is both ways.
    pub talking: Option<Talking>,
    /// Whether they're new to it. A game for anyone suits everyone.
    pub experience: Option<Experience>,
    /// How it takes players.
    pub taking: Option<Taking>,
    /// The language it's played in. Where it's spoken makes no difference.
    pub language: Option<String>,
    /// What has to make it easier to play.
    #[cfg_attr(feature = "ts", ts(as = "Vec<Comfort>"))]
    pub comforts: BTreeSet<Comfort>,
    /// Whom it's for.
    pub audience: Option<Audience>,
}

/// Which listings come first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Order {
    /// Those that fit best, for the reasons they each give.
    Fit,
    /// Those that start soonest.
    Soonest,
}

/// Looking for a game.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Search {
    /// What they want.
    pub wanted: Wanted,
    /// Which to put first.
    pub order: Order,
    /// The language they're using the app in.
    pub language: String,
    /// How far ahead of UTC their clock is, in minutes.
    pub utc_offset: i16,
    /// What an answer gave to ask for the ones after it with.
    pub after: Option<String>,
}

/// Something that puts a listing nearer the top. These are all there are, and nothing about whoever's looking is
/// among them but what they sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Reason {
    /// It has a free seat.
    Seats,
    /// It's in the language they're using the app in.
    Language,
    /// It starts within a day.
    Day,
    /// It starts within a week, though not within a day.
    Week,
    /// It starts between 8 in the morning and 11 at night by their clock.
    Hour,
}

/// A listing that was found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Found {
    /// It.
    pub listing: ListingView,
    /// Why it's where it is. Empty if nothing puts it nearer the top, or they're in order of when they start.
    pub why: Vec<Reason>,
}

/// Some of the listings someone can see, in the order they asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Directory {
    /// Them.
    pub listings: Vec<Found>,
    /// What to ask for the ones after these with, unless that's all of them.
    pub next: Option<String>,
}

/// `GET /api/spaces/{space}/discord`: where its listed games are posted on Discord. Only for those who
/// change its settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct OnDiscord {
    /// Where they're posted.
    pub on: Option<PostedTo>,
    /// Where to add the bot to a server.
    pub invite: String,
}

/// The channel games are posted to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PostedTo {
    /// What its server is called.
    pub server: String,
    /// What it's called.
    pub channel: String,
    /// Whether Discord didn't let the bot post there the last time.
    pub refused: bool,
}

/// `POST /api/spaces/{space}/discord`: posts its games to a channel.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ChoosingChannel {
    /// The server.
    pub server: Snowflake,
    /// The channel.
    pub channel: Snowflake,
}

/// The listed games an instance tells anyone about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Feed {
    /// Which version of this format it is. New fields can be added without another.
    pub version: u8,
    /// Where the games are.
    pub instance: FeedInstance,
    /// When this was put together, in seconds since 1970.
    pub made_at: i64,
    /// The games, the soonest first.
    pub games: Vec<FeedGame>,
}

/// An instance, as its feed names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedInstance {
    /// Its name.
    pub name: String,
    /// Its origin, such as `https://play.example.org`.
    pub url: String,
}

/// What a feed says of a listed game. Nobody's named: not whoever runs it, nor anyone in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedGame {
    /// Its id, unique across instances.
    pub id: Uuid,
    /// Its page, where someone signs in to join.
    pub url: String,
    /// Its title.
    pub title: String,
    /// The game, by its id.
    pub game: String,
    /// The space it's in.
    pub space: String,
    /// Who it's for. Whoever shows it to others has to keep to that.
    pub audience: Audience,
    /// When it starts, in seconds since 1970.
    pub starts_at: i64,
    /// How long it lasts, in minutes.
    pub minutes: u16,
    /// How many it seats.
    pub seats: u8,
    /// How many seats are free.
    pub free: u8,
    /// Whether it has a Narrator.
    pub narrated: bool,
    /// How people talk.
    pub talking: Talking,
    /// Who it suits.
    pub experience: Experience,
    /// The language it's in, as a tag such as `en`.
    pub language: String,
    /// Whether it costs something. The price is on its page.
    pub costs: bool,
}

/// Saving a search.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Saving {
    /// What to call it.
    pub name: String,
    /// What they want. Times in seconds are left out, since they're soon over.
    pub wanted: Wanted,
    /// How far ahead of UTC their clock is, in minutes.
    pub utc_offset: i16,
}

/// A search someone saved, as only they see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SavedSearch {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What they call it.
    pub name: String,
    /// What they want.
    pub wanted: Wanted,
    /// How many games have been listed since they last looked, up to 50.
    pub new: u32,
    /// Whether it has a calendar link.
    pub linked: bool,
    /// Whether new games it finds are in their news.
    pub tells: bool,
}

/// `POST /api/searches/{search}/tells`: whether new games a search finds are in their news.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SearchTells {
    /// Whether they are.
    pub on: bool,
}

/// What someone can follow at a listed game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum FollowWhat {
    /// The games that whoever runs this one lists in its space.
    Person,
    /// Every game in its space.
    Space,
}

/// `POST /api/listings/{listing}/follow`: follows one of those, or stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Following {
    /// Which.
    pub what: FollowWhat,
    /// Whether they follow it from now on.
    pub on: bool,
}

/// Something someone follows, as only they see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Follow {
    /// Its id.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// The space.
    pub space: String,
    /// What the person is called there, if it's only their games.
    pub person: Option<String>,
}

/// A search's calendar link, when it's made. The server can't show it again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CalendarLink {
    /// Where it is on this instance.
    pub path: String,
}

/// What became of someone's seat in a listed game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
#[sqlx(type_name = "text", rename_all = "kebab-case")]
pub enum SeatState {
    /// They asked for one, and whoever runs the game hasn't answered.
    Asked,
    /// They have one.
    Playing,
    /// Whoever runs the game said no. They can't ask again.
    Refused,
    /// They're on the waitlist.
    Waiting,
    /// One came free, and it's kept for them for a while.
    Offered,
    /// They were offered one and didn't take it in time. They can ask again.
    Missed,
    /// They were invited, and can have one at once if there's one free.
    Invited,
    /// They were invited and don't want one.
    Declined,
}

/// Whether someone who has a seat came, once the game has started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Turnout {
    /// They came to the room, or nobody has said they didn't come in person.
    Here,
    /// They haven't come.
    Absent,
    /// They haven't come, and whoever runs the game said it isn't to count.
    Excused,
}

/// Saying whether it counts that someone didn't come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TurnoutCounts {
    /// Whether it does.
    pub counts: bool,
}

/// How many listed games someone has come to in the last six months, as a band and never as a count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Practice {
    /// Fewer than 3.
    #[default]
    New,
    /// Up to 14.
    Some,
    /// 15 or more.
    Experienced,
}

/// Whether someone came to the listed games they had a seat in, over the last six months.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Record {
    /// How many they came to.
    pub experience: Practice,
    /// How many times they gave up a seat in the last day before the start.
    pub gave_up: u32,
    /// How many times they didn't come.
    pub absent: u32,
}

/// Someone's own record. Nobody else is shown its games.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct OwnRecord {
    /// What whoever runs a game they take a seat in is shown.
    pub record: Record,
    /// Each game it's made of, the latest first.
    pub games: Vec<RecordedGame>,
}

/// A game on someone's record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RecordedGame {
    /// Which game it was.
    pub game: String,
    /// When it started, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub starts_at: i64,
    /// What they did.
    pub became: Became,
}

/// What someone who had a seat in a game did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
#[sqlx(type_name = "text", rename_all = "kebab-case")]
pub enum Became {
    /// They came.
    Came,
    /// They gave up their seat in the last day before it.
    GaveUp,
    /// They didn't come.
    Absent,
}

/// Taking a seat, or asking for one.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TakingSeat {
    /// What to call them there.
    pub called: String,
    /// What they'd like whoever runs the game to know. Nobody else is shown it.
    pub note: String,
    /// What they said to its questions, if anything. Nobody else is shown that either.
    #[serde(default)]
    pub answers: Vec<Answered>,
}

/// What someone said to a game's question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Answered {
    /// The question, as they saw it.
    pub question: String,
    /// Their answer.
    pub answer: String,
}

/// Whether they have the seat, wait for one or have asked for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Taken {
    /// Which.
    pub seat: SeatState,
}

/// Standing by for a listed game, or not any more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct StandingBy {
    /// Whether they do.
    pub on: bool,
}

/// Who can be invited to a listed game, for whoever runs it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Invitations {
    /// The members of the space who haven't asked for a seat or been asked, by name.
    pub people: Vec<Invitee>,
    /// The secret in the game's link, if it has one.
    pub invite: Option<String>,
}

/// A member of a space who can be invited to a game there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Invitee {
    /// Which member they are, in this space alone.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What they're called there.
    pub name: String,
}

/// Inviting a member of the space to a listed game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct InvitingTo {
    /// Which member.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub member: Uuid,
}

/// Making or stopping the link to a listed game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LinkTo {
    /// Whether there's to be a new link, or none.
    pub open: bool,
}

/// Someone who has a seat, waits for one or asked for one, as whoever runs the game sees them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SeatView {
    /// The seat's id. It isn't theirs, and says nothing about them.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub id: Uuid,
    /// What to call them.
    pub called: String,
    /// What they wrote.
    pub note: String,
    /// What they said to its questions.
    pub answers: Vec<Answered>,
    /// Whether they have it, wait for one or asked for it.
    pub state: SeatState,
    /// Whether they stand by.
    pub standby: bool,
    /// Whether they're a regular, if it repeats.
    pub regular: bool,
    /// Whether they've said they're still coming, if they have a seat and are being asked.
    pub still_coming: Option<bool>,
    /// Whether they came, if they have a seat and the game has started.
    pub turnout: Option<Turnout>,
    /// Whether they've come to other games, unless they're only invited.
    pub record: Option<Record>,
    /// How long the one they're offered is kept for them, in seconds since 1970.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub until: Option<i64>,
}

/// What someone who runs games in a space writes about themselves there.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct HostWords {
    /// About them, and the games they run.
    pub about: String,
    /// Where else to find them, such as a stream. Each is a whole `https` address.
    pub links: Vec<String>,
}

/// `GET /api/spaces/{space}/host`: that, for whoever wrote it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct OwnHostWords {
    /// What they wrote.
    pub words: HostWords,
    /// Whether a moderator hid it. It's shown again once they change it.
    pub hidden: bool,
}

/// A link on a host's page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct HostLink {
    /// Where it goes.
    pub url: String,
    /// Whether it can be followed from here. Where people under 18 can be, only links to sites the instance lists can, unless
    /// its settings let them all.
    pub opens: bool,
}

/// `GET /api/listings/{listing}/host`: whoever runs a listed game, in its space.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct HostView {
    /// What they're called there.
    pub name: String,
    /// The space.
    pub space: String,
    /// Whether it's whoever's looking.
    pub mine: bool,
    /// Whether the space trusts them to run its games.
    pub trusted: bool,
    /// What people have thanked them for, as it's shown on their games.
    pub kudos: Vec<KudosCount>,
    /// What they wrote.
    pub about: String,
    /// Their links.
    pub links: Vec<HostLink>,
    /// The games they list there that whoever's looking may see, the soonest first.
    pub games: Vec<ListingView>,
}
