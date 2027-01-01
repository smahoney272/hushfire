//! Rooms that spread teams around: what a room remembers of who was on which team, who is told, and
//! what the next deal is given ([ADR 0084](../../../docs/adr/0084-spreading-teams-around.md)). Docker
//! must be running.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
#[path = "common/spaces.rs"]
mod spaces;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
#[path = "common/team.rs"]
mod team;

use std::collections::BTreeMap;

use axum::http::StatusCode;
use hushfire_server::room::protocol::Admission;
use serde_json::{Value, json};
use team::{Screen, Server, SignedIn, born};

const NAMES: [&str; 5] = ["Ana", "Bo", "Cy", "Dee", "Eli"];

/// The five people, each with an account and in a space that Ana owns.
struct Regulars {
    server: Server,
    people: Vec<SignedIn>,
    space: String,
}

impl Regulars {
    async fn new() -> Self {
        let server = Server::start().await;
        let mut people = vec![server.sign_up("ana").await];
        let space = server.make(&people[0], "Night Owls", "Ana").await;
        let link = server.link(&people[0], &space).await;
        for name in &NAMES[1..] {
            let who = server.sign_up(&name.to_lowercase()).await;
            server.join(&who, &link, name).await;
            people.push(who);
        }
        Self {
            server,
            people,
            space,
        }
    }

    /// Everyone in the lobby of a new room that Ana hosts and the rules run.
    async fn room(&self, spread: bool, in_space: bool) -> Room {
        let mut body = json!({
            "who": { "name": NAMES[0] }, "born": born(), "game": "werewolf", "rules": true,
            "spread_teams": spread,
        });
        if in_space {
            body["place"] = json!({ "space": self.space });
        }
        let mut seats = vec![self.admitted("/api/rooms", 0, body).await];
        let path = format!("/api/rooms/{}/people", seats[0].room);
        for (at, name) in NAMES.iter().enumerate().skip(1) {
            let body = json!({ "who": { "name": name }, "born": born() });
            seats.push(self.admitted(&path, at, body).await);
        }
        let mut screens = Vec::new();
        for seat in &seats {
            screens.push(self.server.enter(seat).await);
        }
        Room {
            id: seats[0].room.clone(),
            screens,
        }
    }

    async fn admitted(&self, path: &str, who: usize, body: Value) -> Admission {
        let (status, body) = self.server.post(path, &self.people[who], body).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        serde_json::from_value(body).unwrap()
    }

    /// The team the server remembers for each seat of a room.
    async fn kept(&self, room: &Room) -> BTreeMap<String, String> {
        let kept = "SELECT row_number() OVER (ORDER BY place) - 1, last_team FROM room_people
                    WHERE room = $1 AND last_team IS NOT NULL";
        let kept: Vec<(i64, String)> = sqlx::query_as(kept)
            .bind(&room.id)
            .fetch_all(&self.server.owner)
            .await
            .unwrap();
        let kept = kept.into_iter();
        kept.map(|(seat, team)| (seat.to_string(), team)).collect()
    }

    /// What a room's latest game was given to make less likely.
    async fn given(&self, room: &Room) -> BTreeMap<String, String> {
        let header = "SELECT header FROM room_games WHERE room = $1 ORDER BY game DESC LIMIT 1";
        let header: String = sqlx::query_scalar(header)
            .bind(&room.id)
            .fetch_one(&self.server.owner)
            .await
            .unwrap();
        let header: Value = serde_json::from_str(&header).unwrap();
        let given = header.get("last_teams").cloned();
        serde_json::from_value(given.unwrap_or(json!({}))).unwrap()
    }
}

struct Room {
    id: String,
    screens: Vec<Screen>,
}

impl Room {
    async fn start(&mut self) {
        self.ask("start", "view").await;
    }

    async fn end(&mut self) {
        self.ask("lobby", "lobby").await;
    }

    /// The host asks for something, and everyone hears what comes of it. Nobody is ever told
    /// what team anyone was last on.
    async fn ask(&mut self, what: &str, heard: &str) {
        for screen in &mut self.screens {
            screen.settle().await;
            screen.heard.clear();
        }
        self.screens[0].say(&json!(what)).await;
        for screen in &mut self.screens {
            screen.until(heard).await;
            screen.settle().await;
            let mut heard = screen.heard.iter().map(Value::to_string);
            assert!(heard.all(|m| !m.contains("last_team")));
        }
    }
}

#[tokio::test]
async fn a_room_remembers_the_last_teams_for_its_next_deal_and_tells_nobody() {
    let club = Box::pin(Regulars::new()).await;
    let mut room = Box::pin(club.room(true, false)).await;
    for screen in &mut room.screens {
        screen.settle().await;
        assert_eq!(screen.last("lobby").unwrap()["spread_teams"], true);
    }
    room.start().await;
    assert_eq!(club.given(&room).await, BTreeMap::new());
    assert_eq!(
        club.kept(&room).await,
        BTreeMap::new(),
        "nothing is kept during a game"
    );
    room.end().await;
    let first = club.kept(&room).await;
    assert_eq!(first.len(), NAMES.len());
    assert!(first.values().any(|team| team == "werewolves"));
    assert!(first.values().any(|team| team == "village"));

    room.start().await;
    assert_eq!(club.given(&room).await, first);
    room.end().await;
}

#[tokio::test]
async fn a_room_that_doesnt_spread_teams_keeps_nothing_and_uses_nothing() {
    let club = Box::pin(Regulars::new()).await;
    let mut before = Box::pin(club.room(true, true)).await;
    before.start().await;
    before.end().await;
    let mut room = Box::pin(club.room(false, true)).await;
    room.screens[1].settle().await;
    let lobby = room.screens[1].last("lobby").unwrap();
    assert_eq!(lobby.get("spread_teams"), None);
    room.start().await;
    assert_eq!(club.given(&room).await, BTreeMap::new());
    room.end().await;
    assert_eq!(club.kept(&room).await, BTreeMap::new());
}

#[tokio::test]
async fn a_new_room_counts_the_last_one_in_the_same_space_and_no_other() {
    let club = Box::pin(Regulars::new()).await;
    let mut last_week = Box::pin(club.room(true, true)).await;
    last_week.start().await;
    last_week.end().await;
    let played = club.kept(&last_week).await;

    let mut private = Box::pin(club.room(true, false)).await;
    private.start().await;
    assert_eq!(club.given(&private).await, BTreeMap::new());

    let mut tonight = Box::pin(club.room(true, true)).await;
    tonight.start().await;
    assert_eq!(club.given(&tonight).await, played);
    tonight.end().await;
    // The later of the two counts from now on.
    let later = club.kept(&tonight).await;
    last_week.start().await;
    assert_eq!(club.given(&last_week).await, later);
}

/// An update can take a team away, or the room's people can have played another game.
#[tokio::test]
async fn a_team_the_game_doesnt_have_is_ignored() {
    let club = Box::pin(Regulars::new()).await;
    let mut room = Box::pin(club.room(true, false)).await;
    let other = "UPDATE room_people SET last_team = 'long-gone', last_team_at = now()";
    club.server.sql(other).await;
    room.start().await;
    assert_eq!(club.given(&room).await, BTreeMap::new());
}
