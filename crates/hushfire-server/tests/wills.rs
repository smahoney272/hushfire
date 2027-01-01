//! Wills, notes and deafened players ([ADR 0186](../../../docs/adr/0186-wills-and-deafening.md)), from several
//! browsers' side of the connection, against a real Postgres and Valkey (Docker must be running, unless `pnpm check`
//! shares them): who reads what, and when.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

#[path = "common/team.rs"]
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod team;

use serde_json::{Value, json};

use team::*;

const GAME: &str = "gaslight-row-long-fog";
// A player's screen comes after the Narrator's, so it's at their seat's number and one.
const NARRATOR: usize = 0;
const LODGER: usize = 1;
const INSPECTOR: usize = 2;
const RINGLEADER: usize = 5;
const FORGER: usize = 7;
const EVERYONE: [usize; 8] = [0, 1, 2, 3, 4, 5, 6, 7];
const ROLES: [&str; 7] = [
    "lodger",
    "inspector",
    "physician",
    "watchman",
    "ringleader",
    "firebug",
    "mountebank",
];

async fn open() -> Server {
    Server::start_with(|c| c.public.content.enabled_games = vec![GAME.to_owned()]).await
}

const fn seat(who: usize) -> usize {
    who - 1
}

impl Table {
    async fn settle(&mut self) {
        for _ in 0..2 {
            for screen in &mut self.screens {
                screen.settle().await;
            }
        }
    }

    /// Has the Narrator do something, which has to be accepted.
    async fn act(&mut self, action: Value) {
        self.sends(
            NARRATOR,
            json!({ "act": { "reference": 8, "action": action } }),
        )
        .await;
    }

    async fn sends(&mut self, who: usize, message: Value) {
        self.screens[who].say(&message).await;
        let reply = self.screens[who].until("reply").await;
        assert_eq!(reply["outcome"], "accepted", "{message}");
        // Taken out, so that the next is awaited.
        self.screens[who].heard.retain(|m| m.get("reply").is_none());
        self.settle().await;
    }

    async fn answers(&mut self, who: usize, prompt: &str, answer: Value) {
        let answer = json!({ "prompt": prompt, "answer": answer });
        self.sends(
            who,
            json!({ "answer": { "reference": 7, "answer": answer } }),
        )
        .await;
    }

    fn prompts(&self, who: usize) -> Vec<Value> {
        let view = self.screens[who].last("view").unwrap()["view"].clone();
        let asked = if who == NARRATOR { "narrator" } else { "you" };
        view[asked]["prompts"].as_array().unwrap().clone()
    }

    /// Answers whichever of these someone is asked.
    async fn taps(&mut self, who: usize, labels: &[&str]) {
        let prompts = self.prompts(who);
        let asked = |p: &&Value| labels.iter().any(|label| p["label"] == *label);
        let prompt = prompts.iter().find(asked);
        let prompt = prompt.unwrap_or_else(|| panic!("none of {labels:?} in {prompts:?}"));
        let id = prompt["id"].as_str().unwrap().to_owned();
        self.answers(who, &id, json!("acknowledge")).await;
    }

    async fn goes(&mut self, who: usize, to: usize) {
        let id = self.prompts(who)[0]["id"].as_str().unwrap().to_owned();
        self.answers(who, &id, json!({ "seats": [seat(to)] })).await;
    }

    fn phase(&self) -> Value {
        self.screens[NARRATOR].last("view").unwrap()["view"]["table"]["phase"].clone()
    }

    /// Has the ringleader stay in, so the rules don't choose for them.
    async fn nobody_is_killed(&mut self) {
        let id = self.prompts(RINGLEADER)[0]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        self.answers(RINGLEADER, &id, json!("pass")).await;
    }

    /// Ends the night, and whatever comes before the day.
    async fn day(&mut self) {
        while self.phase() != "day" {
            self.taps(NARRATOR, &["close-slot", "end-night", "advance"])
                .await;
        }
    }

    /// Has someone keep a page, and returns what became of it.
    async fn keep(&mut self, who: usize, page: &str, words: &str) -> String {
        let keep = json!({ "reference": 5, "page": page, "words": words });
        self.asks(who, json!({ "keep": keep })).await
    }

    async fn says(&mut self, who: usize, words: &str) -> String {
        let say = json!({ "reference": 5, "channel": { "id": "street" }, "words": words });
        self.asks(who, json!({ "say": say })).await
    }

    async fn asks(&mut self, who: usize, message: Value) -> String {
        self.screens[who].say(&message).await;
        self.settle().await;
        let sent = self.screens[who].last("sent").unwrap();
        sent["refused"].as_str().unwrap_or("sent").to_owned()
    }

    async fn dies(&mut self, who: usize) {
        self.act(json!({ "set-alive": { "seat": seat(who), "alive": false } }))
            .await;
    }

    /// Who has been sent these words, by where their screens are.
    fn heard(&self, words: &str) -> Vec<usize> {
        let has = |screen: &Screen| screen.heard.iter().any(|m| m.to_string().contains(words));
        let screens = self.screens.iter().enumerate();
        screens.filter(|(_, s)| has(s)).map(|(at, _)| at).collect()
    }

    /// The messages someone's been sent that were found with the dead.
    fn found(&self, who: usize) -> Vec<Value> {
        let messages = self.screens[who].heard.iter();
        let messages = messages.filter_map(|m| m.get("message").cloned());
        messages.filter(|m| m.get("found").is_some()).collect()
    }

    /// The pages someone was last told they can write.
    fn pages(&self, who: usize) -> Value {
        let told = |m: &Value| m.get("channels").or_else(|| m.get("chat")).cloned();
        let last = self.screens[who].heard.iter().rev().find_map(told).unwrap();
        last.get("pages").cloned().unwrap_or_else(|| json!([]))
    }
}

/// The first night of a game of seven, with a role each.
async fn night(server: &Server) -> Table {
    let mut table = server.lobby_with(&json!({ "game": GAME })).await;
    for name in ["Gus", "Hal"] {
        let room = table.seats[0].room.clone();
        let seat = server.try_join(&room, name).await.unwrap();
        table.screens.push(server.enter(&seat).await);
        table.seats.push(seat);
    }
    table.screens[NARRATOR].say(&json!("start")).await;
    for screen in &mut table.screens {
        screen.until("view").await;
    }
    table.settle().await;
    for (at, role) in ROLES.iter().enumerate() {
        table
            .answers(
                NARRATOR,
                &format!("assign-{at}"),
                json!({ "options": [role] }),
            )
            .await;
    }
    table.taps(NARRATOR, &["reveal"]).await;
    for who in 1..=ROLES.len() {
        table.taps(who, &["see-role"]).await;
    }
    let forger = json!({ "seat": seat(FORGER), "role": "forger", "tell": true });
    table.act(json!({ "set-role": forger })).await;
    table
}

#[tokio::test]
async fn a_will_is_its_writers_alone_until_theyre_dead_and_then_everyones_once() {
    let server = open().await;
    let mut table = night(&server).await;
    assert_eq!(table.keep(LODGER, "will", "I saw the cabman").await, "sent");
    assert_eq!(table.heard("I saw the cabman"), [LODGER]);
    let will = json!([{ "page": "will", "words": "I saw the cabman" }]);
    assert_eq!(table.pages(LODGER), will);
    // Not a page they have, and none of the Narrator's.
    assert_eq!(table.keep(LODGER, "note", "Ha").await, "closed");
    assert_eq!(table.keep(NARRATOR, "will", "Ha").await, "closed");

    table.dies(LODGER).await;
    assert_eq!(table.heard("I saw the cabman"), EVERYONE);
    for who in EVERYONE {
        let found = table.found(who);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0]["found"], json!({ "seat": 0, "page": "will" }));
        assert_eq!(found[0]["channel"], json!({ "id": "street" }));
        assert_eq!(found[0].get("editable"), None);
    }
    assert_eq!(
        table.pages(LODGER),
        json!([]),
        "the dead write nothing more"
    );
    assert_eq!(table.keep(LODGER, "will", "Wait").await, "closed");

    // Going back over it and through it again reads it out no second time.
    table.act(json!("undo")).await;
    table.dies(LODGER).await;
    assert_eq!(table.found(INSPECTOR).len(), 1);
}

#[tokio::test]
async fn only_the_narrator_is_told_of_a_forgery_and_who_left_a_note() {
    let server = open().await;
    let mut table = night(&server).await;
    // Someone made the forger in the night has nothing to do until the next one.
    table.nobody_is_killed().await;
    table.day().await;
    while table.phase() != "night" {
        table
            .taps(NARRATOR, &["advance", "end-voting", "close-vote"])
            .await;
    }
    table.keep(LODGER, "will", "The real one").await;
    assert_eq!(
        table.keep(FORGER, "forgery", "I was the syndicate's").await,
        "sent"
    );
    assert_eq!(table.keep(RINGLEADER, "note", "Goodnight").await, "sent");
    assert_eq!(table.keep(FORGER, "will", "Not this one").await, "sent");
    table.goes(FORGER, LODGER).await;
    table.goes(RINGLEADER, LODGER).await;
    assert_eq!(table.found(INSPECTOR), [Value::Null; 0], "nobody knows yet");
    table.day().await;

    assert_eq!(table.heard("The real one"), [LODGER]);
    assert_eq!(table.heard("Not this one"), [FORGER]);
    for who in EVERYONE {
        let found = table.found(who);
        let pages: Vec<&str> = found
            .iter()
            .map(|m| m["found"]["page"].as_str().unwrap())
            .collect();
        let writers: Vec<Option<u64>> = found.iter().map(|m| m["from"]["seat"].as_u64()).collect();
        let (forger, killer) = (Some(6), Some(4));
        let expected = match who {
            NARRATOR => (vec!["forgery", "note"], vec![forger, killer]),
            FORGER => (vec!["will", "note"], vec![forger, None]),
            RINGLEADER => (vec!["will", "note"], vec![None, killer]),
            _ => (vec!["will", "note"], vec![None, None]),
        };
        assert_eq!((pages, writers), expected, "screen {who}");
    }
}

#[tokio::test]
async fn nothing_is_read_out_for_someone_whos_been_muted_and_pages_go_once_the_game_is_over() {
    let server = open().await;
    let mut table = night(&server).await;
    table.keep(LODGER, "will", "Nobody reads this").await;
    table.keep(INSPECTOR, "will", "Nor this").await;
    let kept = "SELECT count(*) FROM room_people WHERE pages IS NOT NULL";
    let count: i64 = sqlx::query_scalar(kept)
        .fetch_one(&server.owner)
        .await
        .unwrap();
    assert_eq!(count, 2);
    // They joined first, after the Narrator.
    let mute = json!({ "mute": { "about": { "person": 1 }, "muted": true } });
    table.screens[NARRATOR].say(&mute).await;
    table.settle().await;
    assert_eq!(table.keep(LODGER, "will", "Please").await, "muted");
    table.dies(LODGER).await;
    assert_eq!(table.heard("Nobody reads this"), [LODGER]);

    table.nobody_is_killed().await;
    // Only the syndicate are left standing, so the game ends at dawn.
    for who in [3, 4, 6] {
        table.dies(who).await;
    }
    while table.screens[NARRATOR].last("view").unwrap()["view"]["table"]["status"] != "ended" {
        table
            .taps(NARRATOR, &["close-slot", "end-night", "advance"])
            .await;
    }
    let count: i64 = sqlx::query_scalar(kept)
        .fetch_one(&server.owner)
        .await
        .unwrap();
    assert_eq!(count, 0);
    assert_eq!(table.heard("Nor this"), [INSPECTOR]);
}

#[tokio::test]
async fn wills_are_deleted_when_chat_is() {
    let server = open().await;
    let mut table = night(&server).await;
    table.keep(LODGER, "will", "Old news").await;
    let age =
        "UPDATE room_people SET pages_at = now() - interval '31 days' WHERE pages IS NOT NULL";
    server.sql(age).await;
    let keeping = hushfire_server::retention::Keeping::default();
    let tenant = &server.state.tenant.id;
    hushfire_server::retention::sweep(&server.state.db, tenant, keeping)
        .await
        .unwrap();
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM room_people WHERE pages IS NOT NULL")
        .fetch_one(&server.owner)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn someone_deafened_reads_only_the_narrator_and_themself() {
    let server = open().await;
    let mut table = night(&server).await;
    table.nobody_is_killed().await;
    table.day().await;
    let state = |on: bool| json!({ "set-state": { "seat": 1, "state": "deafened", "on": on } });
    table.act(state(true)).await;
    let channels = table.screens[INSPECTOR].last("channels").unwrap()["channels"].clone();
    let street = channels.as_array().unwrap().iter();
    let mut street = street.filter(|c| c["channel"] == json!({ "id": "street" }));
    let street = street.next().unwrap();
    assert_eq!(
        (&street["deaf"], &street["write"]),
        (&json!(true), &json!(true))
    );

    assert_eq!(table.says(LODGER, "Can they hear me").await, "sent");
    assert_eq!(table.heard("Can they hear me"), [0, 1, 3, 4, 5, 6, 7]);
    assert_eq!(table.says(INSPECTOR, "What").await, "sent");
    assert_eq!(table.heard("\"What\""), EVERYONE);
    assert_eq!(table.says(NARRATOR, "Hush now").await, "sent");
    assert_eq!(table.heard("Hush now"), EVERYONE);

    table.act(state(false)).await;
    assert_eq!(table.says(LODGER, "And now").await, "sent");
    assert_eq!(table.heard("And now"), EVERYONE);
}
