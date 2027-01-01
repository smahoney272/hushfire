//! Blocks, reports, moderation actions and the audit log (safety.md sections 4, 5 and 8), against
//! a real Postgres started in a container: what's kept reads back as it was given, records can't
//! be rewritten, and they outlive the accounts they're about without naming them.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

use std::net::{Ipv6Addr, SocketAddr};

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use hushfire_server::AppState;
use hushfire_server::account::store as accounts;
use hushfire_server::db;
use hushfire_server::moderation::audit::{self, NewEntry};
use hushfire_server::moderation::blocks;
use hushfire_server::moderation::store::{self, NewAction, NewReport};
use hushfire_server::moderation::{
    About, Actor, Audited, Author, Category, Measure, MeasureKind, Role, Scope, Seconds, Someone,
    Status,
};
use hushfire_server::room::protocol::{Introduction, PersonId};
use hushfire_server::safety::{Age, AgeBand, AgeGiven, Born, Country, Month};
use hushfire_server::tenant::TenantId;
use serde_json::json;
use sqlx::{AssertSqlSafe, PgPool};
use tower::ServiceExt;
use uuid::Uuid;

use common::{Database, database};

/// A migrated database, with the server's pool and the owner's.
struct Safety {
    database: Database,
    server: PgPool,
    owner: PgPool,
    tenant: TenantId,
}

impl Safety {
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

    async fn begin(&self) -> db::TenantTx {
        db::begin(&self.server, &self.tenant).await.unwrap()
    }

    /// Makes an account, born in 1990 unless a test says otherwise.
    async fn account(&self) -> Uuid {
        self.account_born(1990, 1, AgeBand::Adult).await
    }

    async fn account_born(&self, year: u16, month: u8, band: AgeBand) -> Uuid {
        let mut tx = self.begin().await;
        let age = Age {
            band,
            given: AgeGiven::Declared,
        };
        let born = Born { year, month };
        let id = accounts::create_account(&mut tx, &self.tenant, Uuid::new_v4(), born, age)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        id
    }

    async fn band(&self, account: Uuid) -> AgeBand {
        let mut tx = self.begin().await;
        let row = accounts::account(&mut tx, &self.tenant, account).await;
        row.unwrap().unwrap().age.band
    }

    async fn file(&self, report: &NewReport) -> Uuid {
        let mut tx = self.begin().await;
        let id = store::file_report(&mut tx, &self.tenant, report)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        id
    }

    async fn act(&self, action: &NewAction) -> Uuid {
        let mut tx = self.begin().await;
        let id = store::act(&mut tx, &self.tenant, action).await.unwrap();
        tx.commit().await.unwrap();
        id
    }

    /// Deletes an account, as the sweep does once its wait is over.
    async fn delete(&self, account: Uuid) {
        sqlx::query("UPDATE accounts SET deletion_due = now() WHERE id = $1")
            .bind(account)
            .execute(&self.owner)
            .await
            .unwrap();
        let swept = accounts::sweep(&self.server, &self.tenant).await.unwrap();
        assert_eq!(swept.accounts, 1);
    }

    /// Whether the server's own login may run a statement in a tenant's transaction.
    async fn server_may(&self, sql: &str) -> bool {
        let mut tx = self.begin().await;
        match sqlx::query(AssertSqlSafe(sql.to_owned()))
            .execute(&mut *tx)
            .await
        {
            Ok(_) => true,
            Err(error) => {
                assert!(error.to_string().contains("permission denied"), "{error}");
                false
            }
        }
    }
}

fn report_of(reporter: Uuid, subject: Uuid) -> NewReport {
    NewReport {
        place: None,
        room: Some(("a-room".to_owned(), Some(2))),
        reporter: Some(Someone::Account(reporter)),
        about: About::Message("message-7".to_owned()),
        subject: Some(Someone::Account(subject)),
        photo: None,
        category: Category::Threats,
        words: "He said it twice.".to_owned(),
        evidence: json!({ "messages": [{ "words": "the reported words" }] }),
    }
}

fn warning(by: Uuid, subject: Uuid) -> NewAction {
    NewAction {
        report: None,
        acting_for: None,
        scope: Scope::Space("night-owls".to_owned()),
        measure: Measure::Warning,
        subject: Some(Someone::Account(subject)),
        by: Actor::Person(Someone::Account(by), Role::Moderator),
        rule: Some(Category::Threats),
        reason: "Rule 2: no threats.".to_owned(),
    }
}

#[tokio::test]
async fn a_block_counts_both_ways_and_only_its_maker_lists_or_undoes_it() {
    let safety = Safety::start().await;
    let (ana, bo, cy) = (
        safety.account().await,
        safety.account().await,
        safety.account().await,
    );
    let tenant = &safety.tenant;
    let mut tx = safety.begin().await;
    for name in ["Bo", "Bo again"] {
        blocks::block(&mut tx, tenant, ana, bo, name).await.unwrap();
    }

    for (one, others, blocked) in [
        (ana, [bo, cy], vec![bo]),
        (bo, [cy, ana], vec![ana]),
        (cy, [ana, bo], vec![]),
    ] {
        let between = blocks::between(&mut tx, tenant, one, &others).await;
        assert_eq!(between.unwrap(), blocked);
    }
    let made = blocks::made_by(&mut tx, tenant, ana).await.unwrap();
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].name, "Bo");
    let theirs = blocks::made_by(&mut tx, tenant, bo).await;
    assert_eq!(theirs.unwrap(), []);

    let id = made[0].id;
    assert!(!blocks::unblock(&mut tx, tenant, bo, id).await.unwrap());
    let still = blocks::between(&mut tx, tenant, bo, &[ana]).await;
    assert_eq!(still.unwrap(), [ana]);
    assert!(blocks::unblock(&mut tx, tenant, ana, id).await.unwrap());
    let gone = blocks::between(&mut tx, tenant, bo, &[ana]).await;
    assert_eq!(gone.unwrap(), [] as [Uuid; 0]);

    let themself = blocks::block(&mut tx, tenant, ana, ana, "Ana").await;
    assert!(themself.is_err());
}

#[tokio::test]
async fn blocks_go_with_either_account() {
    let safety = Safety::start().await;
    let (ana, bo) = (safety.account().await, safety.account().await);
    let mut tx = safety.begin().await;
    blocks::block(&mut tx, &safety.tenant, ana, bo, "Bo")
        .await
        .unwrap();
    tx.commit().await.unwrap();
    safety.delete(bo).await;
    let mut tx = safety.begin().await;
    let left = blocks::made_by(&mut tx, &safety.tenant, ana).await;
    assert_eq!(left.unwrap(), []);
}

#[tokio::test]
async fn a_report_reads_back_as_it_was_made() {
    let safety = Safety::start().await;
    let (ana, bo) = (safety.account().await, safety.account().await);
    let id = safety.file(&report_of(ana, bo)).await;
    let mut tx = safety.begin().await;
    let report = store::report(&mut tx, &safety.tenant, id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(report.scope, Scope::Instance);
    assert_eq!(report.room, Some(("a-room".to_owned(), Some(2))));
    assert_eq!(report.reporter, Author::Known(Someone::Account(ana)));
    assert_eq!(report.about, About::Message("message-7".to_owned()));
    assert_eq!(report.subject, Some(Someone::Account(bo)));
    assert_eq!(report.category, Category::Threats);
    assert_eq!(report.words, "He said it twice.");
    assert_eq!(report.evidence, report_of(ana, bo).evidence);
    assert_eq!(report.status, Status::Open);
    let none = store::report(&mut tx, &safety.tenant, Uuid::new_v4()).await;
    assert!(none.unwrap().is_none());
}

#[tokio::test]
async fn guests_and_visitors_can_report_and_a_guest_needs_their_room() {
    let safety = Safety::start().await;
    let bo = safety.account().await;
    let guest = Someone::Guest(PersonId(3));
    let from_guest = NewReport {
        reporter: Some(guest),
        subject: Some(Someone::Guest(PersonId(4))),
        photo: None,
        about: About::Person,
        ..report_of(bo, bo)
    };
    let from_visitor = NewReport {
        room: None,
        reporter: None,
        ..report_of(bo, bo)
    };
    let nowhere = NewReport {
        room: None,
        ..from_guest.clone()
    };
    let guest_report = safety.file(&from_guest).await;
    let visitor_report = safety.file(&from_visitor).await;
    let mut tx = safety.begin().await;
    for (id, reporter) in [
        (guest_report, Author::Known(guest)),
        (visitor_report, Author::Nobody),
    ] {
        let report = store::report(&mut tx, &safety.tenant, id).await.unwrap();
        assert_eq!(report.unwrap().reporter, reporter);
    }
    let refused = store::file_report(&mut tx, &safety.tenant, &nowhere).await;
    assert!(refused.is_err());
}

#[tokio::test]
async fn the_server_can_move_a_report_on_but_not_rewrite_or_delete_records() {
    let safety = Safety::start().await;
    let (ana, bo) = (safety.account().await, safety.account().await);
    safety.file(&report_of(ana, bo)).await;
    safety.act(&warning(ana, bo)).await;

    for allowed in [
        "UPDATE reports SET status = 'claimed'",
        "UPDATE reports SET status = 'closed', outcome = 'action', closed_at = now()",
        "UPDATE reports SET legal_hold = true",
        "UPDATE moderation_actions SET lifted_at = now()",
        "UPDATE moderation_actions SET seen_at = now()",
    ] {
        assert!(safety.server_may(allowed).await, "{allowed}");
    }
    for refused in [
        "UPDATE reports SET evidence = '{}'",
        "UPDATE reports SET words = ''",
        "UPDATE reports SET subject = NULL",
        "UPDATE reports SET created_at = now()",
        "DELETE FROM reports",
        "TRUNCATE reports CASCADE",
        "UPDATE moderation_actions SET reason = 'another'",
        "DELETE FROM moderation_actions",
        "UPDATE appeals SET words = 'another'",
        "DELETE FROM appeals",
        "DELETE FROM report_present",
        "INSERT INTO instance_team VALUES ('main', gen_random_uuid(), 'operator')",
        "UPDATE audit_log SET reason = 'another'",
        "DELETE FROM audit_log",
        "TRUNCATE audit_log",
    ] {
        assert!(!safety.server_may(refused).await, "{refused}");
    }
}

#[tokio::test]
async fn an_action_is_logged_when_its_taken_and_when_its_lifted() {
    let safety = Safety::start().await;
    let (ana, bo) = (safety.account().await, safety.account().await);
    let report = safety.file(&report_of(bo, ana)).await;
    let ban = NewAction {
        report: Some(report),
        acting_for: None,
        measure: Measure::Ban(Some(Seconds(3600))),
        ..warning(ana, bo)
    };
    let id = safety.act(&ban).await;
    let tenant = &safety.tenant;

    let mut tx = safety.begin().await;
    let actions = store::actions_against(&mut tx, tenant, bo).await.unwrap();
    assert_eq!(actions.len(), 1);
    let taken = &actions[0];
    assert_eq!((taken.id, taken.report), (id, Some(report)));
    assert_eq!(taken.kind, MeasureKind::Ban);
    assert_eq!(taken.by, Author::Known(Someone::Account(ana)));
    assert_eq!(taken.ends, Some(taken.given + 3600));
    assert_eq!(taken.lifted, None);

    let admin = Actor::Person(Someone::Account(ana), Role::Admin);
    assert!(
        store::lift(&mut tx, tenant, id, admin, "Appeal upheld.")
            .await
            .unwrap()
    );
    // It's over, so there's nothing left to lift, and nothing more to log.
    assert!(
        !store::lift(&mut tx, tenant, id, admin, "Again.")
            .await
            .unwrap()
    );
    let actions = store::actions_against(&mut tx, tenant, bo).await.unwrap();
    assert!(actions[0].lifted.is_some());

    let log = audit::entries(&mut tx, tenant, &ban.scope, None, 10)
        .await
        .unwrap();
    assert_eq!(log.len(), 2);
    let (lifted, given) = (&log[0], &log[1]);
    assert!(lifted.number > given.number);
    assert_eq!(given.entry.action, Audited::ActionTaken);
    assert_eq!(given.entry.by, ban.by);
    assert_eq!(given.entry.target, Some(Someone::Account(bo)));
    assert_eq!(given.entry.reason.as_deref(), Some("Rule 2: no threats."));
    assert_eq!(given.entry.report, Some(report));
    let after = given.entry.after.as_ref().unwrap();
    assert_eq!(after["kind"], "ban");
    assert_eq!(after["ends"], json!(taken.ends));
    assert_eq!(lifted.entry.action, Audited::ActionLifted);
    assert_eq!(lifted.entry.by, admin);
    assert_eq!(lifted.entry.reason.as_deref(), Some("Appeal upheld."));

    // Another level's log doesn't show it, and a page starts before the entry it's given.
    let elsewhere = audit::entries(&mut tx, tenant, &Scope::Instance, None, 10).await;
    assert!(elsewhere.unwrap().is_empty());
    let page = audit::entries(&mut tx, tenant, &ban.scope, Some(lifted.number), 10)
        .await
        .unwrap();
    assert_eq!(page.len(), 1);
    assert_eq!(page[0].number, given.number);
}

#[tokio::test]
async fn an_action_that_isnt_kept_isnt_logged() {
    let safety = Safety::start().await;
    let (ana, bo) = (safety.account().await, safety.account().await);
    // A guest is known only in their room, so nothing outside it can be done to them.
    let guest_at_space = NewAction {
        subject: Some(Someone::Guest(PersonId(1))),
        ..warning(ana, bo)
    };
    let no_reason = NewAction {
        reason: String::new(),
        ..warning(ana, bo)
    };
    for refused in [guest_at_space, no_reason] {
        let mut tx = safety.begin().await;
        assert!(store::act(&mut tx, &safety.tenant, &refused).await.is_err());
    }
    let entries: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_log")
        .fetch_one(&safety.owner)
        .await
        .unwrap();
    assert_eq!(entries, 0);
}

#[tokio::test]
async fn every_measure_category_and_role_can_be_kept() {
    let safety = Safety::start().await;
    let (ana, bo) = (safety.account().await, safety.account().await);
    let tenant = &safety.tenant;
    let mut tx = safety.begin().await;
    for &category in Category::ALL {
        let report = NewReport {
            category,
            ..report_of(ana, bo)
        };
        store::file_report(&mut tx, tenant, &report).await.unwrap();
    }
    let id = || "it".to_owned();
    for about in [
        About::Person,
        About::Voice,
        About::Message(id()),
        About::Listing(id()),
        About::Space(id()),
        About::Group(id()),
        About::Pack(id()),
        About::Recap(id()),
    ] {
        let report = NewReport {
            about: about.clone(),
            ..report_of(ana, bo)
        };
        let filed = store::file_report(&mut tx, tenant, &report).await.unwrap();
        let read = store::report(&mut tx, tenant, filed).await.unwrap();
        assert_eq!(read.unwrap().about, about);
    }
    let measures = [
        Measure::Note,
        Measure::Warning,
        Measure::MuteChat(Seconds(60)),
        Measure::MuteVoice(Seconds(60)),
        Measure::RemoveVoice,
        Measure::RemoveFromGame,
        Measure::Ban(None),
        Measure::Ban(Some(Seconds(60))),
        Measure::ProtectiveHold,
        Measure::RemoveMessage(id()),
        Measure::HideListing(id()),
        Measure::HideHost(id()),
        Measure::HideSetup(id()),
        Measure::UnpublishPack(id()),
        Measure::ForceRename(Introduction {
            name: "Bo".to_owned(),
            pronouns: None,
        }),
        Measure::LockRoom,
        Measure::RemovePhoto,
    ];
    for &kind in MeasureKind::ALL {
        assert!(measures.iter().any(|m| m.kind() == kind), "{kind:?}");
    }
    for measure in measures {
        let action = NewAction {
            measure,
            ..warning(ana, bo)
        };
        store::act(&mut tx, tenant, &action).await.unwrap();
    }
    for &role in Role::ALL {
        let entry = NewEntry {
            scope: Scope::Room("a-room".to_owned()),
            by: Actor::Person(Someone::Guest(PersonId(0)), role),
            action: Audited::ActionTaken,
            target: Some(Someone::Guest(PersonId(1))),
            thing: None,
            before: None,
            after: None,
            reason: None,
            report: None,
        };
        audit::log(&mut tx, tenant, &entry).await.unwrap();
    }
}

#[tokio::test]
async fn records_outlive_a_deleted_account_and_only_the_log_keeps_its_id() {
    let safety = Safety::start().await;
    let (ana, bo) = (safety.account().await, safety.account().await);
    let about_bo = safety.file(&report_of(ana, bo)).await;
    let by_bo = safety.file(&report_of(bo, ana)).await;
    safety.act(&warning(ana, bo)).await;
    safety.act(&warning(bo, ana)).await;
    safety.delete(bo).await;

    let tenant = &safety.tenant;
    let mut tx = safety.begin().await;
    let report = store::report(&mut tx, tenant, about_bo).await.unwrap();
    let report = report.unwrap();
    assert_eq!(report.subject, None);
    assert_eq!(report.evidence, report_of(ana, bo).evidence);
    let report = store::report(&mut tx, tenant, by_bo).await.unwrap();
    assert_eq!(report.unwrap().reporter, Author::FormerAccount);

    let against_ana = store::actions_against(&mut tx, tenant, ana).await.unwrap();
    assert_eq!(against_ana[0].by, Author::FormerAccount);
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM moderation_actions")
        .fetch_one(&safety.owner)
        .await
        .unwrap();
    assert_eq!(kept, 2);

    let scope = warning(ana, bo).scope;
    let log = audit::entries(&mut tx, tenant, &scope, None, 10)
        .await
        .unwrap();
    assert_eq!(log[1].entry.target, Some(Someone::Account(bo)));
}

#[tokio::test]
async fn a_birthday_moves_an_account_up_a_band_and_nothing_moves_one_down() {
    let safety = Safety::start().await;
    let today = Month {
        year: 2027,
        month: 5,
    };
    // Born in the month before turns the age; born this month hasn't yet.
    let turned_16 = safety.account_born(2011, 4, AgeBand::From13To15).await;
    let not_yet_16 = safety.account_born(2011, 5, AgeBand::From13To15).await;
    let long_since_18 = safety.account_born(2000, 1, AgeBand::From13To15).await;
    let set_older = safety.account_born(2013, 1, AgeBand::Adult).await;

    for moved in [2, 0] {
        let mut tx = safety.begin().await;
        let rolled = accounts::roll_bands_over(&mut tx, &safety.tenant, today).await;
        assert_eq!(rolled.unwrap(), moved);
        tx.commit().await.unwrap();
    }
    assert_eq!(safety.band(turned_16).await, AgeBand::From16To17);
    assert_eq!(safety.band(not_yet_16).await, AgeBand::From13To15);
    assert_eq!(safety.band(long_since_18).await, AgeBand::Adult);
    assert_eq!(safety.band(set_older).await, AgeBand::Adult);
}

#[tokio::test]
async fn a_country_is_kept_until_its_cleared() {
    let safety = Safety::start().await;
    let ana = safety.account().await;
    let mut tx = safety.begin().await;
    for country in [None, Some(Country::parse("GB").unwrap()), None] {
        accounts::set_country(&mut tx, &safety.tenant, ana, country)
            .await
            .unwrap();
        let row = accounts::account(&mut tx, &safety.tenant, ana).await;
        assert_eq!(row.unwrap().unwrap().country, country);
    }
}

#[test]
fn a_category_is_sent_as_its_stored() {
    for category in Category::ALL {
        assert_eq!(json!(category), category.as_str());
    }
}

/// Sends the web form from an address.
async fn send(state: &AppState, from: Ipv6Addr, body: &serde_json::Value) -> (StatusCode, String) {
    let mut request = Request::post("/api/reports")
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let address = SocketAddr::from((from, 443));
    request.extensions_mut().insert(ConnectInfo(address));
    let response = hushfire_server::router(state.clone())
        .oneshot(request)
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
    (status, body["reason"].as_str().unwrap_or("").to_owned())
}

/// Rooms and accounts are both off by default, and the form is there all the same.
#[tokio::test]
async fn anyone_can_report_with_the_web_form_and_the_operator_can_read_it() {
    let safety = Safety::start().await;
    let config = &safety.database.config;
    let state = hushfire_server::prepare(config).await.unwrap();
    // Test runs can share a Valkey, which counts by address, so each has its own.
    let [one, other] = [(); 2].map(|()| Ipv6Addr::from(Uuid::new_v4().as_u128()));
    let full = json!({
        "category": "intimate-images", "words": " A picture of me. ",
        "place": "https://example.org/x", "contact": "me@example.org",
    });
    let brief = json!({ "category": "spam", "words": "Adverts." });
    assert_eq!(send(&state, one, &brief).await.0, StatusCode::CREATED);
    assert_eq!(send(&state, one, &full).await.0, StatusCode::CREATED);
    let long = "x".repeat(4001);
    for (body, why) in [
        (json!({ "category": "spam", "words": "  " }), "no-words"),
        (json!({ "category": "spam", "words": long }), "too-long"),
        (
            json!({ "category": "spam", "words": "x", "contact": &long[..301] }),
            "too-long",
        ),
    ] {
        let refused = (StatusCode::BAD_REQUEST, why.to_owned());
        assert_eq!(send(&state, one, &body).await, refused);
    }
    for _ in 2..10 {
        assert_eq!(send(&state, one, &brief).await.0, StatusCode::CREATED);
    }
    let refused = (StatusCode::TOO_MANY_REQUESTS, "too-many".to_owned());
    assert_eq!(send(&state, one, &brief).await, refused);
    assert_eq!(send(&state, other, &brief).await.0, StatusCode::CREATED);

    // The urgent one comes first, though it wasn't the first made.
    let listed = hushfire_server::waiting_reports(config).await.unwrap();
    assert_eq!(listed.len(), 11);
    assert_eq!(listed[0].category, Category::IntimateImages);
    let read = |id| hushfire_server::read_report(config, id);
    let report = read(listed[0].id).await.unwrap().unwrap();
    assert_eq!(report.words, "A picture of me.");
    assert_eq!(report.reporter, Author::Nobody);
    assert_eq!(report.about, About::Described);
    assert_eq!(report.evidence["contact"], "me@example.org");
    assert!(read(Uuid::new_v4()).await.unwrap().is_none());
    // Reading one is in the audit log. Listing them, or finding none, isn't.
    let mut tx = safety.begin().await;
    let entries = audit::entries(&mut tx, &safety.tenant, &Scope::Instance, None, 10).await;
    let entries = entries.unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].entry.action, Audited::EvidenceRead);
    assert_eq!(entries[0].entry.report, Some(listed[0].id));
}
