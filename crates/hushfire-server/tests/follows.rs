//! Following whoever runs games and spaces, and hearing of new games (ADR 0133): who's told of which, and that nobody
//! learns who follows them or that someone has two names.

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

use listed::{Listing, game_saying};
use team::SignedIn;

async fn follows(listing: &Listing, who: &SignedIn, path: &str, what: &str, on: bool) {
    let body = json!({ "what": what, "on": on });
    let server = &listing.club.server;
    server.done(&format!("{path}/follow"), who, body).await;
}

/// Three minutes later, what's new to someone: what kind, and which game.
async fn hears(listing: &Listing, who: &SignedIn) -> Vec<Value> {
    let server = &listing.club.server;
    let later = "UPDATE listings SET made_at = made_at - interval '3 minutes';
                 UPDATE follows SET since = since - interval '3 minutes'";
    server.sql(later).await;
    move_waitlists(&server.state).await.unwrap();
    let (_, all) = server.get("/api/news", who).await;
    let all = all.as_array().unwrap().iter();
    let all: Vec<_> = all.filter(|one| one["seen"] == false).collect();
    let ids: Vec<_> = all.iter().map(|one| &one["id"]).collect();
    server
        .done("/api/news/seen", who, json!({ "ids": ids }))
        .await;
    let one = |one: &&Value| json!([one["kind"], one["game"]["says"]["title"]]);
    all.iter().map(one).collect()
}

/// Whom someone follows, as they're told it.
async fn list(listing: &Listing, who: &SignedIn) -> Vec<Value> {
    let (_, all) = listing.club.server.get("/api/follows", who).await;
    all.as_array().unwrap().clone()
}

const NOBODY: [Value; 0] = [];

#[tokio::test]
async fn followers_hear_of_a_persons_games_or_a_spaces_and_nobody_else_does() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, sol, bo) = (&club.server, &listing.sol, &club.bo);
    let first = listing.made(game_saying(48, "Embers", json!({}))).await;
    follows(&listing, sol, &first, "person", true).await;
    follows(&listing, bo, &first, "space", true).await;
    let (_, page) = server.get(&first, sol).await;
    assert_eq!(page["follows"], json!(["person"]));
    // It was there when they followed.
    for who in [sol, bo] {
        assert_eq!(hears(&listing, who).await, NOBODY);
    }
    listing.made(game_saying(50, "Ash", json!({}))).await;
    // Ana runs one there too.
    let anas = game_saying(51, "Flint", json!({}));
    server.done(&listing.at(), &club.ana, anas).await;
    let (ash, flint) = (json!(["listed", "Ash"]), json!(["listed", "Flint"]));
    assert_eq!(hears(&listing, sol).await, std::slice::from_ref(&ash));
    assert_eq!(hears(&listing, bo).await, [flint, ash]);
    for who in [&club.nia, &club.ana, &club.mo] {
        assert_eq!(hears(&listing, who).await, NOBODY);
    }

    // Each is told once, and stops when they do.
    follows(&listing, sol, &first, "person", false).await;
    listing.made(game_saying(52, "Tinder", json!({}))).await;
    assert_eq!(hears(&listing, sol).await, NOBODY);
    assert_eq!(hears(&listing, bo).await, [json!(["listed", "Tinder"])]);
}

#[tokio::test]
async fn following_someone_in_one_space_says_nothing_of_another() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, ana, sol) = (&club.server, &club.ana, &listing.sol);
    let other = listing.adults().await;
    let first = server
        .done(&listing.at(), ana, game_saying(48, "Embers", json!({})))
        .await;
    let first = format!("/api/listings/{}", first["id"].as_str().unwrap());
    follows(&listing, sol, &first, "person", true).await;
    let at = format!("/api/spaces/{other}/listings");
    server
        .done(&at, ana, game_saying(49, "Cinder", json!({})))
        .await;
    assert_eq!(hears(&listing, sol).await, NOBODY);
    let all = list(&listing, sol).await;
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(
        json!([all[0]["space"], all[0]["person"]]),
        json!(["Night Owls", "Ana"])
    );
}

#[tokio::test]
async fn whom_they_follow_is_theirs_alone_and_a_block_ends_it() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, nia, sol) = (&club.server, &club.nia, &listing.sol);
    let path = listing.made(game_saying(48, "Embers", json!({}))).await;
    assert_eq!(
        listing
            .no(
                nia,
                &format!("{path}/follow"),
                json!({ "what": "person", "on": true })
            )
            .await,
        "not-found"
    );
    for what in ["person", "space"] {
        follows(&listing, sol, &path, what, true).await;
        follows(&listing, sol, &path, what, true).await;
    }
    let theirs = list(&listing, sol).await;
    assert_eq!(theirs.len(), 2);
    let (_, page) = server.get(&path, nia).await;
    assert_eq!(page["follows"], json!([]));
    let id = theirs[0]["id"].as_str().unwrap();
    let remove = format!("/api/follows/{id}/remove");
    assert_eq!(listing.no(nia, &remove, Value::Null).await, "not-found");
    assert_eq!(list(&listing, sol).await.len(), 2);

    let block = "INSERT INTO blocks (tenant, blocker, blocked, known_as)
               SELECT o.tenant, o.account, t.account, 'Someone' FROM account_methods AS o
               JOIN account_methods AS t ON t.tenant = o.tenant
               WHERE o.subject = 'nia@example.org' AND t.subject = 'sol@example.org'";
    server.sql(block).await;
    // They aren't told of it: only that the space's games are still followed.
    let left = list(&listing, sol).await;
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0]["person"], Value::Null);
    listing.made(game_saying(50, "Ash", json!({}))).await;
    assert_eq!(hears(&listing, sol).await, NOBODY);
    let id = left[0]["id"].as_str().unwrap();
    server
        .done(&format!("/api/follows/{id}/remove"), sol, Value::Null)
        .await;
    assert_eq!(list(&listing, sol).await, NOBODY);
}

#[tokio::test]
async fn a_saved_search_tells_of_new_games_that_fit_if_its_asked_to() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, sol, bo) = (&club.server, &listing.sol, &club.bo);
    for who in [sol, bo] {
        let body = json!({ "name": "Ash", "wanted": { "words": "ash" }, "utc_offset": 0 });
        server.done("/api/searches", who, body).await;
    }
    let (_, all) = server.get("/api/searches", sol).await;
    assert_eq!(all[0]["tells"], false);
    let at = format!("/api/searches/{}/tells", all[0]["id"].as_str().unwrap());
    assert_eq!(
        listing.no(bo, &at, json!({ "on": true })).await,
        "not-found"
    );
    server.done(&at, sol, json!({ "on": true })).await;
    assert_eq!(server.get("/api/searches", sol).await.1[0]["tells"], true);

    listing.made(game_saying(48, "Embers", json!({}))).await;
    listing
        .made(game_saying(49, "Night of Ash", json!({})))
        .await;
    // One only for those who are invited isn't theirs to find.
    listing
        .made(game_saying(
            50,
            "Ash in secret",
            json!({ "taking": "invited" }),
        ))
        .await;
    assert_eq!(
        hears(&listing, sol).await,
        [json!(["found", "Night of Ash"])]
    );
    assert_eq!(hears(&listing, bo).await, NOBODY);
    // A game that's both is said once.
    let path = listing.made(game_saying(51, "Flint", json!({}))).await;
    follows(&listing, sol, &path, "space", true).await;
    listing.made(game_saying(52, "Ash again", json!({}))).await;
    assert_eq!(hears(&listing, sol).await, [json!(["listed", "Ash again"])]);
}

#[tokio::test]
async fn someone_can_follow_only_so_much() {
    let listing = Listing::new().await;
    let sol = &listing.sol;
    let path = listing.made(game_saying(48, "Embers", json!({}))).await;
    let forty_nine = "WITH made AS (INSERT INTO scopes (tenant, id, kind, name)
             SELECT tenant, gen_random_uuid(), 'space', 'Club' FROM account_methods, generate_series(1, 49)
             WHERE subject = 'sol@example.org' RETURNING tenant, id)
         INSERT INTO follows (tenant, account, space)
         SELECT m.tenant, a.account, m.id FROM made AS m JOIN account_methods AS a ON a.tenant = m.tenant
         WHERE a.subject = 'sol@example.org'";
    listing.club.server.sql(forty_nine).await;
    follows(&listing, sol, &path, "person", true).await;
    let more = json!({ "what": "space", "on": true });
    let refused = listing.no(sol, &format!("{path}/follow"), more).await;
    assert_eq!(refused, "too-many-follows");
}
