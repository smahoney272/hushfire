//! Everything kept about an account, for its owner to download
//! ([ADR 0026](../../../../../docs/adr/0026-accounts-and-sign-in.md#downloading-an-accounts-data)).
//!
//! These types are the file, field for field. It says what the person did and what they were told,
//! and nothing they aren't meant to learn: not that someone reported or blocked them, not a
//! moderator's private note, and never another account's id, which would link one person across
//! rooms.
//!
//! None of it has a `Debug`, so it can't be logged. A new table that names an account fails
//! `tests/account_data.rs` until someone has decided whether it belongs here.

use std::collections::BTreeMap;

use hushfire_board::SetupChanges;
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use uuid::Uuid;

use crate::account::protocol::{KudosCount, ProfileView};
use crate::account::{kudos, profile};
use crate::listings::protocol::{Answered, RecordedGame, Saying, SeatState, Wanted};
use crate::news::protocol::{NewsChoices, NewsKind};
use crate::safety::Born;
use crate::tenant::TenantId;

use super::{Tx, recovery_codes_left};

/// The version of the file. It goes up when a field changes its meaning or goes away.
pub const DATA_FORMAT: u32 = 3;

/// A time as the file writes it: ISO 8601, in UTC.
macro_rules! time {
    ($column:literal) => {
        concat!(
            "to_char(",
            $column,
            " AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')"
        )
    };
}

/// An account's data, as its owner downloads it.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize)]
pub struct AccountData {
    /// [`DATA_FORMAT`].
    pub format: u32,
    /// When it was put together.
    pub made: String,
    /// The account itself.
    pub account: Profile,
    /// What it's called unless it chooses otherwise somewhere, its pronouns and its picture.
    pub profile: ProfileView,
    /// What it lets others see on its profile page.
    pub shown: crate::shown::protocol::Shows,
    /// Its photos, the latest first: the one on its profile, and any it came into a room with that's still
    /// shown there.
    pub photos: Vec<PhotoData>,
    /// Names it no longer goes by, the latest first.
    pub past_names: Vec<PastNameData>,
    /// Its ways in, oldest first.
    pub sign_in_methods: Vec<SignInMethodData>,
    /// How many recovery codes are unused. Only their hashes are kept.
    pub recovery_codes_left: i64,
    /// Where it's signed in, the last used first.
    pub sessions: Vec<SessionData>,
    /// The rooms it has a place in, the last used first.
    pub rooms: Vec<RoomData>,
    /// What it wrote in rooms' chat in the last 30 days, the oldest first.
    pub messages: Vec<MessageData>,
    /// The spaces and groups it's in, the first joined first.
    pub spaces: Vec<SpaceData>,
    /// The game packs it added for spaces, which they still have.
    pub packs: Vec<PackData>,
    /// The setups it keeps, those it shared in spaces and those it published.
    pub setups: Vec<SetupData>,
    /// Those in the directory that it's played or run, and which it likes.
    pub setups_played: Vec<crate::kept::plays::PlayedSetupData>,
    /// The games it's played or run, the latest first, if it keeps them.
    pub games: Vec<crate::played::PastGameData>,
    /// What it wrote about games it ran, the latest first.
    pub game_notes: Vec<crate::played::NoteData>,
    /// The leagues it's in, with how each season went.
    pub leagues: Vec<crate::spaces::leagues::LeagueData>,
    /// The games it listed for everyone, the soonest first. They're deleted a day after they start.
    pub listings: Vec<ListingData>,
    /// Those that repeat, as their next session says.
    pub repeating: Vec<RepeatingData>,
    /// What it kept or shared to list games from.
    pub listing_templates: Vec<crate::listings::TemplateData>,
    /// How the games it listed from a template went, the latest first, if it keeps its games.
    pub template_games: Vec<crate::listings::TemplateGameData>,
    /// The games of others it's a regular in.
    pub regular_in: Vec<RegularData>,
    /// What it wrote about itself in each space where it runs games.
    pub hosts: Vec<crate::listings::HostData>,
    /// The searches of listed games it saved, by name.
    pub searches: Vec<SearchData>,
    /// Its friends, those who asked and those it asked, by the names it knows them by.
    pub friends: crate::friends::FriendsData,
    /// What it wrote to others outside games in the last 30 days, the oldest first.
    pub direct_messages: Vec<crate::messages::DirectMessageData>,
    /// What it wrote as one of a space's moderators, or to them, in the last 30 days.
    pub team_messages: Vec<crate::messages::TeamMessageData>,
    /// What it noted about members, as one of a space's moderators, the latest first.
    pub member_notes: Vec<crate::spaces::noted::MemberNoteData>,
    /// Who it lets reach it, and see what it does.
    pub reach: crate::reach::protocol::Reach,
    /// The spaces whose listed games it follows, the first followed first.
    pub follows: Vec<crate::listings::Followed>,
    /// The seats it has or asked for in listed games, the soonest first.
    pub seats: Vec<SeatData>,
    /// The listed games it came to, gave up its seat in late or didn't come to, the latest first.
    pub record: Vec<RecordedGame>,
    /// The game it last waited for others to play, for a day after.
    pub quick_play: Option<QuickPlayData>,
    /// What it was thanked for after games, and by how many people.
    pub kudos: Vec<KudosCount>,
    /// What it thanked people for, and how many. It doesn't say whom.
    pub thanked: Vec<KudosCount>,
    /// What it was told of the games it's in, the latest first.
    pub news: Vec<NewsData>,
    /// Which of that it wants by email, and when.
    pub news_by_email: NewsChoices,
    /// Each time it blocked someone, the latest first. It doesn't say whom.
    pub blocks: Vec<BlockData>,
    /// The older age its owner has asked for, if a moderator hasn't agreed to one.
    pub age_asked: Option<AgeAskedData>,
    /// When its owner was last vetted to help run spaces for teens only, if an operator recorded that.
    pub vetted_on: Option<String>,
    /// Whether an operator trusts it to publish packs without waiting.
    pub trusted_publisher: bool,
    /// Reports it made, the latest first.
    pub reports: Vec<ReportData>,
    /// What moderators did to it, the latest first, except private notes.
    pub actions: Vec<ActionData>,
}

/// Something it was told.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct NewsData {
    /// What happened.
    pub kind: NewsKind,
    /// The game it's about.
    pub game: String,
    /// When.
    pub at: i64,
    /// Whether they'd seen it.
    pub seen: bool,
}

/// A photo it uploaded, as the server keeps it.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct PhotoData {
    /// When.
    pub uploaded: String,
    /// The JPEG, in base64.
    pub jpeg: String,
}

/// The account itself.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize)]
pub struct Profile {
    /// Its id.
    pub id: Uuid,
    /// When it was made.
    pub created: String,
    /// The month and year of birth from the age screen. No screen shows them.
    pub born: Born,
    /// `13-15`, `16-17` or `18+`.
    pub age_band: String,
    /// How the age was given, such as `declared`.
    pub age_given: String,
    /// The rough country, if it's known.
    pub country: Option<String>,
    /// Its role in the instance's team, if it has one.
    pub team: Option<String>,
}

/// A name it no longer goes by.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct PastNameData {
    /// It.
    pub name: String,
    /// The space it was used in, or nothing for the account's own.
    pub space: Option<String>,
    /// When it stopped being used.
    pub until: String,
}

/// One way in.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct SignInMethodData {
    /// `email`, `passkey` or `discord`.
    pub kind: String,
    /// The address, the passkey's id or the Discord user id.
    pub subject: String,
    /// The name a passkey was given, or a Discord account's name.
    pub name: Option<String>,
    /// When it was added.
    pub added: String,
    /// When it was last used to sign in.
    pub last_used: Option<String>,
}

/// One place it's signed in.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct SessionData {
    /// `phone`, `tablet`, `computer` or `unknown`.
    pub device: String,
    /// Roughly where it was last used from, if the instance can tell.
    pub place: Option<String>,
    /// When it began.
    pub created: String,
    /// When it was last used.
    pub last_used: String,
}

/// One room it has a place in.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize)]
pub struct RoomData {
    /// The room, as in its invite link.
    pub room: String,
    /// What they're called there.
    pub name: String,
    /// Their pronouns there, if they gave any.
    pub pronouns: Option<String>,
    /// Whether they're its Narrator.
    pub narrator: bool,
    /// The age band the room goes by for them.
    pub age_band: String,
    /// Whether they'd rather be dealt something simple there.
    pub rather_simple: bool,
    /// The teams they'd rather not be on there, by their identifiers.
    pub rather_not: Vec<String>,
    /// The will and notes they've written there, in a game that isn't over.
    pub pages: BTreeMap<String, String>,
    /// The team they were last on there, if the room spreads teams around.
    pub last_team: Option<String>,
    /// The notes they wrote as its Narrator, oldest first.
    pub notes: Vec<NoteData>,
    /// What they've marked messages with in its chat, such as `agree`, the first message first.
    pub reactions: Vec<String>,
}

/// Something it wrote in a room's chat in the last 30 days.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct MessageData {
    /// The room, as in its invite link.
    pub room: String,
    /// The game's channel it's in, or nothing for the room's own.
    pub channel: Option<String>,
    /// What it says.
    pub words: String,
    /// What it said before each time it was changed, the first first.
    pub earlier_words: Vec<String>,
    /// The role it claims, if it claims one.
    pub claim: Option<String>,
    /// When it was sent.
    pub sent: String,
    /// Who took it down, if anyone did: `writer`, `narrator` or `moderator`.
    pub removed: Option<String>,
}

/// One of a Narrator's notes.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct NoteData {
    /// Which of the room's games it was in, counting from 1.
    pub game: i32,
    /// What they wrote.
    pub words: String,
    /// When.
    pub written: String,
}

/// A space or a group it's in. Its personal space isn't here: it holds nothing of its own.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct SpaceData {
    /// `space` or `group`.
    pub kind: String,
    /// What it's called.
    pub name: Option<String>,
    /// What the account is called there, in a space.
    pub called: Option<String>,
    /// When it joined.
    pub joined: String,
    /// Its roles there: `owner`, `admin`, `moderator` or `narrator`.
    pub roles: Vec<String>,
    /// What its roles that the space made are called.
    pub custom_roles: Vec<String>,
    /// The Discord server they follow, if it chose that.
    pub roles_from_discord: Option<String>,
}

/// A game pack it added for a space, which it may have left since.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct PackData {
    /// What the space is called.
    pub space: Option<String>,
    /// The pack's identifier.
    pub pack: String,
    /// Whether it only asked an operator for it so far.
    pub asked: bool,
}

/// A setup it keeps to play again, or shared in a space, which it may have left since.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct SetupData {
    /// What it's called.
    pub name: String,
    /// The game.
    pub game: String,
    /// The rule changes it's played with.
    pub modifiers: Vec<String>,
    /// What's changed of the game's setup.
    pub changes: Json<SetupChanges>,
    /// What the space it's shared in is called, if it's shared.
    pub space: Option<String>,
    /// Whether it's published for everyone.
    pub published: bool,
}

/// A game it listed for everyone.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct ListingData {
    /// When it starts, in seconds since 1970.
    pub starts_at: i64,
    /// What it says.
    pub says: Json<Saying>,
    /// Where people meet, if they meet in person.
    pub address: Option<String>,
    /// What the space or group it's in is called.
    pub place: String,
}

/// A game it listed that repeats.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct RepeatingData {
    /// How many weeks apart.
    pub weeks: i16,
    /// When it first was, on a clock in the time zone.
    pub starts: String,
    /// The time zone.
    pub zone: String,
    /// What it says.
    pub says: Json<Saying>,
    /// Where people meet, if they meet in person.
    pub address: Option<String>,
}

/// A game that repeats in which it's kept a seat each time.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct RegularData {
    /// What the game is called.
    pub game: String,
    /// What it's called there.
    pub called: String,
    /// Since when, in seconds since 1970.
    pub since: i64,
}

/// A game an account waited for others to play.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct QuickPlayData {
    /// The game, by its id.
    pub game: String,
    /// Whom it was among.
    pub audience: String,
    /// The language.
    pub language: String,
    /// Since when, in seconds since 1970.
    pub since: i64,
}

/// A seat it has or asked for in a listed game.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct SeatData {
    /// What the game is called.
    pub game: String,
    /// When it starts, in seconds since 1970.
    pub starts_at: i64,
    /// Whether it has the seat, asked for it, waits for it or was refused.
    pub state: SeatState,
    /// Whether it stands by for it.
    pub standby: bool,
    /// When it last said it's coming, in seconds since 1970.
    pub coming_at: Option<i64>,
    /// What it's called there.
    pub called: String,
    /// What it wrote to whoever runs the game.
    pub note: String,
    /// What it said to the game's questions.
    pub answers: Json<Vec<Answered>>,
}

/// A search it saved.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct SearchData {
    /// What it's called.
    pub name: String,
    /// What it looks for.
    pub wanted: Json<Wanted>,
    /// Whether it has a calendar link. Only its hash is kept.
    pub linked: bool,
    /// Whether new games it finds are in its news.
    pub tells: bool,
}

/// Blocking someone.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct BlockData {
    /// When.
    pub made: String,
}

/// A report it made. The evidence kept with it is mostly other people's words, so it isn't here.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct ReportData {
    /// When.
    pub made: String,
    /// The room it happened in, if it was in one.
    pub room: Option<String>,
    /// What kind of thing was reported.
    pub about: String,
    /// What was wrong.
    pub category: String,
    /// What they wrote.
    pub words: String,
    /// What was decided, `action` or `no-action`, once it has been.
    pub outcome: Option<String>,
    /// Why, as they were told.
    pub reason: Option<String>,
    /// When it was decided.
    pub decided: Option<String>,
}

/// Something a moderator did to it, as it was told.
#[expect(missing_debug_implementations, reason = "it's all personal details")]
#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct ActionData {
    /// What was done.
    pub kind: String,
    /// Where it applies: a `room`, `group`, `space` or the whole `instance`.
    pub level: String,
    /// Which room, group or space that is.
    pub scope: Option<String>,
    /// Why.
    pub reason: String,
    /// When.
    pub given: String,
    /// When it ends by itself, if it does.
    pub ends: Option<String>,
    /// When it was ended early, if it was.
    pub lifted: Option<String>,
    /// Which rule it was under.
    pub rule: Option<String>,
    /// What they were called, if they had to choose another name.
    pub called: Option<String>,
    /// The pronouns they had with it.
    pub called_pronouns: Option<String>,
    /// Their appeals against it, the first first.
    pub appeals: Json<Vec<AppealRecord>>,
}

/// An appeal the account made.
#[derive(Clone, Serialize, Deserialize)]
#[expect(
    missing_debug_implementations,
    reason = "it must not reach the server's logs"
)]
pub struct AppealRecord {
    /// What they wrote.
    pub words: String,
    /// How they asked to be answered.
    pub contact: Option<String>,
    /// What was decided about it, `upheld` or `overturned`, once it has been.
    pub outcome: Option<String>,
    /// Why, as they were told.
    pub reason: Option<String>,
}

#[derive(sqlx::FromRow)]
struct ProfileRow {
    made: String,
    created: String,
    born_year: i16,
    born_month: i16,
    age_band: String,
    age_given: String,
    country: Option<String>,
    team: Option<String>,
}

#[derive(sqlx::FromRow)]
struct RoomRow {
    room: String,
    person: i32,
    name: String,
    pronouns: Option<String>,
    narrator: bool,
    age_band: String,
    rather_simple: bool,
    rather_not: Vec<String>,
    pages: Option<Json<BTreeMap<String, String>>>,
    last_team: Option<String>,
}

/// Everything kept about an account, or `None` if there's no such account.
///
/// # Errors
///
/// Returns an error if the database fails, or holds a month and year that aren't ones.
pub async fn account_data(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Option<AccountData>, sqlx::Error> {
    let row: Option<ProfileRow> = sqlx::query_as(concat!(
        "SELECT ",
        time!("now()"),
        " AS made, ",
        time!("created_at"),
        " AS created, born_year, born_month, age_band, age_given, country,
         (SELECT role FROM instance_team WHERE tenant = $1 AND account = $2) AS team
         FROM accounts WHERE tenant = $1 AND id = $2"
    ))
    .bind(tenant.as_str())
    .bind(account)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(row) = row else { return Ok(None) };
    let decode = |error: std::num::TryFromIntError| sqlx::Error::Decode(Box::new(error));
    let about = Profile {
        id: account,
        created: row.created,
        born: Born {
            year: u16::try_from(row.born_year).map_err(decode)?,
            month: u8::try_from(row.born_month).map_err(decode)?,
        },
        age_band: row.age_band,
        age_given: row.age_given,
        country: row.country,
        team: row.team,
    };
    Ok(Some(AccountData {
        format: DATA_FORMAT,
        made: row.made,
        account: about,
        profile: profile::of(tx, tenant, account).await?,
        shown: crate::shown::chosen(tx, tenant, account).await?,
        photos: photos(tx, tenant, account).await?,
        past_names: past_names(tx, tenant, account).await?,
        sign_in_methods: sign_in_methods(tx, tenant, account).await?,
        recovery_codes_left: recovery_codes_left(tx, tenant, account).await?,
        sessions: sessions(tx, tenant, account).await?,
        rooms: rooms(tx, tenant, account).await?,
        messages: messages(tx, tenant, account).await?,
        spaces: spaces(tx, tenant, account).await?,
        packs: packs(tx, tenant, account).await?,
        setups: setups(tx, tenant, account).await?,
        setups_played: crate::kept::plays::played_by(tx, tenant, account).await?,
        games: crate::played::of_account(tx, tenant, account).await?,
        game_notes: crate::played::notes::of_account(tx, tenant, account).await?,
        leagues: crate::spaces::leagues::of_account(tx, tenant, account).await?,
        listings: listings(tx, tenant, account).await?,
        repeating: repeating(tx, tenant, account).await?,
        listing_templates: crate::listings::templates::of(tx, tenant, account).await?,
        template_games: crate::listings::template_games::of(tx, tenant, account).await?,
        regular_in: regular_in(tx, tenant, account).await?,
        hosts: crate::listings::hosts::of(tx, tenant, account).await?,
        searches: searches(tx, tenant, account).await?,
        friends: crate::friends::of(tx, tenant, account).await?,
        direct_messages: crate::messages::written(tx, tenant, account).await?,
        team_messages: crate::messages::written_to_teams(tx, tenant, account).await?,
        member_notes: crate::spaces::noted::written(tx, tenant, account).await?,
        reach: crate::reach::chosen(tx, tenant, account).await?,
        follows: crate::listings::follows_of(tx, tenant, account).await?,
        seats: seats(tx, tenant, account).await?,
        record: crate::listings::games_of(tx, tenant, account).await?,
        quick_play: quick_play(tx, tenant, account).await?,
        kudos: kudos::of(tx, tenant, account).await?,
        thanked: kudos::given(tx, tenant, account).await?,
        news: news(tx, tenant, account).await?,
        news_by_email: crate::news::choices_of(tx, tenant, account).await?,
        blocks: blocks(tx, tenant, account).await?,
        age_asked: age_asked(tx, tenant, account).await?,
        vetted_on: sqlx::query_scalar(
            "SELECT to_char(checked_on, 'YYYY-MM-DD') FROM vetted
             WHERE tenant = $1 AND account = $2",
        )
        .bind(tenant.as_str())
        .bind(account)
        .fetch_optional(&mut **tx)
        .await?,
        trusted_publisher: crate::packs::publishers::is_trusted(tx, tenant, account).await?,
        reports: reports(tx, tenant, account).await?,
        actions: actions(tx, tenant, account).await?,
    }))
}

async fn photos(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<PhotoData>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        time!("made_at"),
        " AS uploaded, translate(encode(jpeg, 'base64'), E'\\n', '') AS jpeg
         FROM photos WHERE tenant = $1 AND account = $2 ORDER BY made_at DESC, id"
    ))
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

async fn past_names(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<PastNameData>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT n.name, s.name AS space, ",
        time!("n.until"),
        " AS until FROM past_names AS n
         LEFT JOIN scopes AS s ON s.tenant = $1 AND s.id = n.scope
         WHERE n.tenant = $1 AND n.account = $2 ORDER BY n.until DESC, n.id"
    ))
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

async fn sign_in_methods(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<SignInMethodData>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT m.kind, m.subject, COALESCE(p.name, m.display) AS name, ",
        time!("m.added_at"),
        " AS added, ",
        time!("m.last_used_at"),
        " AS last_used
         FROM account_methods AS m
         LEFT JOIN passkeys AS p ON p.tenant = $1 AND p.method = m.id
         WHERE m.tenant = $1 AND m.account = $2 ORDER BY m.added_at, m.id"
    ))
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

async fn sessions(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<SessionData>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT device, place, ",
        time!("created_at"),
        " AS created, ",
        time!("last_used_at"),
        " AS last_used
         FROM sessions WHERE tenant = $1 AND account = $2 ORDER BY last_used_at DESC, id"
    ))
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

async fn rooms(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<RoomData>, sqlx::Error> {
    let rows: Vec<RoomRow> = sqlx::query_as(
        "SELECT p.room, p.person, p.name, p.pronouns, p.narrator OR p.co_narrator AS narrator, p.age_band,
                p.rather_simple, p.rather_not, p.pages, p.last_team
         FROM room_people AS p
         JOIN rooms AS r ON r.tenant = p.tenant AND r.id = p.room
         WHERE p.tenant = $1 AND p.account = $2 ORDER BY r.active_at DESC, r.id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await?;
    let mut rooms = Vec::with_capacity(rows.len());
    for row in rows {
        let notes = notes(tx, tenant, &row.room, row.person).await?;
        let reactions = reactions(tx, tenant, &row.room, row.person).await?;
        rooms.push(RoomData {
            room: row.room,
            name: row.name,
            pronouns: row.pronouns,
            narrator: row.narrator,
            age_band: row.age_band,
            rather_simple: row.rather_simple,
            rather_not: row.rather_not,
            pages: row.pages.map_or_default(|Json(pages)| pages),
            last_team: row.last_team,
            notes,
            reactions,
        });
    }
    Ok(rooms)
}

async fn messages(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<MessageData>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT room, channel, words, earlier_words, claim, removed, ",
        time!("sent_at"),
        " AS sent
         FROM room_messages WHERE tenant = $1 AND account = $2 ORDER BY sequence"
    ))
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

async fn notes(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    room: &str,
    person: i32,
) -> Result<Vec<NoteData>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT game, words, ",
        time!("to_timestamp(written_at)"),
        " AS written
         FROM room_texts WHERE tenant = $1 AND room = $2 AND written_by = $3 ORDER BY game, written_at, id"
    ))
    .bind(tenant.as_str())
    .bind(room)
    .bind(person)
    .fetch_all(&mut **tx)
    .await
}

async fn reactions(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    room: &str,
    person: i32,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT r.reaction FROM room_reactions AS r
         JOIN room_messages AS m ON m.tenant = r.tenant AND m.id = r.message
         WHERE r.tenant = $1 AND m.room = $2 AND r.person = $3 ORDER BY m.sequence, r.reaction",
    )
    .bind(tenant.as_str())
    .bind(room)
    .bind(person)
    .fetch_all(&mut **tx)
    .await
}

async fn spaces(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<SpaceData>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT s.kind, s.name, m.name AS called, ",
        time!("m.joined_at"),
        " AS joined, ARRAY(
             SELECT r.role FROM scope_roles AS r
             WHERE r.tenant = $1 AND r.scope = m.scope AND r.account = $2 ORDER BY r.role) AS roles, ARRAY(
             SELECT c.name FROM custom_role_holders AS h
             JOIN custom_roles AS c ON c.tenant = $1 AND c.id = h.role
             WHERE h.tenant = $1 AND h.scope = m.scope AND h.account = $2
             ORDER BY c.made_at, c.id) AS custom_roles, (
             SELECT d.guild_name FROM discord_role_followers AS f
             JOIN discord_role_sources AS d ON d.tenant = $1 AND d.scope = f.scope
             WHERE f.tenant = $1 AND f.scope = m.scope AND f.account = $2) AS roles_from_discord
         FROM scope_members AS m
         JOIN scopes AS s ON s.tenant = $1 AND s.id = m.scope
         WHERE m.tenant = $1 AND m.account = $2 ORDER BY m.joined_at, s.kind DESC, m.scope"
    ))
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

async fn packs(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<PackData>, sqlx::Error> {
    sqlx::query_as(
        "SELECT s.name AS space, p.pack, false AS asked FROM space_packs AS p
         JOIN scopes AS s ON s.tenant = $1 AND s.id = p.scope
         WHERE p.tenant = $1 AND p.added_by = $2
         UNION ALL
         SELECT s.name, r.pack, true FROM space_pack_requests AS r
         JOIN scopes AS s ON s.tenant = $1 AND s.id = r.scope
         WHERE r.tenant = $1 AND r.asked_by = $2 ORDER BY space, pack, asked",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

async fn setups(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<SetupData>, sqlx::Error> {
    sqlx::query_as(
        "SELECT name, game, modifiers, changes, NULL AS space, false AS published
         FROM account_setups
         WHERE tenant = $1 AND account = $2
         UNION ALL
         SELECT s.name, s.game, s.modifiers, s.changes, p.name, false FROM space_setups AS s
         JOIN scopes AS p ON p.tenant = $1 AND p.id = s.scope
         WHERE s.tenant = $1 AND s.shared_by = $2
         UNION ALL
         SELECT name, game, modifiers, changes, NULL, true FROM published_setups
         WHERE tenant = $1 AND account = $2
         ORDER BY published, space NULLS FIRST, name",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

async fn listings(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<ListingData>, sqlx::Error> {
    sqlx::query_as(
        "SELECT extract(epoch FROM l.starts_at)::bigint AS starts_at, l.says, l.address, p.name AS place
         FROM listings AS l JOIN scopes AS p ON p.tenant = $1 AND p.id = l.scope
         WHERE l.tenant = $1 AND l.made_by = $2 ORDER BY l.starts_at, l.id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

async fn repeating(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<RepeatingData>, sqlx::Error> {
    sqlx::query_as(
        "SELECT weeks, to_char(starts, 'YYYY-MM-DD HH24:MI') AS starts, zone, says, address FROM game_series
         WHERE tenant = $1 AND made_by = $2 ORDER BY id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

async fn regular_in(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<RegularData>, sqlx::Error> {
    sqlx::query_as(
        "SELECT q.says->>'title' AS game, r.called, extract(epoch FROM r.since)::bigint AS since
         FROM regulars AS r JOIN game_series AS q ON q.tenant = $1 AND q.id = r.series
         WHERE r.tenant = $1 AND r.account = $2 ORDER BY r.since, r.id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

async fn searches(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<SearchData>, sqlx::Error> {
    sqlx::query_as(
        "SELECT name, wanted, link_hash IS NOT NULL AS linked, tells FROM saved_searches
         WHERE tenant = $1 AND account = $2 ORDER BY name, id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

async fn news(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<NewsData>, sqlx::Error> {
    sqlx::query_as(
        "SELECT n.kind, coalesce(n.title, l.says->>'title') AS game, extract(epoch FROM n.at)::bigint AS at,
                n.seen_at IS NOT NULL AS seen
         FROM news AS n LEFT JOIN listings AS l ON l.tenant = $1 AND l.id = n.listing
         WHERE n.tenant = $1 AND n.account = $2 ORDER BY n.at DESC, n.id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

async fn quick_play(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Option<QuickPlayData>, sqlx::Error> {
    sqlx::query_as(
        "SELECT game, audience, language, extract(epoch FROM since)::bigint AS since FROM quick_play
         WHERE tenant = $1 AND account = $2",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_optional(&mut **tx)
    .await
}

async fn seats(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<SeatData>, sqlx::Error> {
    sqlx::query_as(
        "SELECT l.says->>'title' AS game, extract(epoch FROM l.starts_at)::bigint AS starts_at,
                t.state, t.standby, extract(epoch FROM t.coming_at)::bigint AS coming_at, t.called, t.note, t.answers
         FROM listing_seats AS t JOIN listings AS l ON l.tenant = $1 AND l.id = t.listing
         WHERE t.tenant = $1 AND t.account = $2 ORDER BY l.starts_at, l.id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

async fn blocks(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<BlockData>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        time!("created_at"),
        " AS made
         FROM blocks WHERE tenant = $1 AND blocker = $2 ORDER BY created_at DESC"
    ))
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

async fn reports(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<ReportData>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        time!("m.created_at"),
        " AS made, m.room, m.about, m.category, m.words, r.outcome, r.told AS reason, ",
        time!("r.closed_at"),
        " AS decided
         FROM reports AS m
         JOIN reports AS r ON r.tenant = $1 AND r.id = coalesce(m.part_of, m.id)
         WHERE m.tenant = $1 AND m.reporter = $2 ORDER BY m.created_at DESC, m.id"
    ))
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

async fn actions(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<ActionData>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT a.kind, a.level, a.scope, a.reason, a.rule, a.called, a.called_pronouns,
                (SELECT coalesce(json_agg(json_build_object('words', p.words,
                     'contact', p.contact, 'outcome', p.outcome, 'reason', p.reason)
                     ORDER BY p.round), '[]')
                 FROM appeals AS p WHERE p.tenant = $1 AND p.action = a.id) AS appeals, ",
        time!("a.given_at"),
        " AS given, ",
        time!("a.ends_at"),
        " AS ends, ",
        time!("a.lifted_at"),
        " AS lifted
         FROM moderation_actions AS a
         WHERE a.tenant = $1 AND a.subject = $2 AND a.kind <> 'note'
         ORDER BY a.given_at DESC, a.id"
    ))
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

/// An older age an account's owner asked for.
#[expect(
    missing_debug_implementations,
    reason = "like the rest of the file, it must not reach the server's logs"
)]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgeAskedData {
    /// The month and year of birth they gave.
    pub born: Born,
    /// When.
    pub asked: String,
    /// Why a moderator didn't agree, if one hasn't.
    pub refused: Option<String>,
}

async fn age_asked(
    tx: &mut Tx<'_>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Option<AgeAskedData>, sqlx::Error> {
    let row: Option<(i16, i16, String, Option<String>)> = sqlx::query_as(concat!(
        "SELECT born_year, born_month, ",
        time!("asked_at"),
        ", refused FROM age_requests WHERE tenant = $1 AND account = $2"
    ))
    .bind(tenant.as_str())
    .bind(account)
    .fetch_optional(&mut **tx)
    .await?;
    let decode = |error: std::num::TryFromIntError| sqlx::Error::Decode(Box::new(error));
    row.map(|(year, month, asked, refused)| {
        Ok(AgeAskedData {
            born: Born {
                year: u16::try_from(year).map_err(decode)?,
                month: u8::try_from(month).map_err(decode)?,
            },
            asked,
            refused,
        })
    })
    .transpose()
}
