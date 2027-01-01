//! Rooms in Postgres.
//!
//! Every query runs in a transaction for one tenant ([`db::begin`]), names the tenant in its
//! `WHERE` clause and writes it into every row, so a room is found only in its own tenant.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_board::board::{Kept, Since};
use hushfire_board::{BoardError, Saved, SetupChanges, TeamId, Wish};
use hushfire_engine::id::{BatchIndex, FreeTextRef, Name, SeatId};
use hushfire_engine::log::Batch;
use hushfire_engine::screen::message::Aid;
use sqlx::PgPool;
use sqlx::types::Json;
use uuid::Uuid;

mod blocked;
pub mod chat;
mod discord;
mod moderated;
mod names;
pub mod pages;
mod places;
mod teams;
pub mod voice;
mod watching;
mod wishes;

pub use moderated::{Known, Moderation, lock_down};
pub use names::{called_now, give_name_back, take_name};
pub use places::{Found, delete_in, for_teens_only, rooms_in};
pub use watching::watched;

use super::identity::{KeyHash, RoomId};
use super::nodes::NodesError;
use super::protocol::{ChatRules, Introduction, Lock, PersonId, WhichNarrator};
use crate::db::{self, TenantTx};
use crate::moderation::Someone;
use crate::moderation::actions::{self, InRoom};
use crate::moderation::store::{self as moderation, NewReport};
use crate::played::protocol::Recaps;
use crate::retention::Keeping;
use crate::safety::{Age, AgeBand, AgeGiven, Audience, Country, Other, Person, Tie, UnknownValue};
use crate::spaces::{GroupId, Place, SpaceId};
use crate::tenant::TenantId;
use voice::StoredVoice;

/// Why a room can't be read or written.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// A query failed. A clash on a batch's number means another server runs this room now.
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    /// A game can't be read or written.
    #[error(transparent)]
    Game(#[from] BoardError),
    /// A batch can't be read or written.
    #[error("a batch can't be read: {0}")]
    Batch(#[from] serde_json::Error),
    /// A number in the database is out of range.
    #[error("a number in the database is out of range")]
    Range(#[from] std::num::TryFromIntError),
    /// Another server has started a game in this room.
    #[error("another server runs this room now")]
    Replaced,
    /// It runs on another server, which can't be reached.
    #[error(transparent)]
    Elsewhere(#[from] NodesError),
    /// A stored value isn't one this build knows.
    #[error(transparent)]
    Unknown(#[from] UnknownValue),
}

/// Someone in a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// Their number.
    pub id: PersonId,
    /// How their device is recognised.
    pub key: KeyHash,
    /// What they're called.
    pub intro: Introduction,
    /// Their account's picture when they came in, or nothing for the one made from their name. It stays the
    /// same while they're here, so changing it can't tell anyone anything.
    pub picture: Option<String>,
    /// The photo on their profile when they came in, until it's deleted or taken down. Only some people are
    /// shown it.
    pub photo: Option<Uuid>,
    /// Their age band. It's never sent to anyone.
    pub age: Age,
    /// Their account's rough country, if it has one. It's never sent to anyone.
    pub country: Option<Country>,
    /// Whether they play or run the game.
    pub part: Part,
    /// Their account, if they have one here. It's never sent to anyone.
    pub account: Option<Uuid>,
    /// What they'd rather be dealt. It's never sent to anyone else.
    pub wish: Wish,
}

/// What someone in a room does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    /// Runs the game, and alone can go back, end it or change the room's settings. A room has one.
    Lead,
    /// Runs the game with the lead.
    CoNarrator,
    /// Leads a room whose games the rules run, and plays in them. They see what any player does
    /// ([ADR 0071](../../../../docs/adr/0071-rooms-without-a-narrator.md)).
    Host,
    /// Plays, or waits for a seat.
    Player,
    /// Stands by in a listed game's room, and plays once they're given a seat
    /// ([ADR 0116](../../../../docs/adr/0116-joining-a-listed-game.md)).
    Standby,
    /// Watches, and never plays ([ADR 0096](../../../../docs/adr/0096-watching-a-room.md)).
    Watcher,
}

impl Member {
    /// Them, as the safety rules see them in the room.
    #[must_use]
    pub fn person(&self) -> Person {
        Person {
            country: self.country,
            ..Person::guest(self.age)
        }
    }

    /// Them, as someone else in the room the rules are asked about.
    #[must_use]
    pub fn other(&self, blocked: bool) -> Other {
        Other {
            band: self.age.band,
            tie: Tie::Strangers,
            blocked,
            country: self.country,
        }
    }

    /// Whether they run the game, leading or not, and so see everything.
    #[must_use]
    pub fn runs(&self) -> bool {
        matches!(self.part, Part::Lead | Part::CoNarrator)
    }

    /// Whether they lead those who run the game, or host it.
    #[must_use]
    pub fn leads(&self) -> bool {
        matches!(self.part, Part::Lead | Part::Host)
    }

    /// Who a record says they are: their account, if they have one.
    #[must_use]
    pub fn someone(&self) -> Someone {
        self.account
            .map_or(Someone::Guest(self.id), Someone::Account)
    }
}

/// Where a new room is, and whom it's for. A private room opened by a guest has none of these.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Belongs {
    /// The space or group it's in.
    pub scope: Option<Uuid>,
    /// The listing it's the room of.
    pub listing: Option<Uuid>,
    /// Those who were put together to play in it.
    pub party: Option<Uuid>,
    /// The league its games count in.
    pub league: Option<Uuid>,
}

/// A room as it was left.
#[derive(Debug)]
pub struct Stored {
    /// Who it's for.
    pub audience: Audience,
    /// The space or group it's in, and its name. A private room has none.
    pub place: Option<(Place, String)>,
    /// The listing whose game it's the room of.
    pub listing: Option<Uuid>,
    /// Those who were put together to play in it, if they were.
    pub party: Option<Uuid>,
    /// The league its games count in, and its name.
    pub league: Option<(Uuid, String)>,
    /// Who can see how its games went, if it's in a space.
    pub recaps: Option<Recaps>,
    /// The space that's in, or is.
    pub space: Option<SpaceId>,
    /// The game it plays, by its id in the games' catalog.
    pub plays: String,
    /// The version of its pack it plays, by its fingerprint, unless that comes with the app.
    pub pack: Option<String>,
    /// The modifiers its games are played with.
    pub modifiers: BTreeSet<Name>,
    /// What's changed of its game's setup.
    pub changes: SetupChanges,
    /// Whether it spreads teams around ([ADR 0084](../../../../docs/adr/0084-spreading-teams-around.md)).
    pub spreads_teams: bool,
    /// Whether players choose where they sit.
    pub chooses_seats: bool,
    /// Who's Narrator 1 and who's Narrator 2, in games that have two.
    pub two: BTreeMap<WhichNarrator, PersonId>,
    /// The aids its players do without.
    pub without: BTreeSet<Aid>,
    /// Everyone in it: the Narrator, the players in the order they sit, then anyone who watches.
    pub members: Vec<Member>,
    /// The game being played, and its number.
    pub game: Option<(i32, Saved)>,
    /// Who holds each seat in the game being played
    /// ([ADR 0035](../../../../docs/adr/0035-room-seats.md)).
    pub seats: BTreeMap<SeatId, PersonId>,
    /// Whether it relays an in-person game run on the Narrator's device
    /// ([ADR 0037](../../../../docs/adr/0037-in-person-relay-and-backup.md)).
    pub relayed: bool,
    /// Who locked it, if it's locked.
    pub locked: Option<Lock>,
    /// The highest number anyone in it has had.
    pub last_person: u16,
    /// Who moderators took out of it, and the warnings nobody has seen.
    pub told: Vec<InRoom>,
    /// Who its Narrator has stopped writing where other players read.
    pub muted: BTreeSet<PersonId>,
    /// The messages moderators have taken down.
    pub taken: BTreeSet<Uuid>,
    /// The rules for its chat.
    pub chat_rules: ChatRules,
    /// The controls over its voice.
    pub voice: StoredVoice,
    /// The end of the link people watch it from, if they can.
    pub watch: Option<RoomId>,
}

/// How many reports one account can make in rooms in a day.
pub const MOST_REPORTS_A_DAY: i64 = 30;

fn age_of(band: &str, given: &str) -> Result<Age, UnknownValue> {
    Ok(Age {
        band: AgeBand::parse(band)?,
        given: AgeGiven::parse(given)?,
    })
}

/// What someone does in a room with a Narrator, as its table keeps it.
fn part_of(leads: bool, helps: bool, (stands_by, watches): (bool, bool)) -> Part {
    match (leads, helps) {
        _ if watches => Part::Watcher,
        _ if stands_by => Part::Standby,
        (true, _) => Part::Lead,
        (false, true) => Part::CoNarrator,
        (false, false) => Part::Player,
    }
}

/// A person's row, as it's read.
type PersonRow = (
    i32,
    Vec<u8>,
    String,
    Option<String>,
    Option<String>,
    String,
    String,
    bool,
    bool,
    Option<i32>,
    Option<Uuid>,
    Option<Uuid>,
    bool,
    Vec<String>,
    bool,
    bool,
);

/// A room's row, as it's read.
#[derive(sqlx::FromRow)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a column that's on or off"
)]
struct RoomRow {
    game: Option<i32>,
    audience: String,
    plays: String,
    pack: Option<String>,
    modifiers: Vec<String>,
    changes: Option<Json<SetupChanges>>,
    spread_teams: bool,
    choose_seats: bool,
    without: Vec<String>,
    relayed: bool,
    by_rules: bool,
    locked: Option<String>,
    last_person: i32,
    scope: Option<Uuid>,
    listing: Option<Uuid>,
    party: Option<Uuid>,
    league: Option<Uuid>,
    league_name: Option<String>,
    recaps: Option<Recaps>,
    kind: Option<String>,
    parent: Option<Uuid>,
    called: Option<String>,
    watch: Option<String>,
}

impl RoomRow {
    /// The space it's in, or its group is.
    fn space(&self) -> Option<SpaceId> {
        self.parent.or(self.scope).map(SpaceId)
    }

    /// The space or group it's in. Someone's personal space is only theirs, and has no rules of its own.
    fn place(&mut self) -> Option<(Place, String)> {
        let place = match (self.scope?, self.kind.as_deref()?) {
            (id, "space") => Place::Space(SpaceId(id)),
            (id, "group") => Place::Group(GroupId(id)),
            _ => return None,
        };
        Some((place, self.called.take()?))
    }
}

/// The modifiers a room was opened with. Whether its game still takes them is for its table to say.
fn chosen(modifiers: &[String]) -> BTreeSet<Name> {
    let named = modifiers.iter().map(Name::new).collect::<Result<_, _>>();
    named.unwrap_or_default()
}

/// The aids a room is without. One this version doesn't have is nothing to leave out.
fn aids(named: &[String]) -> BTreeSet<Aid> {
    let all = Aid::ALL.into_iter();
    all.filter(|aid| named.iter().any(|name| name == aid.as_str()))
        .collect()
}

/// What a new room's games are.
#[derive(Debug, Clone)]
pub struct Games<'a> {
    /// The game it plays, by its id in the games' catalog.
    pub plays: &'a str,
    /// The version of its pack they're played with, by its fingerprint, unless that comes with the app.
    pub pack: Option<String>,
    /// The modifiers they're played with.
    pub modifiers: BTreeSet<Name>,
    /// What's changed of their setup.
    pub changes: SetupChanges,
    /// Whether they spread teams around ([ADR 0084](../../../../docs/adr/0084-spreading-teams-around.md)).
    pub spread_teams: bool,
    /// The aids their players do without.
    pub without: BTreeSet<Aid>,
}

/// One room's rows, in one tenant.
#[derive(Debug, Clone)]
pub struct Store {
    db: PgPool,
    tenant: TenantId,
    room: RoomId,
    keeping: Keeping,
}

impl Store {
    /// The rows of one room in a tenant.
    #[must_use]
    pub fn new(db: PgPool, tenant: TenantId, room: RoomId) -> Self {
        Self {
            db,
            tenant,
            room,
            keeping: Keeping::default(),
        }
    }

    /// The same rows, kept as long as an operator chose.
    #[must_use]
    pub fn keeping(self, keeping: Keeping) -> Self {
        Self { keeping, ..self }
    }

    /// The room's id.
    #[must_use]
    pub fn room(&self) -> &str {
        self.room.as_str()
    }

    /// Keeps a report made in the room, unless its reporter has made `most` here in the past hour,
    /// or their account has made [`MOST_REPORTS_A_DAY`] anywhere.
    /// Returns its id, if it's kept.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database fails.
    pub async fn report(&self, report: &NewReport, most: i64) -> Result<Option<Uuid>, StoreError> {
        let mut tx = self.begin().await?;
        if let Some(by) = report.reporter
            && moderation::made_lately(&mut tx, &self.tenant, self.room(), by).await? >= most
        {
            return Ok(None);
        }
        if let Some(Someone::Account(account)) = report.reporter
            && moderation::made_today(&mut tx, &self.tenant, account).await? >= MOST_REPORTS_A_DAY
        {
            return Ok(None);
        }
        let id = moderation::file_report(&mut tx, &self.tenant, report).await?;
        tx.commit().await?;
        moderation::announce(id, report.category);
        Ok(Some(id))
    }

    /// One of the room's games, and whether it's the one the room has open. `None` if there's no
    /// such game, or it has been deleted.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if it can't be read.
    pub async fn game(&self, number: i32) -> Result<Option<(Saved, bool)>, StoreError> {
        let mut tx = self.begin().await?;
        let open: Option<bool> = sqlx::query_scalar(
            "SELECT coalesce(r.game = g.game, false) FROM room_games AS g
             JOIN rooms AS r ON r.tenant = $1 AND r.id = g.room
             WHERE g.tenant = $1 AND g.room = $2 AND g.game = $3",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(number)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(open) = open else {
            return Ok(None);
        };
        let saved = self.load_game(&mut tx, number).await?;
        tx.commit().await?;
        Ok(Some((saved, open)))
    }

    async fn begin(&self) -> Result<TenantTx, StoreError> {
        Ok(db::begin(&self.db, &self.tenant).await?)
    }

    /// Opens a new room for an audience and its games, with its Narrator or host. A room that relays an in-person game has the hash of the proof that restores it.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn create(
        &self,
        belongs: Belongs,
        audience: Audience,
        games: &Games<'_>,
        narrator: &Member,
        restore: Option<&KeyHash>,
    ) -> Result<(), StoreError> {
        let modifiers: Vec<&str> = games.modifiers.iter().map(Name::as_str).collect();
        let without: Vec<&str> = games.without.iter().map(|aid| aid.as_str()).collect();
        let mut tx = self.begin().await?;
        sqlx::query(
            "INSERT INTO rooms (tenant, id, audience, plays, relayed, restore_hash, scope, by_rules,
                 modifiers, spread_teams, without, pack, changes, listing, party, league)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(audience.as_str())
        .bind(games.plays)
        .bind(restore.is_some())
        .bind(restore.map(|hash| hash.0.clone()))
        .bind(belongs.scope)
        .bind(narrator.part == Part::Host)
        .bind(modifiers)
        .bind(games.spread_teams)
        .bind(without)
        .bind(games.pack.as_deref())
        .bind(Some(&games.changes).filter(|c| !c.is_empty()).map(Json))
        .bind(belongs.listing)
        .bind(belongs.party)
        .bind(belongs.league)
        .execute(&mut *tx)
        .await?;
        insert(&mut tx, self, narrator, 0).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Whether the room exists.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be read.
    pub async fn exists(&self) -> Result<bool, StoreError> {
        let mut tx = self.begin().await?;
        let exists =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM rooms WHERE tenant = $1 AND id = $2)")
                .bind(self.tenant.as_str())
                .bind(self.room.as_str())
                .fetch_one(&mut *tx)
                .await?;
        tx.commit().await?;
        Ok(exists)
    }

    /// Reads the room, or `None` if there's no such room.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if it can't be read.
    pub async fn load(&self) -> Result<Option<Stored>, StoreError> {
        let mut tx = self.begin().await?;
        let Some(mut found) = self.room_row(&mut tx).await? else {
            return Ok(None);
        };
        let rows: Vec<PersonRow> = sqlx::query_as(
            "SELECT person, key_hash, name, pronouns, picture, age_band, age_given, narrator,
                    co_narrator, seat, account, photo, rather_simple, rather_not, watches, stands_by
             FROM room_people WHERE tenant = $1 AND room = $2 ORDER BY place, person",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .fetch_all(&mut *tx)
        .await?;
        let known = self.who_they_are(&mut tx).await?;
        let mut seats = BTreeMap::new();
        let mut members = rows
            .into_iter()
            .map(
                |(
                    person,
                    key,
                    name,
                    pronouns,
                    picture,
                    band,
                    given,
                    leads,
                    helps,
                    seat,
                    account,
                    photo,
                    simple,
                    avoids,
                    watches,
                    stands_by,
                )| {
                    let id = PersonId(u16::try_from(person)?);
                    if let Some(seat) = seat {
                        seats.insert(SeatId(u16::try_from(seat)?), id);
                    }
                    Ok(Member {
                        id,
                        key: KeyHash(key),
                        intro: Introduction { name, pronouns },
                        picture,
                        photo,
                        age: age_of(&band, &given)?,
                        country: known.get(&id).and_then(|known| known.country),
                        part: if found.by_rules && leads {
                            Part::Host
                        } else {
                            part_of(leads, helps, (stands_by, watches))
                        },
                        account,
                        wish: wishes::read(simple, avoids),
                    })
                },
            )
            .collect::<Result<Vec<_>, StoreError>>()?;
        // Whoever stands by or watches takes a place among the players, and is listed after them.
        members.sort_by_key(|m| m.part.max(Part::Player));
        let highest = members.iter().map(|m: &Member| m.id.0).max().unwrap_or(0);
        let told = actions::in_room(&mut tx, &self.tenant, self.room()).await?;
        let muted = self.muted(&mut tx).await?;
        let taken = self.taken(&mut tx).await?;
        let chat_rules = self.chat_rules(&mut tx).await?;
        let voice = self.voice(&mut tx).await?;
        let two = self.two(&mut tx).await?;
        let game = self.game_now(&mut tx, found.game).await?;
        tx.commit().await?;
        Ok(Some(Stored {
            audience: Audience::parse(&found.audience)?,
            space: found.space(),
            place: found.place(),
            listing: found.listing,
            party: found.party,
            league: found.league.zip(found.league_name),
            recaps: found.recaps,
            modifiers: chosen(&found.modifiers),
            changes: found.changes.map_or_default(|Json(changes)| changes),
            spreads_teams: found.spread_teams,
            chooses_seats: found.choose_seats,
            two,
            without: aids(&found.without),
            plays: found.plays,
            pack: found.pack,
            members,
            game,
            seats,
            relayed: found.relayed,
            locked: found.locked.as_deref().map(Lock::parse).transpose()?,
            last_person: highest.max(u16::try_from(found.last_person)?),
            told,
            muted,
            taken,
            chat_rules,
            voice,
            watch: found.watch.and_then(|link| link.parse().ok()),
        }))
    }

    /// Lets players choose where they sit, or not any more.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn choose_seats(&self, on: bool) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        sqlx::query("UPDATE rooms SET choose_seats = $3 WHERE tenant = $1 AND id = $2")
            .bind(self.tenant.as_str())
            .bind(self.room.as_str())
            .bind(on)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Keeps who's Narrator 1 and who's Narrator 2.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn keep_two(
        &self,
        two: &BTreeMap<WhichNarrator, PersonId>,
    ) -> Result<(), StoreError> {
        let person = |which| two.get(&which).map(|person| i32::from(person.0));
        let mut tx = self.begin().await?;
        sqlx::query(
            "UPDATE room_people SET narrates_as =
                 CASE person WHEN $3 THEN 1 WHEN $4 THEN 2 END
             WHERE tenant = $1 AND room = $2",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(person(WhichNarrator::One))
        .bind(person(WhichNarrator::Two))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn two(
        &self,
        tx: &mut TenantTx,
    ) -> Result<BTreeMap<WhichNarrator, PersonId>, StoreError> {
        let rows: Vec<(i32, bool)> = sqlx::query_as(
            "SELECT person, narrates_as = 1 FROM room_people
             WHERE tenant = $1 AND room = $2 AND narrates_as IS NOT NULL",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .fetch_all(&mut **tx)
        .await?;
        let read = |(person, first)| {
            let which = if first {
                WhichNarrator::One
            } else {
                WhichNarrator::Two
            };
            Ok((which, PersonId(u16::try_from(person)?)))
        };
        rows.into_iter().map(read).collect()
    }

    async fn room_row(&self, tx: &mut TenantTx) -> Result<Option<RoomRow>, StoreError> {
        Ok(sqlx::query_as(
            "SELECT r.game, r.audience, r.plays, r.pack, r.modifiers, r.changes, r.spread_teams, r.choose_seats, r.without, r.relayed, r.by_rules, r.locked, r.last_person, r.scope, r.listing, r.party, r.watch,
                 s.kind, s.parent, s.name AS called, r.league, l.name AS league_name, (
                     SELECT p.recaps FROM scopes AS p
                     WHERE p.tenant = $1 AND p.id = coalesce(s.parent, s.id)) AS recaps
             FROM rooms AS r LEFT JOIN scopes AS s ON s.tenant = $1 AND s.id = r.scope
             LEFT JOIN leagues AS l ON l.tenant = $1 AND l.id = r.league
             WHERE r.tenant = $1 AND r.id = $2",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .fetch_optional(&mut **tx)
        .await?)
    }

    async fn game_now(
        &self,
        tx: &mut TenantTx,
        number: Option<i32>,
    ) -> Result<Option<(i32, Saved)>, StoreError> {
        Ok(match number {
            Some(number) => Some((number, self.load_game(tx, number).await?)),
            None => None,
        })
    }

    async fn load_game(&self, tx: &mut TenantTx, number: i32) -> Result<Saved, StoreError> {
        let header: String = sqlx::query_scalar(
            "SELECT header FROM room_games WHERE tenant = $1 AND room = $2 AND game = $3",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(number)
        .fetch_one(&mut **tx)
        .await?;
        let batches: Vec<(String, i64)> = sqlx::query_as(
            "SELECT body, accepted_at FROM room_batches
             WHERE tenant = $1 AND room = $2 AND game = $3 ORDER BY batch",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(number)
        .fetch_all(&mut **tx)
        .await?;
        // Words that are too old to keep are left for the sweep, and never used again.
        let texts: Vec<(i64, String, i64, i64)> = sqlx::query_as(
            "SELECT id, words, written_at, batch FROM room_texts
             WHERE tenant = $1 AND room = $2 AND game = $3 AND written_at >=
                   extract(epoch FROM now() - make_interval(days => (SELECT chat_days($1, $2, $4))))::bigint",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(number)
        .bind(i32::from(self.keeping.chat))
        .fetch_all(&mut **tx)
        .await?;
        let mut saved = Saved::parse(&header)?;
        for (id, words, at, batch) in texts {
            let kept = Kept {
                words,
                at: u32::try_from(at)?,
                batch: BatchIndex(u64::try_from(batch)?),
            };
            saved.keep(FreeTextRef(u64::try_from(id)?), kept);
        }
        for (body, at) in batches {
            let batch: Batch = serde_json::from_str(&body)?;
            saved
                .push(batch, u32::try_from(at)?)
                .map_err(BoardError::from)?;
        }
        Ok(saved)
    }

    /// Adds someone at a place round the table.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn add(&self, member: &Member, place: usize) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        insert(&mut tx, self, member, place).await?;
        sqlx::query(
            "UPDATE rooms SET active_at = now(), last_person = greatest(last_person, $3)
             WHERE tenant = $1 AND id = $2",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(i32::from(member.id.0))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Takes someone out, with their name.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn remove(&self, person: PersonId) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        sqlx::query("DELETE FROM room_people WHERE tenant = $1 AND room = $2 AND person = $3")
            .bind(self.tenant.as_str())
            .bind(self.room.as_str())
            .bind(i32::from(person.0))
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Makes someone an account's, with the age they have in the room from now on.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn give_account(
        &self,
        person: PersonId,
        account: Uuid,
        age: Age,
    ) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        sqlx::query(
            "UPDATE room_people SET account = $4, age_band = $5, age_given = $6
             WHERE tenant = $1 AND room = $2 AND person = $3",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(i32::from(person.0))
        .bind(account)
        .bind(age.band.as_str())
        .bind(age.given.as_str())
        .execute(&mut *tx)
        .await?;
        // What they wrote as a guest is the account's too, to download or delete.
        sqlx::query(
            "UPDATE room_messages SET account = $4
             WHERE tenant = $1 AND room = $2 AND person = $3 AND account IS NULL",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(i32::from(person.0))
        .bind(account)
        .execute(&mut *tx)
        .await?;
        moderation::was_here(&mut tx, &self.tenant, self.room(), account).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Writes the order people sit in.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn arrange(&self, members: &[Member]) -> Result<(), StoreError> {
        let people: Vec<i32> = members.iter().map(|m| i32::from(m.id.0)).collect();
        let mut tx = self.begin().await?;
        sqlx::query(
            "UPDATE room_people AS p SET place = o.place
             FROM unnest($3::integer[]) WITH ORDINALITY AS o (person, place)
             WHERE p.tenant = $1 AND p.room = $2 AND p.person = o.person",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(people)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Starts a game with these people in these seats, and returns its number.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn start(
        &self,
        saved: &Saved,
        seats: &BTreeMap<SeatId, PersonId>,
    ) -> Result<i32, StoreError> {
        let header = saved.without_batches()?;
        let mut tx = self.begin().await?;
        let number: i32 = sqlx::query_scalar(
            "INSERT INTO room_games (tenant, room, game, header)
             SELECT $1, $2, COALESCE(max(game), 0) + 1, $3 FROM room_games
             WHERE tenant = $1 AND room = $2
             RETURNING game",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(header)
        .fetch_one(&mut *tx)
        .await?;
        let set = sqlx::query(
            "UPDATE rooms SET game = $3 WHERE tenant = $1 AND id = $2 AND game IS NULL",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(number)
        .execute(&mut *tx)
        .await?;
        if set.rows_affected() != 1 {
            return Err(StoreError::Replaced);
        }
        let (held, people): (Vec<i32>, Vec<i32>) = seats
            .iter()
            .map(|(seat, person)| (i32::from(seat.0), i32::from(person.0)))
            .unzip();
        sqlx::query(
            "UPDATE room_people AS p SET seat = s.seat
             FROM unnest($3::integer[], $4::integer[]) AS s (seat, person)
             WHERE p.tenant = $1 AND p.room = $2 AND p.person = s.person",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(held)
        .bind(people)
        .execute(&mut *tx)
        .await?;
        append(&mut tx, self, number, saved, 0, None).await?;
        touch(&mut tx, self).await?;
        tx.commit().await?;
        Ok(number)
    }

    /// Notes whether one of the room's games is over.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn set_ended(&self, game: i32, ended: bool) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        sqlx::query(
            "UPDATE room_games SET ended = $4 WHERE tenant = $1 AND room = $2 AND game = $3",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(game)
        .bind(ended)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Writes the batches after the first `written`, and the words they kept, which `by` wrote.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written, or another server has written
    /// them first.
    pub async fn record(
        &self,
        number: i32,
        saved: &Saved,
        written: usize,
        by: Option<PersonId>,
    ) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        append(&mut tx, self, number, saved, written, by).await?;
        touch(&mut tx, self).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Gives someone a seat in the game being played, which nobody else holds from now on.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn seat(&self, person: PersonId, seat: SeatId) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        sqlx::query(
            "UPDATE room_people SET seat = NULL WHERE tenant = $1 AND room = $2 AND seat = $3",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(i32::from(seat.0))
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE room_people SET seat = $3, stands_by = false WHERE tenant = $1 AND room = $2 AND person = $4",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(i32::from(seat.0))
        .bind(i32::from(person.0))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Has someone who stands by play from the next game on.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn stand_in(&self, person: PersonId) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        sqlx::query(
            "UPDATE room_people SET stands_by = false WHERE tenant = $1 AND room = $2 AND person = $3",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(i32::from(person.0))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Takes away someone's seat in the game being played. They wait to be seated again.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn unseat(&self, person: PersonId) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        sqlx::query(
            "UPDATE room_people SET seat = NULL WHERE tenant = $1 AND room = $2 AND person = $3",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(i32::from(person.0))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Keeps a relayed game's backup, encrypted on its board, in place of the last one, if `key`
    /// is the Narrator's. Says whether it was kept.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn back_up(&self, key: &KeyHash, backup: &[u8]) -> Result<bool, StoreError> {
        let mut tx = self.begin().await?;
        let kept = sqlx::query(
            "UPDATE rooms SET backup = $3, backup_at = now(), active_at = now()
             WHERE tenant = $1 AND id = $2 AND relayed AND EXISTS (
                 SELECT 1 FROM room_people
                 WHERE tenant = $1 AND room = $2 AND narrator AND key_hash = $4
             )",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(backup)
        .bind(key.0.clone())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(kept.rows_affected() == 1)
    }

    /// Gives a relayed game's Narrator a new key, if `proof` hashes to what the room keeps. The
    /// old key no longer works. Says whether the proof was right.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn restore(&self, proof: &KeyHash, key: &KeyHash) -> Result<bool, StoreError> {
        let mut tx = self.begin().await?;
        let changed = sqlx::query(
            "UPDATE room_people SET key_hash = $4
             WHERE tenant = $1 AND room = $2 AND narrator AND EXISTS (
                 SELECT 1 FROM rooms
                 WHERE tenant = $1 AND id = $2 AND relayed AND restore_hash = $3
             )",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(proof.0.clone())
        .bind(key.0.clone())
        .execute(&mut *tx)
        .await?;
        let restored = changed.rows_affected() == 1;
        if restored {
            touch(&mut tx, self).await?;
        }
        tx.commit().await?;
        Ok(restored)
    }

    /// Whether `proof` would restore the room's game.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be read.
    pub async fn can_restore(&self, proof: &KeyHash) -> Result<bool, StoreError> {
        let mut tx = self.begin().await?;
        let can = sqlx::query_scalar(
            "SELECT EXISTS (
                 SELECT 1 FROM rooms WHERE tenant = $1 AND id = $2 AND relayed AND restore_hash = $3)",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(proof.0.clone())
        .fetch_one(&mut *tx)
        .await?;
        Ok(can)
    }

    /// A relayed game's last backup, encrypted as its board sent it, if `key` is the Narrator's.
    /// `None` if it isn't, or the room doesn't relay a game; `Some(None)` if there's no backup yet.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be read.
    pub async fn backup(&self, key: &KeyHash) -> Result<Option<Option<Vec<u8>>>, StoreError> {
        let mut tx = self.begin().await?;
        let backup = sqlx::query_scalar(
            "SELECT backup FROM rooms
             WHERE tenant = $1 AND id = $2 AND relayed AND EXISTS (
                 SELECT 1 FROM room_people
                 WHERE tenant = $1 AND room = $2 AND narrator AND key_hash = $3
             )",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(key.0.clone())
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(backup)
    }

    /// Goes back to the lobby. The game's log stays until the room is deleted.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn finish(&self, teams: &BTreeMap<PersonId, TeamId>) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        teams::keep(&mut tx, self, teams).await?;
        sqlx::query(
            "UPDATE rooms SET game = NULL, active_at = now() WHERE tenant = $1 AND id = $2",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE room_people SET seat = NULL WHERE tenant = $1 AND room = $2")
            .bind(self.tenant.as_str())
            .bind(self.room.as_str())
            .execute(&mut *tx)
            .await?;
        voice::give_back(&mut tx, self).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Has the room play another version of its game's pack.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn play_version(&self, pack: Option<&str>) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        sqlx::query("UPDATE rooms SET pack = $3 WHERE tenant = $1 AND id = $2")
            .bind(self.tenant.as_str())
            .bind(self.room.as_str())
            .bind(pack)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Deletes the room and everything in it.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn delete(&self) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        sqlx::query("DELETE FROM rooms WHERE tenant = $1 AND id = $2")
            .bind(self.tenant.as_str())
            .bind(self.room.as_str())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}

/// The rooms an account is in, the last used first, and its name in each. It leaves out any it was
/// removed from, and any it only watches: those are entered by their watch link.
///
/// # Errors
///
/// Returns an error if the database can't be read.
pub async fn rooms_of(
    tx: &mut TenantTx,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Vec<(String, String)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT r.id, p.name FROM room_people AS p
         JOIN rooms AS r ON r.tenant = p.tenant AND r.id = p.room
         WHERE p.tenant = $1 AND p.account = $2 AND NOT p.watches AND NOT EXISTS (
             SELECT 1 FROM moderation_actions AS a
             WHERE a.tenant = $1 AND a.kind = 'remove-from-game' AND a.scope = r.id
               AND (a.subject = $2 OR a.subject_person = p.person) AND a.lifted_at IS NULL)
         ORDER BY r.active_at DESC, r.id",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_all(&mut **tx)
    .await
}

async fn touch(tx: &mut TenantTx, store: &Store) -> Result<(), StoreError> {
    sqlx::query("UPDATE rooms SET active_at = now() WHERE tenant = $1 AND id = $2")
        .bind(store.tenant.as_str())
        .bind(store.room.as_str())
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn insert(
    tx: &mut TenantTx,
    store: &Store,
    member: &Member,
    place: usize,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO room_people
         (tenant, room, person, key_hash, name, pronouns, age_band, age_given, narrator, place,
          account, picture, photo, watches, stands_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12,
                 (SELECT id FROM photos WHERE tenant = $1 AND id = $13), $14, $15)",
    )
    .bind(store.tenant.as_str())
    .bind(store.room.as_str())
    .bind(i32::from(member.id.0))
    .bind(member.key.0.clone())
    .bind(member.intro.name.clone())
    .bind(member.intro.pronouns.clone())
    .bind(member.age.band.as_str())
    .bind(member.age.given.as_str())
    .bind(member.leads())
    .bind(i32::try_from(place)?)
    .bind(member.account)
    .bind(member.picture.clone())
    .bind(member.photo)
    .bind(member.part == Part::Watcher)
    .bind(member.part == Part::Standby)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn append(
    tx: &mut TenantTx,
    store: &Store,
    number: i32,
    saved: &Saved,
    written: usize,
    by: Option<PersonId>,
) -> Result<(), StoreError> {
    let Since { batches, texts } = saved.since(written);
    let new: Vec<(i64, String, u32)> = batches
        .into_iter()
        .map(|(batch, at)| {
            let index = i64::try_from(batch.index.0)?;
            Ok((index, serde_json::to_string(batch)?, at))
        })
        .collect::<Result<_, StoreError>>()?;
    for (index, body, at) in new {
        sqlx::query(
            "INSERT INTO room_batches (tenant, room, game, batch, body, accepted_at)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(store.tenant.as_str())
        .bind(store.room.as_str())
        .bind(number)
        .bind(index)
        .bind(body)
        .bind(i64::from(at))
        .execute(&mut **tx)
        .await?;
    }
    for (id, kept) in texts {
        sqlx::query(
            "INSERT INTO room_texts (tenant, room, game, id, words, written_at, batch, written_by)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(store.tenant.as_str())
        .bind(store.room.as_str())
        .bind(number)
        .bind(i64::try_from(id.0)?)
        .bind(kept.words.as_str())
        .bind(i64::from(kept.at))
        .bind(i64::try_from(kept.batch.0)?)
        .bind(by.map(|by| i32::from(by.0)))
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}
