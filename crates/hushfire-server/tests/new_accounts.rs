//! What people new to listed games can do, and the Narrators a space trusts (ADR 0129).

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
use hushfire_server::{db, listings};
use serde_json::{Value, json};

use listed::{Listing, game, game_saying};
use team::SignedIn;

const TRUSTED: &str = "trusted-narrator";

async fn lists(listing: &Listing, who: &SignedIn) -> Result<Value, String> {
    let server = &listing.club.server;
    let (status, made) = server.post(&listing.at(), who, game()).await;
    if status == StatusCode::CREATED {
        Ok(made["id"].clone())
    } else {
        Err(made["reason"].as_str().unwrap().to_owned())
    }
}

async fn sweep(listing: &Listing) {
    let state = &listing.club.server.state;
    let mut tx = db::begin(&state.db, &state.tenant.id).await.unwrap();
    listings::sweep(&mut tx, &state.tenant.id).await.unwrap();
    tx.commit().await.unwrap();
}

#[tokio::test]
async fn someone_new_lists_two_games_until_the_space_trusts_them_or_theyve_played_a_few() {
    let listing = Listing::new().await;
    let club = &listing.club;
    club.role("Bo", "narrator", true).await;
    club.role("Cai", "narrator", true).await;
    for who in [&club.bo, &club.cai] {
        for _ in 0..2 {
            lists(&listing, who).await.unwrap();
        }
        assert_eq!(lists(&listing, who).await.unwrap_err(), "new-to-listing");
    }
    club.role("Bo", TRUSTED, true).await;
    listing.played("cai").await;
    for who in [&club.bo, &club.cai] {
        for _ in 0..8 {
            lists(&listing, who).await.unwrap();
        }
        assert_eq!(lists(&listing, who).await.unwrap_err(), "too-many-listings");
    }
}

#[tokio::test]
async fn someone_new_has_a_seat_in_three_games_until_theyve_played_a_few() {
    let listing = Listing::new().await;
    let server = &listing.club.server;
    let sol = &listing.sol;
    let body = json!({ "called": "Sol", "note": "" });
    let mut seats = Vec::new();
    for hours in 2..6 {
        let path = listing.made(game_saying(hours, "Many", json!({}))).await;
        seats.push(format!("{path}/seat"));
    }
    for seat in &seats[..3] {
        let (status, _) = server.post(seat, sol, body.clone()).await;
        assert_eq!(status, StatusCode::CREATED);
    }
    assert_eq!(
        listing.no(sol, &seats[3], body.clone()).await,
        "new-to-seats"
    );
    listing.played("sol").await;
    let (status, _) = server.post(&seats[3], sol, body).await;
    assert_eq!(status, StatusCode::CREATED);
}

#[tokio::test]
async fn whoever_runs_a_space_trusts_a_narrator_and_listings_say_so() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let server = &club.server;
    let path = listing.made(game()).await;
    let trusted = async || server.get(&path, &listing.sol).await.1["trusted"].clone();
    assert_eq!(trusted().await, false);

    // Not a Narrator or a moderator, and nobody says it of themself.
    let view = server.space(&club.ana, &club.space).await;
    let give =
        |name: &str| json!({ "member": spaces::id_of(&view, name), "role": TRUSTED, "has": true });
    let roles = format!("/api/spaces/{}/roles", club.space);
    for (who, whom) in [(&club.nia, "Bo"), (&club.mo, "Nia"), (&club.ana, "Ana")] {
        assert_eq!(listing.no(who, &roles, give(whom)).await, "not-allowed");
    }
    // Nor a group of the space.
    let group = club.group().await;
    let (_, view) = server.get(&format!("/api/groups/{group}"), &club.ana).await;
    assert!(!view["gives"].as_array().unwrap().contains(&json!(TRUSTED)));
    let give = json!({ "member": spaces::id_of(&view, "Nia"), "role": TRUSTED, "has": true });
    let roles = format!("/api/groups/{group}/roles");
    assert_eq!(listing.no(&club.ana, &roles, give).await, "not-allowed");
    assert_eq!(trusted().await, false);

    club.role("Nia", TRUSTED, true).await;
    assert_eq!(trusted().await, true);
    // It lets them run games by itself.
    club.role("Nia", "narrator", false).await;
    assert_eq!(trusted().await, true);
    club.role("Nia", TRUSTED, false).await;
    assert!(!listing.sees(&listing.sol, &path).await);
}

#[tokio::test]
async fn running_a_game_in_person_counts_if_anyone_came() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let server = &club.server;
    let space = listing.adults().await;
    let at = format!("/api/spaces/{space}/listings");
    for title in ["Round the fire", "Empty table"] {
        let game = game_saying(48, title, json!({ "area": "North Leeds" }));
        let made = server.done(&at, &club.ana, game).await;
        if title == "Round the fire" {
            let seat = format!("/api/listings/{}/seat", made["id"].as_str().unwrap());
            server
                .done(&seat, &listing.sol, json!({ "called": "Sol", "note": "" }))
                .await;
        }
    }
    server
        .sql("UPDATE listings SET starts_at = now() - interval '25 hours'")
        .await;
    sweep(&listing).await;
    let (_, record) = server.get("/api/record", &club.ana).await;
    let games = record["games"].as_array().unwrap();
    assert_eq!(games.len(), 1, "{record}");
    assert_eq!(games[0]["became"], "came");
}
