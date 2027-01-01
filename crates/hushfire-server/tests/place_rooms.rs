//! Rooms in spaces and groups, over the server's own routes: who opens them, who finds and joins them, and
//! what happens to them when people or places go.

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

use axum::http::StatusCode;
use hushfire_server::room::protocol::Admission;
use serde_json::{Value, json};
use spaces::{id_of, teen};
use team::{Server, SignedIn, born};

/// A space with its owner Ana, and its members Bo and Dee, who's 16. Cy isn't in it.
struct Club {
    server: Server,
    ana: SignedIn,
    bo: SignedIn,
    cy: SignedIn,
    dee: SignedIn,
    space: String,
}

impl Club {
    async fn new() -> Self {
        let server = Server::start().await;
        let ana = server.sign_up("ana").await;
        let bo = server.sign_up("bo").await;
        let cy = server.sign_up("cy").await;
        let dee = server.sign_up_born("dee", teen()).await;
        let space = server.make(&ana, "Night Owls", "Ana").await;
        let link = server.link(&ana, &space).await;
        server.join(&bo, &link, "Bo").await;
        server.join(&dee, &link, "Dee").await;
        Self {
            server,
            ana,
            bo,
            cy,
            dee,
            space,
        }
    }

    fn here(&self) -> Value {
        json!({ "space": self.space })
    }

    async fn group(&self, joining: &str) -> String {
        let path = format!("/api/spaces/{}/groups", self.space);
        let body = json!({ "name": "Quiet table", "joining": joining });
        let (status, made) = self.server.post(&path, &self.ana, body).await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        made["group"].as_str().unwrap().to_owned()
    }

    /// Opens a room in a place, or says why not.
    async fn open(&self, who: &SignedIn, name: &str, place: Value) -> Result<Admission, String> {
        let body = json!({ "who": { "name": name }, "born": born(), "place": place });
        self.admitted("/api/rooms", who, body).await
    }

    async fn join(&self, who: &SignedIn, room: &str, name: &str) -> Result<Admission, String> {
        let body = json!({ "who": { "name": name }, "born": born() });
        self.admitted(&format!("/api/rooms/{room}/people"), who, body)
            .await
    }

    async fn admitted(&self, path: &str, who: &SignedIn, body: Value) -> Result<Admission, String> {
        let (status, body) = self.server.post(path, who, body).await;
        if status == StatusCode::CREATED {
            Ok(serde_json::from_value(body).unwrap())
        } else {
            Err(body["reason"].as_str().unwrap().to_owned())
        }
    }

    /// The rooms someone finds in the space.
    async fn rooms(&self, who: &SignedIn) -> Vec<Value> {
        let view = self.server.space(who, &self.space).await;
        view["rooms"].as_array().unwrap().clone()
    }

    async fn role(&self, name: &str, role: &str, has: bool) {
        let view = self.server.space(&self.ana, &self.space).await;
        let body = json!({ "member": id_of(&view, name), "role": role, "has": has });
        self.server
            .change(&self.ana, &self.space, "roles", body)
            .await;
    }

    async fn remove(&self, name: &str) {
        let view = self.server.space(&self.ana, &self.space).await;
        let body = json!({ "member": id_of(&view, name) });
        self.server
            .change(&self.ana, &self.space, "remove", body)
            .await;
    }
}

fn why<T>(outcome: Result<T, String>) -> String {
    outcome.err().unwrap_or_else(|| "nothing".to_owned())
}

#[tokio::test]
async fn only_someone_who_runs_games_there_opens_a_room() {
    let club = Club::new().await;
    assert_eq!(
        why(club.open(&club.bo, "Bo", club.here()).await),
        "cant-host"
    );
    assert_eq!(
        why(club.open(&club.cy, "Cy", club.here()).await),
        "cant-host"
    );
    let nowhere = json!({ "space": "00000000-0000-4000-8000-000000000000" });
    assert_eq!(why(club.open(&club.ana, "Ana", nowhere).await), "cant-host");
    let guest = json!({ "who": { "name": "Ana" }, "born": born(), "place": club.here() });
    let (status, body) = club
        .server
        .stranger(axum::http::Method::POST, "/api/rooms", guest)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["reason"], "cant-host");

    assert_eq!(
        club.server.space(&club.bo, &club.space).await["runs_games"],
        false
    );
    club.role("Bo", "narrator", true).await;
    assert_eq!(
        club.server.space(&club.bo, &club.space).await["runs_games"],
        true
    );
    assert!(club.open(&club.bo, "Bo", club.here()).await.is_ok());
}

#[tokio::test]
async fn the_lead_goes_only_to_someone_who_runs_games_there() {
    let club = Club::new().await;
    let nia = club.open(&club.ana, "Ana", club.here()).await.unwrap();
    let bo = club.join(&club.bo, &nia.room, "Bo").await.unwrap();
    let mut lead = club.server.enter(&nia).await;
    let _bo = club.server.enter(&bo).await;
    let give = json!({ "hand-over": { "reference": 3, "to": { "person": 1 } } });
    lead.say(&give).await;
    lead.settle().await;
    assert_eq!(lead.last("handed").unwrap()["refused"], "cant-host");
    club.role("Bo", "narrator", true).await;
    lead.say(&give).await;
    lead.settle().await;
    assert_eq!(lead.last("handed").unwrap()["refused"], Value::Null);
}

#[tokio::test]
async fn members_find_a_room_and_nobody_else_can_join_it() {
    let club = Club::new().await;
    let room = club.open(&club.ana, "Ana", club.here()).await.unwrap();
    // Nobody is in it until the Narrator is.
    assert_eq!(club.rooms(&club.bo).await, [] as [Value; 0]);
    let mut ana = club.server.enter(&room).await;
    let lobby = ana.until("lobby").await;
    assert_eq!(
        lobby["place"],
        json!({ "name": "Night Owls", "group": false, "listed": false })
    );
    let found = json!([{
        "id": room.room, "game": "werewolf", "narrator": "Ana", "players": 0, "playing": false,
        "here": false,
    }]);
    assert_eq!(json!(club.rooms(&club.bo).await), found);

    assert_eq!(
        why(club.join(&club.cy, &room.room, "Cy").await),
        "members-only"
    );
    let guest = club.server.try_join(&room.room, "Guest").await;
    assert_eq!(why(guest), "members-only");

    // A teen can, because the space is for them too.
    club.join(&club.dee, &room.room, "Dee").await.unwrap();
    let theirs = club.rooms(&club.dee).await;
    assert_eq!(
        (&theirs[0]["here"], &theirs[0]["players"]),
        (&json!(true), &json!(1))
    );

    // Locked, only the people in it see it.
    ana.say(&json!({ "lock": { "locked": true } })).await;
    ana.until("locked").await;
    assert_eq!(club.rooms(&club.bo).await, [] as [Value; 0]);
    assert_eq!(club.rooms(&club.dee).await.len(), 1);
}

#[tokio::test]
async fn nobody_plays_under_another_members_name() {
    let club = Club::new().await;
    assert_eq!(
        why(club.open(&club.ana, "Bo", club.here()).await),
        "name-in-space"
    );
    let room = club.open(&club.ana, "Ana", club.here()).await.unwrap().room;
    assert_eq!(
        why(club.join(&club.bo, &room, "DEE").await),
        "name-in-space"
    );
    // Their own, or one nobody there has, is fine.
    club.join(&club.bo, &room, "Bo").await.unwrap();
    club.join(&club.dee, &room, "Moth").await.unwrap();
}

#[tokio::test]
async fn a_groups_room_is_for_the_group() {
    let club = Club::new().await;
    let group = club.group("by-link").await;
    let place = json!({ "group": group });
    let room = club.open(&club.ana, "Ana", place).await.unwrap();
    let mut ana = club.server.enter(&room).await;
    let lobby = ana.until("lobby").await;
    assert_eq!(
        lobby["place"],
        json!({ "name": "Quiet table", "group": true, "listed": false })
    );

    // Bo is in the space, and isn't told the group or its room is there.
    assert_eq!(club.rooms(&club.bo).await, [] as [Value; 0]);
    let path = format!("/api/groups/{group}");
    let (status, _) = club.server.get(&path, &club.bo).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        why(club.join(&club.bo, &room.room, "Bo").await),
        "members-only"
    );
    // A group's name isn't taken for a space's.
    let mixed_up = json!({ "space": group });
    assert_eq!(
        why(club.open(&club.ana, "Ana", mixed_up).await),
        "cant-host"
    );

    let (_, view) = club.server.get(&path, &club.ana).await;
    assert_eq!(view["rooms"][0]["id"], room.room);
    assert_eq!(view["runs_games"], true);
}

#[tokio::test]
async fn a_room_has_the_audience_and_the_rules_of_its_space() {
    let club = Club::new().await;
    let body = json!({ "name": "Late", "audience": "adults-only", "called": "Ana" });
    let (_, made) = club.server.post("/api/spaces", &club.ana, body).await;
    // What's asked for is left aside.
    let body = json!({
        "who": { "name": "Ana" }, "born": born(), "audience": "mixed",
        "place": { "space": made["space"] },
    });
    let room = club.admitted("/api/rooms", &club.ana, body).await.unwrap();
    let mut ana = club.server.enter(&room).await;
    assert_eq!(ana.until("lobby").await["audience"], "adults-only");
}

#[tokio::test]
async fn someone_taken_out_of_the_space_cant_come_back_to_the_lobby() {
    let club = Club::new().await;
    let room = club.open(&club.ana, "Ana", club.here()).await.unwrap();
    let _ana = club.server.enter(&room).await;
    let bo = club.join(&club.bo, &room.room, "Bo").await.unwrap();
    drop(club.server.enter(&bo).await);
    club.remove("Bo").await;
    let mut back = club.server.enter(&bo).await;
    assert_eq!(back.ends().await["reason"], "refused");
}

#[tokio::test]
async fn someone_taken_out_of_the_space_isnt_seated_when_the_game_starts() {
    let club = Club::new().await;
    let room = club.open(&club.ana, "Ana", club.here()).await.unwrap();
    let mut ana = club.server.enter(&room).await;
    let mut seated = Vec::new();
    for (who, name) in [(&club.bo, "Bo"), (&club.dee, "Dee")] {
        let seat = club.join(who, &room.room, name).await.unwrap();
        seated.push(club.server.enter(&seat).await);
    }
    ana.say(&json!({ "fill": { "players": 5 } })).await;
    club.remove("Bo").await;
    ana.say(&json!("start")).await;
    // Dee and the five who were added are.
    let table = ana.until("room").await;
    let names: Vec<_> = table["people"]
        .as_array()
        .unwrap()
        .iter()
        .map(|person| person["name"].as_str().unwrap())
        .collect();
    assert_eq!(names.len(), 6, "{names:?}");
    assert!(
        names.contains(&"Dee") && !names.contains(&"Bo"),
        "{names:?}"
    );
    assert_eq!(seated[0].ends().await["reason"], "removed");
}

#[tokio::test]
async fn deleting_a_space_ends_its_rooms_and_its_groups_rooms() {
    let club = Club::new().await;
    let group = json!({ "group": club.group("open").await });
    let mut screens = Vec::new();
    for place in [club.here(), group] {
        let room = club.open(&club.ana, "Ana", place).await.unwrap();
        let mut screen = club.server.enter(&room).await;
        // It listens the whole time, as a browser does.
        screens.push(tokio::spawn(async move { screen.ends().await }));
    }
    let private = club.open(&club.ana, "Ana", Value::Null).await.unwrap();
    club.server
        .change(&club.ana, &club.space, "delete", json!({}))
        .await;
    for screen in screens {
        assert_eq!(screen.await.unwrap()["reason"], "ended");
    }
    let left: Vec<String> = sqlx::query_scalar("SELECT id FROM rooms")
        .fetch_all(&club.server.owner)
        .await
        .unwrap();
    assert_eq!(left, [private.room]);
}

#[tokio::test]
async fn a_private_room_is_in_its_openers_personal_space_and_outlives_their_account() {
    let club = Club::new().await;
    let room = club.open(&club.ana, "Ana", Value::Null).await.unwrap();
    let guests = club.server.open("Guest").await;
    let kinds = || async {
        let found: Vec<(String, Option<String>)> = sqlx::query_as(
            "SELECT r.id, s.kind FROM rooms AS r LEFT JOIN scopes AS s ON s.id = r.scope",
        )
        .fetch_all(&club.server.owner)
        .await
        .unwrap();
        found
            .into_iter()
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let before = kinds().await;
    assert_eq!(before[&room.room].as_deref(), Some("personal"));
    assert_eq!(before[&guests.room], None);
    // It takes anyone who has its link, and its lobby names no place.
    let guest = club.server.try_join(&room.room, "Bo").await.unwrap();
    let mut screen = club.server.enter(&guest).await;
    assert_eq!(screen.until("lobby").await.get("place"), None);

    club.server
        .sql("DELETE FROM accounts WHERE id IN (SELECT account FROM scopes WHERE id IN (SELECT scope FROM rooms))")
        .await;
    assert_eq!(kinds().await[&room.room], None);
}
