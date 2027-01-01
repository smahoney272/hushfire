//! Postgres: the connection pools, migrations, tenant transactions and the readiness probe.
//!
//! Two logins reach the database ([ADR 0027](../../../docs/adr/0027-tenancy.md)). Migrations run
//! as the role that owns the tables ([`connect_owner`]). The server serves as a login of the
//! `hushfire_server` role ([`connect_lazy`]), which owns nothing and can't bypass row-level
//! security: each connection checks that before it's used. Every query of a tenant's data runs
//! in a transaction from [`begin`], which tells Postgres whose rows it may see.

use std::time::Duration;

use sqlx::migrate::Migrator;
use sqlx::postgres::PgPoolOptions;
use sqlx::{Connection, PgConnection, PgPool, Postgres, Transaction};
use tracing::Instrument as _;

use crate::config::DatabaseConfig;
use crate::tenant::TenantId;
use crate::traces;

/// Migrations embedded from `crates/hushfire-server/migrations` at build time.
pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// How long a readiness check waits for the database.
pub const PING_TIMEOUT: Duration = Duration::from_secs(2);

/// Metadata key holding the version of the server that last started.
pub const SERVER_VERSION_KEY: &str = "server_version";

/// Why a database operation failed.
#[derive(Debug, thiserror::Error)]
pub enum DbError {
    /// A query or connection failed.
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    /// A migration failed to apply.
    #[error("migration failed: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    /// The database didn't answer in time.
    #[error("database did not answer within {0:?}")]
    Timeout(Duration),
    /// Migrations need a URL of their own.
    #[error(
        "no migration URL: set DATABASE_MIGRATION_URL or `database.migration_url` to a login of the role that owns the tables"
    )]
    NoMigrationUrl,
    /// The server's login could get past row-level security.
    #[error(
        "the server's database login can get past row-level security: {0}. Serve as a login that belongs to hushfire_server and owns nothing"
    )]
    CanBypass(String),
}

/// A transaction that sees and writes one tenant's rows.
pub type TenantTx = Transaction<'static, Postgres>;

/// The setting the row-level security policies compare each row's tenant with.
pub const TENANT_SETTING: &str = "hushfire.tenant";

/// The role every login the server serves as belongs to. Migrations grant it what it may do.
pub const SERVER_ROLE: &str = "hushfire_server";

/// Every table that holds a tenant's data. Each has `tenant` in its primary key and in every
/// reference, and a row-level security policy. A test fails on any other table that isn't in
/// [`SHARED_TABLES`], and on any query of these that doesn't name the tenant.
pub const TENANT_TABLES: &[&str] = &[
    "discord_boards",
    "discord_mutes",
    "discord_posts",
    "discord_role_followers",
    "discord_role_pairs",
    "discord_role_sources",
    "discord_roles_given",
    "discord_tables",
    "rooms",
    "room_people",
    "room_games",
    "room_batches",
    "room_texts",
    "room_messages",
    "room_reactions",
    "accounts",
    "account_setups",
    "listings",
    "saved_searches",
    "listing_seats",
    "quick_play",
    "game_records",
    "kudos",
    "follows",
    "conversations",
    "direct_messages",
    "friends",
    "reach",
    "hosts",
    "game_series",
    "regulars",
    "listing_templates",
    "member_notes",
    "team_threads",
    "team_messages",
    "published_setups",
    "setup_plays",
    "setup_players",
    "leagues",
    "league_players",
    "league_results",
    "past_games",
    "past_logs",
    "past_notes",
    "turnouts",
    "template_games",
    "past_seats",
    "tablemates",
    "news",
    "news_choices",
    "account_methods",
    "sessions",
    "email_challenges",
    "recovery_codes",
    "passkeys",
    "blocks",
    "reports",
    "moderation_actions",
    "instance_team",
    "report_present",
    "appeals",
    "audit_log",
    "audit_log_cleared",
    "safety_settings",
    "allowed_names",
    "held_accounts",
    "referrals",
    "instance_setup",
    "setup_codes",
    "games_off",
    "notices",
    "scopes",
    "scope_members",
    "scope_roles",
    "custom_roles",
    "custom_role_holders",
    "role_names",
    "safeguarding",
    "vetted",
    "age_requests",
    "country_settings",
    "statement_words",
    "transparency_counts",
    "pack_publishers",
    "scope_settings",
    "profiles",
    "past_names",
    "photos",
    "report_photos",
    "taken_photos",
    "taken_packs",
    "packs",
    "installed_packs",
    "pack_art",
    "space_packs",
    "space_pack_requests",
    "space_setups",
];

/// The tables that belong to no tenant: facts about the installation, and the migrations
/// applied. The server's login can only read the first.
pub const SHARED_TABLES: &[&str] = &["instance_metadata", "_sqlx_migrations"];

/// Why the server's login could get past row-level security, if it could. Checked on every new
/// connection, so a misconfigured login serves nothing.
const LOGIN_CHECK: &str = "
    SELECT CASE
        WHEN r.rolsuper THEN 'it is a superuser'
        WHEN r.rolbypassrls THEN 'it has BYPASSRLS'
        WHEN NOT pg_has_role(current_user, $1, 'MEMBER')
            THEN 'it does not belong to the ' || $1 || ' role'
        ELSE (
            SELECT 'it can act as ' || t.tableowner || ', which owns ' || t.tablename
            FROM pg_tables AS t
            WHERE t.schemaname = 'public' AND pg_has_role(current_user, t.tableowner, 'MEMBER')
            ORDER BY t.tablename
            LIMIT 1
        )
    END
    FROM pg_roles AS r
    WHERE r.rolname = current_user";

/// Opens the pool the server serves with. Connections are made on first use, so the server starts
/// even while the database is still coming up, and reports itself not ready until it answers.
///
/// Each new connection first checks that its login can't get past row-level security: that it
/// isn't a superuser, has no BYPASSRLS, belongs to [`SERVER_ROLE`] and can't act as the owner of
/// any table. A connection that fails is never used.
///
/// # Errors
///
/// Returns an error if the URL can't be parsed.
pub fn connect_lazy(config: &DatabaseConfig) -> Result<PgPool, DbError> {
    Ok(PgPoolOptions::new()
        .max_connections(config.max_connections)
        .acquire_timeout(config.connection_wait)
        .after_connect(|connection, _| Box::pin(check_login(connection)))
        .connect_lazy(config.url.expose())?)
}

/// Opens one connection as the role that owns the tables, to migrate or seed.
///
/// # Errors
///
/// Returns an error if there's no migration URL, or the database can't be reached.
pub async fn connect_owner(config: &DatabaseConfig) -> Result<PgPool, DbError> {
    let url = config
        .migration_url
        .as_ref()
        .ok_or(DbError::NoMigrationUrl)?;
    Ok(PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(config.connection_wait)
        .connect(url.expose())
        .await?)
}

/// Checks, on one connection of its own, that the server's login can't get past row-level
/// security. The server's pool checks every connection anyway, but a pool that can't connect only
/// says it timed out, so startup calls this to say why.
///
/// # Errors
///
/// Returns [`DbError::CanBypass`] if the login could get past the policies, or another error if
/// the database can't be reached.
pub async fn check_server_login(config: &DatabaseConfig) -> Result<(), DbError> {
    let mut connection = PgConnection::connect(config.url.expose()).await?;
    let reason = bypass(&mut connection).await?;
    connection.close().await?;
    reason.map_or(Ok(()), |reason| Err(DbError::CanBypass(reason)))
}

/// How the connection's login could get past row-level security, if it could.
async fn bypass(connection: &mut PgConnection) -> Result<Option<String>, sqlx::Error> {
    Ok(sqlx::query_scalar(LOGIN_CHECK)
        .bind(SERVER_ROLE)
        .fetch_optional(&mut *connection)
        .await?
        .flatten())
}

/// Refuses a login that could get past row-level security.
async fn check_login(connection: &mut PgConnection) -> Result<(), sqlx::Error> {
    match bypass(connection).await? {
        None => Ok(()),
        Some(reason) => {
            let error = DbError::CanBypass(reason);
            tracing::error!(%error, "refused a database connection");
            Err(sqlx::Error::Configuration(error.to_string().into()))
        }
    }
}

/// Opens a transaction that sees and writes only `tenant`'s rows. Every query of a tenant's data
/// runs in one. The setting lasts only until the transaction ends, so a pooled connection never
/// carries one tenant into another's request.
///
/// # Errors
///
/// Returns an error if the database can't be reached.
pub async fn begin(pool: &PgPool, tenant: &TenantId) -> Result<TenantTx, sqlx::Error> {
    // Boxed, since nearly everything here waits for this and would hold all of it.
    let connection = Box::pin(pool.begin().instrument(traces::database()));
    let mut tx = connection.await?;
    sqlx::query("SELECT set_config($1, $2, true)")
        .bind(TENANT_SETTING)
        .bind(tenant.as_str())
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}

/// Applies every pending migration.
///
/// # Errors
///
/// Returns an error if the database can't be reached or a migration fails.
pub async fn migrate(pool: &PgPool) -> Result<(), DbError> {
    MIGRATOR.run(pool).await?;
    Ok(())
}

/// Records the version of the server that is starting.
///
/// # Errors
///
/// Returns an error if the database can't be reached.
pub async fn record_start(pool: &PgPool, version: &str) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO instance_metadata (key, value) VALUES ($1, $2)
         ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()",
    )
    .bind(SERVER_VERSION_KEY)
    .bind(version)
    .execute(pool)
    .await?;
    Ok(())
}

/// The database's time, in seconds since 1970, which is what stored times are compared with.
///
/// # Errors
///
/// Returns an error if the database fails.
pub async fn now(tx: &mut TenantTx) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT floor(extract(epoch FROM now()))::bigint")
        .fetch_one(&mut **tx)
        .await
}

/// Checks the database answers a trivial query within [`PING_TIMEOUT`].
///
/// # Errors
///
/// Returns an error if it doesn't.
pub async fn ping(pool: &PgPool) -> Result<(), DbError> {
    tokio::time::timeout(PING_TIMEOUT, sqlx::query("SELECT 1").execute(pool))
        .await
        .map_err(|_| DbError::Timeout(PING_TIMEOUT))??;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// Every string literal in some Rust source, outside its unit tests.
    fn literals(source: &str) -> Vec<String> {
        let code = source.split("#[cfg(test)]").next().unwrap_or(source);
        let chars: Vec<char> = code.chars().collect();
        let mut found = Vec::new();
        let mut i = 0;
        while let Some(&c) = chars.get(i) {
            match c {
                '/' if chars.get(i + 1) == Some(&'/') => {
                    while chars.get(i).is_some_and(|&c| c != '\n') {
                        i += 1;
                    }
                }
                '\'' if chars.get(i + 1) == Some(&'\\') => {
                    i += 2;
                    while chars.get(i).is_some_and(|&c| c != '\'') {
                        i += 1;
                    }
                    i += 1;
                }
                '\'' if chars.get(i + 2) == Some(&'\'') => i += 3,
                '"' => {
                    let mut text = String::new();
                    i += 1;
                    while let Some(&c) = chars.get(i) {
                        match c {
                            '\\' => i += 1,
                            '"' => break,
                            c => text.push(c),
                        }
                        i += 1;
                    }
                    found.push(text);
                    i += 1;
                }
                _ => i += 1,
            }
        }
        found
    }

    /// Why a statement of a tenant table doesn't name the tenant, if it doesn't.
    fn unscoped(sql: &str) -> Option<String> {
        let words: Vec<&str> = sql
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .filter(|w| !w.is_empty())
            .collect();
        let is_sql = ["SELECT", "INSERT", "UPDATE", "DELETE"]
            .iter()
            .any(|verb| words.contains(verb));
        let tables: Vec<&&str> = TENANT_TABLES
            .iter()
            .filter(|table| words.contains(table))
            .collect();
        if !is_sql || tables.is_empty() {
            return None;
        }
        let flat = sql.split_whitespace().collect::<Vec<_>>().join(" ");
        let filters = flat.contains("tenant = $");
        let inserts = flat.contains("INSERT INTO") && flat.contains("(tenant,");
        let reads = ["SELECT", "UPDATE", "DELETE"]
            .iter()
            .any(|verb| words.contains(verb));
        if (reads && !filters) || (words.contains(&"INSERT") && !inserts) {
            return Some(format!("{tables:?} without the tenant: {flat}"));
        }
        None
    }

    fn sources(dir: &Path, into: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, into);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                into.push((path.display().to_string(), text));
            }
        }
    }

    #[test]
    fn every_query_of_a_tenant_table_names_the_tenant() {
        let mut files = Vec::new();
        sources(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut files,
        );
        let mut queries = 0;
        let mut wrong = Vec::new();
        for (path, text) in &files {
            for sql in literals(text) {
                let names_a_table = TENANT_TABLES.iter().any(|t| sql.contains(t));
                let verb = ["SELECT", "INSERT", "UPDATE", "DELETE"]
                    .iter()
                    .any(|v| sql.contains(v));
                if names_a_table && verb {
                    queries += 1;
                }
                if let Some(why) = unscoped(&sql) {
                    wrong.push(format!("{path}: {why}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        // The rooms' queries were found, so the check above looked at something.
        assert!(queries >= 15, "found only {queries} queries");
    }

    #[test]
    fn the_check_catches_a_query_without_the_tenant() {
        let source = r#"
            let a = sqlx::query("SELECT name FROM room_people WHERE room = $1");
            let b = sqlx::query("DELETE FROM rooms WHERE id = $1");
            let c = sqlx::query("INSERT INTO room_texts (room, id) VALUES ($1, $2)");
            let d = sqlx::query("SELECT 1 FROM rooms WHERE tenant = $1 AND id = $2");
            let e = sqlx::query("INSERT INTO rooms (tenant, id) VALUES ($1, $2)");
            let f = '"'; let g = "SELECT \"quoted\" FROM rooms WHERE id = $1";
            // "SELECT * FROM rooms" in a comment is not a query.
        "#;
        let found: Vec<bool> = literals(source)
            .iter()
            .map(|s| unscoped(s).is_some())
            .collect();
        assert_eq!(found, [true, true, true, false, false, true]);
    }
}
