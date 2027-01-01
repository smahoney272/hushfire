//! What a listed game shows besides its words (ADR 0180): where it's streamed, for how long that says it's live and to
//! whom, and the games a space features.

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
use listed::{Listing, game, game_saying};
use serde_json::{Value, json};
use sqlx::AssertSqlSafe;

const CHANNEL: &str = "https://video.example.org/lantern";

fn streamed(at: &str) -> Value {
    game_saying(2, "Night of Ash", json!({ "stream": at }))
}

impl Listing {
    /// Ana lists a game in a space for adults, and this is where it is.
    async fn among_adults(&self, body: Value) -> String {
        let space = self.adults().await;
        let at = format!("/api/spaces/{space}/listings");
        let made = self.club.server.done(&at, &self.club.ana, body).await;
        format!("/api/listings/{}", made["id"].as_str().unwrap())
    }

    /// Every game started so many minutes ago.
    async fn started(&self, minutes: u16) {
        let sql = format!("UPDATE listings SET starts_at = now() - interval '{minutes} minutes'");
        let owner = &self.club.server.owner;
        sqlx::raw_sql(AssertSqlSafe(sql))
            .execute(owner)
            .await
            .unwrap();
    }

    /// What someone in the space sees coming up on its page, by title and whether it's featured.
    async fn coming(&self) -> Vec<(String, bool)> {
        let path = format!("/api/spaces/{}/coming", self.club.space);
        let (status, games) = self.club.server.get(&path, &self.club.bo).await;
        assert_eq!(status, StatusCode::OK, "{games}");
        let one = |game: &Value| {
            let title = game["title"].as_str().unwrap().to_owned();
            (title, game["featured"].as_bool().unwrap())
        };
        games.as_array().unwrap().iter().map(one).collect()
    }
}

#[tokio::test]
async fn a_game_can_say_where_its_streamed_among_adults() {
    let listing = Listing::new().await;
    let (server, club) = (&listing.club.server, &listing.club);
    // Someone under 18 could take a seat in this one.
    let no = listing
        .no(&club.nia, &listing.at(), streamed(CHANNEL))
        .await;
    assert_eq!(no, "no-streams");

    let path = listing.among_adults(streamed(CHANNEL)).await;
    let (_, page) = server.get(&path, &listing.sol).await;
    assert_eq!(page["says"]["stream"], CHANNEL);
    assert_eq!(page["stream_opens"], true);
    assert_eq!(page["live"], false);
    for bad in [
        "",
        "video.example.org",
        "http://video.example.org",
        "javascript:alert(1)",
    ] {
        assert_eq!(
            listing.no(&club.ana, &path, streamed(bad)).await,
            "bad-stream",
            "{bad}"
        );
    }

    server.done(&path, &club.ana, game()).await;
    let (_, page) = server.get(&path, &listing.sol).await;
    assert_eq!(page["says"]["stream"], Value::Null);
}

#[tokio::test]
async fn a_game_cant_start_to_be_streamed_once_someone_has_a_seat() {
    let listing = Listing::new().await;
    let (server, club) = (&listing.club.server, &listing.club);
    let path = listing.among_adults(game()).await;
    let seat = json!({ "called": "Sol", "note": "" });
    let (status, _) = server
        .post(&format!("{path}/seat"), &listing.sol, seat)
        .await;
    assert!(status.is_success());
    assert_eq!(
        listing.no(&club.ana, &path, streamed(CHANNEL)).await,
        "stream-set"
    );
}

#[tokio::test]
async fn a_streamed_game_is_live_for_as_long_as_it_was_to_last() {
    let listing = Listing::new().await;
    let (server, sol) = (&listing.club.server, &listing.sol);
    let path = listing.among_adults(streamed(CHANNEL)).await;
    assert!(listing.sees(sol, &path).await);
    // It's started, but nobody has opened its room.
    listing.started(10).await;
    assert!(!listing.sees(sol, &path).await);
    let (status, room) = server
        .post(
            &format!("{path}/room"),
            &listing.club.ana,
            json!({ "name": "Ana" }),
        )
        .await;
    assert!(status.is_success(), "{room}");
    assert!(listing.sees(sol, &path).await);
    let (_, page) = server.get(&path, sol).await;
    assert_eq!(page["live"], true);
    // Where it's played is still only for those who play.
    assert_eq!(page["room"], Value::Null);
    // It isn't one somebody could join.
    let soon = listing.found(&json!({ "when": "soon" })).await;
    assert_eq!(soon, [""; 0]);
    listing.started(91).await;
    assert!(!listing.sees(sol, &path).await);
}

#[tokio::test]
async fn a_space_features_a_few_games_and_they_come_first_on_its_page() {
    let listing = Listing::new().await;
    let (server, club) = (&listing.club.server, &listing.club);
    let mut paths = Vec::new();
    for (hours, title) in [(2, "First"), (3, "Second"), (4, "Third"), (5, "Fourth")] {
        paths.push(listing.made(game_saying(hours, title, json!({}))).await);
    }
    let on = json!({ "on": true });
    let feature = |at: usize| format!("{}/featured", paths[at]);
    // Whoever runs a game doesn't choose, and neither does someone who only came across it.
    for who in [&club.nia, &club.mo, &club.bo, &listing.sol] {
        let (status, _) = server.post(&feature(3), who, on.clone()).await;
        assert!(status.is_client_error());
        let (_, page) = server.get(&paths[3], who).await;
        assert_eq!(page["features"], false);
    }
    server.done(&feature(3), &club.ana, on.clone()).await;
    let (_, page) = server.get(&paths[3], &club.ana).await;
    assert_eq!(
        (&page["features"], &page["featured"]),
        (&json!(true), &json!(true))
    );
    let named = |games: &[(&str, bool)]| -> Vec<(String, bool)> {
        games
            .iter()
            .map(|(title, on)| ((*title).to_owned(), *on))
            .collect()
    };
    let expected = [
        ("Fourth", true),
        ("First", false),
        ("Second", false),
        ("Third", false),
    ];
    assert_eq!(listing.coming().await, named(&expected));
    // It moves nothing among everyone's.
    let found = listing.found(&json!({})).await;
    assert_eq!(found, ["First", "Second", "Third", "Fourth"]);

    server.done(&feature(1), &club.ana, on.clone()).await;
    server.done(&feature(2), &club.ana, on.clone()).await;
    assert_eq!(
        server.refused(&feature(0), &club.ana, on.clone()).await,
        "too-many-featured"
    );
    server
        .done(&feature(3), &club.ana, json!({ "on": false }))
        .await;
    server.done(&feature(0), &club.ana, on).await;

    // Its page is for the people in it.
    let coming = format!("/api/spaces/{}/coming", club.space);
    let (status, _) = server.get(&coming, &listing.sol).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
