//! Whispers to a neighbour ([ADR 0093](../../../docs/adr/0093-whispers.md)), from several browsers' side of the
//! connection, against a real Postgres and Valkey (Docker must be running, unless `pnpm check` shares
//! them): who reads one, and what everyone else can tell.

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
use serde_json::{Value, json};

use team::*;

// A player's screen comes after the Narrator's, so it's at their seat's number and one.
const NARRATOR: usize = 0;
const ANA: usize = 1;
const CAI: usize = 2;
const DEE: usize = 3;
const ELI: usize = 4;

fn whispers() -> Value {
    json!({ "id": "whispers" })
}

impl Table {
    async fn settle(&mut self) {
        for _ in 0..2 {
            for screen in &mut self.screens {
                screen.settle().await;
            }
        }
    }

    async fn act(&mut self, action: Value) {
        let act = json!({ "act": { "reference": 8, "action": action } });
        self.screens[NARRATOR].say(&act).await;
        let reply = self.screens[NARRATOR].until("reply").await;
        assert_eq!(reply["outcome"], "accepted", "{action}");
        // Taken out, so that the next is awaited.
        self.screens[NARRATOR]
            .heard
            .retain(|m| m.get("reply").is_none());
        self.settle().await;
    }

    /// Has someone whisper to a seat, and returns what became of it.
    async fn whisper(&mut self, who: usize, to: Option<u16>, words: &str) -> String {
        let mut say = json!({ "reference": 5, "channel": whispers(), "words": words });
        if let Some(to) = to {
            say["to"] = json!(to);
        }
        self.screens[who].say(&json!({ "say": say })).await;
        self.settle().await;
        let sent = self.screens[who].last("sent").unwrap();
        sent["refused"].as_str().unwrap_or("sent").to_owned()
    }

    /// Who has been sent these words, by where their screens are.
    fn heard(&self, words: &str) -> Vec<usize> {
        let has = |screen: &Screen| screen.heard.iter().any(|m| m.to_string().contains(words));
        let screens = self.screens.iter().enumerate();
        screens.filter(|(_, s)| has(s)).map(|(at, _)| at).collect()
    }

    /// How many times each screen has been told that someone is whispering.
    fn noticed(&self) -> Vec<usize> {
        let told = |m: &&Value| m.get("whispering").is_some();
        let screens = self.screens.iter();
        screens
            .map(|s| s.heard.iter().filter(told).count())
            .collect()
    }

    /// The whispers, as someone was last told of their channels.
    fn channel(&self, who: usize) -> Option<Value> {
        let channels = self.screens[who].last("channels").unwrap()["channels"].clone();
        let mut channels = channels.as_array().unwrap().iter();
        channels.find(|c| c["channel"] == whispers()).cloned()
    }
}

/// A game by day with whispers turned on. The players sit in the order of their screens.
async fn whispering(server: &Server) -> Table {
    let mut table = server.playing().await;
    table.settle().await;
    table
        .act(json!({ "switch-channel": { "channel": "whispers", "on": true } }))
        .await;
    table
}

#[tokio::test]
async fn a_whisper_reaches_only_the_neighbour_its_to_and_the_table_sees_it_happen() {
    let server = Server::start().await;
    let mut table = whispering(&server).await;
    let last = table.screens.len() - 2;
    assert_eq!(
        table.channel(ANA).unwrap()["neighbours"],
        json!({ "seats": [1, last], "refusing": [] })
    );
    assert_eq!(table.channel(NARRATOR).unwrap()["write"], false);

    assert_eq!(table.whisper(ANA, Some(1), "I saw Dee").await, "sent");
    assert_eq!(table.heard("I saw Dee"), [ANA, CAI]);
    let company = |who: usize| table.screens[who].last("message").unwrap()["with"].clone();
    assert_eq!(
        (company(ANA), company(CAI)),
        (json!(["Cai"]), json!(["Ana"]))
    );

    // Everyone but the two of them is told that they are, and once is enough for a while.
    let others = |n: usize| -> Vec<usize> {
        let screens = 0..table.screens.len();
        let two = |at: usize| at == ANA || at == CAI;
        screens.map(|at| if two(at) { 0 } else { n }).collect()
    };
    let (once, twice) = (others(1), others(2));
    assert_eq!(table.noticed(), once);
    let told = table.screens[DEE].last("whispering").unwrap().clone();
    assert_eq!(told, json!({ "from": 0, "to": 1 }));
    assert_eq!(table.whisper(ANA, Some(1), "Really").await, "sent");
    assert_eq!(table.noticed(), once);
    assert_eq!(table.whisper(CAI, Some(0), "Are you sure").await, "sent");
    assert_eq!(table.noticed(), twice);

    // The Narrator and the rest can't do anything with one, and nobody whispers past a neighbour.
    let id = table.screens[CAI].last("message").unwrap()["id"].clone();
    for who in [NARRATOR, DEE] {
        let earlier = json!({ "earlier": { "channel": whispers(), "before": id } });
        table.screens[who].say(&earlier).await;
        let react = json!({ "react": { "message": id, "reaction": "love", "on": true } });
        table.screens[who].say(&react).await;
        table.settle().await;
        let earlier = table.screens[who].last("earlier").unwrap();
        assert_eq!(earlier["messages"], json!([]), "screen {who}");
    }
    assert!(table.screens[ANA].last("reacted").is_none());
    for (who, to) in [
        (ANA, Some(2)),
        (ANA, Some(0)),
        (ANA, None),
        (NARRATOR, Some(0)),
    ] {
        assert_eq!(table.whisper(who, to, "Psst").await, "closed");
    }
    assert_eq!(table.heard("Psst"), Vec::<usize>::new());

    // The two of them can react to it, and change it.
    let react = json!({ "react": { "message": id, "reaction": "agree", "on": true } });
    table.screens[ANA].say(&react).await;
    table.settle().await;
    assert!(table.screens[CAI].last("reacted").is_some());
    let edit = json!({ "edit": { "reference": 6, "message": id, "words": "Quite sure?" } });
    table.screens[CAI].say(&edit).await;
    table.settle().await;
    assert_eq!(table.heard("Quite sure?"), [ANA, CAI]);
}

#[tokio::test]
async fn a_whisper_goes_past_the_dead_to_the_next_player() {
    let server = Server::start().await;
    let mut table = whispering(&server).await;
    assert_eq!(table.whisper(ANA, Some(1), "Before").await, "sent");
    let id = table.screens[ANA].last("message").unwrap()["id"].clone();
    table
        .act(json!({ "set-alive": { "seat": 1, "alive": false } }))
        .await;
    assert_eq!(table.channel(ANA).unwrap()["neighbours"]["seats"][0], 2);
    assert_eq!(table.channel(CAI).unwrap()["write"], false);
    assert_eq!(table.whisper(ANA, Some(1), "Psst").await, "closed");
    // What was said before can't be changed into something new for them.
    let edit = json!({ "edit": { "reference": 6, "message": id, "words": "After" } });
    table.screens[ANA].say(&edit).await;
    table.settle().await;
    assert_eq!(table.heard("After"), Vec::<usize>::new());
    assert_eq!(table.whisper(ANA, Some(2), "Are you there").await, "sent");
    assert_eq!(table.heard("Are you there"), [ANA, DEE]);
}

#[tokio::test]
async fn whoever_is_kept_from_a_neighbour_cant_tell() {
    let server = Server::start().await;
    let mut table = whispering(&server).await;
    // Cai turns Ana down, and Dee blocks Eli.
    let refuse = json!({ "side": { "refuse": { "seat": 0, "on": true } } });
    table.screens[CAI].say(&refuse).await;
    for (who, name) in [(DEE, "Dee"), (ELI, "Eli")] {
        let account = server.sign_up(name).await;
        let (status, _) = server.keep(&account, &table.seats[who]).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }
    let block = json!({ "block": { "reference": 9, "about": { "seat": 3 } } });
    table.screens[DEE].say(&block).await;
    table.settle().await;
    assert!(table.screens[DEE].last("blocked").unwrap()["refused"].is_null());
    let refusing = |who: usize| table.channel(who).unwrap()["neighbours"]["refusing"].clone();
    assert_eq!(refusing(CAI), json!([0]));
    assert_eq!(refusing(ANA), json!([]));

    let before = table.screens[CAI].heard.len();
    assert_eq!(table.whisper(ANA, Some(1), "Trust me").await, "sent");
    assert_eq!(table.heard("Trust me"), [ANA]);
    // Its writer sees what they'd see anyway, and whoever it was for is sent nothing at all.
    let theirs = table.screens[ANA].last("message").unwrap();
    assert_eq!(theirs["with"], json!(["Cai"]));
    assert_eq!(table.screens[CAI].heard.len(), before);
    assert_eq!(table.noticed()[ELI], 1);
    assert_eq!(table.whisper(ELI, Some(2), "Trust me too").await, "sent");
    assert_eq!(table.heard("Trust me too"), [ELI]);
}
