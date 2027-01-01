//! What a space's games add up to (ADR 0154): what's counted, and who's shown it.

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

use axum::http::StatusCode;
use serde_json::{Value, json};

use club::{Club, club};
use team::SignedIn;

impl Club {
    async fn stats(&self, who: &SignedIn) -> (StatusCode, Value) {
        let path = format!("/api/spaces/{}/stats", self.space);
        self.server.get(&path, who).await
    }
}

#[tokio::test]
async fn whoever_moderates_a_space_sees_what_its_games_add_up_to() {
    let club = Box::pin(club()).await;
    let server = &club.server;
    let dee = server.sign_up("dee").await;
    server.join(&dee, &club.link, "Dee").await;
    let (_, none) = club.stats(&club.ana).await;
    assert_eq!(none["weeks"], json!(vec![0; 12]));
    assert_eq!(none["games"], json!([]));

    let mut table = Box::pin(club.big_game(&dee, None)).await;
    whole::play(&mut table).await;
    whole::reveal(&mut table).await;
    whole::settle(&mut table).await;
    // One from three weeks ago in one of its groups, and one too long ago to count.
    server.sql("
        INSERT INTO scopes (tenant, id, kind, parent, name)
        SELECT tenant, '00000000-0000-0000-0000-0000000000aa', 'group', id, 'Quiet table' FROM scopes WHERE name = 'Night Owls';
        INSERT INTO past_games (tenant, room, number, game, modifiers, setup, players, narrated, sides, drawn, started_at, ended_at, scope)
        SELECT tenant, 'old', n, 'low-tide', '{}', 'Slack water', 5, false, '{}', false, at, at, '00000000-0000-0000-0000-0000000000aa'
        FROM past_games, (VALUES (1, now() - interval '15 days'), (2, now() - interval '100 days')) AS old (n, at)")
        .await;
    for who in [&club.ana, &club.mo] {
        let (answer, stats) = club.stats(who).await;
        assert_eq!(answer, StatusCode::OK, "{stats}");
        assert_eq!(stats["weeks"], json!([1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
        let games = json!([
            { "game": "low-tide", "pack": null, "setup": "Slack water", "games": 1 },
            { "game": "werewolf", "pack": null, "setup": null, "games": 1 },
        ]);
        assert_eq!(stats["games"], games);
        assert_eq!(
            (&stats["members"], &stats["joined"]),
            (&json!(6), &json!(6))
        );
        assert_eq!(stats["active"], 6);
        assert_eq!(stats["turnout"], Value::Null);
        // It names nobody.
        let said = stats.to_string();
        for name in ["Ana", "Mo", "Nia", "Bo", "Cai", "Dee"] {
            assert!(!said.contains(name), "{said}");
        }
    }

    // Two people keep their games to themselves, which leaves too few to count.
    let keeps = json!({ "keeps": false });
    for who in [&club.bo, &club.cai] {
        server.done("/api/account/games", who, keeps.clone()).await;
    }
    assert_eq!(club.stats(&club.ana).await.1["active"], Value::Null);
}

#[tokio::test]
async fn nobody_else_sees_it_and_how_many_came_is_said_only_of_enough_seats() {
    let club = Box::pin(club()).await;
    let sol = club.server.sign_up("sol").await;
    for who in [&club.nia, &club.bo] {
        let (status, _) = club.stats(who).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    // Nor is the instance's team shown it for running the instance.
    for who in [&sol, &club.op] {
        let (status, _) = club.stats(who).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
    let turnout = "INSERT INTO turnouts (tenant, listing, scope, starts_at, came, gave_up, absent)
        SELECT tenant, gen_random_uuid(), id, now() - interval '3 days', 2, 1, 1 FROM scopes WHERE name = 'Night Owls'";
    club.server.sql(turnout).await;
    assert_eq!(club.stats(&club.mo).await.1["turnout"], Value::Null);
    club.server.sql(turnout).await;
    let said = json!({ "came": 4, "gave_up": 2, "absent": 2 });
    assert_eq!(club.stats(&club.mo).await.1["turnout"], said);
}
