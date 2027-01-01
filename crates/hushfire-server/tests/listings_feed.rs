//! The public feed of listed games (ADR 0150): who chooses to be in it, exactly what it tells people with no account,
//! and everything it leaves out.

#![allow(clippy::unwrap_used, reason = "tests may panic on setup failures")]

#[path = "common/club.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod club;
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod common;
#[path = "common/listed.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod listed;
#[path = "common/spaces.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod spaces;
#[path = "common/team.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod team;

use axum::http::{Method, StatusCode};
use hushfire_server::config::InstanceConfig;
use listed::{Listing, game, game_saying};
use serde_json::{Value, json};
use spaces::teen;
use team::ORIGIN;

/// One on an instance with a feed.
async fn listing() -> Listing {
    let set = |config: &mut InstanceConfig| {
        config.public.rooms.feed = true;
        config.tenant = team::own_tenant();
    };
    Box::pin(Listing::with(set)).await
}

impl Listing {
    /// Ana says whether her space's games are in the feed.
    async fn feeds(&self, on: bool) {
        let (server, ana) = (&self.club.server, &self.club.ana);
        let body = json!({ "on": on });
        server.change(ana, &self.club.space, "in-feed", body).await;
    }

    /// What someone with no account is told, put together afresh.
    async fn feed(&self) -> Value {
        let state = &self.club.server.state;
        let key = state.tenant.id.key("feed");
        state.valkey.take(&key).await.unwrap();
        self.kept().await
    }

    /// The same, as it may have been for a minute.
    async fn kept(&self) -> Value {
        let server = &self.club.server;
        let feed = server.request(Method::GET, "/api/feed", None, ORIGIN, Value::Null);
        let (status, feed) = feed.await;
        assert_eq!(status, StatusCode::OK);
        feed
    }

    async fn titles(&self) -> Vec<String> {
        let feed = self.feed().await;
        let games = feed["games"].as_array().unwrap().iter();
        games
            .map(|game| game["title"].as_str().unwrap().to_owned())
            .collect()
    }
}

#[tokio::test]
async fn it_tells_people_with_no_account_this_much_of_a_game_and_no_more() {
    let listing = listing().await;
    let path = listing.made(game()).await;
    // Listing games doesn't put a space in it.
    assert_eq!(listing.feed().await["games"], json!([]));
    listing.feeds(true).await;
    let feed = listing.feed().await;
    let id = path.rsplit('/').next().unwrap();
    let (_, seen) = listing.club.server.get(&path, &listing.sol).await;
    let says = &seen["says"];
    let expected = json!({
        "version": 1,
        "instance": { "name": listing.club.server.config.public.identity.name, "url": ORIGIN },
        "made_at": feed["made_at"],
        "games": [{
            "id": id, "url": format!("{ORIGIN}/games/{id}"), "title": says["title"], "game": says["game"],
            "space": "Night Owls", "audience": "mixed", "starts_at": seen["starts_at"], "minutes": says["minutes"],
            "seats": says["seats"], "free": seen["free"], "narrated": says["narrated"], "talking": says["talking"],
            "experience": says["experience"], "language": says["language"], "costs": false,
        }],
    });
    assert_eq!(feed, expected);
    assert!(feed["made_at"].is_i64());
}

#[tokio::test]
async fn only_an_instance_that_turns_it_on_has_one() {
    let listing = Listing::new().await;
    let server = &listing.club.server;
    listing.made(game()).await;
    listing.feeds(true).await;
    let feed = server.request(Method::GET, "/api/feed", None, ORIGIN, Value::Null);
    assert_eq!(feed.await.0, StatusCode::NOT_FOUND);
    // So the space isn't said to be in one.
    let view = server.space(&listing.club.ana, &listing.club.space).await;
    assert_eq!(view["in_feed"], false);
}

#[tokio::test]
async fn whoever_changes_a_spaces_settings_chooses_and_everyone_who_lists_there_can_tell() {
    let listing = listing().await;
    let club = &listing.club;
    let server = &club.server;
    let at = format!("/api/spaces/{}/in-feed", club.space);
    let on = json!({ "on": true });
    for who in [&club.nia, &club.bo] {
        assert_eq!(server.refused(&at, who, on.clone()).await, "not-allowed");
    }
    let (status, _) = server.post(&at, &listing.sol, on.clone()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let told = async || server.space(&club.nia, &club.space).await["in_feed"].clone();
    assert_eq!(told().await, false);
    listing.feeds(true).await;
    assert_eq!(told().await, true);
    listing.made(game()).await;
    assert_eq!(listing.titles().await.len(), 1);
    // Its games stay listed when it comes out.
    listing.feeds(false).await;
    assert_eq!(listing.titles().await.len(), 0);
    assert_eq!(listing.directory(&listing.sol).await.len(), 1);

    // Someone who starts listing games again has to choose this again too.
    listing.feeds(true).await;
    listing.switch(false).await;
    assert_eq!(server.refused(&at, &club.ana, on).await, "lists-no-games");
    listing.switch(true).await;
    assert_eq!(told().await, false);
}

#[tokio::test]
async fn it_leaves_out_what_a_stranger_couldnt_join_or_shouldnt_be_told_of() {
    let listing = listing().await;
    let server = &listing.club.server;
    listing.feeds(true).await;
    let shown = listing.made(game_saying(5, "Ash", json!({}))).await;
    listing
        .made(game_saying(3, "Friends", json!({ "taking": "invited" })))
        .await;
    listing.made(game_saying(2, "Soonest", json!({}))).await;
    assert_eq!(listing.titles().await, ["Soonest", "Ash"]);

    // One in person says when strangers will be somewhere.
    let adults = listing.adults().await;
    let on = json!({ "on": true });
    server
        .change(&listing.club.ana, &adults, "in-feed", on)
        .await;
    let late = format!("/api/spaces/{adults}/listings");
    for (title, more) in [("Late", json!({})), ("Leeds", json!({ "area": "Leeds" }))] {
        let mut game = game_saying(9, title, more);
        game["address"] = Value::Null;
        server.done(&late, &listing.club.ana, game).await;
    }
    let feed = listing.feed().await;
    let last = feed["games"].as_array().unwrap().last().unwrap();
    assert_eq!(listing.titles().await, ["Soonest", "Ash", "Late"]);
    assert_eq!(last["audience"], "adults-only");

    // One that's taken down, started, or run by someone who no longer could.
    server
        .done(&format!("{shown}/remove"), &listing.club.nia, json!({}))
        .await;
    assert_eq!(listing.titles().await, ["Soonest", "Late"]);
    let sql = "UPDATE listings SET starts_at = now() WHERE says->>'title' = 'Soonest'";
    server.sql(sql).await;
    assert_eq!(listing.titles().await, ["Late"]);
    server.sql("UPDATE accounts SET created_at = now()").await;
    assert_eq!(listing.titles().await.len(), 0);
}

#[tokio::test]
async fn a_minors_game_isnt_in_it_even_where_they_can_list_one() {
    let listing = listing().await;
    let club = &listing.club;
    let server = &club.server;
    listing.feeds(true).await;
    let (_, stored) = server.get("/api/console/safety", &club.op).await;
    let mut settings = stored["settings"].clone();
    settings["minors_suggested"] = json!("allowed");
    let body = json!({ "version": stored["version"], "settings": settings, "loosen": true });
    let set = server.post("/api/console/safety", &club.op, body).await;
    assert_eq!(set.0, StatusCode::NO_CONTENT, "{}", set.1);

    let tia = server.sign_up_born("tia", teen()).await;
    server.join(&tia, &club.link, "Tia").await;
    club.role("Tia", "narrator", true).await;
    listing.age_accounts().await;
    server
        .done(&listing.at(), &tia, game_saying(4, "Tia's", json!({})))
        .await;
    listing.made(game_saying(5, "Nia's", json!({}))).await;
    assert_eq!(listing.directory(&listing.sol).await.len(), 2);
    assert_eq!(listing.titles().await, ["Nia's"]);
}

#[tokio::test]
async fn it_can_be_a_minute_old_and_any_site_can_read_it() {
    let listing = listing().await;
    listing.feeds(true).await;
    assert_eq!(listing.feed().await["games"], json!([]));
    listing.made(game()).await;
    assert_eq!(listing.kept().await["games"], json!([]));
    assert_eq!(listing.titles().await.len(), 1);

    let server = &listing.club.server;
    let url = format!("http://{}/api/feed", server.address);
    let answer = reqwest::get(url).await.unwrap();
    let header = |name: &str| answer.headers()[name].to_str().unwrap().to_owned();
    assert_eq!(header("content-type"), "application/json");
    assert_eq!(header("cache-control"), "public, max-age=60");
    assert_eq!(header("access-control-allow-origin"), "*");
}
