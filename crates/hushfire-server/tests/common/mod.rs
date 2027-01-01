//! A Postgres and a Valkey for tests, in containers. A test binary's tests share one of each, and
//! each test gets a database of its own in the Postgres.
//!
//! One container per test meant starting a dozen at once. Under load (the pre-push hook runs
//! clippy beside the whole workspace's tests) some took longer than testcontainers waits, and the
//! test failed before it began.
//!
//! Under `cargo nextest`, which runs every test in a process of its own, that still meant a
//! Postgres and a Valkey for each test. `pnpm check` (`scripts/check.mjs`) starts one of each for
//! the whole run instead and names their ports in [`ENV_POSTGRES_PORT`] and [`ENV_VALKEY_PORT`].
//! Every test process then uses those, with a database of each test's own, named by its process
//! as well. The ignored tests that stop the database or Valkey on purpose aren't run that way.
//!
//! The tests share the Valkey as it is, because the server doesn't store anything in it yet. Give
//! each test a key prefix of its own once it does.
//!
//! As on a real instance, two logins reach each database (ADR 0027): migrations run as the
//! container's superuser, which owns the tables, and the server serves as [`SERVER_LOGIN`], which
//! belongs to the `hushfire_server` role and owns nothing.

#![allow(
    clippy::unwrap_used,
    unreachable_pub,
    reason = "shared by test files, which panic on setup failures"
)]

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use hushfire_server::config::{
    ENV_DATABASE_MIGRATION_URL, ENV_DATABASE_URL, ENV_VALKEY_URL, InstanceConfig,
};
use hushfire_server::limits::Limits;
use sqlx::postgres::PgPoolOptions;
use sqlx::{AssertSqlSafe, Connection, PgConnection, PgPool};
use testcontainers_modules::postgres::Postgres;
use testcontainers_modules::testcontainers::runners::AsyncRunner;
use testcontainers_modules::testcontainers::{ImageExt, TestcontainersError};
use testcontainers_modules::valkey::{VALKEY_PORT, Valkey};
use tokio::sync::{Mutex, oneshot};

const EXAMPLE: &str = include_str!("../../../../deploy/instance.example.toml");

/// The password the test Valkey asks for, as every instance's does.
pub const VALKEY_PASSWORD: &str = "test-valkey-password";

/// The login the server serves as in tests.
pub const SERVER_LOGIN: &str = "hushfire_test_server";

/// Its password.
const SERVER_PASSWORD: &str = "test-server-password";

/// The port of a Postgres already running for the whole test run, whose superuser is `postgres`
/// with the password `postgres`. Set with [`ENV_VALKEY_PORT`], tests use it instead of starting
/// containers of their own.
pub const ENV_POSTGRES_PORT: &str = "HUSHFIRE_TEST_POSTGRES_PORT";

/// The port of a Valkey already running for the whole test run, which asks for
/// [`VALKEY_PASSWORD`].
pub const ENV_VALKEY_PORT: &str = "HUSHFIRE_TEST_VALKEY_PORT";

/// How long a test's server waits for a connection. Making databases for many tests at once can
/// keep Postgres busy for longer than the 2 seconds a real server waits.
const CONNECTION_WAIT: Duration = Duration::from_secs(30);

/// Nothing listens here, so a Valkey URL pointing at it never connects.
pub const NO_VALKEY: &str = "redis://:test-valkey-password@127.0.0.1:1";

/// The containers while any test is using them.
static SHARED: Mutex<Weak<Containers>> = Mutex::const_new(Weak::new());

/// Numbers each test's database.
static DATABASES: AtomicU32 = AtomicU32::new(0);

/// A database of a test's own, and a config pointing at it and the shared Valkey. The containers
/// are removed when the last test using them drops this.
#[derive(Clone)]
pub struct Database {
    _containers: Arc<Containers>,
    /// Points at the test's database and the shared Valkey.
    pub config: InstanceConfig,
}

impl Database {
    /// The URL of the role that owns the tables: the container's superuser, which row-level
    /// security doesn't stop. For tests that look at every tenant's rows.
    pub fn owner_url(&self) -> &str {
        self.config
            .database
            .migration_url
            .as_ref()
            .unwrap()
            .expose()
    }

    /// A pool of the owner's, which sees every tenant's rows.
    pub async fn owner(&self) -> PgPool {
        PgPoolOptions::new()
            .max_connections(2)
            .connect(self.owner_url())
            .await
            .unwrap()
    }
}

/// A name no other test's database has. Test processes can share a Postgres, so it holds the process
/// and the time too: a process's number is used again once it ends, often within one run on Windows.
fn database_name() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    format!(
        "test_{}_{:x}_{}",
        std::process::id(),
        now.as_nanos(),
        DATABASES.fetch_add(1, Ordering::Relaxed)
    )
}

/// Creates a database for one test, of an instance that's set up and open.
pub async fn database() -> Database {
    let database = new_database().await;
    hushfire_server::migrate_database(&database.config)
        .await
        .unwrap();
    set_up(&database).await;
    database
}

/// Records that a database's instance is set up, as if its operator had.
pub async fn set_up(database: &Database) {
    let owner = database.owner().await;
    let tenant = &database.config.tenant;
    let mut tx = hushfire_server::db::begin(&owner, tenant).await.unwrap();
    hushfire_server::setup::finish_setup(&mut tx, tenant)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

/// Creates an empty database for one test, starting the containers if no test is using them.
pub async fn new_database() -> Database {
    let containers = shared().await;
    let name = database_name();
    let mut admin = PgConnection::connect(&containers.postgres_url("postgres"))
        .await
        .unwrap();
    let create = format!("CREATE DATABASE {name}");
    sqlx::raw_sql(AssertSqlSafe(create))
        .execute(&mut admin)
        .await
        .unwrap();
    admin.close().await.unwrap();
    let mut config = config_with_owner(
        &containers.server_url(&name),
        &containers.postgres_url(&name),
        &containers.valkey_url(),
    );
    config.database.connection_wait = CONNECTION_WAIT;
    Database {
        _containers: containers,
        config,
    }
}

/// The containers the running tests share, started if there are none.
async fn shared() -> Arc<Containers> {
    let mut shared = SHARED.lock().await;
    if let Some(containers) = shared.upgrade() {
        return containers;
    }
    let containers = Arc::new(Containers::start().await);
    *shared = Arc::downgrade(&containers);
    containers
}

/// The host ports the containers answer on.
struct Ports {
    postgres: u16,
    valkey: u16,
}

/// A Postgres and a Valkey container, kept by a thread of their own. Each test has its own
/// runtime, which ends with the test, so the containers can't belong to any one test's.
struct Containers {
    ports: Ports,
    /// Tells the keeper to remove the containers.
    stop: Option<oneshot::Sender<()>>,
    keeper: Option<JoinHandle<()>>,
}

impl Containers {
    async fn start() -> Self {
        if let Some(ports) = shared_ports() {
            make_roles(ports.postgres).await;
            return Self {
                ports,
                stop: None,
                keeper: None,
            };
        }
        let (started, ports) = oneshot::channel();
        let (stop, stopped) = oneshot::channel::<()>();
        let keeper = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async move {
                // Both official images through Amazon's public registry, because Docker Hub
                // rate-limits shared CI runners. Every test's server connects to the Postgres,
                // and each may open a pool of its own.
                let (postgres, valkey) = tokio::join!(
                    Postgres::default()
                        .with_name("public.ecr.aws/docker/library/postgres")
                        .with_tag("17-alpine")
                        .with_cmd(["-c", "fsync=off", "-c", "max_connections=1000"])
                        .start(),
                    Valkey::default()
                        .with_valkey_extra_flags(&format!("--requirepass {VALKEY_PASSWORD}"))
                        .with_name("public.ecr.aws/valkey/valkey")
                        .with_tag("9-alpine")
                        .start(),
                );
                // Removes whichever started if the other didn't.
                let (postgres, valkey) = match (postgres, valkey) {
                    (Ok(postgres), Ok(valkey)) => (postgres, valkey),
                    (postgres, valkey) => {
                        let mut errors = Vec::new();
                        match postgres {
                            Ok(postgres) => postgres.rm().await.unwrap(),
                            Err(error) => errors.push(format!("Postgres: {error}")),
                        }
                        match valkey {
                            Ok(valkey) => valkey.rm().await.unwrap(),
                            Err(error) => errors.push(format!("Valkey: {error}")),
                        }
                        let _ = started.send(Err(errors.join("; ")));
                        return;
                    }
                };
                let ports: Result<Ports, TestcontainersError> = async {
                    Ok(Ports {
                        postgres: postgres.get_host_port_ipv4(5432).await?,
                        valkey: valkey.get_host_port_ipv4(VALKEY_PORT).await?,
                    })
                }
                .await;
                let _ = started.send(ports.map_err(|e| e.to_string()));
                // Every test is done with them, or the process is ending.
                let _ = stopped.await;
                postgres.rm().await.unwrap();
                valkey.rm().await.unwrap();
            });
        });
        let ports = ports
            .await
            .unwrap()
            .unwrap_or_else(|error| panic!("the test containers didn't start: {error}"));
        make_roles(ports.postgres).await;
        Self {
            ports,
            stop: Some(stop),
            keeper: Some(keeper),
        }
    }

    fn postgres_url(&self, database: &str) -> String {
        let port = self.ports.postgres;
        format!("postgres://postgres:postgres@127.0.0.1:{port}/{database}")
    }

    /// The server's own login, to a database.
    fn server_url(&self, database: &str) -> String {
        let port = self.ports.postgres;
        format!("postgres://{SERVER_LOGIN}:{SERVER_PASSWORD}@127.0.0.1:{port}/{database}")
    }

    fn valkey_url(&self) -> String {
        let port = self.ports.valkey;
        format!("redis://:{VALKEY_PASSWORD}@127.0.0.1:{port}")
    }
}

impl Drop for Containers {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        // Waits for the containers to go, so the test binary doesn't exit and leave them running.
        if let Some(keeper) = self.keeper.take() {
            let _ = keeper.join();
        }
    }
}

/// The ports in [`ENV_POSTGRES_PORT`] and [`ENV_VALKEY_PORT`], if both are set.
fn shared_ports() -> Option<Ports> {
    let port = |name| {
        std::env::var(name)
            .ok()
            .map(|port: String| port.parse().unwrap())
    };
    Some(Ports {
        postgres: port(ENV_POSTGRES_PORT)?,
        valkey: port(ENV_VALKEY_PORT)?,
    })
}

/// Makes the roles every database on the server shares, before any migration runs. Test
/// processes sharing a Postgres may make them at the same time, so one that finds them made
/// carries on.
async fn make_roles(postgres: u16) {
    let url = format!("postgres://postgres:postgres@127.0.0.1:{postgres}/postgres");
    let mut admin = PgConnection::connect(&url).await.unwrap();
    let roles = format!(
        "DO $$ BEGIN
             CREATE ROLE hushfire_server NOLOGIN;
         EXCEPTION WHEN duplicate_object OR unique_violation THEN NULL;
         END $$;
         DO $$ BEGIN
             CREATE ROLE {SERVER_LOGIN} LOGIN PASSWORD '{SERVER_PASSWORD}' IN ROLE hushfire_server;
         EXCEPTION WHEN duplicate_object OR unique_violation THEN NULL;
         END $$;"
    );
    sqlx::raw_sql(AssertSqlSafe(roles))
        .execute(&mut admin)
        .await
        .unwrap();
    admin.close().await.unwrap();
}

/// The example configuration with another database, and a Valkey that never answers.
pub fn config_with_database(url: &str) -> InstanceConfig {
    config_with(url, NO_VALKEY)
}

/// The example configuration with another database and Valkey, and no login to migrate with.
pub fn config_with(database: &str, valkey: &str) -> InstanceConfig {
    InstanceConfig::from_toml(EXAMPLE, |key| match key {
        ENV_DATABASE_URL => Some(database.to_owned()),
        ENV_VALKEY_URL => Some(valkey.to_owned()),
        _ => None,
    })
    .map(|config| InstanceConfig {
        limits: NO_LIMITS,
        ..config
    })
    .unwrap()
}

/// The example configuration with the server's login to a database, its owner's to migrate with,
/// and a Valkey.
pub fn config_with_owner(database: &str, owner: &str, valkey: &str) -> InstanceConfig {
    InstanceConfig::from_toml(EXAMPLE, |key| match key {
        ENV_DATABASE_URL => Some(database.to_owned()),
        ENV_DATABASE_MIGRATION_URL => Some(owner.to_owned()),
        ENV_VALKEY_URL => Some(valkey.to_owned()),
        _ => None,
    })
    .map(|config| InstanceConfig {
        limits: NO_LIMITS,
        ..config
    })
    .unwrap()
}

/// Tests share one address and often one Valkey, so only those about limits have any.
pub const NO_LIMITS: Limits = Limits {
    rooms_an_hour: u32::MAX,
    joins_an_hour: u32::MAX,
    accounts_a_day: u32::MAX,
    packs_an_hour: u32::MAX,
    recaps_an_hour: u32::MAX,
    spaces_an_account: 5,
};
