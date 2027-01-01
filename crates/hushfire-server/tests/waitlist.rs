//! The waitlist of a listed game (ADR 0116): who's offered a seat that comes free, for how long, and who's told how many
//! are waiting.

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

use axum::http::StatusCode;
use hushfire_server::listings::move_waitlists;
use serde_json::{Value, json};

use listed::{Listing, game_saying, search, titles};
use team::SignedIn;

/// Someone takes a seat, asks for one or waits for one, and this is which.
async fn takes(listing: &Listing, who: &SignedIn, path: &str, called: &str) -> Value {
    let body = json!({ "called": called, "note": "Hello" });
    let server = &listing.club.server;
    server.done(&format!("{path}/seat"), who, body).await["seat"].clone()
}

async fn leaves(listing: &Listing, who: &SignedIn, path: &str) {
    let server = &listing.club.server;
    let leave = format!("{path}/leave");
    server.done(&leave, who, Value::Null).await;
}

/// How many seats are free, how many wait, what became of theirs and where they are in line, as someone's shown it.
async fn sees(listing: &Listing, who: &SignedIn, path: &str) -> [Value; 4] {
    let (status, page) = listing.club.server.get(path, who).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    ["free", "waiting", "seat", "turn"].map(|what| page[what].clone())
}

/// What became of someone's seat.
async fn seat(listing: &Listing, who: &SignedIn, path: &str) -> Value {
    let [_, _, seat, _] = sees(listing, who, path).await;
    seat
}

/// Everyone Nia is shown but Mo, and what became of each.
async fn coming(listing: &Listing, path: &str) -> Vec<Value> {
    let club = &listing.club;
    let (_, all) = club.server.get(&format!("{path}/seats"), &club.nia).await;
    let one = |seat: &Value| json!([seat["called"], seat["state"]]);
    let all = all.as_array().unwrap().iter();
    all.filter(|seat| seat["called"] != "Mo").map(one).collect()
}

async fn answers(listing: &Listing, path: &str, called: &str, act: &str) {
    let club = &listing.club;
    let (_, all) = club.server.get(&format!("{path}/seats"), &club.nia).await;
    let seat = all.as_array().unwrap().iter();
    let seat = seat.clone().find(|seat| seat["called"] == called).unwrap();
    let act = format!("{path}/seats/{}/{act}", seat["id"].as_str().unwrap());
    club.server.done(&act, &club.nia, Value::Null).await;
}

/// A game with two seats, which Mo and Sol have, with Bo and then Cai waiting.
async fn full(listing: &Listing, hours: u64) -> String {
    let club = &listing.club;
    let path = listing
        .made(game_saying(hours, "Two chairs", json!({ "seats": 2 })))
        .await;
    assert_eq!(takes(listing, &club.mo, &path, "Mo").await, "playing");
    assert_eq!(takes(listing, &listing.sol, &path, "Sol").await, "playing");
    assert_eq!(takes(listing, &club.bo, &path, "Bo").await, "waiting");
    assert_eq!(takes(listing, &club.cai, &path, "Cai").await, "waiting");
    path
}

/// Every offer there is runs out, and the server looks.
async fn time_passes(listing: &Listing) {
    let server = &listing.club.server;
    let late = "UPDATE listing_seats SET offered_until = now() - interval '1 second'
                WHERE state = 'offered'";
    server.sql(late).await;
    move_waitlists(&server.state).await.unwrap();
}

#[tokio::test]
async fn a_freed_seat_is_offered_to_whoever_waited_longest() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, sol, bo, cai) = (&club.server, &listing.sol, &club.bo, &club.cai);
    let path = full(&listing, 8).await;
    let none = Value::Null;
    assert_eq!(
        sees(&listing, bo, &path).await,
        [json!(0), json!(2), json!("waiting"), json!(1)]
    );
    assert_eq!(
        sees(&listing, cai, &path).await,
        [json!(0), json!(2), json!("waiting"), json!(2)]
    );
    // Whoever only looks is told how many wait, and nobody's told who but Nia.
    assert_eq!(
        sees(&listing, &club.ana, &path).await,
        [json!(0), json!(2), none.clone(), none.clone()]
    );
    let (_, page) = server.get(&path, &club.ana).await;
    assert!(!page.to_string().contains("Bo"), "{page}");
    assert_eq!(
        coming(&listing, &path).await,
        [
            json!(["Sol", "playing"]),
            json!(["Bo", "waiting"]),
            json!(["Cai", "waiting"])
        ]
    );
    let take = format!("{path}/take-offer");
    assert_eq!(listing.no(bo, &take, none.clone()).await, "offer-over");

    leaves(&listing, sol, &path).await;
    assert_eq!(
        sees(&listing, bo, &path).await,
        [json!(0), json!(1), json!("offered"), none.clone()]
    );
    // It's kept for Bo, and nobody else can have it or finds it free.
    assert_eq!(listing.no(cai, &take, none.clone()).await, "offer-over");
    assert_eq!(takes(&listing, sol, &path, "Sol").await, "waiting");
    let free = listing.search(sol, search(&json!({ "free": true }))).await;
    assert_eq!(titles(&free), [""; 0]);
    assert_eq!(sees(&listing, cai, &path).await[3], 1);
    // It's no way into the game until they take it.
    let (_, page) = server.get(&path, bo).await;
    assert_eq!((&page["room"], &page["address"]), (&none, &none));

    server.done(&take, bo, none.clone()).await;
    assert_eq!(seat(&listing, bo, &path).await, "playing");
    assert_eq!(listing.no(bo, &take, none).await, "offer-over");
}

#[tokio::test]
async fn an_offer_moves_on_when_it_runs_out_or_is_turned_down() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (sol, bo, cai) = (&listing.sol, &club.bo, &club.cai);
    let path = full(&listing, 8).await;
    leaves(&listing, sol, &path).await;
    time_passes(&listing).await;
    assert_eq!(seat(&listing, bo, &path).await, "missed");
    assert_eq!(seat(&listing, cai, &path).await, "offered");
    let take = format!("{path}/take-offer");
    assert_eq!(listing.no(bo, &take, Value::Null).await, "offer-over");
    // Nia needn't know that Bo was too late.
    assert_eq!(coming(&listing, &path).await, [json!(["Cai", "offered"])]);

    // Bo can wait again, last.
    assert_eq!(takes(&listing, sol, &path, "Sol").await, "waiting");
    assert_eq!(takes(&listing, bo, &path, "Bo").await, "waiting");
    leaves(&listing, cai, &path).await;
    assert_eq!(seat(&listing, sol, &path).await, "offered");
    assert_eq!(sees(&listing, bo, &path).await[3], 1);

    // With nobody left in line, the seat's free for anyone.
    leaves(&listing, bo, &path).await;
    leaves(&listing, sol, &path).await;
    assert_eq!(takes(&listing, cai, &path, "Cai").await, "playing");
}

/// How long the seat someone's offered is kept, in minutes.
async fn kept(listing: &Listing, who: &SignedIn, path: &str) -> u64 {
    let (_, page) = listing.club.server.get(path, who).await;
    let until = page["until"].as_u64().unwrap();
    (until + 30 - listed::in_hours(0)) / 60
}

#[tokio::test]
async fn an_offer_is_shorter_the_sooner_the_game_is() {
    let listing = Listing::new().await;
    for name in ["mo", "bo", "cai", "sol"] {
        listing.played(name).await;
    }
    for (hours, minutes) in [(24 * 20, 24 * 60), (48, 12 * 60), (8, 120), (1, 15)] {
        let path = full(&listing, hours).await;
        leaves(&listing, &listing.sol, &path).await;
        let found = kept(&listing, &listing.club.bo, &path).await;
        assert_eq!(found, minutes, "{hours} hours before");
    }
    let path = full(&listing, 1).await;
    let soon = "UPDATE listings SET starts_at = now() + interval '20 minutes'";
    listing.club.server.sql(soon).await;
    leaves(&listing, &listing.sol, &path).await;
    assert_eq!(kept(&listing, &listing.club.bo, &path).await, 10);
    // Never past the start, wherever that moves to.
    let sooner = "UPDATE listings SET starts_at = now() + interval '4 minutes'";
    listing.club.server.sql(sooner).await;
    assert_eq!(kept(&listing, &listing.club.bo, &path).await, 4);
}

#[tokio::test]
async fn where_whoever_runs_the_game_chooses_only_those_they_accept_wait() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (sol, bo, cai) = (&listing.sol, &club.bo, &club.cai);
    let asks = json!({ "seats": 2, "taking": "request" });
    let path = listing.made(game_saying(8, "Ask first", asks)).await;
    let all = [(&club.mo, "Mo"), (sol, "Sol"), (bo, "Bo"), (cai, "Cai")];
    for (who, called) in all {
        assert_eq!(takes(&listing, who, &path, called).await, "asked");
    }
    answers(&listing, &path, "Mo", "accept").await;
    answers(&listing, &path, "Sol", "accept").await;
    // Cai asked last and is accepted first, so that's who's next.
    answers(&listing, &path, "Cai", "accept").await;
    answers(&listing, &path, "Bo", "accept").await;
    assert_eq!(
        coming(&listing, &path).await,
        [
            json!(["Sol", "playing"]),
            json!(["Cai", "waiting"]),
            json!(["Bo", "waiting"])
        ]
    );
    // Someone who's told no isn't in line any more, and a seat taken back is offered on.
    answers(&listing, &path, "Cai", "refuse").await;
    answers(&listing, &path, "Sol", "refuse").await;
    assert_eq!(seat(&listing, cai, &path).await, "refused");
    assert_eq!(seat(&listing, bo, &path).await, "offered");
}

#[tokio::test]
async fn a_seat_goes_past_whoever_cant_have_it_any_more() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = full(&listing, 8).await;
    // Nia and Bo are kept apart since.
    let block = "INSERT INTO blocks (tenant, blocker, blocked, known_as)
               SELECT o.tenant, o.account, t.account, 'Someone' FROM account_methods AS o
               JOIN account_methods AS t ON t.tenant = o.tenant
               WHERE o.subject = 'nia@example.org' AND t.subject = 'bo@example.org'";
    club.server.sql(block).await;
    // And Sol's account is gone, which nobody tells the waitlist.
    club.server
        .sql("DELETE FROM listing_seats WHERE called = 'Sol'")
        .await;
    move_waitlists(&club.server.state).await.unwrap();
    assert_eq!(coming(&listing, &path).await, [json!(["Cai", "offered"])]);
}

#[tokio::test]
async fn more_seats_are_offered_to_those_waiting_and_none_once_the_game_starts() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, bo, cai) = (&club.server, &club.bo, &club.cai);
    let path = full(&listing, 8).await;
    let three = game_saying(8, "Three chairs", json!({ "seats": 3 }));
    server.done(&path, &club.nia, three).await;
    assert_eq!(seat(&listing, bo, &path).await, "offered");
    // One that's offered can't be taken away either.
    let two = game_saying(8, "Two chairs", json!({ "seats": 2 }));
    assert_eq!(listing.no(&club.nia, &path, two).await, "seats-taken");

    server
        .sql("UPDATE listings SET starts_at = now() - interval '1 minute'")
        .await;
    move_waitlists(&server.state).await.unwrap();
    for who in [bo, cai] {
        assert_eq!(server.get(&path, who).await.0, StatusCode::NOT_FOUND);
        let take = format!("{path}/take-offer");
        assert_eq!(listing.no(who, &take, Value::Null).await, "not-found");
        assert_eq!(server.get("/api/seats", who).await.1, json!([]));
    }
    assert_eq!(seat(&listing, &listing.sol, &path).await, "playing");
}

#[tokio::test]
async fn a_seat_cant_be_offered_twice_at_once() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = full(&listing, 8).await;
    club.server
        .sql("DELETE FROM listing_seats WHERE called = 'Sol'")
        .await;
    let state = &club.server.state;
    let (one, other, _) = tokio::join!(
        move_waitlists(state),
        move_waitlists(state),
        coming(&listing, &path)
    );
    one.unwrap();
    other.unwrap();
    assert_eq!(
        coming(&listing, &path).await,
        [json!(["Bo", "offered"]), json!(["Cai", "waiting"])]
    );
}
