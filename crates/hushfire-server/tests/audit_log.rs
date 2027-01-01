//! The audit log's chain and retention (ADR 0044), against a real Postgres: tampering shows, what's
//! old goes without breaking the chain, and the server can do neither by itself.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

use hushfire_server::db;
use hushfire_server::moderation::audit::{self, Checked, Fault, Mark, NewEntry, Reader};
use hushfire_server::moderation::{Actor, Audited, Role, Scope, Someone};
use hushfire_server::tenant::TenantId;
use sqlx::{AssertSqlSafe, PgPool};
use uuid::Uuid;

use common::{Database, database, new_database};

const ANA: Uuid = Uuid::from_u128(1);

struct Log {
    database: Database,
    server: PgPool,
    owner: PgPool,
    tenant: TenantId,
}

impl Log {
    async fn start() -> Self {
        let database = database().await;
        hushfire_server::migrate_database(&database.config)
            .await
            .unwrap();
        Self {
            server: db::connect_lazy(&database.config.database).unwrap(),
            owner: database.owner().await,
            database,
            tenant: TenantId::main(),
        }
    }

    /// Adds an entry as the server does.
    async fn add(&self, tenant: &TenantId, reason: &str) {
        let mut tx = db::begin(&self.server, tenant).await.unwrap();
        audit::log(&mut tx, tenant, &entry(reason)).await.unwrap();
        tx.commit().await.unwrap();
    }

    /// Adds this many entries.
    async fn with(self, entries: usize) -> Self {
        for n in 0..entries {
            self.add(&self.tenant, &format!("Reason {n}")).await;
        }
        self
    }

    /// Runs a statement as the owner, whom nothing stops.
    async fn tamper(&self, sql: &str) {
        let sql = AssertSqlSafe(sql.to_owned());
        sqlx::raw_sql(sql).execute(&self.owner).await.unwrap();
    }

    /// Adds an entry from long ago, which only the owner can.
    async fn add_old(&self, years: u8, report: &str) {
        self.tamper(&format!(
            "INSERT INTO audit_log (tenant, level, actor_kind, action, reason, report, at)
             VALUES ('main', 'instance', 'system', 'action-taken', 'An old reason', {report},
                     now() - interval '{years} years')"
        ))
        .await;
    }

    async fn check(&self, kept: Option<Mark>) -> Result<Checked, Fault> {
        let mut tx = db::begin(&self.server, &self.tenant).await.unwrap();
        audit::check(&mut tx, &self.tenant, kept).await.unwrap()
    }

    /// The last entry's mark, of a log that's intact.
    async fn mark(&self) -> Mark {
        self.check(None).await.unwrap().last.unwrap()
    }

    async fn clear(&self, days: u16) -> Result<i64, sqlx::Error> {
        let mut tx = db::begin(&self.server, &self.tenant).await?;
        let cleared = audit::clear(&mut tx, days).await?;
        tx.commit().await?;
        Ok(cleared)
    }

    /// Whether the server's own login may run a statement.
    async fn server_may(&self, sql: &str) -> bool {
        let mut tx = db::begin(&self.server, &self.tenant).await.unwrap();
        let sql = AssertSqlSafe(sql.to_owned());
        match sqlx::query(sql).execute(&mut *tx).await {
            Ok(_) => true,
            Err(error) => {
                assert!(error.to_string().contains("permission denied"), "{error}");
                false
            }
        }
    }
}

fn entry(reason: &str) -> NewEntry {
    NewEntry {
        scope: Scope::Space("night-owls".to_owned()),
        by: Actor::Person(Someone::Account(ANA), Role::Admin),
        action: Audited::ActionTaken,
        target: Some(Someone::Account(Uuid::from_u128(2))),
        thing: Some("message-7".to_owned()),
        before: None,
        // Text and numbers that JSON could write more than one way.
        after: Some(serde_json::json!({ "z": 1.50, "a": "é \" \\ \n 🐺", "n": null })),
        reason: Some(reason.to_owned()),
        report: None,
    }
}

#[tokio::test]
async fn what_postgres_chains_checks_out_here() {
    let log = Log::start().await;
    let empty = log.check(None).await.unwrap();
    assert_eq!((empty.entries, empty.last), (0, None));

    let log = log.with(3).await;
    log.add_old(1, "NULL").await;
    // Another tenant's log is a chain of its own.
    let owls: TenantId = "night-owls".parse().unwrap();
    log.add(&owls, "Theirs").await;
    log.add(&log.tenant, "Émigré's “reason”\nover two lines")
        .await;
    let checked = log.check(None).await.unwrap();
    assert_eq!((checked.entries, checked.cleared), (5, 0));
    assert_eq!(checked.last.unwrap().entry, 5);
    let mut tx = db::begin(&log.server, &owls).await.unwrap();
    let theirs = audit::check(&mut tx, &owls, None).await.unwrap().unwrap();
    assert_eq!(theirs.last.unwrap().entry, 1);
}

#[tokio::test]
async fn entries_added_at_once_make_one_chain() {
    let log = Log::start().await;
    let reasons: Vec<String> = (0..24).map(|n| format!("Reason {n}")).collect();
    let adding = reasons.iter().map(|reason| log.add(&log.tenant, reason));
    futures_util::future::join_all(adding).await;
    // One that's undone leaves no gap.
    let mut tx = db::begin(&log.server, &log.tenant).await.unwrap();
    audit::log(&mut tx, &log.tenant, &entry("Undone"))
        .await
        .unwrap();
    tx.rollback().await.unwrap();
    log.add(&log.tenant, "Last").await;
    let checked = log.check(None).await.unwrap();
    assert_eq!(checked.entries, 25);
    assert_eq!(checked.last.unwrap().entry, 25);
}

#[tokio::test]
async fn a_changed_or_missing_entry_breaks_the_chain() {
    for (tampering, fault) in [
        (
            "UPDATE audit_log SET reason = 'x' WHERE entry = 2",
            Fault::Changed(2),
        ),
        (
            "UPDATE audit_log SET actor_role = 'operator' WHERE entry = 2",
            Fault::Changed(2),
        ),
        (
            "UPDATE audit_log SET at = at - interval '1 second' WHERE entry = 2",
            Fault::Broken(2),
        ),
        ("DELETE FROM audit_log WHERE entry = 2", Fault::Broken(3)),
        ("DELETE FROM audit_log WHERE entry = 1", Fault::Broken(2)),
        // Its own digest made to match what it now says.
        (
            "UPDATE audit_log SET reason = 'x' WHERE entry = 2;
             UPDATE audit_log AS a SET digest = audit_digest(a, a.salt) WHERE entry = 2",
            Fault::Broken(2),
        ),
        // Made to look as if it was cleared for its age.
        (
            "INSERT INTO audit_log_cleared
             SELECT tenant, entry, at, digest, fingerprint FROM audit_log WHERE entry = 2;
             DELETE FROM audit_log WHERE entry = 2",
            Fault::ClearedEarly(2),
        ),
    ] {
        let log = Log::start().await.with(4).await;
        log.check(None).await.unwrap();
        log.tamper(tampering).await;
        assert_eq!(log.check(None).await, Err(fault), "{tampering}");
    }
}

/// The owner's login can make a chain that holds together. A fingerprint kept elsewhere tells.
#[tokio::test]
async fn a_kept_fingerprint_shows_what_the_chain_alone_cant() {
    let log = Log::start().await.with(3).await;
    let kept = log.mark().await;
    log.add(&log.tenant, "Later").await;
    assert_eq!(log.check(Some(kept)).await.unwrap().entries, 4);

    // The end is dropped.
    log.tamper("DELETE FROM audit_log WHERE entry >= 3").await;
    log.check(None).await.unwrap();
    assert_eq!(log.check(Some(kept)).await, Err(Fault::NotAsKept(3)));
    // And written again, saying something else.
    log.add(&log.tenant, "Rewritten").await;
    log.check(None).await.unwrap();
    assert_eq!(log.check(Some(kept)).await, Err(Fault::NotAsKept(3)));

    // The command an operator runs says the same.
    let config = &log.database.config;
    let run = |kept| hushfire_server::check_audit_log(config, kept);
    assert_eq!(run(None).await.unwrap().entries, 3);
    let error = run(Some(kept)).await.unwrap_err().to_string();
    assert!(error.contains("entry 3"), "{error}");
}

#[tokio::test]
async fn an_old_entry_is_cleared_and_the_chain_still_holds() {
    let log = Log::start().await;
    let held = "'00000000-0000-4000-8000-000000000009'";
    log.tamper(&format!(
        "INSERT INTO reports (tenant, id, level, reporter_kind, about, category, words, evidence,
                              legal_hold)
         VALUES ('main', {held}, 'instance', 'visitor', 'person', 'threats', 'words', '{{}}', true)"
    ))
    .await;
    log.add_old(5, "NULL").await;
    log.add_old(4, held).await;
    log.add_old(3, "NULL").await;
    let kept = log.mark().await;
    log.add(&log.tenant, "Recent").await;

    assert_eq!(log.clear(730).await.unwrap(), 2);
    assert_eq!(log.clear(730).await.unwrap(), 0, "once is enough");
    let checked = log.check(Some(kept)).await.unwrap();
    assert_eq!((checked.entries, checked.cleared), (4, 2));
    let left: Vec<i64> = sqlx::query_scalar("SELECT entry FROM audit_log ORDER BY entry")
        .fetch_all(&log.owner)
        .await
        .unwrap();
    assert_eq!(left, [2, 4], "the held one and the recent one");

    // Released, it goes too.
    log.tamper("UPDATE reports SET legal_hold = false").await;
    assert_eq!(log.clear(730).await.unwrap(), 1);
    log.check(Some(kept)).await.unwrap();
}

#[tokio::test]
async fn the_chain_goes_on_from_a_log_that_was_all_cleared() {
    let log = Log::start().await;
    log.add_old(3, "NULL").await;
    assert_eq!(log.clear(365).await.unwrap(), 1);
    log.add(&log.tenant, "Next").await;
    let checked = log.check(None).await.unwrap();
    assert_eq!((checked.entries, checked.cleared), (2, 1));
}

#[tokio::test]
async fn the_server_can_add_entries_and_nothing_else() {
    let log = Log::start().await.with(1).await;
    log.add_old(0, "NULL").await;
    assert!(log.clear(364).await.is_err(), "less than a year");
    assert_eq!(log.clear(365).await.unwrap(), 0);
    let add = |column: &str, value: &str| {
        format!(
            "INSERT INTO audit_log (tenant, level, actor_kind, action{column})
             VALUES ('main', 'instance', 'system', 'action-taken'{value})"
        )
    };
    assert!(log.server_may(&add("", "")).await);
    for refused in [
        // It can't backdate an entry to have it cleared, or choose its place in the chain.
        add(", at", ", now() - interval '3 years'"),
        add(", entry", ", 1"),
        add(", salt", ", '\\x00'"),
        add(", fingerprint", ", '\\x00'"),
        "UPDATE audit_log SET reason = 'x'".to_owned(),
        "DELETE FROM audit_log".to_owned(),
        "INSERT INTO audit_log_cleared (tenant, entry, at, digest, fingerprint)
         VALUES ('main', 1, now(), '', '')"
            .to_owned(),
        "DELETE FROM audit_log_cleared".to_owned(),
    ] {
        assert!(!log.server_may(&refused).await, "{refused}");
    }
}

/// On a real instance the tables' owner is often no superuser, so row-level security holds it too.
#[tokio::test]
async fn an_owner_that_isnt_a_superuser_can_clear() {
    let log = Log::start().await;
    log.add_old(3, "NULL").await;
    let role = format!("owner_{}", Uuid::new_v4().simple());
    log.tamper(&format!(
        "CREATE ROLE {role} NOSUPERUSER NOBYPASSRLS;
         GRANT CREATE ON SCHEMA public TO {role};
         ALTER TABLE reports OWNER TO {role};
         ALTER TABLE audit_log OWNER TO {role};
         ALTER TABLE audit_log_cleared OWNER TO {role};
         ALTER FUNCTION clear_audit_log(integer) OWNER TO {role}"
    ))
    .await;
    assert_eq!(log.clear(730).await.unwrap(), 1);
    assert_eq!(log.check(None).await.unwrap().cleared, 1);
    // Roles belong to the whole Postgres, which other tests share.
    log.tamper(&format!(
        "REASSIGN OWNED BY {role} TO CURRENT_USER; DROP OWNED BY {role}; DROP ROLE {role}"
    ))
    .await;
}

#[tokio::test]
async fn reading_the_whole_log_is_in_the_log() {
    let log = Log::start().await.with(2).await;
    let mut tx = db::begin(&log.server, &log.tenant).await.unwrap();
    let (tenant, auditor) = (&log.tenant, Reader::Auditor(ANA));
    let all = audit::read(&mut tx, tenant, auditor, None, None, 10).await;
    let numbers: Vec<i64> = all.unwrap().iter().map(|e| e.number).collect();
    assert_eq!(numbers, [2, 1]);

    let operator = Reader::Operator(ANA);
    let instance = Some(&Scope::Instance);
    let reads = audit::read(&mut tx, tenant, operator, instance, None, 10).await;
    let reads = reads.unwrap();
    assert_eq!(reads.len(), 1, "only the auditor's reading");
    let read = &reads[0].entry;
    assert_eq!(read.action, Audited::LogRead);
    assert_eq!(read.by, Actor::Person(Someone::Account(ANA), Role::Auditor));
    let after = read.after.as_ref().unwrap();
    assert_eq!(
        (&after["latest"], &after["earliest"]),
        (&2.into(), &1.into())
    );
    tx.commit().await.unwrap();
    assert_eq!(log.check(None).await.unwrap().entries, 4);
}

/// Entries from before there were fingerprints get them, each tenant's its own chain.
#[tokio::test]
async fn entries_already_there_are_chained() {
    let database = new_database().await;
    let owner = database.owner().await;
    let before = sqlx::migrate::Migrator {
        migrations: db::MIGRATOR
            .iter()
            .filter(|m| m.version < 16)
            .cloned()
            .collect::<Vec<_>>()
            .into(),
        ..sqlx::migrate::Migrator::DEFAULT
    };
    before.run(&owner).await.unwrap();
    for tenant in ["main", "night-owls", "main"] {
        sqlx::query(
            "INSERT INTO audit_log (tenant, level, actor_kind, action)
             VALUES ($1, 'instance', 'system', 'action-taken')",
        )
        .bind(tenant)
        .execute(&owner)
        .await
        .unwrap();
    }
    db::MIGRATOR.run(&owner).await.unwrap();
    let server = db::connect_lazy(&database.config.database).unwrap();
    for (tenant, last) in [("main", 3), ("night-owls", 2)] {
        let tenant: TenantId = tenant.parse().unwrap();
        let mut tx = db::begin(&server, &tenant).await.unwrap();
        let checked = audit::check(&mut tx, &tenant, None).await.unwrap().unwrap();
        assert_eq!(checked.last.unwrap().entry, last);
    }
}
