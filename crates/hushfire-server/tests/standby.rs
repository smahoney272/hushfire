//! Standing by for a listed game (ADR 0116): who can, who's told, and how they come to play when someone with a seat
//! doesn't come.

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
use hushfire_server::room::protocol::Admission;
use serde_json::{Value, json};

use listed::{Listing, game_saying};
use team::{Screen, SignedIn};

async fn takes(listing: &Listing, who: &SignedIn, path: &str, called: &str) -> Value {
    let body = json!({ "called": called, "note": "" });
    let server = &listing.club.server;
    server.done(&format!("{path}/seat"), who, body).await["seat"].clone()
}

async fn stands_by(listing: &Listing, who: &SignedIn, path: &str, on: bool) {
    let at = format!("{path}/standby");
    listing
        .club
        .server
        .done(&at, who, json!({ "on": on }))
        .await;
}

/// Why someone can't stand by.
async fn cant(listing: &Listing, who: &SignedIn, path: &str) -> String {
    let at = format!("{path}/standby");
    listing.no(who, &at, json!({ "on": true })).await
}

async fn page(listing: &Listing, who: &SignedIn, path: &str) -> Value {
    let (status, page) = listing.club.server.get(path, who).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    page
}

/// What became of someone's seat, whether they stand by and how many do, as they're shown it.
async fn sees(listing: &Listing, who: &SignedIn, path: &str) -> Value {
    let page = page(listing, who, path).await;
    json!([page["seat"], page["stands_by"], page["standby"]])
}

/// A game with two seats, which Mo and Sol have, with Bo and then Cai waiting. One of them can stand by.
async fn full(listing: &Listing, more: Value) -> String {
    let club = &listing.club;
    let mut says = json!({ "game": "low-tide", "seats": 2, "standby": 1 });
    let Value::Object(more) = more else {
        panic!("not an object")
    };
    says.as_object_mut().unwrap().extend(more);
    let path = listing.made(game_saying(3, "Two chairs", says)).await;
    assert_eq!(takes(listing, &club.mo, &path, "Mo").await, "playing");
    assert_eq!(takes(listing, &listing.sol, &path, "Sol").await, "playing");
    assert_eq!(takes(listing, &club.bo, &path, "Bo").await, "waiting");
    assert_eq!(takes(listing, &club.cai, &path, "Cai").await, "waiting");
    path
}

async fn goes_in(
    listing: &Listing,
    who: &SignedIn,
    path: &str,
    name: &str,
) -> Result<Admission, String> {
    let server = &listing.club.server;
    let body = json!({ "name": name });
    let (status, answer) = server.post(&format!("{path}/room"), who, body).await;
    if status == StatusCode::CREATED {
        Ok(serde_json::from_value(answer).unwrap())
    } else {
        Err(answer["reason"].as_str().unwrap().to_owned())
    }
}

const SOON: &str = "UPDATE listings SET starts_at = now() + interval '14 minutes'";
const STARTED: &str = "UPDATE listings SET starts_at = now() - interval '1 minute'";

/// The names in one of a lobby's lists.
fn names(lobby: &Value, list: &str) -> Vec<String> {
    let people = lobby[list].as_array().cloned().unwrap_or_default();
    let name = |person: &Value| person["name"].as_str().unwrap().to_owned();
    people.iter().map(name).collect()
}

fn number(lobby: &Value, list: &str, name: &str) -> Value {
    let people = lobby[list].as_array().unwrap();
    let found = people.iter().find(|person| person["name"] == name);
    found.unwrap()["id"].clone()
}

#[tokio::test]
async fn someone_in_line_stands_by_if_the_game_wants_them_to() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, sol, bo, cai) = (&club.server, &listing.sol, &club.bo, &club.cai);
    let path = full(&listing, json!({})).await;
    assert_eq!(
        sees(&listing, bo, &path).await,
        json!(["waiting", false, 0])
    );
    stands_by(&listing, bo, &path, true).await;
    // Saying so again changes nothing.
    stands_by(&listing, bo, &path, true).await;
    assert_eq!(sees(&listing, bo, &path).await, json!(["waiting", true, 1]));

    // Everyone's told how many do, and only Nia is told who.
    let seen = page(&listing, &club.ana, &path).await;
    assert_eq!(seen["standby"], 1);
    assert_eq!(seen["stands_by"], false);
    assert!(!seen.to_string().contains("Bo"), "{seen}");
    let (_, all) = server.get(&format!("{path}/seats"), &club.nia).await;
    let all: Vec<Value> = all.as_array().unwrap().clone();
    let standing = all.iter().filter(|seat| seat["standby"] == true);
    let standing: Vec<&Value> = standing.map(|seat| &seat["called"]).collect();
    assert_eq!(standing, ["Bo"]);

    // It wants one, and only from those in line.
    assert_eq!(cant(&listing, cai, &path).await, "no-standby");
    assert_eq!(cant(&listing, sol, &path).await, "no-standby");
    assert_eq!(cant(&listing, &club.ana, &path).await, "no-standby");
    stands_by(&listing, bo, &path, false).await;
    stands_by(&listing, cai, &path, true).await;
    // They keep their places in the line.
    assert_eq!(page(&listing, bo, &path).await["turn"], 1);
    assert_eq!(page(&listing, cai, &path).await["turn"], 2);

    let none = listing.made(game_saying(3, "None", json!({}))).await;
    assert_eq!(page(&listing, bo, &none).await["standby"], 0);
    let most = game_saying(3, "Many", json!({ "standby": 6 }));
    assert_eq!(
        listing.no(&club.nia, &listing.at(), most).await,
        "bad-listing"
    );
}

#[tokio::test]
async fn standing_by_ends_with_a_seat_or_a_missed_offer() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, sol, bo, cai) = (&club.server, &listing.sol, &club.bo, &club.cai);
    let path = full(&listing, json!({ "standby": 2 })).await;
    for who in [bo, cai] {
        stands_by(&listing, who, &path, true).await;
    }
    let leave = format!("{path}/leave");
    server.done(&leave, sol, Value::Null).await;
    assert_eq!(sees(&listing, bo, &path).await, json!(["offered", true, 2]));
    let take = format!("{path}/take-offer");
    server.done(&take, bo, Value::Null).await;
    assert_eq!(
        sees(&listing, bo, &path).await,
        json!(["playing", false, 1])
    );

    server.done(&leave, &club.mo, Value::Null).await;
    let late = "UPDATE listing_seats SET offered_until = now() - interval '1 second'
                WHERE state = 'offered'";
    server.sql(late).await;
    move_waitlists(&server.state).await.unwrap();
    assert_eq!(
        sees(&listing, cai, &path).await,
        json!(["missed", false, 0])
    );
}

/// Reads what someone's sent until the lobby has these players and these people standing by.
async fn lobby_with(screen: &mut Screen, players: &[&str], standby: &[&str]) -> Value {
    loop {
        if let Some(lobby) = screen.last("lobby")
            && names(&lobby, "players") == players
            && names(&lobby, "standby") == standby
        {
            return lobby;
        }
        assert!(
            screen.read().await.is_some(),
            "never {players:?} and {standby:?}"
        );
    }
}

#[tokio::test]
async fn whoever_stands_by_plays_only_once_theyre_given_a_seat() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, sol) = (&club.server, &listing.sol);
    let (eve, fay, gil) = (
        server.sign_up("eve").await,
        server.sign_up("fay").await,
        server.sign_up("gil").await,
    );
    listing.age_accounts().await;
    let says = json!({ "seats": 4, "standby": 2 });
    let path = listing.made(game_saying(3, "Four chairs", says)).await;
    let play = [
        (sol, "Sol"),
        (&club.mo, "Mo"),
        (&club.ana, "Ana"),
        (&club.cai, "Cai"),
    ];
    for (who, name) in play {
        assert_eq!(takes(&listing, who, &path, name).await, "playing");
    }
    for (who, name) in [(&eve, "Eve"), (&fay, "Fay"), (&gil, "Gil")] {
        assert_eq!(takes(&listing, who, &path, name).await, "waiting");
    }
    for who in [&eve, &fay] {
        stands_by(&listing, who, &path, true).await;
    }
    server.sql(SOON).await;
    let opened = goes_in(&listing, &club.nia, &path, "Nia").await.unwrap();
    let mut nia = server.enter(&opened).await;

    // Waiting isn't enough, and whoever only waits isn't told of the room.
    let no = goes_in(&listing, &gil, &path, "Gil").await;
    assert_eq!(no.err().unwrap(), "not-found");
    assert_eq!(page(&listing, &gil, &path).await["room"], json!(null));
    assert_eq!(
        page(&listing, &eve, &path).await["room"],
        json!(opened.room)
    );
    let mut screens = Vec::new();
    for (who, name) in [(&eve, "Eve"), (&fay, "Fay")].into_iter().chain(play) {
        let seat = goes_in(&listing, who, &path, name).await.unwrap();
        screens.push(server.enter(&seat).await);
    }
    // They come after those who play, though they were there first.
    let players = ["Sol", "Mo", "Ana", "Cai"];
    let lobby = lobby_with(&mut nia, &players, &["Eve", "Fay"]).await;
    let (eve_is, fay_is) = (
        number(&lobby, "standby", "Eve"),
        number(&lobby, "standby", "Fay"),
    );

    // Once it has started it's still shown to whoever stands by, and not to whoever only waited.
    server.sql(STARTED).await;
    assert_eq!(
        sees(&listing, &eve, &path).await,
        json!(["waiting", true, 2])
    );
    let (status, _) = server.get(&path, &gil).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Four are too few for the game, and whoever stands by doesn't count. Only Nia can change that.
    let stand_in = json!({ "stand-in": { "person": eve_is } });
    nia.say(&json!("start")).await;
    screens[2].say(&stand_in).await;
    screens[2].say(&json!({ "wish": { "simple": true } })).await;
    nia.say(&json!({ "lock": { "locked": true } })).await;
    nia.until("locked").await;
    lobby_with(&mut nia, &players, &["Eve", "Fay"]).await;
    nia.say(&stand_in).await;
    lobby_with(&mut nia, &["Sol", "Mo", "Ana", "Cai", "Eve"], &["Fay"]).await;

    // Fay isn't dealt in, and takes over from Mo, who leaves.
    nia.say(&json!("start")).await;
    for screen in screens.iter_mut().chain([&mut nia]) {
        screen.until("view").await;
    }
    let people = nia.until("waiting").await["people"].clone();
    assert_eq!(people.as_array().unwrap().len(), 1, "{people}");
    assert_eq!(people[0]["id"], fay_is);
    let mo = screens.remove(3);
    let replace = json!({ "replace": { "reference": 7, "person": fay_is, "seat": 1 } });
    drop(mo);
    // The server hears that Mo's gone a moment later.
    let outcome = loop {
        nia.say(&replace).await;
        let reply = loop {
            let message = nia.read().await.unwrap();
            if message["reply"]["reference"] == 7 {
                break message["reply"]["outcome"].clone();
            }
        };
        if reply["refused"]["reason"] != "still-here" {
            break reply;
        }
    };
    assert_eq!(outcome, "accepted");

    // Fay plays from then on, and so does Eve.
    let stands = "SELECT count(*) FROM room_people WHERE stands_by";
    let left: i64 = sqlx::query_scalar(stands)
        .fetch_one(&server.owner)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn someone_offered_a_seat_until_the_start_still_stands_by_after_it() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, sol, bo) = (&club.server, &listing.sol, &club.bo);
    let path = full(&listing, json!({})).await;
    stands_by(&listing, bo, &path, true).await;
    server
        .done(&format!("{path}/leave"), sol, Value::Null)
        .await;
    assert_eq!(sees(&listing, bo, &path).await, json!(["offered", true, 1]));
    server.sql(STARTED).await;
    let late = "UPDATE listing_seats SET offered_until = now() - interval '1 second'
                WHERE state = 'offered'";
    server.sql(late).await;
    move_waitlists(&server.state).await.unwrap();
    assert_eq!(sees(&listing, bo, &path).await, json!(["waiting", true, 1]));
}

#[tokio::test]
async fn whoever_stands_by_in_person_is_shown_the_address() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, ana, sol, bo, cai) = (&club.server, &club.ana, &listing.sol, &club.bo, &club.cai);
    let at = format!("/api/spaces/{}/listings", listing.adults().await);
    let says = json!({ "area": "Old Town", "seats": 2, "standby": 1, "late": true });
    let mut game = game_saying(3, "Upstairs", says);
    game["address"] = json!("12 Quiet Lane");
    let made = server.done(&at, ana, game).await;
    let path = format!("/api/listings/{}", made["id"].as_str().unwrap());
    for (who, name) in [(sol, "Sol"), (&club.mo, "Mo"), (bo, "Bo"), (cai, "Cai")] {
        takes(&listing, who, &path, name).await;
    }
    stands_by(&listing, bo, &path, true).await;
    let shown = page(&listing, bo, &path).await;
    assert_eq!(shown["address"], "12 Quiet Lane");
    assert_eq!(shown["says"]["late"], true);
    let shown = page(&listing, cai, &path).await;
    assert!(!shown.to_string().contains("Quiet Lane"), "{shown}");
}
