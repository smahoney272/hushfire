//! What people write in a room, in the database. Each message keeps who could read it when it was sent,
//! and every read here names who it's for.

use std::collections::{BTreeMap, BTreeSet};

use hushfire_engine::id::{Name, SeatId};
use uuid::Uuid;

use super::{Store, StoreError, touch};
use crate::db::TenantTx;
use crate::moderation::{Audited, Someone, audit};
use crate::room::protocol::{Channel, ChatRules, PersonId, Reaction, RemovedBy, WillPage};
use crate::safety::UnknownValue;
use crate::tenant::TenantId;

/// How many messages are read at a time in each channel.
pub const PAGE: i64 = 50;

/// How many messages before a reported one are kept with the report, and how many after it.
const BEFORE: i64 = 20;
const AFTER: i64 = 5;

/// A message as it's kept.
#[derive(Clone, PartialEq, Eq)]
#[expect(
    missing_debug_implementations,
    reason = "what someone wrote must not reach the server's logs"
)]
pub struct Message {
    /// Its id.
    pub id: Uuid,
    /// Which of the room's games it was in, unless it's in the room's own channel.
    pub game: Option<i32>,
    /// Its channel.
    pub channel: Channel,
    /// Who wrote it.
    pub person: PersonId,
    /// The seat they had.
    pub seat: Option<SeatId>,
    /// Who could read it besides the Narrator, or `None` for everyone in the room.
    pub readers: Option<BTreeSet<PersonId>>,
    /// Whether its readers aren't told who wrote it.
    pub unnamed: bool,
    /// Whether it's only for its readers, so the Narrator can't read it.
    pub sealed: bool,
    /// Who it's whispered to, if it is.
    pub whispered_to: Option<SeatId>,
    /// Whose death it was found with, if it's a will or a note.
    pub found: Option<Found>,
    /// Whether its writer ran the game then.
    pub narrator: bool,
    /// Its words, even once it's been taken down.
    pub words: String,
    /// What it said before each time its writer changed it, the first first. Players are never sent them.
    pub earlier_words: Vec<String>,
    /// The role it claims, if it claims one.
    pub claim: Option<Name>,
    /// When it was sent, in seconds since 1970.
    pub at: u32,
    /// Who took it down, if anyone has.
    pub removed: Option<RemovedBy>,
    /// What people have marked it with.
    pub reactions: Vec<Mark>,
}

/// The death a will or a note was found with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    /// Who died.
    pub victim: SeatId,
    /// Which of their deaths it was, from 1.
    pub nth: u32,
    /// What it is.
    pub page: WillPage,
}

/// Someone's reaction to a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    /// Who.
    pub person: PersonId,
    /// What they marked it with.
    pub reaction: Reaction,
    /// Whether the message's readers aren't told who.
    pub unnamed: bool,
}

/// Whose messages to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reader {
    /// The Narrator, who reads everything but what's said in side rooms and whispers.
    Narrator,
    /// Anyone else, who reads what they could when it was sent.
    Person(PersonId),
}

impl Reader {
    /// The person to look for among each message's readers, or `None` for the Narrator.
    fn among(self) -> Option<i32> {
        match self {
            Self::Narrator => None,
            Self::Person(person) => Some(i32::from(person.0)),
        }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    game: Option<i32>,
    channel: Option<String>,
    line: Option<i32>,
    among: Option<Vec<i32>>,
    person: i32,
    seat: Option<i32>,
    readers: Option<Vec<i32>>,
    unnamed: bool,
    sealed: bool,
    whispered_to: Option<i32>,
    found_with: Option<i32>,
    found_death: Option<i32>,
    found_page: Option<String>,
    narrator: bool,
    words: String,
    earlier_words: Vec<String>,
    claim: Option<String>,
    at: i64,
    removed: Option<String>,
    /// How many there are in its channel up to and including it, the latest being 1.
    back: i64,
}

fn name(stored: String) -> Result<Name, UnknownValue> {
    Name::new(stored.clone()).map_err(|_| UnknownValue(stored))
}

impl Row {
    fn read(self) -> Result<Message, StoreError> {
        let person = |id: i32| u16::try_from(id).map(PersonId);
        let seat = |seat: Option<i32>| seat.map(|s| u16::try_from(s).map(SeatId)).transpose();
        let among = self.among.into_iter().flatten().map(|s| seat(Some(s)));
        let among = among.collect::<Result<Vec<_>, _>>()?;
        let found = match (seat(self.found_with)?, self.found_death, self.found_page) {
            (Some(victim), Some(nth), Some(page)) => Some(Found {
                victim,
                nth: u32::try_from(nth)?,
                page: WillPage::parse(&page)?,
            }),
            _ => None,
        };
        let readers = self.readers.map(|r| r.into_iter().map(person).collect());
        Ok(Message {
            id: self.id,
            game: self.game,
            channel: Channel {
                id: self.channel.map(name).transpose()?,
                line: seat(self.line)?,
                among: among.into_iter().flatten().collect(),
            },
            person: person(self.person)?,
            seat: seat(self.seat)?,
            readers: readers.transpose()?,
            unnamed: self.unnamed,
            sealed: self.sealed,
            whispered_to: seat(self.whispered_to)?,
            found,
            narrator: self.narrator,
            words: self.words,
            earlier_words: self.earlier_words,
            claim: self.claim.map(name).transpose()?,
            at: u32::try_from(self.at)?,
            removed: self.removed.as_deref().map(RemovedBy::parse).transpose()?,
            reactions: Vec::new(),
        })
    }
}

/// Reads one more than a page from each channel, latest first, so it's clear whether there are more.
/// Only messages `$3` could read are counted, so how many there are says nothing of the others.
macro_rules! latest {
    ($and:literal) => {
        concat!(
            "SELECT id, game, channel, line, among, person, seat, readers, unnamed, sealed, whispered_to, found_with, found_death, found_page, narrator, words, earlier_words, claim, removed,
                    extract(epoch FROM sent_at)::bigint AS at, back
             FROM (SELECT *, row_number() OVER (PARTITION BY channel, line, among ORDER BY sequence DESC) AS back
                   FROM room_messages
                   WHERE tenant = $1 AND room = $2 AND (game IS NULL OR game = $4)
                     AND (($3::integer IS NULL AND NOT sealed) OR readers IS NULL OR $3 = ANY (readers))
                     AND sent_at > now() - make_interval(days => (SELECT chat_days($1, $2, $5)))",
            $and,
            ") AS m
             WHERE back <= $6 ORDER BY sequence"
        )
    };
}

/// The messages in a page, and the channels with more before it.
pub type Page = (Vec<Message>, Vec<Channel>);

fn page(rows: Vec<Row>) -> Result<Page, StoreError> {
    let mut messages = Vec::with_capacity(rows.len());
    let mut more = Vec::new();
    for row in rows {
        let extra = row.back > PAGE;
        let message = row.read()?;
        if extra {
            more.push(message.channel);
        } else {
            messages.push(message);
        }
    }
    Ok((messages, more))
}

/// The players in a private talk, as they're kept.
fn among(channel: &Channel) -> Option<Vec<i32>> {
    let seats = channel.among.iter().map(|seat| i32::from(seat.0));
    (!channel.among.is_empty()).then(|| seats.collect())
}

impl Store {
    /// The players in each private talk that something was written in, in one of the room's games.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be read.
    pub async fn talks(&self, game: i32) -> Result<BTreeSet<BTreeSet<SeatId>>, StoreError> {
        let mut tx = self.begin().await?;
        let found: Vec<Vec<i32>> = sqlx::query_scalar(
            "SELECT DISTINCT among FROM room_messages
             WHERE tenant = $1 AND room = $2 AND game = $3 AND among IS NOT NULL
               AND sent_at > now() - make_interval(days => (SELECT chat_days($1, $2, $4)))",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(game)
        .bind(i32::from(self.keeping.chat))
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        let seat = |s: i32| u16::try_from(s).map(SeatId).map_err(StoreError::from);
        let talk = |seats: Vec<i32>| seats.into_iter().map(seat).collect();
        found.into_iter().map(talk).collect()
    }

    /// The latest messages `reader` can read in each channel, in the room's own and those of one of its
    /// games, the oldest first.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be read.
    pub async fn latest(&self, reader: Reader, game: Option<i32>) -> Result<Page, StoreError> {
        let mut tx = self.begin().await?;
        let rows = sqlx::query_as(latest!(""))
            .bind(self.tenant.as_str())
            .bind(self.room.as_str())
            .bind(reader.among())
            .bind(game)
            .bind(i32::from(self.keeping.chat))
            .bind(PAGE + 1)
            .fetch_all(&mut *tx)
            .await?;
        let mut page = page(rows)?;
        self.fill_reactions(&mut tx, &mut page.0).await?;
        tx.commit().await?;
        Ok(page)
    }

    /// Those just before a message `reader` can read, in the same channel.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be read.
    pub async fn before(
        &self,
        reader: Reader,
        game: Option<i32>,
        channel: &Channel,
        message: Uuid,
    ) -> Result<Page, StoreError> {
        let mut tx = self.begin().await?;
        let rows = sqlx::query_as(latest!(
            " AND channel IS NOT DISTINCT FROM $7 AND line IS NOT DISTINCT FROM $8
              AND among IS NOT DISTINCT FROM $10 AND sequence < (SELECT b.sequence FROM room_messages AS b
                              WHERE b.tenant = $1 AND b.room = $2 AND b.id = $9
                                AND b.channel IS NOT DISTINCT FROM $7 AND b.line IS NOT DISTINCT FROM $8
                                AND b.among IS NOT DISTINCT FROM $10
                                AND (($3::integer IS NULL AND NOT b.sealed) OR b.readers IS NULL OR $3 = ANY (b.readers)))"
        ))
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(reader.among())
        .bind(game)
        .bind(i32::from(self.keeping.chat))
        .bind(PAGE + 1)
        .bind(channel.id.as_ref().map(|id| id.as_str().to_owned()))
        .bind(channel.line.map(|seat| i32::from(seat.0)))
        .bind(message)
        .bind(among(channel))
        .fetch_all(&mut *tx)
        .await?;
        let mut page = page(rows)?;
        self.fill_reactions(&mut tx, &mut page.0).await?;
        tx.commit().await?;
        Ok(page)
    }

    /// Keeps a message, before anyone is sent it.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn say(&self, message: &Message, account: Option<Uuid>) -> Result<bool, StoreError> {
        let mut tx = self.begin().await?;
        let readers = message.readers.as_ref();
        let readers = readers.map(|r| r.iter().map(|p| i32::from(p.0)).collect::<Vec<_>>());
        let kept = sqlx::query(
            "INSERT INTO room_messages (tenant, id, room, game, channel, line, person, seat, account,
                                        readers, unnamed, words, sent_at, narrator, claim, sealed, whispered_to, among,
                                        found_with, found_death, found_page)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, to_timestamp($13), $14, $15, $16, $17, $18,
                     $19, $20, $21)
             ON CONFLICT (tenant, room, game, found_with, found_death, (found_page = 'note'))
                 WHERE found_with IS NOT NULL DO NOTHING",
        )
        .bind(self.tenant.as_str())
        .bind(message.id)
        .bind(self.room.as_str())
        .bind(message.game)
        .bind(message.channel.id.as_ref().map(|id| id.as_str().to_owned()))
        .bind(message.channel.line.map(|seat| i32::from(seat.0)))
        .bind(i32::from(message.person.0))
        .bind(message.seat.map(|seat| i32::from(seat.0)))
        .bind(account)
        .bind(readers)
        .bind(message.unnamed)
        .bind(message.words.as_str())
        .bind(f64::from(message.at))
        .bind(message.narrator)
        .bind(message.claim.as_ref().map(Name::as_str))
        .bind(message.sealed)
        .bind(message.whispered_to.map(|seat| i32::from(seat.0)))
        .bind(among(&message.channel))
        .bind(message.found.map(|found| i32::from(found.victim.0)))
        .bind(message.found.map(|found| i32::try_from(found.nth).unwrap_or(i32::MAX)))
        .bind(message.found.map(|found| found.page.as_str()))
        .execute(&mut *tx)
        .await?
        .rows_affected();
        touch(&mut tx, self).await?;
        tx.commit().await?;
        Ok(kept > 0)
    }

    /// Takes a message down for `by`, if it's still up and, when it's its writer, theirs. Returns it, or
    /// `None` if nothing was done.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn unsay(
        &self,
        message: Uuid,
        from: PersonId,
        by: RemovedBy,
    ) -> Result<Option<Message>, StoreError> {
        let mut tx = self.begin().await?;
        let row: Option<Row> = sqlx::query_as(
            "UPDATE room_messages SET removed = $4
             WHERE tenant = $1 AND room = $2 AND id = $3 AND removed IS NULL
               AND (($4 <> 'writer' AND NOT sealed) OR person = $5)
             RETURNING id, game, channel, line, among, person, seat, readers, unnamed, sealed, whispered_to, found_with, found_death, found_page, narrator, words, earlier_words, claim, removed,
                       extract(epoch FROM sent_at)::bigint AS at, 1::bigint AS back",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(message)
        .bind(by.as_str())
        .bind(i32::from(from.0))
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        row.map(Row::read).transpose()
    }

    /// A message someone wrote, if it's still up.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be read.
    pub async fn written_by(
        &self,
        from: PersonId,
        message: Uuid,
    ) -> Result<Option<Message>, StoreError> {
        let mut tx = self.begin().await?;
        let row: Option<Row> = sqlx::query_as(
            "SELECT id, game, channel, line, among, person, seat, readers, unnamed, sealed, whispered_to, found_with, found_death, found_page, narrator, words, earlier_words, claim,
                    removed, extract(epoch FROM sent_at)::bigint AS at, 1::bigint AS back
             FROM room_messages
             WHERE tenant = $1 AND room = $2 AND id = $3 AND person = $4 AND removed IS NULL",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(message)
        .bind(i32::from(from.0))
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        self.with_reactions(row.map(Row::read).transpose()?).await
    }

    /// A message `reader` can read, if it's still up.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be read.
    pub async fn readable(
        &self,
        reader: Reader,
        message: Uuid,
    ) -> Result<Option<Message>, StoreError> {
        let mut tx = self.begin().await?;
        let row: Option<Row> = sqlx::query_as(
            "SELECT id, game, channel, line, among, person, seat, readers, unnamed, sealed, whispered_to, found_with, found_death, found_page, narrator, words, earlier_words, claim,
                    removed, extract(epoch FROM sent_at)::bigint AS at, 1::bigint AS back
             FROM room_messages
             WHERE tenant = $1 AND room = $2 AND id = $3 AND removed IS NULL
               AND (($4::integer IS NULL AND NOT sealed) OR readers IS NULL OR $4 = ANY (readers))",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(message)
        .bind(reader.among())
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        self.with_reactions(row.map(Row::read).transpose()?).await
    }

    async fn with_reactions(&self, found: Option<Message>) -> Result<Option<Message>, StoreError> {
        let Some(message) = found else {
            return Ok(None);
        };
        let mut messages = [message];
        let mut tx = self.begin().await?;
        self.fill_reactions(&mut tx, &mut messages).await?;
        tx.commit().await?;
        let [message] = messages;
        Ok(Some(message))
    }

    /// Reads the reactions to some messages.
    async fn fill_reactions(
        &self,
        tx: &mut TenantTx,
        messages: &mut [Message],
    ) -> Result<(), StoreError> {
        let ids: Vec<Uuid> = messages.iter().map(|m| m.id).collect();
        let rows: Vec<(Uuid, i32, String, bool)> = sqlx::query_as(
            "SELECT message, person, reaction, unnamed FROM room_reactions
             WHERE tenant = $1 AND message = ANY ($2) ORDER BY person",
        )
        .bind(self.tenant.as_str())
        .bind(ids)
        .fetch_all(&mut **tx)
        .await?;
        let mut found: BTreeMap<Uuid, Vec<Mark>> = BTreeMap::new();
        for (message, person, reaction, unnamed) in rows {
            found.entry(message).or_default().push(Mark {
                person: PersonId(u16::try_from(person)?),
                reaction: Reaction::parse(&reaction)?,
                unnamed,
            });
        }
        for message in messages {
            message.reactions = found.remove(&message.id).unwrap_or_default();
        }
        Ok(())
    }

    /// Marks a message, or takes a mark back.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn react(&self, message: Uuid, mark: Mark, on: bool) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        let query = if on {
            sqlx::query(
                "INSERT INTO room_reactions (tenant, message, person, reaction, unnamed)
                 VALUES ($1, $2, $3, $4, $5) ON CONFLICT DO NOTHING",
            )
        } else {
            sqlx::query(
                "DELETE FROM room_reactions
                 WHERE tenant = $1 AND message = $2 AND person = $3 AND reaction = $4
                   AND $5::boolean IS NOT NULL",
            )
        };
        query
            .bind(self.tenant.as_str())
            .bind(message)
            .bind(i32::from(mark.person.0))
            .bind(mark.reaction.as_str())
            .bind(mark.unnamed)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Changes what a message says, and keeps what it said. Returns whether it was still up.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn edit(&self, message: Uuid, words: &str) -> Result<bool, StoreError> {
        let mut tx = self.begin().await?;
        let changed = sqlx::query(
            "UPDATE room_messages SET earlier_words = array_append(earlier_words, words), words = $4
             WHERE tenant = $1 AND room = $2 AND id = $3 AND removed IS NULL",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(message)
        .bind(words)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(changed.rows_affected() > 0)
    }

    /// The Narrator stops someone writing where other players read, or lets them again. It goes in the audit log.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn mute(
        &self,
        person: PersonId,
        muted: bool,
        by: Someone,
        whom: Someone,
    ) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        sqlx::query(
            "UPDATE room_people SET muted = $4 WHERE tenant = $1 AND room = $2 AND person = $3",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(i32::from(person.0))
        .bind(muted)
        .execute(&mut *tx)
        .await?;
        let muted = serde_json::json!({ "muted": muted });
        let entry = self.did(by, Audited::ChatMuted, Some(whom), Some(muted));
        audit::log(&mut tx, &self.tenant, &entry).await?;
        tx.commit().await?;
        Ok(())
    }

    /// A message `reader` can read, with up to [`BEFORE`] and [`AFTER`] it that they can read in the same channel, the oldest
    /// first, and the account that wrote it, if one did. They're empty if there's no such message for them.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be read.
    pub async fn around(
        &self,
        reader: Reader,
        message: Uuid,
    ) -> Result<(Vec<Message>, Option<Uuid>), StoreError> {
        let mut tx = self.begin().await?;
        let rows: Vec<Row> = sqlx::query_as(
            "WITH readable AS (
                 SELECT * FROM room_messages
                 WHERE tenant = $1 AND room = $2
                   AND (($3::integer IS NULL AND NOT sealed) OR readers IS NULL OR $3 = ANY (readers))
                   AND sent_at > now() - make_interval(days => (SELECT chat_days($1, $2, $5)))
             ), near AS (
                 SELECT m.*, m.sequence - it.sequence AS after FROM readable AS m, readable AS it
                 WHERE it.id = $4 AND m.game IS NOT DISTINCT FROM it.game
                   AND m.channel IS NOT DISTINCT FROM it.channel AND m.line IS NOT DISTINCT FROM it.line
                   AND m.among IS NOT DISTINCT FROM it.among
             )
             SELECT id, game, channel, line, among, person, seat, readers, unnamed, sealed, whispered_to, found_with, found_death, found_page, narrator, words, earlier_words, claim, removed,
                    extract(epoch FROM sent_at)::bigint AS at, 1::bigint AS back
             FROM ((SELECT * FROM near WHERE after <= 0 ORDER BY sequence DESC LIMIT $6 + 1)
                   UNION ALL
                   (SELECT * FROM near WHERE after > 0 ORDER BY sequence LIMIT $7)) AS n
             ORDER BY sequence",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(reader.among())
        .bind(message)
        .bind(i32::from(self.keeping.chat))
        .bind(BEFORE)
        .bind(AFTER)
        .fetch_all(&mut *tx)
        .await?;
        let account: Option<Option<Uuid>> =
            sqlx::query_scalar("SELECT account FROM room_messages WHERE tenant = $1 AND id = $2")
                .bind(self.tenant.as_str())
                .bind(message)
                .fetch_optional(&mut *tx)
                .await?;
        let mut messages = rows
            .into_iter()
            .map(Row::read)
            .collect::<Result<Vec<_>, _>>()?;
        self.fill_reactions(&mut tx, &mut messages).await?;
        tx.commit().await?;
        Ok((messages, account.flatten()))
    }

    /// The messages moderators have taken down here.
    pub(super) async fn taken(&self, tx: &mut TenantTx) -> Result<BTreeSet<Uuid>, StoreError> {
        let taken: Vec<Uuid> = sqlx::query_scalar(
            "SELECT id FROM room_messages WHERE tenant = $1 AND room = $2 AND removed = 'moderator'",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .fetch_all(&mut **tx)
        .await?;
        Ok(taken.into_iter().collect())
    }

    /// Changes the rules for the chat.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] if the database can't be written.
    pub async fn set_chat_rules(&self, rules: ChatRules) -> Result<(), StoreError> {
        let mut tx = self.begin().await?;
        sqlx::query(
            "UPDATE rooms SET chat_slow = $3, chat_filter = $4 WHERE tenant = $1 AND id = $2",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .bind(rules.slow.map(i16::try_from).transpose()?)
        .bind(rules.filter)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// The rules for the chat.
    pub(super) async fn chat_rules(&self, tx: &mut TenantTx) -> Result<ChatRules, StoreError> {
        let (slow, filter): (Option<i16>, bool) = sqlx::query_as(
            "SELECT chat_slow, chat_filter FROM rooms WHERE tenant = $1 AND id = $2",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .fetch_one(&mut **tx)
        .await?;
        let slow = slow.map(u16::try_from).transpose()?;
        Ok(ChatRules { slow, filter })
    }

    /// Who can't write where other players read.
    pub(super) async fn muted(&self, tx: &mut TenantTx) -> Result<BTreeSet<PersonId>, StoreError> {
        let people: Vec<i32> = sqlx::query_scalar(
            "SELECT person FROM room_people WHERE tenant = $1 AND room = $2 AND muted",
        )
        .bind(self.tenant.as_str())
        .bind(self.room.as_str())
        .fetch_all(&mut **tx)
        .await?;
        let read = |person| Ok(PersonId(u16::try_from(person)?));
        people.into_iter().map(read).collect()
    }
}

/// The messages reported in a case that nobody has taken down, in the order they were sent.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn reported(
    tx: &mut TenantTx,
    tenant: &TenantId,
    case: Uuid,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT id FROM room_messages
         WHERE tenant = $1 AND removed IS NULL AND id IN (
             SELECT CASE WHEN about = 'message' THEN about_id::uuid END FROM reports
             WHERE tenant = $1 AND (id = $2 OR part_of = $2))
         ORDER BY sequence",
    )
    .bind(tenant.as_str())
    .bind(case)
    .fetch_all(&mut **tx)
    .await
}

/// Takes down the message a moderator's action is about.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn take_down(
    tx: &mut sqlx::PgTransaction<'_>,
    tenant: &TenantId,
    action: Uuid,
) -> Result<(), sqlx::Error> {
    mark(tx, tenant, action, None, Some(RemovedBy::Moderator)).await
}

/// Puts back the message a moderator's action took down, if it took one, now that it's been undone.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn put_back(
    tx: &mut sqlx::PgTransaction<'_>,
    tenant: &TenantId,
    action: Uuid,
) -> Result<(), sqlx::Error> {
    mark(tx, tenant, action, Some(RemovedBy::Moderator), None).await
}

async fn mark(
    tx: &mut sqlx::PgTransaction<'_>,
    tenant: &TenantId,
    action: Uuid,
    was: Option<RemovedBy>,
    now: Option<RemovedBy>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE room_messages SET removed = $4
         WHERE tenant = $1 AND removed IS NOT DISTINCT FROM $3 AND id = (
             SELECT CASE WHEN kind = 'remove-message' THEN content::uuid END FROM moderation_actions
             WHERE tenant = $1 AND id = $2)",
    )
    .bind(tenant.as_str())
    .bind(action)
    .bind(was.map(RemovedBy::as_str))
    .bind(now.map(RemovedBy::as_str))
    .execute(&mut **tx)
    .await?;
    Ok(())
}
