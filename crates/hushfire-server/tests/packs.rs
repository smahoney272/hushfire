//! Packs stored by fingerprint (ADR 0099): what's in the catalog, what anyone can fetch, and how long a version
//! that's no longer used is kept.

#![allow(clippy::unwrap_used, reason = "tests may panic on setup failures")]

#[allow(dead_code, reason = "shared with tests that need more of it")]
mod common;
#[path = "common/team.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod team;

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use http_body_util::BodyExt;
use hushfire_board::catalog::{Catalog, Entry};
use hushfire_server::{db, packs};
use serde_json::{Value, json};
use team::{Screen, Server, born};
use tower::ServiceExt;

const GAME: &str = "lantern-vigil";
const KEEP_DAYS: u16 = 30;

/// A small pack with one setup, whose team has a name of its own in each version.
fn lantern(version: &str, keepers: &str) -> Entry {
    lantern_for(2, version, keepers)
}

/// The same, for this many players.
fn lantern_for(players: u16, version: &str, keepers: &str) -> Entry {
    lantern_with("watcher", players, version, keepers)
}

/// The same, with this role instead of the watcher.
fn lantern_with(watcher: &str, players: u16, version: &str, keepers: &str) -> Entry {
    let manifest = format!(
        "id: lantern\nversion: {version}\nlicence: CC-BY-4.0\nprovenance: original\n\
         rating: everyone\nbase-language: en\nteams: [keepers, shades]\nplan:\n  start: day\n  \
         phases:\n    - id: day\n      exits:\n        - when: advance\n          then: end\n"
    );
    let setup = format!(
        "players: {{ min: {players}, max: {players} }}\nroles: [{watcher}, shade]\nsettings:\n  \
         counts: [{{ players: {players}, keepers: {}, shades: 1 }}]\n",
        players - 1
    );
    let text = format!(
        "pack-name = Lantern\nteam-keepers = {keepers}\nteam-shades = Shades\n\
         role-{watcher} = Watcher\nrole-shade = Shade\nsetup-vigil = Vigil\n"
    );
    let role = format!("roles/{watcher}.yaml");
    let files: BTreeMap<String, Vec<u8>> = [
        ("pack.yaml", manifest),
        (&*role, "team: keepers".to_owned()),
        ("roles/shade.yaml", "team: shades".to_owned()),
        ("setups/vigil.yaml", setup),
        ("i18n/en.ftl", text),
    ]
    .into_iter()
    .map(|(path, text)| (path.to_owned(), text.into_bytes()))
    .collect();
    let mut catalog = Catalog::default();
    catalog.install(&files).unwrap();
    catalog.find(GAME).unwrap().clone()
}

fn fingerprint(game: &Entry) -> String {
    game.compiled().fingerprint.to_string()
}

async fn install(server: &Server, game: &Entry) {
    let tenant = &server.state.tenant.id;
    let mut tx = db::begin(&server.state.db, tenant).await.unwrap();
    packs::install(&mut tx, tenant, game).await.unwrap();
    tx.commit().await.unwrap();
}

async fn uninstall(server: &Server, pack: &str) -> bool {
    let tenant = &server.state.tenant.id;
    let mut tx = db::begin(&server.state.db, tenant).await.unwrap();
    let was = packs::uninstall(&mut tx, tenant, pack).await.unwrap();
    tx.commit().await.unwrap();
    was
}

/// Deletes the packs unused for too long. The server does the same as it starts, and may have been first, so how many
/// says nothing.
async fn sweep(server: &Server) {
    let state = &server.state;
    packs::sweep(&state.db, &state.tenant.id, KEEP_DAYS)
        .await
        .unwrap();
}

/// What a stranger's browser gets for a fingerprint.
async fn fetch(server: &Server, fingerprint: &str) -> (StatusCode, HeaderMap, String) {
    let request = Request::get(format!("/api/packs/{fingerprint}"));
    let response = hushfire_server::router(server.state.clone())
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let (status, headers) = (response.status(), response.headers().clone());
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, headers, String::from_utf8(bytes.to_vec()).unwrap())
}

#[tokio::test]
async fn an_installed_pack_joins_the_catalog_and_anyone_can_fetch_it() {
    let server = Server::start().await;
    let packs = &server.state.packs;
    let game = lantern("1.0.0", "Keepers");
    let before = packs.catalog().await.unwrap();
    assert!(before.find(GAME).is_none());
    let (status, _, body) = fetch(&server, &fingerprint(&game)).await;
    assert_eq!((status, body.as_str()), (StatusCode::NOT_FOUND, ""));

    install(&server, &game).await;
    let after = packs.catalog().await.unwrap();
    let found = after.find(GAME).unwrap();
    assert_eq!(found.compiled(), game.compiled());
    assert!(after.find("werewolf").is_some());
    // Whoever had the catalog keeps it as it was, and it's made again only for a change.
    assert!(before.find(GAME).is_none());
    assert!(Arc::ptr_eq(&after, &packs.catalog().await.unwrap()));

    let (status, headers, body) = fetch(&server, &fingerprint(&game)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, game.compiled().json);
    assert_eq!(headers["content-type"], "application/json");
    assert!(
        headers["cache-control"]
            .to_str()
            .unwrap()
            .contains("immutable")
    );
}

#[tokio::test]
async fn a_replaced_version_is_kept_as_long_as_rooms_are() {
    let server = Server::start().await;
    let packs = &server.state.packs;
    let (old, new) = (lantern("1.0.0", "Keepers"), lantern("1.0.1", "Wardens"));
    install(&server, &old).await;
    install(&server, &new).await;
    let catalog = packs.catalog().await.unwrap();
    assert_eq!(catalog.find(GAME).unwrap().compiled(), new.compiled());

    // A phone in a room that began with the old one can still word it.
    sweep(&server).await;
    assert_eq!(fetch(&server, &fingerprint(&old)).await.0, StatusCode::OK);
    server
        .sql("UPDATE packs SET unused_since = unused_since - interval '31 days'")
        .await;
    sweep(&server).await;
    let gone = fetch(&server, &fingerprint(&old)).await.0;
    assert_eq!(gone, StatusCode::NOT_FOUND);
    assert_eq!(fetch(&server, &fingerprint(&new)).await.0, StatusCode::OK);
}

#[tokio::test]
async fn going_back_to_a_version_keeps_it() {
    let server = Server::start().await;
    let (old, new) = (lantern("1.0.0", "Keepers"), lantern("1.0.1", "Wardens"));
    // Installing the same one again changes nothing.
    for game in [&old, &new, &old, &old] {
        install(&server, game).await;
    }
    server
        .sql("UPDATE packs SET unused_since = unused_since - interval '31 days'")
        .await;
    sweep(&server).await;
    let gone = fetch(&server, &fingerprint(&new)).await.0;
    assert_eq!(gone, StatusCode::NOT_FOUND);
    let catalog = server.state.packs.catalog().await.unwrap();
    assert_eq!(catalog.find(GAME).unwrap().compiled(), old.compiled());
}

#[tokio::test]
async fn a_pack_taken_out_leaves_the_catalog() {
    let server = Server::start().await;
    let game = lantern("1.0.0", "Keepers");
    install(&server, &game).await;
    server.state.packs.catalog().await.unwrap();
    assert!(uninstall(&server, "lantern").await);
    assert!(!uninstall(&server, "lantern").await);
    let catalog = server.state.packs.catalog().await.unwrap();
    assert!(catalog.find(GAME).is_none());
    // The rooms that played it can still word it for now.
    assert_eq!(fetch(&server, &fingerprint(&game)).await.0, StatusCode::OK);
}

#[tokio::test]
async fn a_stored_pack_this_version_cant_play_is_left_out_alone() {
    let server = Server::start().await;
    install(&server, &lantern("1.0.0", "Keepers")).await;
    server
        .sql(
            "INSERT INTO packs (tenant, fingerprint, document, unused_since)
                 SELECT tenant, 'sha256:' || encode(sha256('{}'), 'hex'), '{}', NULL FROM packs;
             INSERT INTO installed_packs (tenant, pack, fingerprint)
                 SELECT tenant, 'later', fingerprint FROM packs WHERE document = '{}'",
        )
        .await;
    let catalog = server.state.packs.catalog().await.unwrap();
    assert!(catalog.find(GAME).is_some());
    assert!(catalog.find("werewolf").is_some());
}

/// A server whose instance file offers the lantern's game, and a lobby for it with two players.
async fn lobby(game: &Entry) -> (Server, Vec<Screen>) {
    let server = Server::start_with(|config| {
        config.public.content.enabled_games = vec!["werewolf".to_owned(), GAME.to_owned()];
    })
    .await;
    install(&server, game).await;
    let body = json!({ "who": { "name": "Nia" }, "born": born(), "game": GAME });
    let (status, body) = server.stranger(Method::POST, "/api/rooms", body).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let lead: hushfire_server::room::protocol::Admission = serde_json::from_value(body).unwrap();
    let mut screens = vec![server.enter(&lead).await];
    for name in ["Ana", "Ben"] {
        let seat = server.try_join(&lead.room, name).await.unwrap();
        screens.push(server.enter(&seat).await);
    }
    (server, screens)
}

/// What anyone's app is told of the instance's games.
async fn told(server: &Server) -> Value {
    let asked = server.stranger(Method::GET, "/api/instance", Value::Null);
    asked.await.1["content"].clone()
}

#[tokio::test]
async fn the_app_is_told_which_packs_to_fetch_and_gets_their_words_without_their_rules() {
    let game = lantern("1.0.0", "Keepers");
    let (server, _screens) = lobby(&game).await;
    let version = fingerprint(&game);
    assert_eq!(told(&server).await["packs"], json!([version]));

    let (status, headers, body) = fetch(&server, &format!("{version}/words")).await;
    assert_eq!(status, StatusCode::OK);
    let cached = headers["cache-control"].to_str().unwrap();
    assert!(!cached.contains("immutable"), "{cached}");
    let words: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(words["games"][0]["id"], json!(GAME));
    assert_eq!(words["games"][0]["teams"], json!(["keepers", "shades"]));
    let english = words["text"]["en"].as_str().unwrap();
    assert!(english.contains("team-keepers = Keepers"));
    assert_eq!(words.as_object().unwrap().len(), 2);

    let none = format!("{}/words", fingerprint(&lantern("9.0.0", "Nobody")));
    assert_eq!(fetch(&server, &none).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_room_for_a_game_that_comes_with_the_app_names_no_pack() {
    let server = Server::start().await;
    assert!(told(&server).await.get("packs").is_none());
    let mut table = server.playing().await;
    let lobby = table.screens[1].last("lobby").unwrap();
    let room = table.screens[1].until("room").await;
    assert!(lobby.get("pack").is_none() && room.get("pack").is_none());
}

/// The next lobby someone is told of that takes this many players, before any game starts.
async fn lobby_for(screen: &mut Screen, least: u16) -> Value {
    loop {
        let lobby = screen.last("lobby").unwrap();
        assert!(screen.last("view").is_none(), "a game started");
        if lobby["least"] == json!(least) {
            return lobby;
        }
        screen.read().await.unwrap();
    }
}

#[tokio::test]
async fn a_room_plays_an_installed_pack_and_an_update_leaves_its_game_alone() {
    let (server, mut screens) = lobby(&lantern("1.0.0", "Keepers")).await;
    let version = json!(fingerprint(&lantern("1.0.0", "Keepers")));
    let lobby = screens[1].until("lobby").await;
    assert_eq!((&lobby["game"], &lobby["pack"]), (&json!(GAME), &version));
    screens[0].say(&json!("start")).await;
    for screen in &mut screens {
        screen.until("view").await;
        assert_eq!(screen.until("room").await["pack"], version);
    }
    install(&server, &lantern_for(3, "2.0.0", "Wardens")).await;
    let saved: String = {
        let tenant = &server.state.tenant.id;
        let mut tx = db::begin(&server.state.db, tenant).await.unwrap();
        sqlx::query_scalar("SELECT header FROM room_games WHERE tenant = $1")
            .bind(tenant.as_str())
            .fetch_one(&mut *tx)
            .await
            .unwrap()
    };
    assert!(saved.contains("Keepers") && !saved.contains("Wardens"));
}

#[tokio::test]
async fn a_lobby_is_told_what_an_update_changed_before_a_game_starts() {
    let (server, mut screens) = lobby(&lantern("1.0.0", "Keepers")).await;
    install(&server, &lantern_for(3, "2.0.0", "Wardens")).await;
    screens[0].say(&json!("start")).await;
    for screen in &mut screens {
        let lobby = lobby_for(screen, 3).await;
        assert_eq!(lobby["most"], json!(3));
    }
}

#[tokio::test]
async fn nothing_starts_in_a_room_whose_pack_was_taken_out() {
    let (server, mut screens) = lobby(&lantern("1.0.0", "Keepers")).await;
    assert!(uninstall(&server, "lantern").await);
    screens[0].say(&json!("start")).await;
    for screen in &mut screens {
        assert_eq!(lobby_for(screen, 1).await["most"], json!(0));
    }
    // Nobody can open another.
    let body = json!({ "who": { "name": "Cai" }, "born": born(), "game": GAME });
    let (status, refused) = server.stranger(Method::POST, "/api/rooms", body).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(refused["reason"], json!("bad-game"));
}

#[tokio::test]
async fn only_the_narrator_is_told_of_a_version_that_plays_differently_and_they_choose() {
    let old = lantern("1.0.0", "Keepers");
    let (server, mut screens) = lobby(&old).await;
    // Wording changes nothing they'd choose about.
    let worded = lantern("1.0.1", "Wardens");
    install(&server, &worded).await;
    let new = lantern_with("lookout", 2, "2.0.0", "Wardens");
    install(&server, &new).await;
    screens[0].settle().await;
    screens[0].heard.clear();
    screens[0].say(&json!("start")).await;
    let lobby = screens[0].until("lobby").await;
    let changes = json!([{ "what": "removed", "named": "role-watcher" }]);
    let newer = json!({
        "pack": fingerprint(&new), "from": "1.0.0", "to": "2.0.0", "changes": changes,
    });
    assert_eq!(
        (&lobby["newer"], &lobby["pack"]),
        (&newer, &json!(fingerprint(&old)))
    );

    // They start with the one they had, however long ago it was replaced.
    server
        .sql("UPDATE packs SET unused_since = now() - interval '31 days' WHERE unused_since IS NOT NULL")
        .await;
    sweep(&server).await;
    screens[0].say(&json!("start")).await;
    for screen in &mut screens {
        assert_eq!(screen.until("room").await["pack"], json!(fingerprint(&old)));
    }
    for screen in &screens[1..] {
        assert!(!json!(screen.heard).to_string().contains("newer"));
    }
}

#[tokio::test]
async fn a_narrator_can_take_a_version_that_plays_differently() {
    let (server, mut screens) = lobby(&lantern("1.0.0", "Keepers")).await;
    let new = lantern_with("lookout", 2, "2.0.0", "Wardens");
    install(&server, &new).await;
    screens[0].settle().await;
    screens[0].heard.clear();
    screens[0].say(&json!("start")).await;
    assert!(screens[0].until("lobby").await["newer"].is_object());
    // Nobody else can choose it, and only the one they were told of can be.
    let version = fingerprint(&new);
    screens[1]
        .say(&json!({ "play-version": { "pack": version } }))
        .await;
    screens[0].heard.clear();
    screens[0]
        .say(&json!({ "play-version": { "pack": "sha256:other" } }))
        .await;
    assert!(screens[0].until("lobby").await["newer"].is_object());
    screens[0].heard.clear();
    screens[0]
        .say(&json!({ "play-version": { "pack": version } }))
        .await;
    let lobby = screens[0].until("lobby").await;
    assert_eq!(
        (&lobby["newer"], &lobby["pack"]),
        (&Value::Null, &json!(version))
    );
    screens[0].say(&json!("start")).await;
    assert_eq!(screens[1].until("room").await["pack"], json!(version));
}
