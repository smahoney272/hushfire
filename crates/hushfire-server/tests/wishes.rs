//! What players would rather be dealt, chosen in the lobby
//! ([ADR 0082](../../../docs/adr/0082-preferences-in-the-deal.md)). Docker must be running.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

#[path = "common/team.rs"]
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod team;

use std::time::Duration;

use hushfire_server::room::protocol::Admission;
use serde_json::{Value, json};

use team::{Screen, Server};

/// A room with a Narrator and five players, each on their own screen. The Narrator is first.
async fn lobby(server: &Server) -> (Vec<Admission>, Vec<Screen>) {
    let mut seats = vec![server.open("Nia").await];
    for name in ["Ana", "Ben", "Cai", "Dee", "Eli"] {
        let room = seats[0].room.clone();
        seats.push(server.try_join(&room, name).await.unwrap());
    }
    let mut screens = Vec::new();
    for seat in &seats {
        screens.push(server.enter(seat).await);
    }
    (seats, screens)
}

const CAI: usize = 3;

/// Everything there is to avoid, so whatever Cai is dealt goes against it.
fn anything() -> Value {
    json!({ "simple": true, "avoids": ["village", "werewolves"] })
}

/// Whatever a screen has been sent that says someone has a wish.
fn heard_of_it(screen: &Screen) -> Vec<&Value> {
    let tells = |m: &&Value| {
        let text = m.to_string();
        text.contains("avoids") || text.contains("unwished")
    };
    screen.heard.iter().filter(tells).collect()
}

#[tokio::test]
async fn only_the_player_and_then_the_narrator_are_told_what_a_player_would_rather() {
    let server = Server::start_timed(|t| t.idle = Duration::from_millis(50)).await;
    let (seats, mut screens) = Box::pin(lobby(&server)).await;
    screens[CAI].settle().await;
    assert_eq!(screens[CAI].last("lobby").unwrap()["wish"], json!({}));
    screens[CAI].say(&json!({ "wish": anything() })).await;
    // A team this game doesn't have is refused, and what they chose before stays.
    let unknown = json!({ "wish": { "avoids": ["mafia"] } });
    screens[CAI].say(&unknown).await;
    // The Narrator isn't dealt anything, so has nothing to choose.
    screens[0].say(&json!({ "wish": { "simple": true } })).await;
    for (at, screen) in screens.iter_mut().enumerate() {
        screen.settle().await;
        if at != CAI {
            assert_eq!(heard_of_it(screen), [] as [&Value; 0], "{at}");
        }
    }
    assert_eq!(screens[CAI].last("lobby").unwrap()["wish"], anything());
    assert_eq!(screens[0].last("lobby").unwrap().get("wish"), None);

    // It's kept while nobody is there.
    screens.clear();
    while server.state.rooms.open_rooms() > 0 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    for seat in &seats {
        screens.push(server.enter(seat).await);
    }
    assert_eq!(screens[CAI].until("lobby").await["wish"], anything());

    // The Narrator hears of it when a deal goes against it, and none of the players do.
    screens[0].say(&json!("start")).await;
    screens[0].until("view").await;
    let answer = json!({ "prompt": "deal-roles", "answer": "acknowledge" });
    let deal = json!({ "answer": { "reference": 7, "answer": answer } });
    screens[0].say(&deal).await;
    assert_eq!(screens[0].until("reply").await["outcome"], "accepted");
    // Too late to choose now.
    screens[CAI].say(&json!({ "wish": {} })).await;
    for screen in &mut screens {
        screen.settle().await;
    }
    let narrator = screens[0].last("view").unwrap()["view"]["narrator"].clone();
    let warnings = narrator["warnings"].to_string();
    assert!(warnings.contains("unwished-role"), "{warnings}");
    for (at, screen) in screens.iter().enumerate().skip(1) {
        let told = heard_of_it(screen);
        let lobby = |m: &&Value| m.get("lobby").is_some();
        assert!(
            at == CAI && told.iter().all(lobby) || told.is_empty(),
            "{told:?}"
        );
    }
    let kept = "SELECT person, rather_not FROM room_people WHERE rather_simple";
    let kept: Vec<(i32, Vec<String>)> =
        sqlx::query_as(kept).fetch_all(&server.owner).await.unwrap();
    assert_eq!(kept, [(3, vec!["village".into(), "werewolves".into()])]);
}
