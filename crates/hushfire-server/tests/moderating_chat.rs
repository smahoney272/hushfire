//! Reporting a chat message, and what moderators do about chat
//! ([ADR 0064](../../../docs/adr/0064-chat-in-rooms.md)), against a real Postgres and Valkey (Docker must be running,
//! unless `pnpm check` shares them): the evidence holds only what the reporter could read, and a message taken
//! down or someone stopped from writing is so in every room it should be.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

#[path = "common/team.rs"]
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod team;

use axum::http::StatusCode;
use hushfire_server::moderation::Role;
use serde_json::{Value, json};

use team::*;

impl Screen {
    /// Writes in a channel. Returns the message's id, or why it wasn't sent.
    async fn write(&mut self, channel: &Value, words: &str) -> Result<Value, String> {
        let say = json!({ "say": { "reference": 5, "channel": channel, "words": words } });
        self.say(&say).await;
        loop {
            let message = self.read().await.unwrap();
            if message["sent"]["reference"] == 5 {
                return match message["sent"]["refused"].as_str() {
                    Some(refused) => Err(refused.to_owned()),
                    None => Ok(self.last("message").unwrap()["id"].clone()),
                };
            }
        }
    }

    /// Reports a message. Returns the report's id, or why it was refused.
    async fn report_message(&mut self, message: &Value) -> Result<String, String> {
        let report = json!({ "report-message": {
            "reference": 77, "message": message, "category": "abuse", "words": "It hurt.",
        } });
        self.say(&report).await;
        loop {
            let message = self.read().await.unwrap();
            if message["reported"]["reference"] == 77 {
                let answer = &message["reported"];
                return match answer["refused"].as_str() {
                    Some(refused) => Err(refused.to_owned()),
                    None => Ok(answer["report"].as_str().unwrap().to_owned()),
                };
            }
        }
    }

    /// What they're told of the chat now, whole.
    async fn chat(&mut self) -> Value {
        self.settle().await;
        self.last("chat").unwrap()
    }
}

fn says(chat: &Value) -> Vec<Value> {
    let messages = chat["messages"].as_array().unwrap().iter();
    messages.map(|m| m["says"].clone()).collect()
}

fn words(evidence: &Value) -> Vec<&str> {
    let messages = evidence["chat"]["messages"].as_array().unwrap().iter();
    messages
        .map(|m| m["says"]["words"]["words"].as_str().unwrap_or("removed"))
        .collect()
}

#[tokio::test]
async fn a_report_of_a_message_has_those_round_it_that_the_reporter_could_read() {
    let server = Server::start().await;
    let mo = server.hire("mo", Role::Moderator).await;
    let mut table = server.lobby().await;
    let room = json!({});
    // Written before and after by the database, since nobody can write so many at once.
    let fill = |from: u32, to: u32| {
        format!(
            "INSERT INTO room_messages (tenant, id, room, person, readers, words)
             SELECT tenant, gen_random_uuid(), id, 2,
                    CASE WHEN n % 10 = 0 THEN ARRAY[3] END, 'Message ' || n
             FROM rooms, generate_series({from}, {to}) AS n ORDER BY n"
        )
    };
    let run = async |sql: String| {
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
            .execute(&server.owner)
            .await
            .unwrap();
    };
    run(fill(1, 30)).await;
    let bad = table.screens[1].write(&room, "You eejit").await.unwrap();
    let edit = json!({ "edit": { "reference": 9, "message": bad, "words": "You idiot" } });
    table.screens[1].say(&edit).await;
    table.screens[1].until("edited").await;
    run(fill(31, 41)).await;
    // As if they'd claimed a role with it, which takes a game.
    run("UPDATE room_messages SET claim = 'seer' WHERE words = 'You idiot'".to_owned()).await;

    let id = table.screens[2].report_message(&bad).await.unwrap();
    let (_, view) = server
        .get(&format!("/api/moderation/cases/{id}"), &mo)
        .await;
    let report = &view["reports"][0];
    let evidence = &report["evidence"];
    assert_eq!(evidence["reported"]["name"], "Ana");
    assert_eq!(evidence["reporter"]["name"], "Cai");
    assert_eq!(evidence["chat"]["message"], bad);
    assert_eq!(evidence["chat"]["words"], "You idiot");
    assert_eq!(evidence["chat"]["earlier_words"], json!(["You eejit"]));
    assert_eq!(evidence["chat"]["claim"], "seer");
    // 20 before and 5 after, without the tenth, twentieth and so on, which only someone else could read.
    let near = words(evidence);
    assert_eq!(near.len(), 26);
    assert_eq!(near[0], "Message 8");
    assert_eq!(near[20], "You idiot");
    assert_eq!(near[25], "Message 35");
    assert!(!near.contains(&"Message 20"));
    // Nobody else in the room hears of it.
    for (at, screen) in table.screens.iter_mut().enumerate() {
        screen.settle().await;
        assert_eq!(screen.last("reported").is_some(), at == 2);
    }

    // Their own, and one that isn't there or that they can't read, are refused alike.
    assert_eq!(
        table.screens[1].report_message(&bad).await,
        Err("not-here".to_owned())
    );
    let hidden: uuid::Uuid =
        sqlx::query_scalar("SELECT id FROM room_messages WHERE words = 'Message 10'")
            .fetch_one(&server.owner)
            .await
            .unwrap();
    for message in [json!(hidden), json!(uuid::Uuid::new_v4())] {
        let answer = table.screens[1].report_message(&message).await;
        assert_eq!(answer, Err("not-here".to_owned()));
    }
}

#[tokio::test]
async fn someone_can_be_reported_for_what_they_wrote_after_theyve_left_or_taken_it_down() {
    let server = Server::start().await;
    let mo = server.hire("mo", Role::Moderator).await;
    let mut table = server.lobby().await;
    let room = json!({});
    let bad = table.screens[1].write(&room, "You idiot").await.unwrap();
    table.screens[1]
        .say(&json!({ "unsay": { "message": bad } }))
        .await;
    table.screens[1].say(&json!("leave")).await;
    table.screens[1].ends().await;
    let id = table.screens[2].report_message(&bad).await.unwrap();
    let case = server.claim(&mo, &id).await;
    let (_, view) = server.get(&case, &mo).await;
    let evidence = &view["reports"][0]["evidence"];
    assert_eq!(evidence["reported"], Value::Null);
    assert_eq!(evidence["chat"]["words"], "You idiot");
    assert_eq!(words(evidence), ["removed"]);
    // It's down already.
    assert_eq!(view["messages"], json!([]));
    let offered = view["measures"].as_array().unwrap();
    assert!(!offered.contains(&json!("remove-message")));
}

#[tokio::test]
async fn a_message_a_moderator_takes_down_goes_for_everyone_until_its_undone() {
    let server = Server::start().await;
    let mo = server.hire("mo", Role::Moderator).await;
    let op = server.hire("op", Role::Operator).await;
    let mut table = server.lobby().await;
    let room = json!({});
    let bad = table.screens[1].write(&room, "You idiot").await.unwrap();
    let other = table.screens[1].write(&room, "Sorry").await.unwrap();
    let id = table.screens[2].report_message(&bad).await.unwrap();
    let case = server.claim(&mo, &id).await;
    let (_, view) = server.get(&case, &mo).await;
    assert_eq!(view["messages"], json!([bad]));
    assert!(
        view["measures"]
            .as_array()
            .unwrap()
            .contains(&json!("remove-message"))
    );
    // Only one that was reported.
    let act = format!("{case}/actions");
    for message in [json!(null), other] {
        let body = json!({ "kind": "remove-message", "reason": "No.", "message": message });
        assert_eq!(server.refused(&act, &mo, body).await, "not-offered");
    }
    let taken = server
        .act(&mo, &case, "remove-message", json!({ "message": bad }))
        .await;
    for (at, screen) in table.screens.iter_mut().enumerate() {
        let said = says(&screen.chat().await);
        assert_eq!(said[0], json!({ "removed": "moderator" }), "screen {at}");
        assert_eq!(said[1]["words"]["words"], "Sorry");
        // Only whoever wrote it is told why.
        assert_eq!(screen.last("told").is_some(), at == 1);
    }
    let (_, view) = server.get(&case, &mo).await;
    assert_eq!(view["messages"], json!([]));

    let lift = format!("/api/moderation/actions/{taken}/lift");
    server
        .done(&lift, &op, json!({ "reason": "It was a quote." }))
        .await;
    for screen in &mut table.screens {
        assert_eq!(says(&screen.chat().await)[0]["words"]["words"], "You idiot");
    }
}

#[tokio::test]
async fn someone_a_moderator_mutes_cant_write_to_anyone_until_it_ends() {
    let server = Server::start().await;
    let mo = server.hire("mo", Role::Moderator).await;
    let mut table = server.lobby().await;
    let ana = server.sign_up("ana").await;
    let (status, _) = server.keep(&ana, &table.seats[1]).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let room = json!({});
    let bad = table.screens[1].write(&room, "You idiot").await.unwrap();
    let id = table.screens[2].report_message(&bad).await.unwrap();
    let case = server.claim(&mo, &id).await;
    let act = format!("{case}/actions");
    let for_good = json!({ "kind": "mute-chat", "reason": "Enough." });
    assert_eq!(server.refused(&act, &mo, for_good).await, "not-offered");
    server
        .act(&mo, &case, "mute-chat", json!({ "days": 1 }))
        .await;

    for screen in &mut table.screens {
        screen.settle().await;
    }
    let told = table.screens[1].last("channels").unwrap();
    assert_eq!(told["silenced"], true);
    assert_eq!(told["channels"][0]["write"], false);
    let statement = table.screens[1].last("told").unwrap()["statement"].clone();
    assert_eq!(statement["kind"], "mute-chat");
    // Not even the Narrator is told.
    for at in [0, 2, 3] {
        assert!(table.screens[at].last("channels").is_none(), "screen {at}");
        assert!(table.screens[at].last("told").is_none(), "screen {at}");
    }
    let silenced = Err("silenced".to_owned());
    assert_eq!(table.screens[1].write(&room, "Hey").await, silenced);
    // Seeing why doesn't end it, here or anywhere else on the instance.
    let seen = json!({ "seen": { "action": statement["action"] } });
    table.screens[1].say(&seen).await;
    assert_eq!(table.screens[1].write(&room, "Hey").await, silenced);
    let mut back = server.enter(&table.seats[1]).await;
    assert_eq!(back.until("chat").await["silenced"], true);
    back.settle().await;
    assert!(back.last("told").is_none());
    let mut elsewhere = server.lobby().await;
    let (status, _) = server.keep(&ana, &elsewhere.seats[1]).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let mut there = server.enter(&elsewhere.seats[1]).await;
    assert_eq!(there.until("chat").await["silenced"], true);
    assert_eq!(there.write(&room, "Hey").await, silenced);
    assert!(elsewhere.screens[2].write(&room, "Hi").await.is_ok());

    // It ends by itself, and they're told without having to ask.
    server
        .sql("UPDATE moderation_actions SET ends_at = now() + interval '2 seconds' WHERE kind = 'mute-chat'")
        .await;
    server
        .state
        .rooms
        .refresh_all(&[table.seats[1].room.clone()])
        .await;
    back.heard.clear();
    assert_eq!(back.until("channels").await["silenced"], false);
    assert!(back.write(&room, "Thanks").await.is_ok());
}
