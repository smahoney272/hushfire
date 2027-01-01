//! The server against a real Postgres and Valkey, started in containers (Docker must be running).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use hushfire_server::valkey::{Valkey, ValkeyError};
use hushfire_server::{AppState, ServeError, db};
use serde_json::Value;
use tower::ServiceExt;

use common::{
    NO_VALKEY, VALKEY_PASSWORD, config_with, config_with_database, database, new_database,
};

async fn get(state: &AppState, path: &str) -> (StatusCode, Value) {
    let response = hushfire_server::router(state.clone())
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn startup_migrates_and_records_the_server_version() {
    let database = database().await;
    let state = hushfire_server::prepare(&database.config).await.unwrap();

    let owner = database.owner().await;
    let applied: Vec<i64> = sqlx::query_scalar("SELECT version FROM _sqlx_migrations ORDER BY 1")
        .fetch_all(&owner)
        .await
        .unwrap();
    let embedded: Vec<i64> = db::MIGRATOR.iter().map(|m| m.version).collect();
    assert_eq!(applied, embedded);

    let version: String = sqlx::query_scalar("SELECT value FROM instance_metadata WHERE key = $1")
        .bind(db::SERVER_VERSION_KEY)
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(version, hushfire_server::VERSION);

    // A second start finds nothing to apply and doesn't fail.
    hushfire_server::prepare(&database.config).await.unwrap();
}

#[tokio::test]
async fn rooms_already_playing_are_given_seats_in_the_order_their_players_sit() {
    let database = new_database().await;
    let owner = database.owner().await;
    let before_seats = sqlx::migrate::Migrator {
        migrations: db::MIGRATOR
            .iter()
            .filter(|m| m.version < 11)
            .cloned()
            .collect::<Vec<_>>()
            .into(),
        ..sqlx::migrate::Migrator::DEFAULT
    };
    before_seats.run(&owner).await.unwrap();
    for (room, game) in [("playing", Some(1)), ("lobby", None)] {
        sqlx::query(
            "INSERT INTO rooms (tenant, id, game, audience) VALUES ('main', $1, $2, 'mixed')",
        )
        .bind(room)
        .bind(game)
        .execute(&owner)
        .await
        .unwrap();
        // The Narrator, then three players sitting in another order than they came in.
        for (person, place, narrator) in [(1, 1, true), (2, 4, false), (3, 2, false), (4, 3, false)]
        {
            sqlx::query(
                "INSERT INTO room_people
                 (tenant, room, person, key_hash, name, narrator, place, age_band, age_given)
                 VALUES ('main', $1, $2, '\\x00', 'Someone', $3, $4, '18+', 'declared')",
            )
            .bind(room)
            .bind(person)
            .bind(narrator)
            .bind(place)
            .execute(&owner)
            .await
            .unwrap();
        }
    }
    db::MIGRATOR.run(&owner).await.unwrap();
    let seats: Vec<(String, i32, Option<i32>)> =
        sqlx::query_as("SELECT room, person, seat FROM room_people ORDER BY room DESC, person")
            .fetch_all(&owner)
            .await
            .unwrap();
    let seats: Vec<(&str, i32, Option<i32>)> =
        seats.iter().map(|(r, p, s)| (r.as_str(), *p, *s)).collect();
    assert_eq!(
        seats,
        [
            ("playing", 1, None),
            ("playing", 2, Some(2)),
            ("playing", 3, Some(0)),
            ("playing", 4, Some(1)),
            ("lobby", 1, None),
            ("lobby", 2, None),
            ("lobby", 3, None),
            ("lobby", 4, None),
        ]
    );
}

#[tokio::test]
async fn seeding_migrates_and_is_idempotent() {
    let database = database().await;
    let first = hushfire_server::seed_database(&database.config)
        .await
        .unwrap();

    let pool = database.owner().await;
    let applied: Vec<i64> = sqlx::query_scalar("SELECT version FROM _sqlx_migrations ORDER BY 1")
        .fetch_all(&pool)
        .await
        .unwrap();
    let embedded: Vec<i64> = db::MIGRATOR.iter().map(|m| m.version).collect();
    assert_eq!(applied, embedded);

    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT key, value FROM instance_metadata ORDER BY key")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        rows,
        vec![
            (
                hushfire_server::seed::DEV_ENABLED_GAMES_KEY.to_owned(),
                "werewolf".to_owned(),
            ),
            (
                hushfire_server::seed::DEV_INSTANCE_NAME_KEY.to_owned(),
                "Hushfire".to_owned(),
            ),
            (
                hushfire_server::seed::DEV_SEED_VERSION_KEY.to_owned(),
                hushfire_server::seed::DEV_SEED_VERSION.to_owned(),
            ),
        ]
    );

    // Running the seeder again must leave the same state without error.
    let second = hushfire_server::seed_database(&database.config)
        .await
        .unwrap();
    assert_eq!(second, first);

    let rows_after: Vec<(String, String)> =
        sqlx::query_as("SELECT key, value FROM instance_metadata ORDER BY key")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(rows_after, rows);
}

#[tokio::test]
async fn migrating_alone_applies_schema_without_seeding() {
    let database = database().await;
    hushfire_server::migrate_database(&database.config)
        .await
        .unwrap();

    let pool = database.owner().await;
    let applied: Vec<i64> = sqlx::query_scalar("SELECT version FROM _sqlx_migrations ORDER BY 1")
        .fetch_all(&pool)
        .await
        .unwrap();
    let embedded: Vec<i64> = db::MIGRATOR.iter().map(|m| m.version).collect();
    assert_eq!(applied, embedded);

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM instance_metadata")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}

/// A state whose database and Valkey are wherever `config` says, without connecting to either.
fn offline_state(config: &hushfire_server::config::InstanceConfig) -> AppState {
    let pool = db::connect_lazy(&config.database).unwrap();
    let valkey = Valkey::connect_lazy(&config.valkey).unwrap();
    AppState::new(pool, valkey, config.tenant.clone(), config.public.clone())
}

#[tokio::test]
async fn startup_refuses_without_valkey_and_says_where_it_looked() {
    let config = config_with_database("postgres://nobody@127.0.0.1:1/none");
    let error = hushfire_server::prepare(&config).await.unwrap_err();
    assert!(matches!(error, ServeError::Valkey(_)), "{error:?}");

    let message = error.to_string();
    assert!(message.contains("Valkey at 127.0.0.1:1"), "{message}");
    assert!(
        !message.contains(VALKEY_PASSWORD),
        "leaks the password: {message}"
    );
    assert!(!format!("{error:?}").contains(VALKEY_PASSWORD), "{error:?}");
}

#[tokio::test]
async fn a_valkey_url_that_cant_be_read_doesnt_leak_its_password() {
    for url in [
        "redis://:do-not-leak@127.0.0.1:6379/not-a-number",
        "redis://:do-not-leak@127.0.0.1:not-a-port",
        "redis://:do-not-leak@[::1/0",
    ] {
        let config = config_with("postgres://nobody@127.0.0.1:1/none", url);
        let error = Valkey::connect_lazy(&config.valkey).unwrap_err();
        assert!(matches!(error, ValkeyError::Url(_)), "{url}: {error:?}");
        for text in [error.to_string(), format!("{error:?}")] {
            assert!(!text.contains("do-not-leak"), "{url} leaks: {text}");
        }
    }
}

#[tokio::test]
async fn startup_refuses_a_wrong_valkey_password() {
    let database = database().await;
    let wrong = database
        .config
        .valkey
        .url
        .expose()
        .replace(VALKEY_PASSWORD, "not-the-password");
    let config = config_with(database.config.database.url.expose(), &wrong);
    let error = hushfire_server::prepare(&config).await.unwrap_err();
    assert!(matches!(error, ServeError::Valkey(_)), "{error:?}");
    assert!(!error.to_string().contains("not-the-password"), "{error}");
}

#[tokio::test]
async fn health_checks_report_the_database_and_valkey() {
    let database = database().await;
    let state = hushfire_server::prepare(&database.config).await.unwrap();

    assert_eq!(
        get(&state, "/health/live").await,
        (StatusCode::OK, serde_json::json!({ "status": "ok" }))
    );
    assert_eq!(
        get(&state, "/health/ready").await,
        (StatusCode::OK, serde_json::json!({ "status": "ok" }))
    );
}

#[tokio::test]
async fn readiness_fails_but_liveness_holds_without_a_database() {
    // Nothing listens on this port: bind it, then release it.
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let config = config_with_database(&format!("postgres://nobody@127.0.0.1:{port}/none"));
    let state = offline_state(&config);

    assert_eq!(
        get(&state, "/health/ready").await,
        (
            StatusCode::SERVICE_UNAVAILABLE,
            serde_json::json!({ "status": "unavailable" })
        )
    );
    assert_eq!(get(&state, "/health/live").await.0, StatusCode::OK);
}

#[tokio::test]
async fn readiness_fails_but_liveness_holds_without_valkey() {
    let database = database().await;
    let config = config_with(database.config.database.url.expose(), NO_VALKEY);
    let state = offline_state(&config);

    assert_eq!(
        get(&state, "/health/ready").await,
        (
            StatusCode::SERVICE_UNAVAILABLE,
            serde_json::json!({ "status": "unavailable" })
        )
    );
    assert_eq!(get(&state, "/health/live").await.0, StatusCode::OK);
}

#[tokio::test]
async fn the_instance_endpoint_shows_branding_and_hides_server_settings() {
    let url = "postgres://hushfire:do-not-leak@127.0.0.1:1/x";
    let config = config_with_database(url);
    let state = offline_state(&config);

    let (status, body) = get(&state, "/api/instance").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["identity"]["name"], "Hushfire");
    assert_eq!(body["attribution"]["show"], "shown");
    assert_eq!(
        body,
        serde_json::to_value(&config.public).unwrap(),
        "exactly the public view"
    );
    let text = body.to_string();
    for hidden in [
        "do-not-leak",
        VALKEY_PASSWORD,
        "postgres",
        "redis",
        "listen",
        "public_url",
        "max_connections",
    ] {
        assert!(!text.contains(hidden), "leaks `{hidden}`: {text}");
    }
}
