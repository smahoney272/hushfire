//! Thanking people after a game (ADR 0128): who can, when, what's kept, and who's shown it.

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
#[path = "common/whole.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod whole;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use listed::{Listing, game};
use team::{Screen, Server, SignedIn, person};
use whole::play;

fn seat(number: u16) -> Value {
    json!({ "seat": number })
}

impl Screen {
    /// Thanks someone, and returns why it wasn't kept, if it wasn't.
    async fn thank(&mut self, about: Value, kudos: &[&str]) -> Value {
        let thank = json!({ "reference": 4, "about": about, "kudos": kudos });
        self.heard.clear();
        self.say(&json!({ "thank": thank })).await;
        let answer = self.until("thanked").await;
        assert_eq!(answer["reference"], 4);
        answer["refused"].clone()
    }
}

async fn thanks(server: &Server, who: &SignedIn) -> Value {
    let (status, all) = server.get("/api/account/kudos", who).await;
    assert_eq!(status, StatusCode::OK, "{all}");
    all
}

fn count(kind: &str, count: u32) -> Value {
    json!({ "kind": kind, "count": count })
}

/// Everyone keeps to themselves that they're in a game.
const HIDDEN: &str = "INSERT INTO reach (tenant, account, messages, requests, status, friends)
    SELECT tenant, id, 'everyone', 'everyone', 'nobody', 'nobody' FROM accounts";

/// Ana and Cai are friends.
const FRIENDS: &str = "INSERT INTO friends (tenant, account, friend, known_as, state)
    SELECT a.tenant, a.account, b.account, 'A friend', 'friends' FROM account_methods AS a
    JOIN account_methods AS b ON b.tenant = a.tenant AND b.account <> a.account
    WHERE a.subject IN ('ana@example.org', 'cai@example.org') AND b.subject IN ('ana@example.org', 'cai@example.org')";

#[tokio::test]
async fn people_thank_each_other_once_a_game_is_over_and_count_once() {
    let server = Server::start().await;
    let mut table = server.playing().await;
    let mut accounts = Vec::new();
    // Nia runs it, and Ana, Bo and Cai play. The others are guests.
    for (at, name) in ["nia", "ana", "bo", "cai"].into_iter().enumerate() {
        let who = server.sign_up(name).await;
        let (status, _) = server.keep(&who, &table.seats[at]).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        accounts.push(who);
    }
    let [nia, ana, bo, _cai] = &accounts[..] else {
        panic!("four of them")
    };
    // Someone who came to watch until there's a seat.
    let gus = server.try_join(&table.seats[0].room, "Gus").await.unwrap();
    let mut gus = server.enter(&gus).await;
    assert_eq!(
        table.screens[1].thank(seat(1), &["welcoming"]).await,
        "not-now"
    );
    // Two friends in it can't talk past the game while it's played.
    server.sql(FRIENDS).await;
    let (_, page) = server.get("/api/friends", ana).await;
    let to = json!({ "friend": page["friends"][0]["id"] });
    let opened = server.done("/api/messages", ana, to).await;
    let send = format!("/api/messages/{}/send", opened["id"].as_str().unwrap());
    let words = json!({ "words": "Who are you?" });
    assert_eq!(server.refused(&send, ana, words.clone()).await, "in-game");
    // A friend sees that much, unless Cai would rather not.
    let sees = async || {
        let (_, page) = server.get("/api/friends", ana).await;
        page["friends"][0]["in_game"] == true
    };
    assert!(sees().await);
    server.sql(HIDDEN).await;
    assert!(!sees().await);
    server.sql("DELETE FROM reach").await;
    play(&mut table).await;
    server.done(&send, ana, words).await;
    assert!(!sees().await);

    // Those with an account can find each other afterwards, by the names they had there.
    let (_, page) = server.get("/api/friends", ana).await;
    let mut names: Vec<_> = page["played"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["name"])
        .collect();
    names.sort_by_key(ToString::to_string);
    assert_eq!(names, ["Cai", "Nia"]);

    let [narrator, by_ana, by_bo, by_cai, by_dee, _] = &mut table.screens[..] else {
        panic!("six of them")
    };
    let kept = Value::Null;
    let both = ["great-narrator", "welcoming"];
    assert_eq!(by_ana.thank(person(0), &both).await, kept);
    assert_eq!(by_ana.thank(person(0), &["welcoming"]).await, kept);
    assert_eq!(by_bo.thank(person(0), &["welcoming"]).await, kept);
    // Bo didn't run it.
    assert_eq!(narrator.thank(seat(1), &["great-narrator"]).await, kept);
    assert_eq!(by_ana.thank(seat(1), &["good-sport"]).await, kept);
    assert_eq!(
        thanks(&server, nia).await,
        json!([count("welcoming", 2), count("great-narrator", 1)])
    );
    assert_eq!(thanks(&server, bo).await, json!([count("good-sport", 1)]));
    assert_eq!(thanks(&server, ana).await, json!([]));
    // Nobody in the room is told, whoever they are.
    by_bo.settle().await;
    assert_eq!(by_bo.last("thanked").unwrap(), json!({ "reference": 4 }));
    by_cai.settle().await;
    assert_eq!(by_cai.last("thanked"), None);

    assert_eq!(
        by_ana.thank(seat(0), &["good-sport"]).await,
        "not-now",
        "herself"
    );
    assert_eq!(by_ana.thank(seat(3), &["good-sport"]).await, "no-account");
    assert_eq!(by_dee.thank(seat(0), &["good-sport"]).await, "guest");
    assert_eq!(by_ana.thank(person(6), &["good-sport"]).await, "not-now");
    assert_eq!(gus.thank(seat(0), &["good-sport"]).await, "not-now");

    // A block takes away what's between them, and lets nothing new through, without a word.
    let block = json!({ "reference": 9, "about": person(0) });
    by_bo.say(&json!({ "block": block })).await;
    by_bo.until("blocked").await;
    let left = json!([count("great-narrator", 1), count("welcoming", 1)]);
    assert_eq!(thanks(&server, nia).await, left);
    assert_eq!(by_bo.thank(person(0), &["welcoming"]).await, kept);
    assert_eq!(narrator.thank(seat(1), &["welcoming"]).await, kept);
    assert_eq!(thanks(&server, nia).await, left);
    assert_eq!(thanks(&server, bo).await, json!([count("good-sport", 1)]));

    let (status, _) = server
        .stranger(Method::GET, "/api/account/kudos", Value::Null)
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_listing_says_roughly_what_whoever_runs_it_was_thanked_for() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = listing.made(game()).await;
    club.server
        .sql(
            "INSERT INTO kudos (tenant, given_to, given_by, kind)
             SELECT t.tenant, t.account, m.account, 'great-narrator' FROM account_methods AS m
             JOIN account_methods AS t ON t.tenant = m.tenant AND t.subject = 'nia@example.org'
             WHERE m.subject IN ('sol@example.org', 'bo@example.org', 'mo@example.org', 'cai@example.org');
             INSERT INTO kudos (tenant, given_to, given_by, kind)
             SELECT t.tenant, t.account, m.account, 'welcoming' FROM account_methods AS m
             JOIN account_methods AS t ON t.tenant = m.tenant AND t.subject = 'nia@example.org'
             WHERE m.subject IN ('sol@example.org', 'bo@example.org')",
        )
        .await;
    // Four, and two, which is too few to say.
    let (_, page) = club.server.get(&path, &listing.sol).await;
    assert_eq!(page["kudos"], json!([count("great-narrator", 3)]));

    // Unless they'd rather it didn't.
    let shows =
        json!({ "games": true, "hidden": [], "kudos": false, "describes": null, "record": false });
    club.server
        .done("/api/account/shown", &club.nia, shows)
        .await;
    let (_, page) = club.server.get(&path, &listing.sol).await;
    assert_eq!(page["kudos"], json!([]));
    let (_, own) = club.server.get("/api/account/kudos", &club.nia).await;
    assert_eq!(own.as_array().unwrap().len(), 2);
}
