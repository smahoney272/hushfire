//! Matchmaking (ADR 0126): who is put together and when, what they are told while they wait, and who can come into their
//! room.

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
use hushfire_server::room::protocol::Admission;
use serde_json::{Value, json};

use listed::Listing;
use team::{SignedIn, born};

const WAIT: &str = "/api/quick-play";
const LOOK: &str = "/api/quick-play/look";
const LEAVE: &str = "/api/quick-play/leave";
const ROOM: &str = "/api/quick-play/room";

fn wolves() -> Value {
    json!({ "game": "werewolf", "audience": "mixed", "language": "en-GB" })
}

/// How it's going for someone, as how many there are and whether they've been put together.
async fn looks(listing: &Listing, who: &SignedIn) -> Value {
    let found = listing.club.server.done(LOOK, who, Value::Null).await;
    if found.is_null() {
        return found;
    }
    json!([found["people"], found["ready"]])
}

async fn goes_in(listing: &Listing, who: &SignedIn, name: &str) -> Result<Admission, String> {
    let body = json!({ "name": name });
    let (status, answer) = listing.club.server.post(ROOM, who, body).await;
    if status == StatusCode::CREATED {
        Ok(serde_json::from_value(answer).unwrap())
    } else {
        Err(answer["reason"].as_str().unwrap().to_owned())
    }
}

/// Everyone who's waiting has for longer than a game waits for more people.
const A_WHILE: &str = "UPDATE quick_play SET since = since - interval '1 minute'";

/// Ana, Bo, Cai, Mo and Sol: as many as the game needs.
fn five(listing: &Listing) -> [(&SignedIn, &'static str); 5] {
    let club = &listing.club;
    [
        (&club.ana, "Ana"),
        (&club.bo, "Bo"),
        (&club.cai, "Cai"),
        (&club.mo, "Mo"),
        (&listing.sol, "Sol"),
    ]
}

/// The five of them put together.
async fn matched(listing: &Listing) {
    for (who, _) in five(listing) {
        listing.club.server.done(WAIT, who, wolves()).await;
    }
    listing.club.server.sql(A_WHILE).await;
    for (who, _) in five(listing) {
        assert_eq!(looks(listing, who).await, json!([5, true]));
    }
}

#[tokio::test]
async fn whoever_waits_for_the_same_game_is_put_in_a_room_together() {
    let listing = Listing::new().await;
    let (server, club) = (&listing.club.server, &listing.club);
    for (at, (who, name)) in (1..).zip(five(&listing)) {
        let told = server.done(WAIT, who, wolves()).await;
        let expected = json!({ "game": "werewolf", "audience": "mixed", "language": "en",
            "people": at, "least": 5, "ready": false, "room": null });
        assert_eq!(told, expected, "{name}");
    }
    // Nobody is told who the others are, and there's no room yet.
    assert_eq!(
        goes_in(&listing, &club.ana, "Ana").await.err().unwrap(),
        "not-yet"
    );
    server.sql(A_WHILE).await;
    assert_eq!(looks(&listing, &club.mo).await, json!([5, true]));
    assert_eq!(looks(&listing, &club.ana).await, json!([5, true]));
    // Nia came too late for that one.
    server.done(WAIT, &club.nia, wolves()).await;
    assert_eq!(looks(&listing, &club.nia).await, json!([1, false]));

    let mut screens = Vec::new();
    let mut room = None;
    for (who, name) in five(&listing) {
        let seat = goes_in(&listing, who, name).await.unwrap();
        assert_eq!(*room.get_or_insert(seat.room.clone()), seat.room);
        screens.push(server.enter(&seat).await);
    }
    let room = room.unwrap();
    let lobby = screens[4].until("lobby").await;
    assert_eq!(lobby["entry"], "matched");
    assert_eq!(
        (&lobby["game"], &lobby["rules"]),
        (&json!("werewolf"), &json!(true))
    );
    assert_eq!(
        goes_in(&listing, &club.ana, "Ana").await.err().unwrap(),
        "already-here"
    );
    let told = server.done(LOOK, &club.ana, Value::Null).await;
    assert_eq!(told["room"], json!(room));

    // Its link brings nobody else.
    let invite = format!("/api/rooms/{room}/people");
    let body = json!({ "who": { "name": "Nia" }, "born": born() });
    assert_eq!(listing.no(&club.nia, &invite, body).await, "no-seat");
    let guest = server.try_join(&room, "Guest").await;
    assert_eq!(guest.err().unwrap(), "no-seat");
    screens[0].say(&json!("start")).await;
    screens[4].until("view").await;
}

#[tokio::test]
async fn two_who_go_to_the_room_at_once_find_the_same_one() {
    let listing = Listing::new().await;
    matched(&listing).await;
    let [ana, bo, cai, ..] = five(&listing);
    let (one, two, three) = tokio::join!(
        goes_in(&listing, ana.0, ana.1),
        goes_in(&listing, bo.0, bo.1),
        goes_in(&listing, cai.0, cai.1),
    );
    let one = one.unwrap().room;
    assert_eq!([&two.unwrap().room, &three.unwrap().room], [&one, &one]);
}

#[tokio::test]
async fn people_with_a_block_between_them_arent_put_together_or_told_why() {
    let listing = Listing::new().await;
    let (server, club) = (&listing.club.server, &listing.club);
    server
        .sql(
            "INSERT INTO blocks (tenant, blocker, blocked, known_as)
             SELECT o.tenant, o.account, t.account, 'Someone' FROM account_methods AS o
             JOIN account_methods AS t ON t.tenant = o.tenant
             WHERE o.subject = 'bo@example.org' AND t.subject = 'sol@example.org'",
        )
        .await;
    for (who, _) in five(&listing) {
        server.done(WAIT, who, wolves()).await;
    }
    server.sql(A_WHILE).await;
    // Neither of the two counts the other, and there aren't enough without one of them.
    assert_eq!(looks(&listing, &club.bo).await, json!([4, false]));
    assert_eq!(looks(&listing, &listing.sol).await, json!([4, false]));
    server.done(WAIT, &club.nia, wolves()).await;
    server.sql(A_WHILE).await;
    assert_eq!(looks(&listing, &club.nia).await, json!([5, true]));
    let both = [
        looks(&listing, &club.bo).await,
        looks(&listing, &listing.sol).await,
    ];
    let left = both.iter().filter(|one| **one == json!([1, false]));
    assert_eq!(left.count(), 1, "{both:?}");
}

#[tokio::test]
async fn someone_who_leaves_or_goes_quiet_isnt_waited_for() {
    let listing = Listing::new().await;
    let (server, club) = (&listing.club.server, &listing.club);
    let (ana, bo, sol) = (&club.ana, &club.bo, &listing.sol);
    assert_eq!(looks(&listing, ana).await, Value::Null);
    for who in [ana, bo, sol] {
        server.done(WAIT, who, wolves()).await;
    }
    assert_eq!(looks(&listing, ana).await, json!([3, false]));
    server.done(LEAVE, bo, Value::Null).await;
    assert_eq!(looks(&listing, bo).await, Value::Null);
    assert_eq!(looks(&listing, ana).await, json!([2, false]));
    server
        .sql("UPDATE quick_play SET seen_at = seen_at - interval '31 seconds'")
        .await;
    // It's too late to say they're still there, however often they ask.
    assert_eq!(looks(&listing, sol).await, Value::Null);
    assert_eq!(looks(&listing, sol).await, Value::Null);
    server.done(WAIT, ana, wolves()).await;
    assert_eq!(looks(&listing, ana).await, json!([1, false]));
}

#[tokio::test]
async fn people_play_only_with_those_who_want_the_same() {
    let listing = Listing::new().await;
    let (server, club) = (&listing.club.server, &listing.club);
    server.done(WAIT, &club.ana, wolves()).await;
    let mut other = wolves();
    other["language"] = json!("de");
    server.done(WAIT, &club.bo, other).await;
    let mut adults = wolves();
    adults["audience"] = json!("adults-only");
    server.done(WAIT, &club.cai, adults).await;
    for who in [&club.ana, &club.bo, &club.cai] {
        assert_eq!(looks(&listing, who).await, json!([1, false]));
    }
    let mut brazil = wolves();
    brazil["language"] = json!("en-US");
    let told = server.done(WAIT, &listing.sol, brazil).await;
    assert_eq!(told["people"], 2);
}

#[tokio::test]
async fn it_takes_someone_who_may_play_and_a_game_the_rules_can_run() {
    let listing = Listing::new().await;
    let server = &listing.club.server;
    let mut teen = born();
    teen.year += 15;
    let kit = server.sign_up_born("kit", teen).await;
    let with = |change: Value| {
        let mut body = wolves();
        let Value::Object(change) = change else {
            panic!("not an object")
        };
        body.as_object_mut().unwrap().extend(change);
        body
    };
    let sol = &listing.sol;
    let adults = with(json!({ "audience": "adults-only" }));
    assert_eq!(listing.no(&kit, WAIT, adults).await, "audience");
    let teens = with(json!({ "audience": "teens-only" }));
    assert_eq!(listing.no(&kit, WAIT, teens).await, "bad-audience");
    for game in ["low-tide", "nothing", "\0"] {
        let body = with(json!({ "game": game }));
        assert_eq!(listing.no(sol, WAIT, body).await, "bad-game", "{game:?}");
    }
    server.done(WAIT, &kit, wolves()).await;
    let (status, _) = server.stranger(Method::POST, WAIT, wolves()).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}
