//! The room of a listed game, and the address of one in person (ADR 0116): who opens it and when, who can come in, and
//! who's told of either.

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
use hushfire_server::config::{Secret, VoiceConfig};
use hushfire_server::room::protocol::Admission;
use serde_json::{Value, json};

use listed::{Listing, game_saying};
use team::{SignedIn, born};

/// Someone takes a seat.
async fn seated(listing: &Listing, who: &SignedIn, path: &str, called: &str) {
    let body = json!({ "called": called, "note": "" });
    let seat = format!("{path}/seat");
    listing.club.server.done(&seat, who, body).await;
}

/// Someone goes to the game's room, or why they can't.
async fn goes_in(
    listing: &Listing,
    who: &SignedIn,
    path: &str,
    name: &str,
) -> Result<Admission, String> {
    let body = json!({ "name": name });
    let server = &listing.club.server;
    let (status, answer) = server.post(&format!("{path}/room"), who, body).await;
    if status == StatusCode::CREATED {
        Ok(serde_json::from_value(answer).unwrap())
    } else {
        Err(answer["reason"].as_str().unwrap().to_owned())
    }
}

fn why(answer: Result<Admission, String>) -> String {
    answer.err().unwrap()
}

/// Moves the start of every listed game.
async fn starts(listing: &Listing, sql: &'static str) {
    listing.club.server.sql(sql).await;
}

const SOON: &str = "UPDATE listings SET starts_at = now() + interval '14 minutes'";
const TOO_SOON: &str = "UPDATE listings SET starts_at = now() + interval '16 minutes'";
const STARTED: &str = "UPDATE listings SET starts_at = now() - interval '1 hour'";
const NEVER: &str = "/api/listings/0198c0de-0000-7000-8000-000000000000";

/// A listing as someone's shown it, if they are.
async fn page(listing: &Listing, who: &SignedIn, path: &str) -> Option<Value> {
    let (status, page) = listing.club.server.get(path, who).await;
    (status == StatusCode::OK).then_some(page)
}

const NIA_BLOCKS_SOL: &str = "INSERT INTO blocks (tenant, blocker, blocked, known_as)
    SELECT o.tenant, o.account, t.account, 'Someone' FROM account_methods AS o
    JOIN account_methods AS t ON t.tenant = o.tenant
    WHERE o.subject = 'nia@example.org' AND t.subject = 'sol@example.org'";

#[tokio::test]
async fn whoever_runs_a_game_opens_its_room_and_those_with_a_seat_come_in() {
    let listing = Listing::new().await;
    let (server, club, sol) = (&listing.club.server, &listing.club, &listing.sol);
    let path = listing.made(game_saying(3, "Ash", json!({}))).await;
    seated(&listing, sol, &path, "Sol").await;
    seated(&listing, &club.bo, &path, "Bo").await;

    // It opens a quarter of an hour before the start, and Nia is the one who opens it.
    starts(&listing, TOO_SOON).await;
    let early = goes_in(&listing, &club.nia, &path, "Nia").await;
    assert_eq!(why(early), "not-yet");
    starts(&listing, SOON).await;
    assert_eq!(why(goes_in(&listing, sol, &path, "Sol").await), "not-yet");
    assert_eq!(
        page(&listing, sol, &path).await.unwrap()["room"],
        json!(null)
    );
    let opened = goes_in(&listing, &club.nia, &path, "Nia").await.unwrap();
    let mut nia = server.enter(&opened).await;
    let lobby = nia.until("lobby").await;
    assert_eq!(
        lobby["place"],
        json!({ "name": "Night Owls", "group": false, "listed": true })
    );
    assert_eq!(lobby["game"], "werewolf");

    for (who, name) in [(sol, "Sol"), (&club.bo, "Bo")] {
        let shown = page(&listing, who, &path).await.unwrap();
        assert_eq!(shown["room"], json!(opened.room));
        assert_eq!(shown["called"], json!(name));
        let seat = goes_in(&listing, who, &path, name).await.unwrap();
        assert_eq!(seat.room, opened.room);
        server.enter(&seat).await;
    }
    for (who, name) in [(&club.nia, "Nia"), (sol, "Sol")] {
        let again = goes_in(&listing, who, &path, name).await;
        assert_eq!(why(again), "already-here");
    }
    // They still find it once it has started, and nobody else does.
    starts(&listing, STARTED).await;
    let (_, games) = server.get("/api/seats", sol).await;
    assert_eq!(games[0]["room"], json!(opened.room));
    assert!(page(&listing, &club.nia, &path).await.is_some());
    assert_eq!(page(&listing, &club.cai, &path).await, None);
    let seat = format!("{path}/seat");
    let body = json!({ "called": "Cai", "note": "" });
    assert_eq!(listing.no(&club.cai, &seat, body).await, "not-found");
}

#[tokio::test]
async fn nobody_without_a_seat_comes_in_or_is_told_of_the_room() {
    let listing = Listing::new().await;
    let (server, club, sol) = (&listing.club.server, &listing.club, &listing.sol);
    let asks = json!({ "taking": "request" });
    let path = listing.made(game_saying(3, "Ash", asks)).await;
    // Sol asked, and nobody has said yes.
    seated(&listing, sol, &path, "Sol").await;
    starts(&listing, SOON).await;
    for who in [sol, &club.cai, &club.ana] {
        let no = goes_in(&listing, who, &path, "Someone").await;
        assert_eq!(
            no.err(),
            goes_in(&listing, who, NEVER, "Someone").await.err()
        );
    }
    let opened = goes_in(&listing, &club.nia, &path, "Nia").await.unwrap();
    let _nia = server.enter(&opened).await;

    let invite = format!("/api/rooms/{}/people", opened.room);
    for (who, name) in [(sol, "Sol"), (&club.cai, "Cai"), (&club.ana, "Ana")] {
        let no = goes_in(&listing, who, &path, name).await;
        assert_eq!(why(no), "not-found", "{name}");
        // Not by its link either, even as a member of the space.
        let body = json!({ "who": { "name": name }, "born": born() });
        assert_eq!(listing.no(who, &invite, body).await, "no-seat", "{name}");
        let shown = page(&listing, who, &path).await.unwrap();
        assert_eq!(shown["room"], json!(null), "{name}");
        let rooms = format!("/api/spaces/{}", club.space);
        let (_, space) = server.get(&rooms, who).await;
        assert!(!space.to_string().contains(&opened.room), "{space}");
    }
    let guest = server.try_join(&opened.room, "Guest").await;
    assert_eq!(why(guest), "no-seat");
    let body = json!({ "name": "Guest" });
    let (status, _) = server
        .stranger(Method::POST, &format!("{path}/room"), body)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_seat_taken_back_or_a_block_keeps_someone_out() {
    let listing = Listing::new().await;
    let (server, club, sol) = (&listing.club.server, &listing.club, &listing.sol);
    let path = listing.made(game_saying(3, "Ash", json!({}))).await;
    seated(&listing, &club.bo, &path, "Bo").await;
    seated(&listing, sol, &path, "Sol").await;
    starts(&listing, SOON).await;
    let opened = goes_in(&listing, &club.nia, &path, "Nia").await.unwrap();
    let _nia = server.enter(&opened).await;

    let seats = format!("{path}/seats");
    let (_, all) = server.get(&seats, &club.nia).await;
    let bo = all.as_array().unwrap().iter().find(|s| s["called"] == "Bo");
    let refuse = format!("{seats}/{}/refuse", bo.unwrap()["id"].as_str().unwrap());
    let (status, _) = server.post(&refuse, &club.nia, Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let no = goes_in(&listing, &club.bo, &path, "Bo").await;
    assert_eq!(why(no), "not-found");
    let body = json!({ "who": { "name": "Bo" }, "born": born() });
    let invite = format!("/api/rooms/{}/people", opened.room);
    assert_eq!(listing.no(&club.bo, &invite, body).await, "no-seat");

    server.sql(NIA_BLOCKS_SOL).await;
    let no = goes_in(&listing, sol, &path, "Sol").await;
    assert_eq!(why(no), "not-found");
}

#[tokio::test]
async fn a_room_outlasts_its_listing_for_those_in_it_alone() {
    let listing = Listing::new().await;
    let (server, club, sol) = (&listing.club.server, &listing.club, &listing.sol);
    let path = listing.made(game_saying(3, "Ash", json!({}))).await;
    seated(&listing, sol, &path, "Sol").await;
    starts(&listing, SOON).await;
    let opened = goes_in(&listing, &club.nia, &path, "Nia").await.unwrap();
    let seat = goes_in(&listing, sol, &path, "Sol").await.unwrap();
    server
        .done(&format!("{path}/remove"), &club.nia, Value::Null)
        .await;
    for seat in [&opened, &seat] {
        server.enter(seat).await.until("lobby").await;
    }
    let body = json!({ "who": { "name": "Bo" }, "born": born() });
    let invite = format!("/api/rooms/{}/people", opened.room);
    assert_eq!(listing.no(&club.bo, &invite, body).await, "no-seat");
}

#[tokio::test]
async fn an_address_is_only_for_those_who_play() {
    let listing = Listing::new().await;
    let ana = &listing.club.ana;
    let (server, club, sol) = (&listing.club.server, &listing.club, &listing.sol);
    let mut online = game_saying(3, "Online", json!({}));
    online["address"] = json!("12 Quiet Lane");
    assert_eq!(
        listing.no(&club.nia, &listing.at(), online).await,
        "bad-address"
    );
    let at = format!("/api/spaces/{}/listings", listing.adults().await);
    let mut game = game_saying(3, "Upstairs", json!({ "area": "Old Town" }));
    game["address"] = json!("a".repeat(201));
    let long = listing.no(ana, &at, game.clone()).await;
    assert_eq!(long, "bad-address");
    game["address"] = json!("Tapioca House");
    let slur = listing.no(ana, &at, game.clone()).await;
    assert_eq!(slur, "name-blocked");
    game["address"] = json!("  The Lamp,  12 Quiet Lane ");
    let made = server.done(&at, ana, game.clone()).await;
    let path = format!("/api/listings/{}", made["id"].as_str().unwrap());
    seated(&listing, sol, &path, "Sol").await;

    let lane = json!("The Lamp, 12 Quiet Lane");
    for who in [sol, ana] {
        assert_eq!(page(&listing, who, &path).await.unwrap()["address"], lane);
    }
    for who in [&club.bo, &club.nia] {
        let shown = page(&listing, who, &path).await.unwrap();
        assert!(!shown.to_string().contains("Quiet Lane"), "{shown}");
        let found = listing.directory(who).await;
        assert!(!json!(found).to_string().contains("Quiet Lane"));
    }
    // Searching for it doesn't give it away either.
    assert_eq!(listing.found(&json!({ "words": "quiet" })).await, [""; 0]);
    // A game in person has no room.
    starts(&listing, SOON).await;
    for who in [sol, ana] {
        assert_eq!(why(goes_in(&listing, who, &path, "Me").await), "not-found");
    }

    let gone = json!({ "starts_at": game["starts_at"], "says": game["says"] });
    server.done(&path, ana, gone).await;
    assert_eq!(
        page(&listing, sol, &path).await.unwrap()["address"],
        json!(null)
    );
}

#[tokio::test]
async fn a_new_account_writes_and_doesnt_talk_aloud_in_a_listed_game() {
    let voice = VoiceConfig {
        url: "ws://localhost:7880".parse().unwrap(),
        // Nothing answers there, and nobody's put out of voice here.
        api_url: "http://127.0.0.1:9".parse().unwrap(),
        api_key: "key".to_owned(),
        api_secret: Secret::new("only for these tests"),
    };
    let listing = Listing::with(|config| config.voice = Some(Box::new(voice))).await;
    let (server, club, sol) = (&listing.club.server, &listing.club, &listing.sol);
    let path = listing.made(game_saying(3, "Ash", json!({}))).await;
    let eve = server.sign_up("eve").await;
    seated(&listing, sol, &path, "Sol").await;
    seated(&listing, &eve, &path, "Eve").await;
    starts(&listing, SOON).await;
    let opened = goes_in(&listing, &club.nia, &path, "Nia").await.unwrap();
    let _nia = server.enter(&opened).await;
    let joins = json!({ "voice": "join" });
    let old = goes_in(&listing, sol, &path, "Sol").await.unwrap();
    let mut old = server.enter(&old).await;
    old.say(&joins).await;
    old.until("voice-pass").await;
    let new = goes_in(&listing, &eve, &path, "Eve").await.unwrap();
    let mut new = server.enter(&new).await;
    new.say(&joins).await;
    let refused = new.until("voice-refused").await;
    assert_eq!(refused["reason"], "new-account");

    // In a room people are invited to it makes no difference.
    let mut invited = server.enter(&server.open("Ana").await).await;
    invited.say(&joins).await;
    invited.until("voice-pass").await;
}
