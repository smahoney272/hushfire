//! Someone's own games (ADR 0151): when one is kept, who's shown it and whom it names, and getting out of it.

#![allow(clippy::unwrap_used, reason = "tests may panic on setup failures")]

#[path = "common/club.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod club;
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod common;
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

use club::{Club, club};
use hushfire_server::account::store::sweep;
use hushfire_server::tenant::TenantId;
use team::{ORIGIN, SignedIn, Table};

const GAMES: &str = "/api/account/games";
const NONE: [Value; 0] = [];

impl Club {
    async fn games(&self, who: &SignedIn) -> Value {
        let (status, body) = self.server.get(GAMES, who).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body
    }

    /// Whom someone's only game says they played with.
    async fn with(&self, who: &SignedIn) -> Vec<String> {
        let seen = self.games(who).await;
        let with = seen["games"][0]["with"].as_array().unwrap().iter();
        let name = |at: &Value| &seen["people"][usize::try_from(at.as_u64().unwrap()).unwrap()];
        let mut names: Vec<String> = with
            .map(|at| name(at).as_str().unwrap().to_owned())
            .collect();
        names.sort();
        names
    }

    async fn dee(&self) -> SignedIn {
        let dee = self.server.sign_up("dee").await;
        self.server.join(&dee, &self.link, "Dee").await;
        dee
    }

    /// A game played to its reveal, which the village wins.
    async fn played(&self, dee: &SignedIn) -> Table {
        let mut table = Box::pin(self.big_game(dee, None)).await;
        whole::play(&mut table).await;
        whole::reveal(&mut table).await;
        table
    }
}

#[tokio::test]
async fn a_game_is_kept_for_those_in_it_once_everything_in_it_is_shown() {
    let club = Box::pin(club()).await;
    let dee = club.dee().await;
    let empty = json!({ "keeps": true, "games": [], "people": [] });
    let mut table = Box::pin(club.big_game(&dee, None)).await;
    whole::play(&mut table).await;
    // It's over, but nobody has been shown who was who, and the Narrator could still go back.
    assert_eq!(club.games(&club.bo).await, empty);
    whole::reveal(&mut table).await;

    let seen = club.games(&club.bo).await;
    let game = &seen["games"][0];
    let expected = json!({
        "id": game["id"], "game": "werewolf", "pack": null, "modifiers": [], "setup": null, "players": 5,
        "narrated": true, "started_at": game["started_at"], "minutes": 0, "sides": ["village"], "drawn": false,
        "ended": { "role": "werewolf", "side": "werewolves", "won": false }, "with": game["with"], "recap": true,
    });
    assert_eq!(seen["games"], json!([expected]));
    assert_eq!(
        club.with(&club.bo).await,
        ["Ana", "Cai", "Dee", "Mo", "Nia"]
    );
    let cais = club.games(&club.cai).await["games"][0]["ended"].clone();
    assert_eq!(
        cais,
        json!({ "role": "seer", "side": "village", "won": true })
    );
    // Whoever ran it wasn't anything in it.
    let nias = club.games(&club.nia).await["games"][0].clone();
    assert_eq!(nias["ended"], Value::Null);
    // The id is each person's own, so two can't tell a game is the same one by it.
    assert_ne!(nias["id"], game["id"]);

    let undo = json!({ "act": { "reference": 9, "action": "undo" } });
    table.screens[0].does(&undo, 9).await;
    assert_eq!(club.games(&club.bo).await, empty);
    whole::ends(&mut table).await;
    whole::reveal(&mut table).await;
    assert_eq!(
        club.games(&club.bo).await["games"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let (_, data) = club.server.get("/api/account/data", &club.cai).await;
    assert_eq!(data["games"][0]["role"], "seer");
    assert_eq!(data["games"][0]["won"], true);
}

#[tokio::test]
async fn nobody_else_is_shown_someones_games() {
    let club = Box::pin(club()).await;
    let dee = club.dee().await;
    Box::pin(club.played(&dee)).await;
    let eve = club.server.sign_up("eve").await;
    // Not the instance's operator either.
    for who in [&eve, &club.op] {
        assert_eq!(club.games(who).await["games"], json!(NONE));
    }
    let out = club
        .server
        .request(Method::GET, GAMES, None, ORIGIN, Value::Null)
        .await;
    assert_eq!(out.0, StatusCode::UNAUTHORIZED);
    // Nor can anyone take someone else out of one.
    let bos = club.games(&club.bo).await["games"][0]["id"].clone();
    let leave = format!("{GAMES}/{}/leave", bos.as_str().unwrap());
    let refused = club.server.refused(&leave, &club.cai, json!({})).await;
    assert_eq!(refused, "not-found");
    assert_eq!(club.with(&club.cai).await.len(), 5);
}

#[tokio::test]
async fn it_names_only_people_who_would_be_named_to_them_anyway() {
    let club = Box::pin(club()).await;
    let server = &club.server;
    let dee = club.dee().await;
    Box::pin(club.played(&dee)).await;
    // Someone who's left is no longer somebody they know, and what they were in the game stays theirs.
    let left = format!("/api/spaces/{}/leave", club.space);
    server.done(&left, &dee, json!({})).await;
    assert_eq!(club.with(&club.bo).await, ["Ana", "Cai", "Mo", "Nia"]);
    assert_eq!(club.with(&dee).await, NONE);
    // Neither side of a block is shown the other.
    server
        .sql(
            "INSERT INTO blocks (tenant, blocker, blocked, known_as)
              SELECT a.tenant, a.account, b.account, 'Cai' FROM scope_members AS a
              JOIN scope_members AS b ON b.tenant = a.tenant AND b.scope = a.scope
              WHERE a.name = 'Bo' AND b.name = 'Cai'",
        )
        .await;
    assert_eq!(club.with(&club.bo).await, ["Ana", "Mo", "Nia"]);
    assert_eq!(club.with(&club.cai).await, ["Ana", "Mo", "Nia"]);
    // A friend is named wherever they are, as they're known.
    server
        .sql("INSERT INTO friends (tenant, account, friend, known_as, state)
              SELECT s.tenant, m.account, s.account, 'Dee from Leeds', 'friends' FROM past_seats AS s
              JOIN scope_members AS m ON m.tenant = s.tenant AND m.name = 'Bo'
              WHERE s.role = 'villager'")
        .await;
    assert_eq!(
        club.with(&club.bo).await,
        ["Ana", "Dee from Leeds", "Mo", "Nia"]
    );
}

#[tokio::test]
async fn someone_can_take_themself_out_of_one_or_all_of_them() {
    let club = Box::pin(club()).await;
    let server = &club.server;
    let dee = club.dee().await;
    let mut table = Box::pin(club.played(&dee)).await;
    let id = club.games(&club.mo).await["games"][0]["id"].clone();
    let leave = format!("{GAMES}/{}/leave", id.as_str().unwrap());
    server.done(&leave, &club.mo, json!({})).await;
    assert_eq!(
        server.refused(&leave, &club.mo, json!({})).await,
        "not-found"
    );
    let gone = json!({ "keeps": true, "games": [], "people": [] });
    assert_eq!(club.games(&club.mo).await, gone);

    server
        .done(GAMES, &club.cai, json!({ "keeps": false }))
        .await;
    let off = json!({ "keeps": false, "games": [], "people": [] });
    assert_eq!(club.games(&club.cai).await, off);
    // They're not named to those who still have it.
    assert_eq!(club.with(&club.bo).await, ["Ana", "Dee", "Nia"]);

    // Nor are later games kept for them, or games gone back to.
    let undo = json!({ "act": { "reference": 9, "action": "undo" } });
    table.screens[0].does(&undo, 9).await;
    whole::ends(&mut table).await;
    whole::reveal(&mut table).await;
    assert_eq!(club.games(&club.cai).await, off);
    // Turning it back on doesn't bring any back.
    server
        .done(GAMES, &club.cai, json!({ "keeps": true }))
        .await;
    assert_eq!(club.games(&club.cai).await, gone);
}

#[tokio::test]
async fn a_game_nobody_keeps_any_more_is_deleted() {
    let club = Box::pin(club()).await;
    let server = &club.server;
    let dee = club.dee().await;
    Box::pin(club.played(&dee)).await;
    let kept = async || {
        let games = "SELECT count(*) FROM past_games";
        let seats = "SELECT count(*) FROM past_seats";
        let count = async |sql: &'static str| -> i64 {
            sqlx::query_scalar(sql)
                .fetch_one(&server.owner)
                .await
                .unwrap()
        };
        (count(games).await, count(seats).await)
    };
    assert_eq!(kept().await, (1, 6));
    for who in [&club.nia, &club.bo, &club.cai, &club.mo, &club.ana] {
        server.done(GAMES, who, json!({ "keeps": false })).await;
    }
    // Dee still has it, and a Narrator's line says nothing once it's nobody's.
    assert_eq!(kept().await, (1, 5));
    server
        .sql(
            "UPDATE accounts SET deletion_due = now() WHERE id IN (SELECT account FROM past_seats)",
        )
        .await;
    sweep(&server.state.db, &TenantId::main()).await.unwrap();
    assert_eq!(kept().await, (0, 0));
}
