//! The safety settings in the database (safety.md section 3), against a real Postgres: where they
//! come from, who hears of a change, and what the audit log says of it.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt as _;
use hushfire_server::AppState;
use hushfire_server::config::{InstanceConfig, OnlineRooms, SafetyConfig};
use hushfire_server::db;
use hushfire_server::moderation::audit::{Entry, entries};
use hushfire_server::moderation::{Actor, Audited, Role, Scope, Someone};
use hushfire_server::safety::{
    Audience, ChangeError, DirectMessages, InvalidSettings, MinimumAge, Month, Preset,
    SafetySettings, Video,
};
use serde_json::{Value, json};
use tower::ServiceExt as _;
use uuid::Uuid;

use common::{Database, database};

const OPERATOR: Uuid = Uuid::from_u128(7);

/// The file these tests start from, with rooms on.
fn file(database: &Database) -> InstanceConfig {
    let mut config = database.config.clone();
    config.public.rooms.online = OnlineRooms::InviteOnly;
    config
}

async fn started(config: &InstanceConfig) -> AppState {
    hushfire_server::prepare(config).await.unwrap()
}

/// The settings in force, and their version.
async fn in_force(state: &AppState) -> (i64, SafetySettings) {
    let stored = state.rules.stored().await.unwrap();
    (stored.version, stored.settings)
}

/// The instance's audit log, oldest first.
async fn log(state: &AppState) -> Vec<Entry> {
    let mut tx = db::begin(&state.db, &state.tenant.id).await.unwrap();
    let mut entries = entries(&mut tx, &state.tenant.id, &Scope::Instance, None, 100)
        .await
        .unwrap();
    entries.reverse();
    entries
}

/// What each entry says was changed, from what and to what.
fn said(entries: &[Entry]) -> Vec<(&str, Value, Value)> {
    entries
        .iter()
        .map(|e| {
            assert_eq!(e.entry.action, Audited::SafetyChanged);
            let thing = e.entry.thing.as_deref().unwrap();
            let (before, after) = (e.entry.before.clone(), e.entry.after.clone());
            (thing, before.unwrap(), after.unwrap())
        })
        .collect()
}

async fn send(state: &AppState, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = hushfire_server::router(state.clone())
        .oneshot(request)
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// Someone who turned `age` at least a month ago.
fn aged(name: &str, age: u16) -> Value {
    let now = Month::now();
    json!({ "who": { "name": name }, "born": { "year": now.year - age - 1, "month": now.month } })
}

#[tokio::test]
async fn a_first_start_takes_the_files_preset_and_logs_what_it_changes() {
    let database = database().await;
    let mut config = file(&database);
    config.public.safety = SafetyConfig::of(Preset::StrictForMinors);
    let state = started(&config).await;

    let (version, settings) = in_force(&state).await;
    assert_eq!(version, 1);
    assert_eq!(settings, Preset::StrictForMinors.settings());
    let log = log(&state).await;
    assert!(log.iter().all(|e| matches!(e.entry.by, Actor::System)));
    let to = |before: Value, after: Value| {
        let after = json!({ "value": after, "loosened": false });
        (json!({ "value": before }), after)
    };
    let expected = [
        ("direct_messages", to(json!("members"), json!("friends"))),
        ("friend_requests", to(json!("everyone"), json!("members"))),
        ("private_voice", to(json!("not-across-ages"), json!("off"))),
        ("voice_wait", to(json!(24), json!(72))),
        ("video", to(json!("adults-only-rooms"), json!("off"))),
        (
            "photos",
            to(json!("everywhere"), json!("adults-only-places")),
        ),
        ("names", to(json!("standard"), json!("strict"))),
        ("minor_paid", to(json!("allowed"), json!("off"))),
    ]
    .map(|(name, (before, after))| (name, before, after));
    assert_eq!(said(&log), expected);

    // Starting again with the same file changes nothing.
    let again = started(&config).await;
    assert_eq!(in_force(&again).await.0, 1);
    assert_eq!(self::log(&again).await.len(), expected.len());
}

#[tokio::test]
async fn the_file_is_followed_until_someone_changes_the_settings_in_the_app() {
    let database = database().await;
    let mut config = file(&database);
    config.public.safety.minimum_age = MinimumAge::Sixteen;
    started(&config).await;

    // The operator edits the file and restarts.
    config.public.safety.minimum_age = MinimumAge::Thirteen;
    let state = started(&config).await;
    let (version, mut settings) = in_force(&state).await;
    assert_eq!(settings.minimum_age, MinimumAge::Thirteen);
    let entries = log(&state).await;
    let last = (
        "minimum_age",
        json!({ "value": 16 }),
        json!({ "value": 13, "loosened": true }),
    );
    assert_eq!(said(&entries).last(), Some(&last));

    // Then changes a setting in the app.
    settings.video = Video::Off;
    let changed = state.rules.change(OPERATOR, version, settings, false).await;
    changed.unwrap();
    let entries = log(&state).await;
    let by = entries.last().unwrap().entry.by;
    let Actor::Person(Someone::Account(OPERATOR), Role::Operator) = by else {
        panic!("not logged as the operator's");
    };

    // The file has no more say.
    config.public.safety.minimum_age = MinimumAge::Sixteen;
    let state = started(&config).await;
    assert_eq!(in_force(&state).await, (version + 1, settings));
    assert_eq!(log(&state).await.len(), entries.len());
}

#[tokio::test]
async fn loosening_has_to_be_confirmed() {
    let database = database().await;
    let state = started(&file(&database)).await;
    let (version, before) = in_force(&state).await;
    let looser = SafetySettings {
        direct_messages: DirectMessages::Everyone,
        video: Video::Off,
        ..before
    };
    let refused = state.rules.change(OPERATOR, version, looser, false).await;
    let Err(ChangeError::Loosens(names)) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(names, ["direct_messages"]);
    assert_eq!(in_force(&state).await, (version, before));
    assert!(log(&state).await.is_empty());

    let confirmed = state.rules.change(OPERATOR, version, looser, true).await;
    confirmed.unwrap();
    assert_eq!(in_force(&state).await, (version + 1, looser));
    let entries = log(&state).await;
    let loosened: Vec<_> = said(&entries)
        .into_iter()
        .map(|(name, _, after)| (name, after["loosened"].clone()))
        .collect();
    assert_eq!(
        loosened,
        [("direct_messages", json!(true)), ("video", json!(false))]
    );
}

#[tokio::test]
async fn a_change_made_from_old_settings_or_to_impossible_ones_is_refused() {
    let database = database().await;
    let state = started(&file(&database)).await;
    let (version, before) = in_force(&state).await;
    let change = |settings| state.rules.change(OPERATOR, version, settings, true);

    let nobody = SafetySettings {
        audiences: std::iter::empty().collect(),
        ..before
    };
    let teens = SafetySettings {
        audiences: [Audience::Mixed, Audience::TeensOnly].into_iter().collect(),
        ..before
    };
    let mixed_adults = SafetySettings {
        minimum_age: MinimumAge::Eighteen,
        ..before
    };
    for (settings, why) in [
        (nobody, InvalidSettings::NoAudience),
        (teens, InvalidSettings::TeensOnly),
        (mixed_adults, InvalidSettings::MixedAdults),
    ] {
        let refused = change(settings).await;
        assert!(matches!(refused, Err(ChangeError::Invalid(w)) if w == why));
    }

    // Two people with the same screen open: only one of their changes is made.
    let one = SafetySettings {
        video: Video::Off,
        ..before
    };
    let other = SafetySettings {
        direct_messages: DirectMessages::Off,
        ..before
    };
    let (first, second) = tokio::join!(change(one), change(other));
    let refused = match (first, second) {
        (Ok(()), Err(refused)) | (Err(refused), Ok(())) => refused,
        both => panic!("{both:?}"),
    };
    assert!(matches!(refused, ChangeError::Stale), "{refused:?}");
    assert_eq!(in_force(&state).await.0, version + 1);
    assert_eq!(log(&state).await.len(), 1);
}

/// A change reaches people at once, with no restart, on another server of the instance's too.
#[tokio::test]
async fn a_change_applies_at_once() {
    let database = database().await;
    let config = file(&database);
    let state = started(&config).await;
    let elsewhere = started(&config).await;
    let opening = json!({ "who": { "name": "Nia" }, "born": { "year": 1990, "month": 1 } });
    let (status, room) = send(&state, "POST", "/api/rooms", opening.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{room}");
    let people = format!("/api/rooms/{}/people", room["room"].as_str().unwrap());
    // Both servers have the room open before the change.
    for (server, name) in [(&state, "Ana"), (&elsewhere, "Cai")] {
        let (status, _) = send(server, "POST", &people, aged(name, 14)).await;
        assert_eq!(status, StatusCode::CREATED);
    }

    let (version, before) = in_force(&state).await;
    let adults = SafetySettings {
        minimum_age: MinimumAge::Eighteen,
        audiences: [Audience::AdultsOnly].into_iter().collect(),
        ..before
    };
    let changed = state.rules.change(OPERATOR, version, adults, false).await;
    changed.unwrap();
    for server in [&state, &elsewhere] {
        let (status, body) = send(server, "POST", &people, aged("Ben", 14)).await;
        assert_eq!(
            (status, body),
            (StatusCode::FORBIDDEN, json!({ "reason": "refused" }))
        );
        // What the app is told, and the room someone gets without choosing an audience.
        let (_, shown) = send(server, "GET", "/api/instance", Value::Null).await;
        assert_eq!(shown["safety"]["minimum_age"], 18);
        assert_eq!(shown["safety"]["audiences"], json!(["adults-only"]));
        assert_eq!(shown["rooms"]["audience"], "adults-only");
        let (status, _) = send(server, "POST", "/api/rooms", opening.clone()).await;
        assert_eq!(status, StatusCode::CREATED);
    }
}

/// What the public page lists as different, and which way.
async fn departures(state: &AppState) -> Vec<(String, String)> {
    let (status, page) = send(state, "GET", "/api/safety", Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    let settings = in_force(state).await.1;
    assert_eq!(page["settings"], json!(settings));
    assert_eq!(page["defaults"], json!(Preset::Flagship.settings()));
    // Who changed a setting, and when, is only in the audit log.
    assert_eq!(page.as_object().unwrap().len(), 5, "{page}");
    let departures = page["departures"].as_array().unwrap();
    let word = |v: &Value| v.as_str().unwrap().to_owned();
    departures
        .iter()
        .map(|d| (word(&d["setting"]), word(&d["direction"])))
        .collect()
}

#[tokio::test]
async fn anyone_can_see_where_an_instance_departs_from_the_defaults() {
    let database = database().await;
    // Rooms and accounts are off, and the page is there all the same.
    let mut config = database.config.clone();
    config.public.accounts.methods.clear();
    let state = started(&config).await;
    let elsewhere = started(&config).await;
    assert_eq!(departures(&state).await, []);

    let (version, before) = in_force(&state).await;
    let settings = SafetySettings {
        minimum_age: MinimumAge::Sixteen,
        // Drops one audience, and adds none.
        audiences: [Audience::Mixed].into_iter().collect(),
        direct_messages: DirectMessages::Everyone,
        video: Video::Off,
        ..before
    };
    let changed = state.rules.change(OPERATOR, version, settings, true).await;
    changed.unwrap();
    let expected = [
        ("minimum_age", "stricter"),
        ("audiences", "stricter"),
        ("direct_messages", "looser"),
        ("video", "stricter"),
    ]
    .map(|(setting, way)| (setting.to_owned(), way.to_owned()));
    // At once, on every server.
    for server in [&state, &elsewhere] {
        assert_eq!(departures(server).await, expected);
    }
}

/// Settings that can't be read let nobody in, rather than falling back to looser ones.
#[tokio::test]
async fn rules_that_cant_be_read_let_nobody_in() {
    let database = database().await;
    let state = started(&file(&database)).await;
    let owner = database.owner().await;
    sqlx::query(
        "INSERT INTO safety_settings (tenant, version, settings, from_file)
         VALUES ('main', 2, '{\"minimum_age\": 9}', false)",
    )
    .execute(&owner)
    .await
    .unwrap();
    let opening = json!({ "who": { "name": "Nia" }, "born": { "year": 1990, "month": 1 } });
    let (status, body) = send(&state, "POST", "/api/rooms", opening).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    // The public page doesn't claim the ones it read before are in force.
    let (status, _) = send(&state, "GET", "/api/safety", Value::Null).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
}

/// A setting added after the row was written has Hushfire's default.
#[tokio::test]
async fn a_setting_the_row_doesnt_have_gets_the_default() {
    let database = database().await;
    let state = started(&file(&database)).await;
    let owner = database.owner().await;
    sqlx::query(
        "INSERT INTO safety_settings (tenant, version, settings, from_file)
         VALUES ('main', 2, '{\"minimum_age\": 16}', false)",
    )
    .execute(&owner)
    .await
    .unwrap();
    let expected = SafetySettings {
        minimum_age: MinimumAge::Sixteen,
        ..SafetySettings::default()
    };
    assert_eq!(in_force(&state).await, (2, expected));
}
