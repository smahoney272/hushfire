//! Side rooms in online games ([ADR 0091](../../../docs/adr/0091-side-rooms.md)), from several browsers' side of
//! the connection, against a real Postgres and Valkey (Docker must be running, unless `pnpm check` shares
//! them): who sees what of them, and that nobody outside one can tell what's said there.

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

use axum::http::StatusCode;
use serde_json::{Value, json};

use team::*;

// A player's screen comes after the Narrator's, so it's at their seat's number and one.
const NARRATOR: usize = 0;
const ANA: usize = 1;
const CAI: usize = 2;
const DEE: usize = 3;
const ELI: usize = 4;

fn side() -> Value {
    json!({ "id": "side-rooms" })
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

    async fn turn(&mut self, on: bool) {
        self.act(json!({ "switch-channel": { "channel": "side-rooms", "on": on } }))
            .await;
    }

    /// Does something about side rooms.
    async fn side(&mut self, who: usize, ask: Value) {
        self.screens[who].say(&json!({ "side": ask })).await;
        self.settle().await;
    }

    /// Has someone write in their side room, and returns what became of it.
    async fn say(&mut self, who: usize, words: &str) -> String {
        let say = json!({ "reference": 5, "channel": side(), "words": words });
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

    /// The side rooms as someone was last told of them.
    fn sees(&self, who: usize) -> Value {
        self.screens[who].last("side-rooms").unwrap()["rooms"].clone()
    }
}

/// A game by day with side rooms turned on, where Ana and Cai are in one.
async fn talking(server: &Server) -> Table {
    let mut table = server.playing().await;
    table.settle().await;
    table.turn(true).await;
    table.side(ANA, json!({ "start": { "with": [1] } })).await;
    table.side(CAI, json!({ "enter": { "room": 1 } })).await;
    table
}

#[tokio::test]
async fn what_is_said_in_a_side_room_reaches_only_those_in_it() {
    let server = Server::start().await;
    let mut table = talking(&server).await;
    // Everyone sees who's talking, and those inside see it's them.
    let theirs = json!([{ "number": 1, "seats": [0, 1], "door": "knock" }]);
    let own = json!([{ "number": 1, "seats": [0, 1], "door": "knock", "you": "inside" }]);
    for (who, seen) in [
        (NARRATOR, &theirs),
        (ANA, &own),
        (CAI, &own),
        (DEE, &theirs),
    ] {
        assert_eq!(table.sees(who), *seen, "screen {who}");
    }
    let before: Vec<usize> = table.screens.iter().map(|s| s.heard.len()).collect();
    assert_eq!(table.say(ANA, "I trust you").await, "sent");
    assert_eq!(table.heard("I trust you"), [ANA, CAI]);
    for who in [NARRATOR, DEE, ELI] {
        assert_eq!(table.screens[who].heard.len(), before[who], "screen {who}");
    }
    let message = table.screens[CAI].last("message").unwrap();
    assert_eq!(message["with"], json!(["Ana"]));
    let id = message["id"].clone();

    // Nobody else can write there, or do anything with what was said, the Narrator among them.
    assert_eq!(table.say(DEE, "Psst").await, "closed");
    assert_eq!(table.say(NARRATOR, "Psst").await, "closed");
    for who in [NARRATOR, DEE] {
        let react = json!({ "react": { "message": id, "reaction": "love", "on": true } });
        table.screens[who].say(&react).await;
        table.screens[who]
            .say(&json!({ "unsay": { "message": id } }))
            .await;
        let earlier = json!({ "earlier": { "channel": side(), "before": id } });
        table.screens[who].say(&earlier).await;
        table.settle().await;
        let earlier = table.screens[who].last("earlier").unwrap();
        assert_eq!(earlier["messages"], json!([]));
        let report = json!({ "report-message": {
            "reference": 7, "message": id, "category": "abuse", "words": "",
        } });
        table.screens[who].say(&report).await;
        table.settle().await;
        let reported = table.screens[who].last("reported").unwrap();
        assert!(reported["refused"].is_string(), "{reported}");
    }
    for who in [ANA, CAI] {
        assert!(table.screens[who].last("reacted").is_none());
        assert!(table.screens[who].last("unsaid").is_none());
    }

    // Someone who comes in later reads from then on, and whoever left keeps what they read.
    table.side(ANA, json!({ "ask": { "seat": 2 } })).await;
    table.side(DEE, json!({ "enter": { "room": 1 } })).await;
    table.side(CAI, json!("leave")).await;
    assert_eq!(table.say(ANA, "Cai is lying").await, "sent");
    for (who, kept) in [
        (NARRATOR, vec![]),
        (ANA, vec!["I trust you", "Cai is lying"]),
        (CAI, vec!["I trust you"]),
        (DEE, vec!["Cai is lying"]),
        (ELI, vec![]),
    ] {
        let mut back = server.enter(&table.seats[who]).await;
        let chat = back.until("chat").await;
        let messages = chat["messages"].as_array().unwrap().iter();
        let words: Vec<_> = messages
            .map(|m| m["says"]["words"]["words"].clone())
            .collect();
        assert_eq!(words, kept, "screen {who}");
    }

    // On their own, nobody's left to write to.
    table.side(DEE, json!("leave")).await;
    assert_eq!(table.say(ANA, "Anyone?").await, "closed");
}

#[tokio::test]
async fn the_narrator_turns_side_rooms_on_and_sends_everyone_back() {
    let server = Server::start().await;
    let mut table = server.playing().await;
    table.settle().await;
    let start = json!({ "start": { "with": [1] } });
    table.side(ANA, start.clone()).await;
    for screen in &table.screens {
        assert!(screen.last("side-rooms").is_none(), "nobody hears of them");
    }

    table.turn(true).await;
    let told = |table: &Table, who: usize| table.screens[who].last("side-rooms").unwrap();
    assert_eq!(
        told(&table, ANA),
        json!({ "others": [1, 2, 3, 4], "rooms": [] })
    );
    assert_eq!(told(&table, NARRATOR), json!({ "others": [], "rooms": [] }));
    table.side(ANA, start.clone()).await;
    table.side(DEE, json!({ "close": {} })).await;
    assert_eq!(table.sees(ELI)[0]["seats"], json!([0]), "players can't");
    table
        .side(NARRATOR, json!({ "close": { "room": 1 } }))
        .await;
    assert_eq!(table.sees(ELI), json!([]));

    // Whoever has died can't be in one, and goes when everyone sees it.
    table.side(ANA, start.clone()).await;
    table.side(CAI, json!({ "enter": { "room": 2 } })).await;
    table
        .act(json!({ "set-alive": { "seat": 0, "alive": false } }))
        .await;
    assert_eq!(table.sees(ELI)[0]["seats"], json!([1]));
    assert_eq!(told(&table, ANA)["others"], json!([]));
    table.side(ANA, json!({ "enter": { "room": 2 } })).await;
    assert!(table.sees(CAI)[0].get("knocks").is_none());

    table.turn(false).await;
    for who in [NARRATOR, ANA, ELI] {
        assert_eq!(told(&table, who), Value::Null);
    }
    table.turn(true).await;
    assert_eq!(table.sees(ELI), json!([]));
}

#[tokio::test]
async fn a_knock_is_heard_only_inside_and_a_block_leaves_it_unanswered() {
    let server = Server::start().await;
    let mut table = talking(&server).await;
    table.side(DEE, json!({ "enter": { "room": 1 } })).await;
    let knock = json!([{ "seat": 2, "waiting": false }]);
    for who in [ANA, CAI] {
        assert_eq!(table.sees(who)[0]["knocks"], knock);
    }
    for who in [NARRATOR, DEE, ELI] {
        assert!(table.sees(who)[0].get("knocks").is_none(), "screen {who}");
    }
    assert_eq!(table.sees(DEE)[0]["you"], "knocked");
    let wait = json!({ "answer": { "seat": 2, "answer": "wait" } });
    table.side(CAI, wait).await;
    assert_eq!(table.sees(DEE)[0]["you"], "waiting");
    let no = json!({ "answer": { "seat": 2, "answer": "turn-away" } });
    table.side(CAI, no).await;
    assert_eq!(table.sees(DEE)[0]["you"], "turned-away");

    // Ana blocks Eli, who asks them in and knocks where they are.
    for (who, name) in [(ANA, "Ana"), (ELI, "Eli")] {
        let account = server.sign_up(name).await;
        let (status, _) = server.keep(&account, &table.seats[who]).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }
    let block = json!({ "block": { "reference": 9, "about": { "seat": 3 } } });
    table.screens[ANA].say(&block).await;
    table.settle().await;
    assert!(table.screens[ANA].last("blocked").unwrap()["refused"].is_null());
    table.side(ELI, json!({ "enter": { "room": 1 } })).await;
    assert_eq!(table.sees(ELI)[0]["you"], "knocked");
    assert!(table.sees(ANA)[0].get("knocks").is_none());
    assert_eq!(table.sees(CAI)[0]["knocks"][0]["seat"], 3);
    let start = json!({ "start": { "with": [0, 2] } });
    table.side(ELI, start).await;
    assert_eq!(table.sees(ELI)[1]["asked"], json!([0, 2]));
    assert!(table.sees(ANA)[1].get("you").is_none());
    assert_eq!(table.sees(DEE)[1]["you"], "asked");
}

#[tokio::test]
async fn everyone_is_warned_before_they_go_back_and_sees_who_talked() {
    let server = Server::start_timed(|t| t.called_back = Duration::from_secs(5)).await;
    let mut table = talking(&server).await;
    table.side(DEE, json!("call-back")).await;
    let told = |table: &Table, who: usize| table.screens[who].last("side-rooms").unwrap();
    assert!(told(&table, ANA).get("closing").is_none(), "players can't");
    table.side(NARRATOR, json!("call-back")).await;
    for who in [NARRATOR, ANA, ELI] {
        assert_eq!(told(&table, who)["closing"], true, "screen {who}");
        assert_eq!(table.sees(who)[0]["seats"], json!([0, 1]), "not yet");
    }
    let start = json!({ "start": { "with": [3] } });
    table.side(DEE, start.clone()).await;
    assert_eq!(
        table.sees(DEE).as_array().unwrap().len(),
        1,
        "nor starts one"
    );

    // The warning runs out by itself.
    while table.sees(ELI) != json!([]) {
        assert!(table.screens[ELI].read().await.is_some());
    }
    table.settle().await;
    for who in [NARRATOR, ANA, ELI] {
        let told = told(&table, who);
        assert!(told.get("closing").is_none(), "screen {who}");
        let talked = told["talked"].as_array().unwrap();
        assert_eq!(talked.len(), 1);
        assert_eq!(talked[0]["seats"], json!([0, 1]));
    }
    table.side(DEE, start).await;
    assert_eq!(table.sees(DEE).as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn whoever_is_turned_down_is_told_nothing() {
    let server = Server::start().await;
    let mut table = talking(&server).await;
    for who in [ANA, CAI] {
        let refuse = json!({ "refuse": { "seat": 2, "on": true } });
        table.side(who, refuse).await;
    }
    let told = |table: &Table, who: usize| table.screens[who].last("side-rooms").unwrap();
    assert_eq!(told(&table, ANA)["refusing"], json!([2]));
    for who in [NARRATOR, DEE, ELI] {
        assert!(told(&table, who).get("refusing").is_none(), "screen {who}");
    }
    table.side(DEE, json!({ "enter": { "room": 1 } })).await;
    assert_eq!(table.sees(DEE)[0]["you"], "knocked");
    for who in [ANA, CAI] {
        assert!(table.sees(who)[0].get("knocks").is_none(), "screen {who}");
    }
    table
        .side(DEE, json!({ "start": { "with": [0, 3] } }))
        .await;
    assert_eq!(table.sees(DEE)[1]["asked"], json!([0, 3]));
    assert!(table.sees(ANA)[1].get("you").is_none());
    assert_eq!(table.sees(ELI)[1]["you"], "asked");
}

/// Fenlight's Long Night has side rooms from the start, twice a day for each player, and its Narrator reads them.
#[tokio::test]
async fn a_setup_limits_talks_and_everyone_is_told_when_the_narrator_reads_them() {
    let server = Server::start_with(|config| {
        config.public.content.enabled_games = vec!["long-night".to_owned()];
    })
    .await;
    let mut table = server.lobby().await;
    let told =
        json!({ "a_day": 2, "seconds": 300, "not_while_voting": true, "narrator_reads": true });
    // Before the game starts, while anyone can still leave.
    for screen in &mut table.screens {
        assert_eq!(screen.until("lobby").await["private_talk"], told);
    }
    table.screens[NARRATOR].say(&json!("start")).await;
    for screen in &mut table.screens {
        screen.until("view").await;
    }
    table.settle().await;
    for screen in &table.screens {
        assert_eq!(screen.last("side-rooms").unwrap()["limits"], told);
        let channels = screen.last("chat").unwrap()["channels"].clone();
        let mut channels = channels.as_array().unwrap().iter();
        let rooms = channels.find(|c| c["channel"] == side()).unwrap();
        assert_eq!(rooms["overheard"], true);
    }

    let left =
        |table: &Table, who: usize| table.screens[who].last("side-rooms").unwrap()["left"].clone();
    assert_eq!(left(&table, NARRATOR), Value::Null);
    assert_eq!(left(&table, ANA), 2);
    table.side(ANA, json!({ "start": { "with": [1] } })).await;
    table.side(CAI, json!({ "enter": { "room": 1 } })).await;
    assert_eq!(table.say(ANA, "I trust you").await, "sent");
    assert_eq!(table.heard("I trust you"), [NARRATOR, ANA, CAI]);
    // They listen, and that's all.
    assert_eq!(table.say(NARRATOR, "Psst").await, "closed");
    let mut back = server.enter(&table.seats[NARRATOR]).await;
    assert!(back.until("chat").await.to_string().contains("I trust you"));
    let mut back = server.enter(&table.seats[DEE]).await;
    assert!(!back.until("chat").await.to_string().contains("I trust you"));

    // After a second talk, Ana can't start one, go into one or be asked.
    table.side(ANA, json!("leave")).await;
    table.side(ANA, json!({ "start": { "with": [2] } })).await;
    assert_eq!(left(&table, ANA), 1, "nobody has come yet");
    table.side(DEE, json!({ "enter": { "room": 2 } })).await;
    assert_eq!(left(&table, ANA), 0);
    assert_eq!(left(&table, CAI), 1);
    table.side(ANA, json!("leave")).await;
    let before = table.sees(ELI);
    table.side(ANA, json!({ "start": { "with": [3] } })).await;
    assert_eq!(table.sees(ELI), before);
    table.side(CAI, json!({ "ask": { "seat": 0 } })).await;
    assert_eq!(table.sees(ELI), before);
    let others = table.screens[CAI].last("side-rooms").unwrap()["others"].clone();
    assert_eq!(others, json!([2, 3, 4]), "Ana can't be asked");
}

#[tokio::test]
async fn the_narrator_sends_one_player_back_and_has_another_asked_in() {
    let server = Server::start().await;
    let mut table = talking(&server).await;
    let free =
        |table: &Table, who: usize| table.screens[who].last("side-rooms").unwrap()["free"].clone();
    assert_eq!(free(&table, NARRATOR), json!([0, 1, 2, 3, 4]));
    assert_eq!(free(&table, DEE), Value::Null);

    // Only the Narrator can, and whoever is asked chooses.
    let ask = json!({ "ask-into": { "room": 1, "seat": 2 } });
    table.side(ELI, ask.clone()).await;
    assert_eq!(table.sees(DEE)[0].get("you"), None);
    table.side(NARRATOR, ask).await;
    assert_eq!(table.sees(DEE)[0]["you"], "asked");
    assert_eq!(table.sees(ELI)[0].get("asked"), None);
    assert_eq!(table.sees(ELI)[0]["seats"], json!([0, 1]));
    table.side(DEE, json!({ "enter": { "room": 1 } })).await;
    assert_eq!(table.sees(ELI)[0]["seats"], json!([0, 1, 2]));

    let back = json!({ "send-back": { "seat": 0 } });
    table.side(CAI, back.clone()).await;
    assert_eq!(table.sees(ELI)[0]["seats"], json!([0, 1, 2]));
    table.side(NARRATOR, back).await;
    assert_eq!(table.sees(ELI)[0]["seats"], json!([1, 2]));

    // Someone who has turned down anyone inside isn't told they were asked.
    table
        .side(ANA, json!({ "refuse": { "seat": 1, "on": true } }))
        .await;
    table
        .side(NARRATOR, json!({ "ask-into": { "room": 1, "seat": 0 } }))
        .await;
    assert_eq!(table.sees(ANA)[0].get("you"), None);
    assert_eq!(table.sees(NARRATOR)[0].get("asked"), None);
}
