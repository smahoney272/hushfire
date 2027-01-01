//! Which rooms talk on Discord, and whom the bot has muted there, in the database.

use std::collections::{BTreeMap, BTreeSet};

use sqlx::PgPool;
use sqlx::types::Json;
use uuid::Uuid;

use super::api::{DiscordServer, Snowflake};
use crate::db;
use crate::room::identity::RoomId;
use crate::tenant::TenantId;

/// How many days someone is still let speak again after the bot muted them. Longer than that, and they've surely had
/// it lifted by somebody else.
const KEEP_TRYING_DAYS: i32 = 30;

/// A room and its channels, as the database has them: the server's id and name, the category, the square, the night, the side rooms and the role.
type LeftOver = (
    String,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    Json<Rooms>,
    Option<String>,
);

/// The channels of side rooms, by number.
pub type Rooms = BTreeMap<u16, Snowflake>;

/// The channels the bot made for a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Channels {
    /// The server they're on.
    pub server: DiscordServer,
    /// The category they're in.
    pub category: Snowflake,
    /// Where the table talks.
    pub square: Option<Snowflake>,
    /// Where nobody can speak.
    pub night: Option<Snowflake>,
    /// The side rooms, by number.
    pub rooms: Rooms,
    /// The role that lets people see them all, if they're kept to those who play.
    pub role: Option<Snowflake>,
}

/// Someone the bot has muted and not let speak again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Muted {
    /// The room it was for.
    pub room: String,
    /// The server.
    pub guild: Snowflake,
    /// Who.
    pub member: Snowflake,
}

/// The rows of one tenant's rooms on Discord.
#[derive(Debug, Clone)]
pub struct Tables {
    db: PgPool,
    tenant: TenantId,
}

/// Who an account is on Discord, if it signs in with it.
pub(crate) async fn account_of(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    tenant: &TenantId,
    account: Uuid,
) -> Result<Option<Snowflake>, sqlx::Error> {
    let id: Option<String> = sqlx::query_scalar(
        "SELECT subject FROM account_methods WHERE tenant = $1 AND account = $2 AND kind = 'discord'
         ORDER BY added_at LIMIT 1",
    )
    .bind(tenant.as_str())
    .bind(account)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(id.and_then(|id| id.try_into().ok()))
}

type Row = (
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    Json<Rooms>,
    Option<String>,
);

fn id(digits: String) -> Result<Snowflake, sqlx::Error> {
    Snowflake::try_from(digits).map_err(|error| sqlx::Error::Decode(Box::new(error)))
}

fn channels(
    (guild, name, category, square, night, rooms, role): Row,
) -> Result<Channels, sqlx::Error> {
    Ok(Channels {
        server: DiscordServer {
            id: id(guild)?,
            name,
        },
        category: id(category)?,
        square: square.map(id).transpose()?,
        night: night.map(id).transpose()?,
        rooms: rooms.0,
        role: role.map(id).transpose()?,
    })
}

impl Tables {
    /// The rows in `tenant`.
    #[must_use]
    pub const fn new(db: PgPool, tenant: TenantId) -> Self {
        Self { db, tenant }
    }

    /// The channels of a room, if it has any.
    ///
    /// # Errors
    ///
    /// Returns an error if the database can't be read.
    pub async fn of(&self, room: &RoomId) -> Result<Option<Channels>, sqlx::Error> {
        let mut tx = db::begin(&self.db, &self.tenant).await?;
        let row: Option<Row> = sqlx::query_as(
            "UPDATE discord_tables SET used_at = now() WHERE tenant = $1 AND room = $2
             RETURNING guild, guild_name, category, square, night, rooms, role",
        )
        .bind(self.tenant.as_str())
        .bind(room.as_str())
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        row.map(channels).transpose()
    }

    /// Keeps a room's channels.
    ///
    /// # Errors
    ///
    /// Returns an error if the database can't be written.
    pub async fn keep(&self, room: &RoomId, channels: &Channels) -> Result<(), sqlx::Error> {
        let mut tx = db::begin(&self.db, &self.tenant).await?;
        sqlx::query(
            "INSERT INTO discord_tables (tenant, room, guild, guild_name, category, square, night, rooms, role)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
             ON CONFLICT (tenant, room) DO UPDATE SET guild = $3, guild_name = $4, category = $5,
                 square = $6, night = $7, rooms = $8, role = $9, used_at = now()
             WHERE discord_tables.tenant = $1",
        )
        .bind(self.tenant.as_str())
        .bind(room.as_str())
        .bind(channels.server.id.as_str())
        .bind(&channels.server.name)
        .bind(channels.category.as_str())
        .bind(channels.square.as_ref().map(Snowflake::as_str))
        .bind(channels.night.as_ref().map(Snowflake::as_str))
        .bind(Json(&channels.rooms))
        .bind(channels.role.as_ref().map(Snowflake::as_str))
        .execute(&mut *tx)
        .await?;
        tx.commit().await
    }

    /// Forgets a room's channels, once they're deleted.
    ///
    /// # Errors
    ///
    /// Returns an error if the database can't be written.
    pub async fn forget(&self, room: &str) -> Result<(), sqlx::Error> {
        let mut tx = db::begin(&self.db, &self.tenant).await?;
        sqlx::query("DELETE FROM discord_tables WHERE tenant = $1 AND room = $2")
            .bind(self.tenant.as_str())
            .bind(room)
            .execute(&mut *tx)
            .await?;
        tx.commit().await
    }

    /// The channels of rooms that are gone, or that nobody has opened for a day.
    ///
    /// # Errors
    ///
    /// Returns an error if the database can't be read.
    pub async fn left_over(&self) -> Result<Vec<(String, Channels)>, sqlx::Error> {
        let mut tx = db::begin(&self.db, &self.tenant).await?;
        let rows: Vec<LeftOver> = sqlx::query_as(
            "SELECT d.room, d.guild, d.guild_name, d.category, d.square, d.night, d.rooms, d.role
                 FROM discord_tables AS d
                 WHERE d.tenant = $1 AND (d.used_at < now() - interval '1 day' OR NOT EXISTS (
                     SELECT FROM rooms AS r WHERE r.tenant = $1 AND r.id = d.room))
                 LIMIT 20",
        )
        .bind(self.tenant.as_str())
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        rows.into_iter()
            .map(
                |(room, guild, name, category, square, night, rooms, role)| {
                    let row = (guild, name, category, square, night, rooms, role);
                    Ok((room, channels(row)?))
                },
            )
            .collect()
    }

    /// Notes that someone is about to be muted for a room.
    ///
    /// # Errors
    ///
    /// Returns an error if the database can't be written.
    pub async fn muting(
        &self,
        room: &RoomId,
        guild: &Snowflake,
        member: &Snowflake,
    ) -> Result<(), sqlx::Error> {
        let mut tx = db::begin(&self.db, &self.tenant).await?;
        sqlx::query(
            "INSERT INTO discord_mutes (tenant, guild, member, room) VALUES ($1, $2, $3, $4)
             ON CONFLICT (tenant, guild, member) DO UPDATE SET room = $4, since = now()
             WHERE discord_mutes.tenant = $1",
        )
        .bind(self.tenant.as_str())
        .bind(guild.as_str())
        .bind(member.as_str())
        .bind(room.as_str())
        .execute(&mut *tx)
        .await?;
        tx.commit().await
    }

    /// Notes that someone can speak again.
    ///
    /// # Errors
    ///
    /// Returns an error if the database can't be written.
    pub async fn unmuted(&self, guild: &Snowflake, member: &Snowflake) -> Result<(), sqlx::Error> {
        let mut tx = db::begin(&self.db, &self.tenant).await?;
        sqlx::query("DELETE FROM discord_mutes WHERE tenant = $1 AND guild = $2 AND member = $3")
            .bind(self.tenant.as_str())
            .bind(guild.as_str())
            .bind(member.as_str())
            .execute(&mut *tx)
            .await?;
        tx.commit().await
    }

    /// Everyone the bot has muted and not let speak again, for any room. Those it muted long ago are forgotten.
    ///
    /// # Errors
    ///
    /// Returns an error if the database can't be used.
    pub async fn muted(&self) -> Result<Vec<Muted>, sqlx::Error> {
        let mut tx = db::begin(&self.db, &self.tenant).await?;
        sqlx::query(
            "DELETE FROM discord_mutes WHERE tenant = $1 AND since < now() - make_interval(days => $2)",
        )
        .bind(self.tenant.as_str())
        .bind(KEEP_TRYING_DAYS)
        .execute(&mut *tx)
        .await?;
        let rows: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT room, guild, member FROM discord_mutes WHERE tenant = $1 ORDER BY since",
        )
        .bind(self.tenant.as_str())
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        rows.into_iter()
            .map(|(room, guild, member)| {
                Ok(Muted {
                    room,
                    guild: id(guild)?,
                    member: id(member)?,
                })
            })
            .collect()
    }

    /// Those the bot has muted for one room.
    ///
    /// # Errors
    ///
    /// Returns an error if the database can't be read.
    pub async fn muted_for(&self, room: &RoomId) -> Result<BTreeSet<Snowflake>, sqlx::Error> {
        let all = self.muted().await?;
        let theirs = all.into_iter().filter(|muted| muted.room == room.as_str());
        Ok(theirs.map(|muted| muted.member).collect())
    }
}
