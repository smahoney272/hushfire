//! Watching a room from its watch link ([ADR 0096](../../../docs/adr/0096-watching-a-room.md)), from several
//! browsers' side of the connection, against a real Postgres and Valkey (Docker must be running, unless
//! `pnpm check` shares them): what someone watching is told, what they can't do, and who knows of them.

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

use axum::http::{Method, StatusCode};
use hushfire_server::room::protocol::Admission;
use hushfire_server::safety::Born;
use serde_json::{Value, json};

use team::*;

const NARRATOR: usize = 0;
const ANA: usize = 1;

impl Table {
    async fn settle(&mut self) {
        for screen in &mut self.screens {
            screen.settle().await;
        }
    }

    /// Has the Narrator ask something about watching.
    async fn ask(&mut self, ask: Value) {
        self.screens[NARRATOR]
            .say(&json!({ "watching": ask }))
            .await;
        self.settle().await;
    }

    /// Turns watching on, and returns the link.
    async fn opens(&mut self) -> String {
        self.ask(json!("open")).await;
        let told = self.screens[NARRATOR].last("watching").unwrap();
        told["desk"]["link"].as_str().unwrap().to_owned()
    }

    /// The number of someone watching, as the Narrator knows them.
    fn watcher(&self, name: &str) -> Value {
        let told = self.screens[NARRATOR].last("watching").unwrap();
        let people = told["desk"]["people"].as_array().unwrap().clone();
        let who = people.into_iter().find(|p| p["name"] == name).unwrap();
        who["id"].clone()
    }
}

async fn try_watch(server: &Server, link: &str, name: &str) -> Result<Admission, String> {
    let body = json!({ "who": { "name": name }, "born": born() });
    let path = format!("/api/watch/{link}/people");
    let (status, body) = server.stranger(Method::POST, &path, body).await;
    if status == StatusCode::CREATED {
        Ok(serde_json::from_value(body).unwrap())
    } else {
        Err(body["reason"].as_str().unwrap().to_owned())
    }
}

/// Someone's way in from the watch link, as a room's address.
fn by_link(seat: &Admission) -> Admission {
    Admission {
        room: format!("watch/{}", seat.room),
        key: seat.key.clone(),
    }
}

async fn watch(server: &Server, link: &str, name: &str) -> Screen {
    let seat = try_watch(server, link, name).await.unwrap();
    server.enter(&by_link(&seat)).await
}

#[tokio::test]
async fn someone_watching_sees_only_what_everyone_does_and_never_the_invite_link() {
    let server = Server::start().await;
    let mut table = server.lobby().await;
    let invite = table.seats[NARRATOR].room.clone();
    let link = table.opens().await;
    assert_ne!(link, invite);
    let seat = try_watch(&server, &link, "Wim").await.unwrap();
    assert_eq!(seat.room, link, "they're told only the link they have");
    let mut wim = server.enter(&by_link(&seat)).await;
    wim.settle().await;
    let players = wim.last("lobby").unwrap()["players"].clone();
    assert_eq!(players.as_array().unwrap().len(), PLAYERS.len());
    let me = json!({ "count": 1, "you": true, "streams": true });
    assert_eq!(wim.last("watching").unwrap(), me);

    table.screens[NARRATOR].say(&json!("start")).await;
    wim.until("view").await;
    table.settle().await;
    wim.settle().await;
    let view = wim.last("view").unwrap()["view"].clone();
    assert!(view["table"].is_object(), "{view}");
    assert!(view.get("you").is_none() && view.get("narrator").is_none());
    let waiting = wim.last("waiting").unwrap();
    assert_eq!(waiting["people"], json!([]), "they aren't waiting to play");
    // Five players have the five seats.
    let room = wim.last("room").unwrap();
    assert_eq!(room["people"].as_array().unwrap().len(), PLAYERS.len());
    assert!(!format!("{:?}", wim.heard).contains(&invite));
    assert!(!format!("{:?}", wim.heard).contains("desk"));

    // The key works by that link and no other.
    let other = Admission {
        room: invite,
        key: seat.key,
    };
    let mut other = server.enter(&other).await;
    assert_eq!(other.ends().await["reason"], "not-found");
    let ana = by_link(&Admission {
        room: link,
        key: table.seats[ANA].key.clone(),
    });
    let mut ana = server.enter(&ana).await;
    assert_eq!(ana.ends().await["reason"], "not-found");
}

#[tokio::test]
async fn players_are_told_how_many_watch_and_only_the_narrator_who() {
    let server = Server::start().await;
    let mut table = server.lobby().await;
    assert!(table.screens[ANA].last("watching").is_none());
    let link = table.opens().await;
    assert_eq!(
        table.screens[ANA].last("watching").unwrap(),
        json!({ "count": 0 })
    );
    let mut wim = watch(&server, &link, "Wim").await;
    table.settle().await;
    assert_eq!(
        table.screens[ANA].last("watching").unwrap(),
        json!({ "count": 1 })
    );
    let person = table.watcher("Wim");

    // Nothing a player can ask shows who it is.
    let ana = &mut table.screens[ANA];
    let report = json!({ "report": {
        "reference": 1, "about": { "person": person }, "category": "abuse", "words": "",
    } });
    ana.say(&report).await;
    assert_eq!(ana.until("reported").await["refused"], "not-here");
    let block = json!({ "block": { "reference": 2, "about": { "person": person } } });
    ana.say(&block).await;
    assert_eq!(ana.until("blocked").await["refused"], "not-here");
    let help = json!({ "watching": { "remove": { "person": person } } });
    ana.say(&help).await;
    ana.say(&json!({ "watching": "close" })).await;
    ana.settle().await;
    assert_eq!(ana.last("watching").unwrap(), json!({ "count": 1 }));
    // Another player can even have their name, so nobody learns it's in use.
    let wim_too = server.try_join(&table.seats[0].room, "Wim").await;
    assert_eq!(wim_too.err(), None);
    // The other way round, whoever watches can't pass for a player.
    let ana_too = try_watch(&server, &link, "Ana").await;
    assert_eq!(ana_too.err().as_deref(), Some("name-taken"));
    table.settle().await;
    for (at, screen) in table.screens.iter().enumerate().skip(1) {
        let heard = format!("{:?}", screen.heard);
        assert!(
            !heard.contains("desk") && !heard.contains(&link),
            "screen {at}"
        );
    }

    // The Narrator can report them, and send them away.
    let nia = &mut table.screens[NARRATOR];
    nia.say(&report).await;
    assert!(nia.until("reported").await["report"].is_string());
    table.ask(json!({ "remove": { "person": person } })).await;
    assert_eq!(wim.ends().await["reason"], "removed");
    assert_eq!(
        table.screens[ANA].last("watching").unwrap(),
        json!({ "count": 0 })
    );
}

#[tokio::test]
async fn someone_watching_can_do_nothing_in_the_game_or_its_chat() {
    let server = Server::start().await;
    let mut table = server.lobby().await;
    let link = table.opens().await;
    let mut wim = watch(&server, &link, "Wim").await;
    table.settle().await;
    let person = table.watcher("Wim");
    let write = |screen: &Screen| {
        let channels = screen.last("channels").or_else(|| screen.last("chat"));
        let channels = channels.unwrap()["channels"].clone();
        let mut channels = channels.as_array().unwrap().iter();
        channels.any(|c| c["write"] == true)
    };
    wim.settle().await;
    assert!(!write(&wim), "not even in the lobby");
    let say = json!({ "say": { "reference": 5, "channel": {}, "words": "Hello from Wim" } });
    wim.say(&say).await;
    wim.say(&json!("start")).await;
    wim.say(&json!({ "lock": { "locked": true } })).await;
    wim.say(&json!("close")).await;
    wim.settle().await;
    table.settle().await;
    assert!(
        table.screens[ANA].last("view").is_none(),
        "it hasn't started"
    );
    // They can't be given the game to run.
    let help = json!({ "help": { "reference": 1, "person": person, "helps": true } });
    table.screens[NARRATOR].say(&help).await;
    let handed = table.screens[NARRATOR].until("handed").await;
    assert_eq!(handed["refused"], "not-here");

    table.screens[NARRATOR].say(&json!("start")).await;
    wim.until("view").await;
    for action in ["undo", "pause"] {
        wim.say(&json!({ "act": { "reference": 1, "action": action } }))
            .await;
        let outcome = wim.until("reply").await["outcome"].clone();
        assert_eq!(outcome["refused"]["reason"], "not-allowed", "{action}");
        wim.heard.retain(|m| m.get("reply").is_none());
    }
    // Nor a seat.
    let seat = json!({ "seat": { "reference": 9, "person": person, "after": null } });
    table.screens[NARRATOR].say(&seat).await;
    let outcome = table.screens[NARRATOR].until("reply").await["outcome"].clone();
    assert_eq!(outcome["refused"]["reason"], "not-waiting");
    table.settle().await;
    for screen in &table.screens {
        assert!(!format!("{:?}", screen.heard).contains("Hello from Wim"));
    }
}

#[tokio::test]
async fn turning_watching_off_ends_the_link_and_sends_everyone_watching_away() {
    let server = Server::start().await;
    let mut table = server.lobby().await;
    assert_eq!(
        try_watch(&server, &table.seats[0].room, "Wim").await.err(),
        Some("not-found".to_owned()),
        "it's off until the Narrator turns it on, and the invite link never works for it"
    );
    let link = table.opens().await;
    let mut wim = watch(&server, &link, "Wim").await;
    table.ask(json!("close")).await;
    assert_eq!(wim.ends().await["reason"], "not-watched");
    assert_eq!(table.screens[ANA].last("watching"), Some(Value::Null));
    let again = try_watch(&server, &link, "Wim").await;
    assert_eq!(again.err().as_deref(), Some("not-found"));
    let next = table.opens().await;
    assert_ne!(next, link);
    // A locked room takes nobody else to watch either.
    table.screens[NARRATOR]
        .say(&json!({ "lock": { "locked": true } }))
        .await;
    table.settle().await;
    let locked = try_watch(&server, &next, "Wim").await;
    assert_eq!(locked.err().as_deref(), Some("locked"));
}

#[tokio::test]
async fn who_watches_lasts_through_a_restart_and_isnt_among_their_accounts_rooms() {
    let server = Server::start_timed(|t| t.idle = Duration::from_millis(50)).await;
    let mut table = server.lobby().await;
    let link = table.opens().await;
    let wim = server.sign_up("wim").await;
    let body = json!({ "who": { "name": "Wim" }, "born": born() });
    let path = format!("/api/watch/{link}/people");
    let seat = server.done(&path, &wim, body.clone()).await;
    assert_eq!(
        server.refused(&path, &wim, body.clone()).await,
        "already-here"
    );
    let (_, rooms) = server.get("/api/account/rooms", &wim).await;
    assert!(!rooms.to_string().contains(&link), "{rooms}");
    assert!(
        !rooms.to_string().contains(&table.seats[NARRATOR].room),
        "{rooms}"
    );
    // Watching gives their account no way in as a player.
    let invite = format!("/api/rooms/{}/people", table.seats[NARRATOR].room);
    assert_eq!(server.refused(&invite, &wim, body).await, "already-here");

    // Once everyone has gone, the room is put away until someone comes back.
    let seats = table.seats;
    drop(table.screens);
    while server.state.rooms.open_rooms() > 0 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let mut screens = Vec::new();
    for seat in &seats {
        screens.push(server.enter(seat).await);
    }
    let mut table = Table { seats, screens };
    let seat: Admission = serde_json::from_value(seat).unwrap();
    let mut wim = server.enter(&by_link(&seat)).await;
    wim.settle().await;
    table.settle().await;
    assert_eq!(
        wim.last("watching").unwrap(),
        json!({ "count": 1, "you": true, "streams": true })
    );
    let told = table.screens[NARRATOR].last("watching").unwrap();
    assert_eq!(told["desk"]["link"], link);
    let lobby = table.screens[ANA].last("lobby").unwrap();
    assert_eq!(lobby["players"].as_array().unwrap().len(), PLAYERS.len());
}

#[tokio::test]
async fn a_room_for_adults_takes_no_teenagers_to_watch_and_no_more_than_twenty_people() {
    let server = Server::start().await;
    let body = json!({ "who": { "name": "Nia" }, "born": born(), "audience": "adults-only" });
    let (_, nia) = server.stranger(Method::POST, "/api/rooms", body).await;
    let nia: Admission = serde_json::from_value(nia).unwrap();
    let mut table = Table {
        screens: vec![server.enter(&nia).await],
        seats: vec![nia],
    };
    let link = table.opens().await;
    let path = format!("/api/watch/{link}/people");
    let young = Born {
        year: born().year + 15,
        ..born()
    };
    let teen = json!({ "who": { "name": "Tam" }, "born": young });
    let (_, refused) = server.stranger(Method::POST, &path, teen).await;
    assert_eq!(refused["reason"], "audience");
    for n in 0..20 {
        let joined = try_watch(&server, &link, &format!("Watcher {n}")).await;
        assert_eq!(joined.err(), None, "{n}");
    }
    let more = try_watch(&server, &link, "One more").await;
    assert_eq!(more.err().as_deref(), Some("full"));
    assert_eq!(
        server.try_join(&table.seats[0].room, "Ana").await.err(),
        None
    );
}

#[tokio::test]
async fn a_game_with_someone_under_eighteen_in_it_cant_be_put_on_a_stream() {
    let server = Server::start().await;
    let mut table = server.lobby().await;
    let link = table.opens().await;
    let mut wim = watch(&server, &link, "Wim").await;
    wim.settle().await;
    assert_eq!(wim.last("watching").unwrap()["streams"], true);

    let young = Born {
        year: born().year + 15,
        ..born()
    };
    let path = format!("/api/rooms/{}/people", table.seats[NARRATOR].room);
    let teen = json!({ "who": { "name": "Tam" }, "born": young });
    let (joined, _) = server.stranger(Method::POST, &path, teen.clone()).await;
    assert_eq!(joined, StatusCode::CREATED);
    wim.settle().await;
    table.settle().await;
    // It says no more than that, and nobody else is told anything of it.
    let me = json!({ "count": 1, "you": true });
    assert_eq!(wim.last("watching").unwrap(), me);
    for screen in &table.screens {
        assert!(!format!("{:?}", screen.heard).contains("streams"));
    }

    // Someone under 18 who only watches isn't on it.
    let mut table = server.lobby().await;
    let link = table.opens().await;
    let path = format!("/api/watch/{link}/people");
    let (joined, _) = server.stranger(Method::POST, &path, teen).await;
    assert_eq!(joined, StatusCode::CREATED);
    let mut wim = watch(&server, &link, "Wim").await;
    wim.settle().await;
    assert_eq!(wim.last("watching").unwrap()["streams"], true);
}
