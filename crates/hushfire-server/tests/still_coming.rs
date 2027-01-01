//! Asking whoever has a seat in a listed game whether they're still coming (ADR 0116): who's asked and when, who's told
//! what they said, and whose seat goes.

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

use listed::{HOUR, Listing, game_saying, in_hours};
use team::SignedIn;

async fn takes(listing: &Listing, who: &SignedIn, path: &str, called: &str) -> Value {
    let body = json!({ "called": called, "note": "Hello" });
    let server = &listing.club.server;
    server.done(&format!("{path}/seat"), who, body).await["seat"].clone()
}

async fn page(listing: &Listing, who: &SignedIn, path: &str) -> Value {
    let (status, page) = listing.club.server.get(path, who).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    page
}

/// What became of someone's seat, and whether they've said they're still coming.
async fn sees(listing: &Listing, who: &SignedIn, path: &str) -> Value {
    let page = page(listing, who, path).await;
    json!([page["seat"], page["still_coming"]])
}

async fn says_so(listing: &Listing, who: &SignedIn, path: &str) {
    let at = format!("{path}/coming");
    listing.club.server.done(&at, who, Value::Null).await;
}

/// Who has a seat, and what Nia's told of whether they're coming.
async fn coming(listing: &Listing, path: &str) -> Vec<Value> {
    let club = &listing.club;
    let (_, all) = club.server.get(&format!("{path}/seats"), &club.nia).await;
    let all = all.as_array().unwrap().iter();
    all.filter(|seat| seat["state"] == "playing")
        .map(|seat| json!([seat["called"], seat["still_coming"]]))
        .collect()
}

/// Everything about every listed game happens this much sooner.
async fn time_passes(listing: &Listing, sql: &'static str) {
    let server = &listing.club.server;
    server.sql(sql).await;
    move_waitlists(&server.state).await.unwrap();
}

/// A game two days away with two seats, which Sol and Mo have, and Bo waiting for one.
async fn full(listing: &Listing, more: Value) -> String {
    let club = &listing.club;
    let mut game = game_saying(48, "Two chairs", json!({ "seats": 2 }));
    let Value::Object(more) = more else {
        panic!("not an object")
    };
    game["says"].as_object_mut().unwrap().extend(more);
    let path = listing.made(game).await;
    assert_eq!(takes(listing, &listing.sol, &path, "Sol").await, "playing");
    assert_eq!(takes(listing, &club.mo, &path, "Mo").await, "playing");
    assert_eq!(takes(listing, &club.bo, &path, "Bo").await, "waiting");
    path
}

const A_DAY_AND_A_HALF: &str = "
    UPDATE listings SET starts_at = starts_at - interval '36 hours', answer_by = answer_by - interval '36 hours';
    UPDATE listing_seats SET coming_at = coming_at - interval '36 hours'";
const TEN_HOURS_AND_A_BIT: &str = "
    UPDATE listings SET starts_at = starts_at - interval '610 minutes', answer_by = answer_by - interval '610 minutes';
    UPDATE listing_seats SET coming_at = coming_at - interval '610 minutes'";

#[tokio::test]
async fn whoever_has_a_seat_is_asked_in_the_last_day_and_nobody_else() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, sol, mo, bo) = (&club.server, &listing.sol, &club.mo, &club.bo);
    let path = full(&listing, json!({})).await;
    let none = Value::Null;
    assert_eq!(sees(&listing, sol, &path).await, json!(["playing", null]));
    let at = format!("{path}/coming");
    assert_eq!(listing.no(sol, &at, none.clone()).await, "offer-over");

    time_passes(&listing, A_DAY_AND_A_HALF).await;
    assert_eq!(sees(&listing, sol, &path).await, json!(["playing", false]));
    assert_eq!(sees(&listing, bo, &path).await, json!(["waiting", null]));
    assert_eq!(listing.no(bo, &at, none.clone()).await, "offer-over");
    assert_eq!(listing.no(&club.nia, &at, none.clone()).await, "offer-over");
    says_so(&listing, sol, &path).await;
    assert_eq!(sees(&listing, sol, &path).await, json!(["playing", true]));
    // Only Nia is told who has.
    let told = [json!(["Sol", true]), json!(["Mo", false])];
    assert_eq!(coming(&listing, &path).await, told);
    let other = page(&listing, mo, &path).await;
    assert!(!other.to_string().contains("Sol"), "{other}");

    // Nobody's seat goes, because Nia didn't choose that.
    assert_eq!(page(&listing, mo, &path).await["answer_by"], none);
    time_passes(&listing, TEN_HOURS_AND_A_BIT).await;
    assert_eq!(sees(&listing, mo, &path).await, json!(["playing", false]));

    // At another time they're all asked again.
    let mut moved = game_saying(5, "Two chairs", json!({ "seats": 2 }));
    server.done(&path, &club.nia, moved.clone()).await;
    assert_eq!(sees(&listing, sol, &path).await, json!(["playing", false]));
    says_so(&listing, sol, &path).await;
    // And not when only its words change.
    moved["says"]["about"] = json!("Bring a friend.");
    server.done(&path, &club.nia, moved).await;
    assert_eq!(sees(&listing, sol, &path).await, json!(["playing", true]));
}

#[tokio::test]
async fn the_seat_of_someone_who_doesnt_answer_goes_if_the_game_says_so() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (sol, mo, bo) = (&listing.sol, &club.mo, &club.bo);
    let path = full(&listing, json!({ "lets_go": true })).await;
    time_passes(&listing, A_DAY_AND_A_HALF).await;
    let shown = page(&listing, mo, &path).await;
    let two_hours_before = shown["starts_at"].as_u64().unwrap() - 2 * HOUR;
    assert_eq!(shown["answer_by"], two_hours_before);
    says_so(&listing, sol, &path).await;
    // It's only for those who haven't answered.
    let none = Value::Null;
    assert_eq!(page(&listing, sol, &path).await["answer_by"], none);
    assert_eq!(page(&listing, bo, &path).await["answer_by"], none);

    time_passes(&listing, TEN_HOURS_AND_A_BIT).await;
    assert_eq!(sees(&listing, sol, &path).await, json!(["playing", true]));
    assert_eq!(sees(&listing, mo, &path).await, json!(["missed", null]));
    assert_eq!(sees(&listing, bo, &path).await, json!(["offered", null]));
    // Taking a seat now says they're coming, so it isn't let go again.
    let take = format!("{path}/take-offer");
    club.server.done(&take, bo, Value::Null).await;
    move_waitlists(&club.server.state).await.unwrap();
    assert_eq!(sees(&listing, bo, &path).await, json!(["playing", true]));
    let late = format!("{path}/coming");
    assert_eq!(listing.no(mo, &late, Value::Null).await, "offer-over");
}

#[tokio::test]
async fn nobody_loses_a_seat_within_two_hours_of_hearing_they_could() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, sol) = (&club.server, &listing.sol);
    let path = full(&listing, json!({ "lets_go": true })).await;
    let by = async |starts: u64, lets_go: bool| {
        let mut game = game_saying(1, "Two chairs", json!({ "seats": 2, "lets_go": lets_go }));
        game["starts_at"] = json!(starts);
        server.done(&path, &club.nia, game).await;
        move_waitlists(&server.state).await.unwrap();
        let shown = page(&listing, sol, &path).await;
        assert_eq!(shown["seat"], "playing");
        shown["answer_by"].as_u64()
    };
    // Moved to three hours away, they still have two.
    let soon = in_hours(3);
    let answer = by(soon, true).await.unwrap();
    assert!((in_hours(2) - 60..=in_hours(2) + 1).contains(&answer));
    // Changing something else doesn't put it off.
    assert_eq!(by(soon, true).await, Some(answer));
    assert_eq!(by(soon, false).await, None);
    assert!(by(soon, true).await.is_some_and(|again| again >= answer));
    // Too near the start for that, nobody's is let go.
    assert_eq!(by(in_hours(1), true).await, None);
}
