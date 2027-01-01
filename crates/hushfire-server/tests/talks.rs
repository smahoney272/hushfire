//! The Narrator's private talks with several players
//! ([ADR 0094](../../../docs/adr/0094-private-talks.md)), from several browsers' side of the connection,
//! against a real Postgres and Valkey (Docker must be running, unless `pnpm check` shares them): who's in one,
//! and that nobody else is sent anything.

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

use serde_json::{Value, json};

use team::*;

// A player's screen comes after the Narrator's, so it's at their seat's number and one.
const NARRATOR: usize = 0;
const ANA: usize = 1;
const CAI: usize = 2;
const DEE: usize = 3;
const ELI: usize = 4;
const FAY: usize = 5;

/// The talk with Ana and Dee.
fn talk() -> Value {
    json!({ "among": [0, 2] })
}

impl Table {
    async fn settle(&mut self) {
        for _ in 0..2 {
            for screen in &mut self.screens {
                screen.settle().await;
            }
        }
    }

    /// Asks for a talk with these seats to go on or be over.
    async fn talk(&mut self, who: usize, seats: &[u16], on: bool) {
        let ask = json!({ "talk": { "seats": seats, "on": on } });
        self.screens[who].say(&ask).await;
        self.settle().await;
    }

    async fn write(&mut self, who: usize, words: &str) -> String {
        let say = json!({ "reference": 5, "channel": talk(), "words": words });
        self.screens[who].say(&json!({ "say": say })).await;
        self.settle().await;
        let sent = self.screens[who].last("sent").unwrap();
        sent["refused"].as_str().unwrap_or("sent").to_owned()
    }

    /// How much each of the players outside the talk has been sent.
    fn sent_outside(&self) -> [usize; 3] {
        [CAI, ELI, FAY].map(|who| self.screens[who].heard.len())
    }

    /// The talks someone was last told of.
    fn talks(&self, who: usize) -> Vec<Value> {
        let channels = self.screens[who].last("channels");
        let chat = self.screens[who].last("chat");
        let told = channels.or(chat).unwrap()["channels"].clone();
        let mut told: Vec<Value> = serde_json::from_value(told).unwrap();
        told.retain(|c| c["channel"].get("among").is_some());
        told
    }
}

#[tokio::test]
async fn only_those_in_a_private_talk_are_sent_anything_about_it() {
    let server = Server::start().await;
    let mut table = server.playing().await;
    table.settle().await;
    let before = table.sent_outside();

    // The order they're chosen in doesn't matter.
    table.talk(NARRATOR, &[2, 0, 2], true).await;
    for who in [NARRATOR, ANA, DEE] {
        let told = table.talks(who);
        assert_eq!(told.len(), 1, "screen {who}");
        assert_eq!(told[0]["channel"], talk());
        assert_eq!(
            (&told[0]["write"], &told[0]["read_by"]),
            (&json!(true), &json!("talk"))
        );
    }
    assert_eq!(table.write(NARRATOR, "You two are lovers").await, "sent");
    assert_eq!(table.write(DEE, "Hello Ana").await, "sent");
    let heard = |table: &Table, who: usize, words: &str| {
        let mut heard = table.screens[who].heard.iter();
        heard.any(|m| m.to_string().contains(words))
    };
    for who in [NARRATOR, ANA, DEE] {
        assert!(heard(&table, who, "You two are lovers"), "screen {who}");
        assert!(heard(&table, who, "Hello Ana"), "screen {who}");
    }
    table.talk(NARRATOR, &[0, 2], false).await;
    assert_eq!(table.sent_outside(), before, "nobody else is sent anything");

    // It can still be read, and not written in until the Narrator goes on with it.
    assert_eq!(table.talks(ANA)[0]["write"], false);
    assert_eq!(table.write(ANA, "Are you there").await, "closed");
    assert_eq!(table.write(NARRATOR, "Are you there").await, "closed");
    table.talk(NARRATOR, &[0, 2], true).await;
    assert_eq!(table.write(ANA, "Yes").await, "sent");
    assert_eq!(table.talks(NARRATOR).len(), 1);
    assert_eq!(table.sent_outside(), before);
}

#[tokio::test]
async fn nobody_else_can_start_a_talk_or_find_one() {
    let server = Server::start().await;
    let mut table = server.playing().await;
    table.settle().await;
    table.talk(ANA, &[0, 2], true).await;
    // One player has a line of their own, and a seat has to have someone in it.
    table.talk(NARRATOR, &[0], true).await;
    table.talk(NARRATOR, &[0, 77], true).await;
    table.talk(NARRATOR, &[0, 2], false).await;
    for who in 0..table.screens.len() {
        assert_eq!(table.talks(who), Vec::<Value>::new(), "screen {who}");
    }

    table.talk(NARRATOR, &[0, 2], true).await;
    assert_eq!(table.write(ANA, "Between us").await, "sent");
    let id = table.screens[ANA].last("message").unwrap()["id"].clone();
    // What Cai is told is the same as for a talk there's never been.
    assert_eq!(table.write(CAI, "Psst").await, "closed");
    let earlier = json!({ "earlier": { "channel": talk(), "before": id } });
    table.screens[CAI].say(&earlier).await;
    let react = json!({ "react": { "message": id, "reaction": "love", "on": true } });
    table.screens[CAI].say(&react).await;
    table.talk(CAI, &[0, 2], false).await;
    let answer = table.screens[CAI].last("earlier").unwrap();
    assert_eq!(answer["messages"], json!([]));
    assert_eq!(answer["more"], false);
    assert!(table.screens[ANA].last("reacted").is_none());
    assert_eq!(table.talks(ANA)[0]["write"], true);

    // Someone who comes back is sent it again, and nobody else is.
    for (who, count) in [(ANA, 1), (CAI, 0), (NARRATOR, 1)] {
        let mut screen = server.enter(&table.seats[who]).await;
        let chat = screen.until("chat").await;
        let messages = chat["messages"].as_array().unwrap().iter();
        let theirs = messages.filter(|m| m["channel"] == talk());
        assert_eq!(theirs.count(), count, "screen {who}");
    }
}

#[tokio::test]
async fn a_talk_is_over_once_the_room_is_opened_again_until_the_narrator_goes_on() {
    let server = Server::start_timed(|t| t.idle = Duration::from_millis(50)).await;
    let mut table = server.playing().await;
    table.settle().await;
    table.talk(NARRATOR, &[0, 2], true).await;
    assert_eq!(table.write(ANA, "Between us").await, "sent");
    table.screens.clear();
    while server.state.rooms.open_rooms() > 0 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    for seat in &table.seats {
        table.screens.push(server.enter(seat).await);
    }
    table.settle().await;
    assert_eq!(table.talks(ANA)[0]["write"], false);
    assert_eq!(table.talks(CAI), Vec::<Value>::new());
    table.talk(NARRATOR, &[0, 2], true).await;
    assert_eq!(table.write(DEE, "Still here").await, "sent");
}
