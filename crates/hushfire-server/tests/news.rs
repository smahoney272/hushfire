//! News of the games someone's in (ADR 0131): what each person is told, what nobody else is, and that nothing is said that
//! has stopped being true or that they may not know.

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

use hushfire_server::listings::move_waitlists;
use serde_json::{Value, json};

use listed::{Listing, game_saying, in_hours};
use team::SignedIn;

async fn takes(listing: &Listing, who: &SignedIn, path: &str, called: &str) {
    let body = json!({ "called": called, "note": "Hello" });
    let server = &listing.club.server;
    server.done(&format!("{path}/seat"), who, body).await;
}

async fn does(listing: &Listing, who: &SignedIn, path: &str, act: &str) {
    let at = format!("{path}/{act}");
    listing.club.server.done(&at, who, Value::Null).await;
}

async fn news(listing: &Listing, who: &SignedIn) -> Vec<Value> {
    let (_, found) = listing.club.server.get("/api/news", who).await;
    found.as_array().unwrap().clone()
}

/// Each thing someone's told, by kind, and whether they've seen it.
async fn told(listing: &Listing, who: &SignedIn) -> Vec<Value> {
    let all = news(listing, who).await;
    all.iter()
        .map(|one| json!([one["kind"], one["seen"]]))
        .collect()
}

/// What someone hasn't seen, by kind, which they then have.
async fn hears(listing: &Listing, who: &SignedIn) -> Vec<String> {
    let all = news(listing, who).await;
    let new: Vec<&Value> = all.iter().filter(|one| one["seen"] == false).collect();
    let ids: Vec<&Value> = new.iter().map(|one| &one["id"]).collect();
    let server = &listing.club.server;
    server
        .done("/api/news/seen", who, json!({ "ids": ids }))
        .await;
    let kind = |one: &&Value| one["kind"].as_str().unwrap().to_owned();
    new.iter().map(kind).collect()
}

/// Nia answers someone who asked for a seat, or takes theirs back.
async fn answers(listing: &Listing, path: &str, called: &str, act: &str) {
    let club = &listing.club;
    let (_, all) = club.server.get(&format!("{path}/seats"), &club.nia).await;
    let mut all = all.as_array().unwrap().iter();
    let seat = all.find(|seat| seat["called"] == called).unwrap();
    let id = seat["id"].as_str().unwrap();
    does(listing, &club.nia, path, &format!("seats/{id}/{act}")).await;
}

async fn moves(listing: &Listing, sql: &'static str) {
    let server = &listing.club.server;
    server.sql(sql).await;
    move_waitlists(&server.state).await.unwrap();
}

#[tokio::test]
async fn whoever_runs_a_game_hears_who_asks_and_they_hear_the_answer() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (nia, sol, bo) = (&club.nia, &listing.sol, &club.bo);
    let asks = json!({ "taking": "request", "seats": 2 });
    let path = listing.made(game_saying(48, "Embers", asks)).await;
    takes(&listing, sol, &path, "Sol").await;
    let heard = news(&listing, nia).await;
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert_eq!(heard[0]["kind"], "asked");
    assert_eq!(heard[0]["asking"], 1);
    assert_eq!(heard[0]["game"]["says"]["title"], "Embers");
    assert_eq!(told(&listing, sol).await, [Value::Null; 0]);

    // It's one thing however many ask, and new again each time.
    assert_eq!(hears(&listing, nia).await, ["asked"]);
    assert_eq!(told(&listing, nia).await, [json!(["asked", true])]);
    takes(&listing, bo, &path, "Bo").await;
    assert_eq!(news(&listing, nia).await[0]["asking"], 2);
    assert_eq!(hears(&listing, nia).await, ["asked"]);

    answers(&listing, &path, "Sol", "accept").await;
    answers(&listing, &path, "Bo", "refuse").await;
    assert_eq!(hears(&listing, sol).await, ["accepted"]);
    assert_eq!(hears(&listing, bo).await, ["refused"]);
    // Nobody's asking any more.
    assert_eq!(told(&listing, nia).await, [Value::Null; 0]);
    // Sol had a seat, and then hadn't. Only the last is true.
    answers(&listing, &path, "Sol", "refuse").await;
    assert_eq!(told(&listing, sol).await, [json!(["refused", false])]);
}

#[tokio::test]
async fn someone_waiting_hears_of_a_seat_and_that_they_missed_it() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (sol, bo) = (&listing.sol, &club.bo);
    let path = listing
        .made(game_saying(48, "Embers", json!({ "seats": 2 })))
        .await;
    takes(&listing, &club.mo, &path, "Mo").await;
    takes(&listing, sol, &path, "Sol").await;
    takes(&listing, bo, &path, "Bo").await;
    assert_eq!(told(&listing, bo).await, [Value::Null; 0]);
    does(&listing, sol, &path, "leave").await;
    let offer = news(&listing, bo).await;
    assert_eq!(offer[0]["kind"], "offered");
    assert!(offer[0]["game"]["until"].is_i64(), "{offer:?}");
    let over = "UPDATE listing_seats SET offered_until = now() WHERE state = 'offered'";
    moves(&listing, over).await;
    assert_eq!(hears(&listing, bo).await, ["missed"]);
    for who in [sol, &club.mo, &club.nia] {
        assert_eq!(told(&listing, who).await, [Value::Null; 0]);
    }
}

#[tokio::test]
async fn an_invitation_is_news_only_to_someone_the_game_is_for() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = listing.made(game_saying(48, "Embers", json!({}))).await;
    // Bo has blocked whoever runs it.
    let block = "INSERT INTO blocks (tenant, blocker, blocked, known_as)
               SELECT o.tenant, o.account, t.account, 'Someone' FROM account_methods AS o
               JOIN account_methods AS t ON t.tenant = o.tenant
               WHERE o.subject = 'bo@example.org' AND t.subject = 'nia@example.org'";
    club.server.sql(block).await;
    let (_, asked) = club
        .server
        .get(&format!("{path}/invitations"), &club.nia)
        .await;
    for person in asked["people"].as_array().unwrap() {
        let body = json!({ "member": person["id"] });
        club.server
            .done(&format!("{path}/invite"), &club.nia, body)
            .await;
    }
    assert_eq!(hears(&listing, &club.mo).await, ["invited"]);
    assert_eq!(told(&listing, &club.bo).await, [Value::Null; 0]);
    // Once it's turned down there's nothing to say, and it stays quiet about a block.
    does(&listing, &club.mo, &path, "leave").await;
    assert_eq!(told(&listing, &club.mo).await, [Value::Null; 0]);
}

#[tokio::test]
async fn those_who_play_are_asked_if_theyre_coming_and_told_its_soon_once() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (nia, sol) = (&club.nia, &listing.sol);
    let path = listing.made(game_saying(48, "Embers", json!({}))).await;
    takes(&listing, sol, &path, "Sol").await;
    moves(&listing, "SELECT 1").await;
    assert_eq!(told(&listing, sol).await, [Value::Null; 0]);

    let tomorrow = "UPDATE listings SET starts_at = starts_at - interval '26 hours'";
    moves(&listing, tomorrow).await;
    let day = "UPDATE listing_seats SET coming_at = now() - interval '26 hours'";
    moves(&listing, day).await;
    assert_eq!(hears(&listing, sol).await, ["check"]);
    moves(&listing, "SELECT 1").await;
    assert_eq!(told(&listing, sol).await, [json!(["check", true])]);
    does(&listing, sol, &path, "coming").await;
    assert_eq!(told(&listing, sol).await, [Value::Null; 0]);

    let soon = "UPDATE listings SET starts_at = now() + interval '50 minutes', made_at = now() - interval '2 days'";
    moves(&listing, soon).await;
    let earlier = "UPDATE listing_seats SET coming_at = now() - interval '5 hours'";
    moves(&listing, earlier).await;
    assert_eq!(hears(&listing, sol).await, ["soon"]);
    assert_eq!(hears(&listing, nia).await, ["soon"]);
    moves(&listing, "SELECT 1").await;
    assert_eq!(hears(&listing, sol).await, [""; 0]);
    assert_eq!(told(&listing, &club.bo).await, [Value::Null; 0]);
}

#[tokio::test]
async fn they_hear_that_a_game_moved_or_was_taken_down() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (nia, sol) = (&club.nia, &listing.sol);
    let mut game = game_saying(48, "Embers", json!({}));
    let path = listing.made(game.clone()).await;
    takes(&listing, sol, &path, "Sol").await;
    club.server.done(&path, nia, game.clone()).await;
    assert_eq!(told(&listing, sol).await, [Value::Null; 0], "nothing moved");
    game["starts_at"] = json!(in_hours(72));
    club.server.done(&path, nia, game).await;
    assert_eq!(hears(&listing, sol).await, ["moved"]);

    does(&listing, nia, &path, "remove").await;
    let gone = news(&listing, sol).await;
    assert_eq!(gone.len(), 1, "{gone:?}");
    let expected = json!(["removed", "Embers", null]);
    let gone = json!([gone[0]["kind"], gone[0]["title"], gone[0]["game"]]);
    assert_eq!(gone, expected);
    // Whoever did it knows, and nobody else had anything to do with it.
    assert_eq!(told(&listing, nia).await, [Value::Null; 0]);
    assert_eq!(told(&listing, &club.bo).await, [Value::Null; 0]);

    // The same when a space stops listing games, or goes.
    let path = listing.made(game_saying(48, "Ash", json!({}))).await;
    takes(&listing, sol, &path, "Sol").await;
    listing.switch(false).await;
    assert_eq!(hears(&listing, sol).await, ["removed", "removed"]);
    assert_eq!(hears(&listing, nia).await, ["removed"]);
}

#[tokio::test]
async fn nobody_can_say_theyve_seen_someone_elses() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let asks = json!({ "taking": "request" });
    let path = listing.made(game_saying(48, "Embers", asks)).await;
    takes(&listing, &listing.sol, &path, "Sol").await;
    let id = news(&listing, &club.nia).await[0]["id"].clone();
    let ids = json!({ "ids": [id] });
    club.server
        .done("/api/news/seen", &club.bo, ids.clone())
        .await;
    assert_eq!(told(&listing, &club.nia).await, [json!(["asked", false])]);
    club.server.done("/api/news/seen", &club.nia, ids).await;
    assert_eq!(told(&listing, &club.nia).await, [json!(["asked", true])]);
}
