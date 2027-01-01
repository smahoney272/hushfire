//! Which channel each space's games are posted to, and the posts there, in the database.

use uuid::Uuid;

use crate::db::TenantTx;
use crate::discord::api::{DiscordServer, Snowflake};
use crate::discord::posts::DiscordChannel;
use crate::spaces::SpaceId;
use crate::tenant::TenantId;

/// Where a space's games are posted.
#[derive(Debug, sqlx::FromRow)]
pub(super) struct Board {
    pub(super) scope: Uuid,
    pub(super) guild_name: String,
    pub(super) channel: String,
    pub(super) channel_name: String,
    pub(super) refused: bool,
}

/// A post on Discord.
#[derive(Debug, sqlx::FromRow)]
pub(super) struct Post {
    pub(super) listing: Uuid,
    pub(super) channel: String,
    pub(super) message: String,
    pub(super) said: String,
}

/// Every space's.
pub(super) async fn boards(
    tx: &mut TenantTx,
    tenant: &TenantId,
) -> Result<Vec<Board>, sqlx::Error> {
    sqlx::query_as(
        "SELECT scope, guild_name, channel, channel_name, refused FROM discord_boards
         WHERE tenant = $1 ORDER BY scope",
    )
    .bind(tenant.as_str())
    .fetch_all(&mut **tx)
    .await
}

/// One space's.
pub(super) async fn board(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
) -> Result<Option<Board>, sqlx::Error> {
    sqlx::query_as(
        "SELECT scope, guild_name, channel, channel_name, refused FROM discord_boards
         WHERE tenant = $1 AND scope = $2",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .fetch_optional(&mut **tx)
    .await
}

/// Whether a place's space has one.
pub(super) async fn has_board(
    tx: &mut TenantTx,
    tenant: &TenantId,
    place: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM scopes AS p
             JOIN discord_boards AS b ON b.tenant = $1 AND b.scope = coalesce(p.parent, p.id)
             WHERE p.tenant = $1 AND p.id = $2)",
    )
    .bind(tenant.as_str())
    .bind(place)
    .fetch_one(&mut **tx)
    .await
}

/// Has a space's games posted to a channel, in place of any other.
pub(super) async fn choose(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
    (server, channel): (&DiscordServer, &DiscordChannel),
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO discord_boards (tenant, scope, guild, guild_name, channel, channel_name)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (tenant, scope) DO UPDATE
             SET guild = $3, guild_name = $4, channel = $5, channel_name = $6, refused = false
             WHERE discord_boards.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(space.0)
    .bind(server.id.as_str())
    .bind(&server.name)
    .bind(channel.id.as_str())
    .bind(&channel.name)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Has a space's games posted nowhere. Returns whether they were.
pub(super) async fn stop(
    tx: &mut TenantTx,
    tenant: &TenantId,
    space: SpaceId,
) -> Result<bool, sqlx::Error> {
    let gone = sqlx::query("DELETE FROM discord_boards WHERE tenant = $1 AND scope = $2")
        .bind(tenant.as_str())
        .bind(space.0)
        .execute(&mut **tx)
        .await?;
    Ok(gone.rows_affected() > 0)
}

/// Writes down whether Discord refused a space's posts.
pub(super) async fn refuse(
    tx: &mut TenantTx,
    tenant: &TenantId,
    board: &Board,
    refused: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE discord_boards SET refused = $4
         WHERE tenant = $1 AND scope = $2 AND channel = $3 AND refused <> $4",
    )
    .bind(tenant.as_str())
    .bind(board.scope)
    .bind(&board.channel)
    .bind(refused)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Every post.
pub(super) async fn posts(tx: &mut TenantTx, tenant: &TenantId) -> Result<Vec<Post>, sqlx::Error> {
    sqlx::query_as("SELECT listing, channel, message, said FROM discord_posts WHERE tenant = $1")
        .bind(tenant.as_str())
        .fetch_all(&mut **tx)
        .await
}

/// Writes down what a post says.
pub(super) async fn keep(
    tx: &mut TenantTx,
    tenant: &TenantId,
    (listing, channel): (Uuid, &str),
    message: &Snowflake,
    said: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO discord_posts (tenant, listing, channel, message, said) VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (tenant, listing, channel) DO UPDATE SET message = $4, said = $5
             WHERE discord_posts.tenant = $1",
    )
    .bind(tenant.as_str())
    .bind(listing)
    .bind(channel)
    .bind(message.as_str())
    .bind(said)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Forgets a post that's gone.
pub(super) async fn forget(
    tx: &mut TenantTx,
    tenant: &TenantId,
    post: &Post,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM discord_posts WHERE tenant = $1 AND listing = $2 AND channel = $3")
        .bind(tenant.as_str())
        .bind(post.listing)
        .bind(&post.channel)
        .execute(&mut **tx)
        .await?;
    Ok(())
}
