//! Inviting people to a listed game (ADR 0116): who can be invited, what an invitation gives them, and who's told of any of
//! it.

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
use serde_json::{Value, json};

use listed::{Listing, game_saying};
use team::SignedIn;

/// A game of Nia's that takes players some way.
async fn game(listing: &Listing, taking: &str) -> String {
    let says = json!({ "taking": taking, "seats": 2 });
    listing.made(game_saying(8, "By firelight", says)).await
}

/// The game's link and who could be invited, as Nia sees them.
async fn invitations(listing: &Listing, path: &str) -> Value {
    let club = &listing.club;
    let (status, all) = club
        .server
        .get(&format!("{path}/invitations"), &club.nia)
        .await;
    assert_eq!(status, StatusCode::OK, "{all}");
    all
}

/// The names of those who could be invited.
async fn people(listing: &Listing, path: &str) -> Vec<String> {
    let all = invitations(listing, path).await;
    let name = |one: &Value| one["name"].as_str().unwrap().to_owned();
    all["people"].as_array().unwrap().iter().map(name).collect()
}

/// Nia invites someone by what they're called in the space.
async fn invites(listing: &Listing, path: &str, name: &str) -> (StatusCode, Value) {
    let club = &listing.club;
    let all = invitations(listing, path).await;
    let found = all["people"].as_array().unwrap().iter();
    let member = found
        .clone()
        .find(|one| one["name"] == name)
        .unwrap_or_else(|| panic!("{name} isn't in {all}"));
    let body = json!({ "member": member["id"] });
    club.server
        .post(&format!("{path}/invite"), &club.nia, body)
        .await
}

/// Nia makes a new link, and this is where someone who follows it asks.
async fn link(listing: &Listing, path: &str) -> String {
    let (server, nia) = (&listing.club.server, &listing.club.nia);
    let open = json!({ "open": true });
    server.done(&format!("{path}/link"), nia, open).await;
    let secret = invitations(listing, path).await["invite"].clone();
    format!("{path}/invited/{}", secret.as_str().unwrap())
}

async fn takes(listing: &Listing, who: &SignedIn, path: &str, called: &str) -> Value {
    let body = json!({ "called": called, "note": "" });
    let server = &listing.club.server;
    server.done(&format!("{path}/seat"), who, body).await["seat"].clone()
}

/// What became of someone's seat.
async fn seat(listing: &Listing, who: &SignedIn, path: &str) -> Value {
    let (status, page) = listing.club.server.get(path, who).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    page["seat"].clone()
}

#[tokio::test]
async fn only_those_invited_see_a_game_thats_for_them_alone() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, sol, bo, cai) = (&club.server, &listing.sol, &club.bo, &club.cai);
    let path = game(&listing, "invited").await;
    for who in [sol, bo, cai, &club.ana, &club.mo] {
        assert!(!listing.sees(who, &path).await);
        let body = json!({ "called": "Me", "note": "" });
        let take = format!("{path}/seat");
        assert_eq!(listing.no(who, &take, body).await, "not-found");
    }
    assert!(listing.sees(&club.nia, &path).await);

    assert_eq!(
        invites(&listing, &path, "Bo").await.0,
        StatusCode::NO_CONTENT
    );
    assert!(listing.sees(bo, &path).await);
    assert!(!listing.sees(cai, &path).await);
    let (_, games) = server.get("/api/seats", bo).await;
    assert_eq!(games[0]["seat"], "invited");
    // Being invited isn't having a seat.
    assert_eq!(games[0]["free"], 2);
    assert_eq!(takes(&listing, bo, &path, "Bo").await, "playing");
    // Someone from outside the space comes by the link.
    let follow = link(&listing, &path).await;
    server.done(&follow, sol, json!({})).await;
    assert!(listing.sees(sol, &path).await);
    assert_eq!(takes(&listing, sol, &path, "Sol").await, "playing");
}

#[tokio::test]
async fn someone_invited_has_a_seat_at_once_where_others_ask() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, bo, cai) = (&club.server, &club.bo, &club.cai);
    let path = game(&listing, "request").await;
    invites(&listing, &path, "Bo").await;
    let (_, page) = server.get(&path, bo).await;
    assert_eq!(
        (&page["seat"], &page["way"]),
        (&json!("invited"), &json!("instant"))
    );
    assert_eq!(takes(&listing, bo, &path, "Bo").await, "playing");
    assert_eq!(takes(&listing, cai, &path, "Cai").await, "asked");
    // Nobody's asked twice, or once they've asked themself.
    let mut left = people(&listing, &path).await;
    left.retain(|name| ["Nia", "Bo", "Cai"].contains(&name.as_str()));
    assert_eq!(left, [""; 0]);
}

#[tokio::test]
async fn an_invitation_can_be_turned_down_or_taken_back() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, bo, cai) = (&club.server, &club.bo, &club.cai);
    let path = game(&listing, "invited").await;
    let ids = invitations(&listing, &path).await;
    for name in ["Bo", "Cai"] {
        invites(&listing, &path, name).await;
    }
    let seats = format!("{path}/seats");
    let (_, all) = server.get(&seats, &club.nia).await;
    let called: Vec<_> = all.as_array().unwrap().iter().collect();
    assert_eq!(called.len(), 2);
    assert!(called.iter().all(|seat| seat["state"] == "invited"));

    server.done(&format!("{path}/leave"), bo, Value::Null).await;
    assert!(!listing.sees(bo, &path).await);
    // They aren't asked again, however they're named.
    let all_people = ids["people"].as_array().unwrap().iter();
    let bo_is = all_people.clone().find(|one| one["name"] == "Bo").unwrap()["id"].clone();
    let again = json!({ "member": bo_is });
    let invite = format!("{path}/invite");
    assert_eq!(listing.no(&club.nia, &invite, again).await, "already-asked");

    // Cai never asked, so taking it back leaves nothing.
    let (_, all) = server.get(&seats, &club.nia).await;
    assert_eq!(all.as_array().unwrap().len(), 1);
    let back = format!("{seats}/{}/refuse", all[0]["id"].as_str().unwrap());
    server.done(&back, &club.nia, Value::Null).await;
    assert!(!listing.sees(cai, &path).await);
    assert!(people(&listing, &path).await.contains(&"Cai".to_owned()));
}

#[tokio::test]
async fn a_link_works_until_its_replaced_and_doesnt_undo_a_refusal() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, sol, bo) = (&club.server, &listing.sol, &club.bo);
    let path = game(&listing, "request").await;
    let old = link(&listing, &path).await;
    let new = link(&listing, &path).await;
    assert_ne!(old, new);
    assert_eq!(listing.no(sol, &old, json!({})).await, "not-found");
    // Its secret is for one game alone, and has to be one.
    let other = game(&listing, "invited").await;
    let secret = new.rsplit('/').next().unwrap();
    for wrong in [
        format!("{other}/invited/{secret}"),
        format!("{path}/invited/x"),
    ] {
        assert_eq!(listing.no(sol, &wrong, json!({})).await, "not-found");
    }

    server.done(&new, sol, json!({})).await;
    // Nia's told of those who followed it once they take a seat.
    let seats = format!("{path}/seats");
    assert_eq!(server.get(&seats, &club.nia).await.1, json!([]));
    assert_eq!(takes(&listing, sol, &path, "Sol").await, "playing");
    let (_, all) = server.get(&seats, &club.nia).await;
    let refuse = format!("{seats}/{}/refuse", all[0]["id"].as_str().unwrap());
    server.done(&refuse, &club.nia, Value::Null).await;
    server.done(&new, sol, json!({})).await;
    assert_eq!(seat(&listing, sol, &path).await, "refused");

    let stop = json!({ "open": false });
    server.done(&format!("{path}/link"), &club.nia, stop).await;
    assert_eq!(listing.no(bo, &new, json!({})).await, "not-found");
}

#[tokio::test]
async fn neither_an_invitation_nor_a_link_gets_past_the_rules_or_says_so() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, bo) = (&club.server, &club.bo);
    let path = game(&listing, "invited").await;
    let follow = link(&listing, &path).await;
    // Bo wants nothing to do with Nia, who hasn't been told.
    let block = "INSERT INTO blocks (tenant, blocker, blocked, known_as)
               SELECT o.tenant, o.account, t.account, 'Someone' FROM account_methods AS o
               JOIN account_methods AS t ON t.tenant = o.tenant
               WHERE o.subject = 'bo@example.org' AND t.subject = 'nia@example.org'";
    server.sql(block).await;
    let answer = invites(&listing, &path, "Bo").await;
    assert_eq!(answer, invites(&listing, &path, "Cai").await);
    assert!(!listing.sees(bo, &path).await);
    assert_eq!(listing.no(bo, &follow, json!({})).await, "not-found");
    let (_, all) = server.get(&format!("{path}/seats"), &club.nia).await;
    let states: Vec<_> = all.as_array().unwrap().iter().collect();
    assert_eq!(states.len(), 2, "that one had gone would say why");
}

#[tokio::test]
async fn only_whoever_runs_the_game_can_invite_or_sees_the_link() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = game(&listing, "instant").await;
    let follow = link(&listing, &path).await;
    let secret = follow.rsplit('/').next().unwrap();
    let ends = [
        (
            "invite",
            json!({ "member": "0198c0de-0000-7000-8000-000000000000" }),
        ),
        ("link", json!({ "open": true })),
    ];
    for who in [&listing.sol, &club.bo, &club.ana, &club.mo] {
        let (status, _) = club.server.get(&format!("{path}/invitations"), who).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        for (end, body) in &ends {
            let no = listing
                .no(who, &format!("{path}/{end}"), body.clone())
                .await;
            assert_eq!(no, "not-found");
        }
        let (_, page) = club.server.get(&path, who).await;
        assert!(!page.to_string().contains(secret), "{page}");
    }
    for (method, end) in [
        (Method::GET, "invitations"),
        (Method::POST, "invite"),
        (Method::POST, "link"),
        (Method::POST, "invited/x"),
    ] {
        let path = format!("{path}/{end}");
        let (status, _) = club.server.stranger(method, &path, json!({})).await;
        assert!(status.is_client_error(), "{end}: {status}");
    }
}
