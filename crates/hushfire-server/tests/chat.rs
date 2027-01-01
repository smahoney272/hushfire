//! Text chat in online rooms ([ADR 0064](../../../docs/adr/0064-chat-in-rooms.md)), from several browsers'
//! side of the connection, against a real Postgres and Valkey (Docker must be running, unless
//! `pnpm check` shares them): who's sent each message, and who can't tell it was written.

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
use hushfire_server::account::store as accounts;
use hushfire_server::retention::{self, Keeping};
use hushfire_server::room::words::ListedSites;
use serde_json::{Value, json};

use team::*;

/// What each player is dealt, by seat. A player's screen comes after the Narrator's, so it's at their
/// seat's number and one.
const ROLES: [&str; 5] = ["werewolf", "seer", "protector", "hunter", "villager"];
const NARRATOR: usize = 0;
const WOLF: usize = 1;
const SEER: usize = 2;
const DEE: usize = 3;

fn room() -> Value {
    json!({})
}

fn game(channel: &str) -> Value {
    json!({ "id": channel })
}

fn line(seat: u16) -> Value {
    json!({ "id": "narrator", "line": seat })
}

impl Table {
    /// Takes in everything that follows from what anyone has sent.
    async fn settle(&mut self) {
        for _ in 0..2 {
            for screen in &mut self.screens {
                screen.settle().await;
            }
        }
    }

    /// Has someone write, and returns what became of it once everyone has heard.
    async fn say(&mut self, who: usize, channel: Value, words: &str) -> String {
        let outcome = self.screens[who].write(channel, words).await;
        self.settle().await;
        outcome
    }

    /// Who has been sent these words, by where their screens are.
    fn heard(&self, words: &str) -> Vec<usize> {
        let has = |screen: &Screen| screen.heard.iter().any(|m| m.to_string().contains(words));
        let screens = self.screens.iter().enumerate();
        screens.filter(|(_, s)| has(s)).map(|(at, _)| at).collect()
    }

    async fn answer(&mut self, who: usize, prompt: &str, answer: Value) {
        let screen = &mut self.screens[who];
        let id = screen
            .find(prompt)
            .unwrap_or_else(|| panic!("no `{prompt}`"));
        let answer = json!({ "prompt": id, "answer": answer });
        let asked = json!({ "answer": { "reference": 7, "answer": answer } });
        screen.say(&asked).await;
        screen.accepted(7).await;
        self.settle().await;
    }

    async fn act(&mut self, action: Value) {
        let act = json!({ "act": { "reference": 8, "action": action } });
        let screen = &mut self.screens[NARRATOR];
        screen.say(&act).await;
        screen.accepted(8).await;
        self.settle().await;
    }
}

impl Screen {
    /// Waits for the reply to what was asked with this reference, which has to be that it was done.
    async fn accepted(&mut self, reference: u32) {
        loop {
            let message = self.read().await.unwrap();
            if message["reply"]["reference"] == reference {
                assert_eq!(message["reply"]["outcome"], "accepted");
                return;
            }
        }
    }

    async fn write(&mut self, channel: Value, words: &str) -> String {
        let say = json!({ "say": { "reference": 5, "channel": channel, "words": words } });
        self.say(&say).await;
        loop {
            let message = self.read().await.unwrap();
            if message["sent"]["reference"] == 5 {
                return message["sent"]["refused"]
                    .as_str()
                    .unwrap_or("sent")
                    .to_owned();
            }
        }
    }

    /// The id of a prompt they can answer, by its id or its label.
    fn find(&self, name: &str) -> Option<Value> {
        let view = &self.last("view").unwrap()["view"];
        let (narrator, you) = (&view["narrator"]["prompts"], &view["you"]["prompts"]);
        let prompts = narrator.as_array().or(you.as_array()).unwrap();
        let mut named = prompts
            .iter()
            .filter(|p| p["id"] == name || p["label"] == name);
        named.next().map(|p| p["id"].clone())
    }

    fn has(&self, prompt: &str) -> bool {
        self.find(prompt).is_some()
    }

    /// Where they can read, and whether they can write there, as they were last told.
    fn channels(&self) -> Vec<(String, bool)> {
        let told = self.heard.iter().rev().find_map(|m| {
            let at = m.get("chat").or(m.get("channels"));
            at.map(|told| told["channels"].as_array().unwrap().clone())
        });
        let named = |c: Value| {
            let id = c["channel"]["id"].as_str().unwrap_or("room").to_owned();
            let line = c["channel"]["line"].as_u64();
            let id = line.map_or(id.clone(), |seat| format!("{id} {seat}"));
            (id, c["write"].as_bool().unwrap())
        };
        told.unwrap().into_iter().map(named).collect()
    }

    /// Changes a message, and says what became of it.
    async fn edit(&mut self, message: &Value, words: &str) -> String {
        let edit = json!({ "edit": { "reference": 6, "message": message, "words": words } });
        self.say(&edit).await;
        loop {
            let read = self.read().await.unwrap();
            if read["sent"]["reference"] == 6 {
                let refused = read["sent"]["refused"].as_str();
                return refused.unwrap_or("sent").to_owned();
            }
        }
    }

    fn message(&self, words: &str) -> Value {
        let mut messages = self.heard.iter().filter_map(|m| m.get("message"));
        let found = messages.find(|m| m["says"]["words"]["words"] == words);
        found.unwrap_or_else(|| panic!("no {words:?}")).clone()
    }

    fn muted(&self) -> Value {
        let mut told = self.heard.iter().rev();
        let last = told.find_map(|m| m.get("chat").or(m.get("channels")));
        last.unwrap()["muted"].clone()
    }
}

/// The words of a chat someone was sent whole.
fn words(chat: &Value) -> Vec<&str> {
    let messages = chat["messages"].as_array().unwrap().iter();
    messages
        .map(|m| m["says"]["words"]["words"].as_str().unwrap_or("removed"))
        .collect()
}

fn can(channel: &str, write: bool) -> (String, bool) {
    (channel.to_owned(), write)
}

/// A game on its first night, with everyone's role seen.
async fn at_night(server: &Server) -> Table {
    let mut table = server.playing().await;
    table.settle().await;
    for (seat, role) in ROLES.iter().enumerate() {
        let dealt = json!({ "options": [role] });
        table
            .answer(NARRATOR, &format!("assign-{seat}"), dealt)
            .await;
    }
    table.answer(NARRATOR, "reveal", json!("acknowledge")).await;
    for player in 1..=5 {
        table.answer(player, "see-role", json!("acknowledge")).await;
    }
    table
}

#[tokio::test]
async fn everyone_in_the_lobby_talks_and_whoever_comes_later_reads_it() {
    let server = Server::start().await;
    let mut table = server.lobby().await;
    table.settle().await;
    assert_eq!(table.screens[1].channels(), [can("room", true)]);
    assert_eq!(table.say(1, room(), "  Hello \n").await, "sent");
    assert_eq!(table.heard("Hello"), [0, 1, 2, 3, 4, 5]);
    let to_ana = table.screens[1].message("Hello");
    assert_eq!(to_ana["yours"], true);
    let to_cai = table.screens[2].message("Hello");
    assert_eq!(to_cai["yours"], false);
    assert_eq!(to_cai["from"], json!({ "person": 1, "name": "Ana" }));

    let gus = server.try_join(&table.seats[0].room, "Gus").await.unwrap();
    let mut gus = server.enter(&gus).await;
    let chat = gus.until("chat").await;
    assert_eq!(words(&chat), ["Hello"]);
    assert_eq!(chat["messages"][0]["from"]["name"], "Ana");

    // The words are never logged, and only whoever wrote them is on them.
    let kept: Vec<(String, i32, Option<Vec<i32>>)> =
        sqlx::query_as("SELECT words, person, readers FROM room_messages")
            .fetch_all(&server.owner)
            .await
            .unwrap();
    assert_eq!(kept, [("Hello".to_owned(), 1, None)]);
}

#[tokio::test]
async fn only_whoever_is_in_a_channel_is_sent_what_is_written_there_or_can_tell_it_was() {
    let server = Server::start().await;
    let mut table = at_night(&server).await;
    let wolf = [
        can("room", false),
        can("narrator 0", true),
        can("square", false),
        can("werewolves", true),
    ];
    assert_eq!(table.screens[WOLF].channels(), wolf);
    let dee = [
        can("room", false),
        can("narrator 2", true),
        can("square", false),
    ];
    assert_eq!(table.screens[DEE].channels(), dee);

    // What the werewolf writes reaches the Narrator, and nobody else hears a thing.
    let before: Vec<usize> = table.screens.iter().map(|s| s.heard.len()).collect();
    assert_eq!(
        table.say(WOLF, game("werewolves"), "Dee tonight").await,
        "sent"
    );
    assert_eq!(table.heard("Dee tonight"), [NARRATOR, WOLF]);
    let secret = table.screens[WOLF].message("Dee tonight")["id"].clone();
    // So does what Dee writes to the Narrator, and what they write back.
    assert_eq!(table.say(DEE, line(2), "Am I the protector?").await, "sent");
    assert_eq!(table.heard("Am I the protector?"), [NARRATOR, DEE]);
    assert_eq!(table.say(NARRATOR, line(2), "You are").await, "sent");
    assert_eq!(table.heard("You are"), [NARRATOR, DEE]);
    for (at, screen) in table.screens.iter().enumerate() {
        if ![NARRATOR, WOLF, DEE].contains(&at) {
            assert_eq!(screen.heard.len(), before[at], "screen {at}");
        }
    }

    // Writing where they aren't is refused just as if it weren't there, and so is a line of someone
    // else's, the square at night, and the room's own channel during a game.
    for elsewhere in [game("werewolves"), game("nonsense"), game("dead"), line(2)] {
        assert_eq!(table.say(SEER, elsewhere, "Psst").await, "closed");
    }
    assert_eq!(table.say(SEER, game("square"), "Psst").await, "closed");
    assert_eq!(table.say(SEER, room(), "Psst").await, "closed");
    assert_eq!(table.heard("Psst"), Vec::<usize>::new());

    // Nor does asking about a message they can't read say it's there.
    for channel in [game("werewolves"), game("square"), room()] {
        let ask = json!({ "earlier": { "channel": channel, "before": secret } });
        table.screens[SEER].say(&ask).await;
        table.screens[SEER].settle().await;
        let earlier = table.screens[SEER].last("earlier").unwrap();
        assert_eq!(
            earlier,
            json!({ "channel": channel, "messages": [], "more": false })
        );
    }
    let unsay = json!({ "unsay": { "message": secret } });
    table.screens[SEER].say(&unsay).await;
    table.settle().await;
    assert!(table.screens[WOLF].last("unsaid").is_none());

    // Coming back shows each of them the same again.
    for (who, expected) in [
        (WOLF, vec!["Dee tonight"]),
        (DEE, vec!["Am I the protector?", "You are"]),
        (SEER, vec![]),
        (
            NARRATOR,
            vec!["Dee tonight", "Am I the protector?", "You are"],
        ),
    ] {
        let mut back = server.enter(&table.seats[who]).await;
        assert_eq!(words(&back.until("chat").await), expected, "screen {who}");
    }
}

#[tokio::test]
async fn whoever_joins_a_channel_sees_only_whats_written_from_then_on() {
    let server = Server::start().await;
    let mut table = at_night(&server).await;
    let dies = |seat: u16| json!({ "set-alive": { "seat": seat, "alive": false } });
    table.act(dies(4)).await;
    assert_eq!(table.say(5, game("dead"), "It was Ana").await, "sent");
    assert_eq!(table.heard("It was Ana"), [NARRATOR, 5]);
    // Dee joins the dead, and isn't sent what was said before.
    table.act(dies(2)).await;
    assert!(table.screens[DEE].channels().contains(&can("dead", true)));
    assert_eq!(table.say(5, game("dead"), "Hello Dee").await, "sent");
    assert_eq!(table.heard("Hello Dee"), [NARRATOR, DEE, 5]);
    let mut back = server.enter(&table.seats[DEE]).await;
    assert_eq!(words(&back.until("chat").await), ["Hello Dee"]);
    // Alive again, they can't read on, but keep what they've read.
    table
        .act(json!({ "set-alive": { "seat": 2, "alive": true } }))
        .await;
    assert!(!table.screens[DEE].channels().contains(&can("dead", true)));
    assert_eq!(table.say(5, game("dead"), "Bye Dee").await, "sent");

    assert_eq!(table.heard("Bye Dee"), [NARRATOR, 5]);
}

#[tokio::test]
async fn someone_without_a_seat_reads_only_what_everyone_can() {
    let server = Server::start().await;
    let mut table = at_night(&server).await;
    let gus = server.try_join(&table.seats[0].room, "Gus").await.unwrap();
    let mut gus = server.enter(&gus).await;
    gus.until("chat").await;
    assert_eq!(gus.channels(), [can("room", false), can("square", false)]);
    table.say(WOLF, game("werewolves"), "Dee tonight").await;
    table
        .say(NARRATOR, game("square"), "Night has fallen")
        .await;
    gus.settle().await;
    table.screens.push(gus);
    assert_eq!(table.heard("Dee tonight"), [NARRATOR, WOLF]);
    assert_eq!(table.heard("Night has fallen"), [0, 1, 2, 3, 4, 5, 6]);
    assert_eq!(table.say(6, game("square"), "Hi").await, "closed");
}

#[tokio::test]
async fn a_co_narrator_reads_everything_until_they_stop() {
    let server = Server::start().await;
    let mut table = at_night(&server).await;
    let gus = server.try_join(&table.seats[0].room, "Gus").await.unwrap();
    let mut gus = server.enter(&gus).await;
    gus.until("chat").await;
    table.screens.push(gus);
    table.say(WOLF, game("werewolves"), "Dee tonight").await;
    assert_eq!(table.heard("Dee tonight"), [NARRATOR, WOLF]);
    let help = |helps: bool| json!({ "help": { "reference": 9, "person": 6, "helps": helps } });
    table.screens[NARRATOR].say(&help(true)).await;
    table.settle().await;
    let chat = table.screens[6].last("chat").unwrap();
    assert_eq!(
        words(&chat),
        ["Dee tonight"],
        "they're sent what was said before"
    );
    table.say(WOLF, game("werewolves"), "Or Eli").await;
    assert_eq!(table.heard("Or Eli"), [NARRATOR, WOLF, 6]);
    // What they write is marked as from someone who runs the game.
    assert_eq!(table.say(6, line(0), "Not Eli").await, "sent");
    assert_eq!(table.heard("Not Eli"), [NARRATOR, WOLF, 6]);
    assert_eq!(
        table.screens[WOLF].message("Not Eli")["from"]["narrator"],
        true
    );
    table.screens[NARRATOR].say(&help(false)).await;
    table.settle().await;
    table.say(WOLF, game("werewolves"), "Settled").await;
    assert_eq!(table.heard("Settled"), [NARRATOR, WOLF]);
}

#[tokio::test]
async fn once_a_game_is_over_everyone_talks_in_the_room_and_a_new_one_starts_clean() {
    let server = Server::start().await;
    let mut table = at_night(&server).await;
    table.say(WOLF, game("werewolves"), "Dee tonight").await;
    // The town wins once the night with the last werewolf's death is over.
    table
        .act(json!({ "set-alive": { "seat": 0, "alive": false } }))
        .await;
    let status = |table: &Table| {
        table.screens[SEER].last("view").unwrap()["view"]["table"]["status"].clone()
    };
    while status(&table) != "ended" {
        let on = ["close-slot", "end-night", "advance"];
        let on = on
            .into_iter()
            .find(|name| table.screens[NARRATOR].has(name));
        table
            .answer(NARRATOR, on.unwrap(), json!("acknowledge"))
            .await;
    }
    for screen in &table.screens {
        let writable = screen.channels().into_iter().filter(|(_, write)| *write);
        assert_eq!(writable.collect::<Vec<_>>(), [can("room", true)]);
    }
    assert_eq!(table.say(WOLF, game("werewolves"), "Oops").await, "closed");
    assert_eq!(table.say(SEER, room(), "Well played").await, "sent");
    assert_eq!(table.heard("Well played"), [0, 1, 2, 3, 4, 5]);
    // The end shows nobody what was written in private.
    assert_eq!(table.heard("Dee tonight"), [NARRATOR, WOLF]);

    table.screens[NARRATOR].say(&json!("lobby")).await;
    table.settle().await;
    let chat = table.screens[WOLF].last("chat").unwrap();
    assert_eq!(words(&chat), ["Well played"]);
    assert_eq!(table.screens[WOLF].channels(), [can("room", true)]);
}

#[tokio::test]
async fn a_message_can_be_taken_down_by_whoever_wrote_it_or_the_narrator() {
    let server = Server::start().await;
    let mut table = server.lobby().await;
    for words in ["One", "Two"] {
        assert_eq!(table.say(1, room(), words).await, "sent");
    }
    let id = |table: &Table, words: &str| table.screens[1].message(words)["id"].clone();
    let (one, two) = (id(&table, "One"), id(&table, "Two"));
    // Cai can't.
    let unsay = |message: &Value| json!({ "unsay": { "message": message } });
    table.screens[2].say(&unsay(&one)).await;
    table.settle().await;
    assert!(table.screens[1].last("unsaid").is_none());

    table.screens[1].say(&unsay(&one)).await;
    table.settle().await;
    for screen in &table.screens {
        let told = screen.last("unsaid").unwrap();
        assert_eq!(told, json!({ "message": one, "by": "writer" }));
    }
    table.screens[NARRATOR].say(&unsay(&two)).await;
    table.settle().await;
    let told = table.screens[3].last("unsaid").unwrap();
    assert_eq!(told, json!({ "message": two, "by": "narrator" }));

    // The words don't come back, for anyone, but are kept for moderators.
    let mut back = server.enter(&table.seats[NARRATOR]).await;
    let chat = back.until("chat").await;
    assert_eq!(words(&chat), ["removed", "removed"]);
    assert_eq!(chat["messages"][0]["says"], json!({ "removed": "writer" }));
    let kept: Vec<String> = sqlx::query_scalar("SELECT words FROM room_messages ORDER BY sequence")
        .fetch_all(&server.owner)
        .await
        .unwrap();
    assert_eq!(kept, ["One", "Two"]);
}

#[tokio::test]
async fn someone_the_narrator_mutes_can_write_only_to_them_and_nobody_else_is_told() {
    let server = Server::start().await;
    let mut table = at_night(&server).await;
    // Only the Narrator can, and not themself.
    let mute = |about: Value, muted: bool| json!({ "mute": { "about": about, "muted": muted } });
    table.screens[SEER]
        .say(&mute(json!({ "seat": 0 }), true))
        .await;
    table.screens[NARRATOR].say(&mute(person(0), true)).await;
    table.settle().await;
    assert_eq!(table.screens[NARRATOR].muted(), json!([]));

    let before = table.screens[SEER].heard.len();
    table.screens[NARRATOR]
        .say(&mute(json!({ "seat": 0 }), true))
        .await;
    table.settle().await;
    assert_eq!(table.screens[NARRATOR].muted(), json!([1]));
    assert_eq!(table.screens[WOLF].muted(), json!([1]));
    assert_eq!(table.screens[SEER].muted(), json!([]));
    assert_eq!(table.screens[SEER].heard.len(), before);
    assert_eq!(table.say(WOLF, game("werewolves"), "Hey").await, "muted");
    assert_eq!(table.say(WOLF, line(0), "Why?").await, "sent");

    // It lasts, until the Narrator undoes it.
    let mut back = server.enter(&table.seats[WOLF]).await;
    assert_eq!(back.until("chat").await["muted"], json!([1]));
    let muted: Vec<i32> = sqlx::query_scalar("SELECT person FROM room_people WHERE muted")
        .fetch_all(&server.owner)
        .await
        .unwrap();
    assert_eq!(muted, [1]);
    table.screens[NARRATOR].say(&mute(person(1), false)).await;
    table.settle().await;
    assert_eq!(table.say(WOLF, game("werewolves"), "Hey").await, "sent");
    // Each went in the audit log, and what wasn't theirs to do didn't.
    assert_eq!(server.log().await, ["chat-muted", "chat-muted"]);
}

#[tokio::test]
async fn the_narrator_can_send_a_player_out_and_give_their_seat_to_someone_else() {
    let server = Server::start().await;
    let mut table = at_night(&server).await;
    let out = |who: Value| json!({ "send-out": { "who": who } });
    // Nobody else can, and the Narrator can't go.
    table.screens[SEER].say(&out(json!({ "seat": 0 }))).await;
    table.screens[NARRATOR].say(&out(person(0))).await;
    table.settle().await;
    assert_eq!(server.log().await, [""; 0]);

    table.screens[NARRATOR]
        .say(&out(json!({ "seat": 0 })))
        .await;
    assert_eq!(table.screens[WOLF].ends().await["reason"], "removed");
    assert_eq!(server.log().await, ["person-removed"]);
    let back = server.enter(&table.seats[WOLF]).await.ends().await;
    assert_eq!(back["reason"], "not-found", "their place is gone");

    // Whoever comes next can take over from them.
    let pass = server.try_join(&table.seats[0].room, "Gus").await.unwrap();
    let mut gus = server.enter(&pass).await;
    gus.settle().await;
    let view = gus.last("view").unwrap()["view"].clone();
    assert!(view["table"].is_object(), "they see the table: {view}");
    assert!(view["you"].is_null(), "they only watch: {view}");
    let number = table.seats.len();
    let give = json!({ "replace": { "reference": 9, "person": number, "seat": 0 } });
    table.screens[NARRATOR].say(&give).await;
    let outcome = loop {
        let heard = table.screens[NARRATOR].read().await.unwrap();
        if heard["reply"]["reference"] == 9 {
            break heard["reply"]["outcome"].clone();
        }
    };
    assert_eq!(outcome, "accepted");
    drop(gus);
    let mut gus = server.enter(&pass).await;
    assert_eq!(gus.until("view").await["view"]["you"]["seat"], 0);
}

#[tokio::test]
async fn a_message_has_to_have_words_that_are_allowed_and_not_too_many_at_once() {
    let server = Server::start().await;
    let mut table = server.lobby().await;
    for (words, refused) in [
        ("  ", "no-words"),
        ("a\u{202E}b", "no-words"),
        (&"x".repeat(501), "too-long"),
        ("you f4ggot", "blocked-word"),
    ] {
        assert_eq!(table.say(1, room(), words).await, refused, "{words}");
    }
    for _ in 0..6 {
        assert_eq!(table.screens[1].write(room(), "Again").await, "sent");
    }
    assert_eq!(table.screens[1].write(room(), "Again").await, "too-fast");
    assert_eq!(table.screens[2].write(room(), "Me too").await, "sent");
}

#[tokio::test]
async fn links_work_where_the_rules_let_them() {
    let server = Server::start_with(|config| {
        config.links = ListedSites::new(&["example.org".to_owned()]).unwrap();
    })
    .await;
    let said = "https://example.org/rules https://example.net";
    for (audience, works) in [
        ("mixed", json!(["https://example.org/rules"])),
        (
            "adults-only",
            json!(["https://example.org/rules", "https://example.net"]),
        ),
    ] {
        let body = json!({ "who": { "name": "Nia" }, "born": born(), "audience": audience });
        let (status, seat) = server.stranger(Method::POST, "/api/rooms", body).await;
        assert_eq!(status, StatusCode::CREATED, "{seat}");
        let mut nia = server.enter(&serde_json::from_value(seat).unwrap()).await;
        assert_eq!(nia.write(room(), said).await, "sent");
        let message = nia.message(said);
        assert_eq!(message["says"]["words"]["links"], works, "{audience}");
    }
}

#[tokio::test]
async fn earlier_messages_come_a_page_at_a_time() {
    let server = Server::start().await;
    let table = server.lobby().await;
    sqlx::query(
        "INSERT INTO room_messages (tenant, id, room, person, words)
         SELECT tenant, gen_random_uuid(), id, 1, 'Message ' || n
         FROM rooms, generate_series(1, 120) AS n ORDER BY n",
    )
    .execute(&server.owner)
    .await
    .unwrap();
    let mut back = server.enter(&table.seats[2]).await;
    let chat = back.until("chat").await;
    assert_eq!(words(&chat).len(), 50);
    assert_eq!(words(&chat)[49], "Message 120");
    assert_eq!(chat["more"], json!([{}]));
    let mut first = chat["messages"][0]["id"].clone();
    for (count, oldest, more) in [(50, "Message 21", true), (20, "Message 1", false)] {
        back.heard.clear();
        let ask = json!({ "earlier": { "channel": room(), "before": first } });
        back.say(&ask).await;
        let earlier = back.until("earlier").await;
        assert_eq!(words(&earlier).len(), count);
        assert_eq!(words(&earlier)[0], oldest);
        assert_eq!(earlier["more"], more);
        first = earlier["messages"][0]["id"].clone();
    }
}

#[tokio::test]
async fn messages_go_after_30_days_and_with_the_account_that_wrote_them() {
    let server = Server::start().await;
    let mut table = server.lobby().await;
    // Ana wrote this before they signed up, and Cai never does.
    table.say(1, room(), "From Ana").await;
    table.say(2, room(), "From Cai").await;
    let ana = server.sign_up("ana").await;
    let (status, _) = server.keep(&ana, &table.seats[1]).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    table.say(1, room(), "Signed in").await;
    let (_, data) = server.get("/api/account/data", &ana).await;
    let mine: Vec<&str> = data["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["words"].as_str().unwrap())
        .collect();
    assert_eq!(mine, ["From Ana", "Signed in"]);

    let kept = async || -> Vec<String> {
        sqlx::query_scalar("SELECT words FROM room_messages ORDER BY sequence")
            .fetch_all(&server.owner)
            .await
            .unwrap()
    };
    let (db, tenant) = (&server.state.db, &server.state.tenant.id);
    server
        .sql("UPDATE accounts SET deletion_due = now() - interval '1 day'")
        .await;
    assert_eq!(accounts::sweep(db, tenant).await.unwrap().accounts, 1);
    assert_eq!(kept().await, ["From Cai"]);

    retention::sweep(db, tenant, Keeping::default())
        .await
        .unwrap();
    assert_eq!(kept().await, ["From Cai"]);
    server
        .sql("UPDATE room_messages SET sent_at = now() - interval '30 days'")
        .await;
    let mut back = server.enter(&table.seats[2]).await;
    assert_eq!(words(&back.until("chat").await), Vec::<&str>::new());
    retention::sweep(db, tenant, Keeping::default())
        .await
        .unwrap();
    assert_eq!(kept().await, Vec::<String>::new());
}

#[tokio::test]
async fn a_room_for_people_playing_in_person_has_no_chat() {
    let server = Server::start().await;
    let body = json!({
        "who": { "name": "Nia" }, "born": born(), "relay": { "proof": "ab".repeat(32) },
    });
    let (status, seat) = server.stranger(Method::POST, "/api/rooms", body).await;
    assert_eq!(status, StatusCode::CREATED, "{seat}");
    let mut nia = server.enter(&serde_json::from_value(seat).unwrap()).await;
    assert_eq!(nia.write(room(), "Hello").await, "closed");
    assert!(nia.last("chat").is_none());
    assert!(nia.last("channels").is_none());
}

/// The chat's rules, as someone was last told them.
fn rules(screen: &Screen) -> Value {
    let mut told = screen.heard.iter().rev();
    let last = told.find_map(|m| m.get("chat").or(m.get("channels")));
    last.unwrap()["rules"].clone()
}

#[tokio::test]
async fn slow_mode_has_everyone_wait_but_whoever_runs_the_room() {
    let server = Server::start().await;
    let mut table = at_night(&server).await;
    let slow = json!({ "set-chat-rules": { "slow": 600, "filter": false } });
    // Players can't choose, and nobody can choose a wait that's none or endless.
    table.screens[SEER].say(&slow).await;
    for wait in [0, 3601] {
        let bad = json!({ "set-chat-rules": { "slow": wait, "filter": false } });
        table.screens[NARRATOR].say(&bad).await;
    }
    table.settle().await;
    assert_eq!(rules(&table.screens[NARRATOR]), json!({ "filter": false }));

    table.screens[NARRATOR].say(&slow).await;
    table.settle().await;
    for screen in &table.screens {
        assert_eq!(rules(screen), json!({ "slow": 600, "filter": false }));
    }
    assert_eq!(table.say(WOLF, game("werewolves"), "One").await, "sent");
    assert_eq!(
        table.say(WOLF, game("werewolves"), "Two").await,
        "slow-mode"
    );
    // Whatever they write to the Narrator goes, and the Narrator never waits.
    assert_eq!(table.say(WOLF, line(0), "Help").await, "sent");
    for _ in 0..2 {
        let said = table.say(NARRATOR, game("werewolves"), "Hush").await;
        assert_eq!(said, "sent");
    }

    // It outlasts the room's task, and can be turned off.
    let kept: (Option<i16>, bool) = sqlx::query_as("SELECT chat_slow, chat_filter FROM rooms")
        .fetch_one(&server.owner)
        .await
        .unwrap();
    assert_eq!(kept, (Some(600), false));
    let off = json!({ "set-chat-rules": { "filter": false } });
    table.screens[NARRATOR].say(&off).await;
    table.settle().await;
    assert_eq!(rules(&table.screens[WOLF]), json!({ "filter": false }));
    assert_eq!(table.say(WOLF, game("werewolves"), "Three").await, "sent");
}

#[tokio::test]
async fn a_room_only_for_adults_can_turn_the_word_filter_on() {
    let server = Server::start_timed(|t| t.idle = Duration::from_millis(50)).await;
    let bad = "you f4ggot";
    for (audience, always) in [("mixed", true), ("adults-only", false)] {
        let body = json!({ "who": { "name": "Nia" }, "born": born(), "audience": audience });
        let (status, seat) = server.stranger(Method::POST, "/api/rooms", body).await;
        assert_eq!(status, StatusCode::CREATED, "{seat}");
        let seat = serde_json::from_value(seat).unwrap();
        let mut nia = server.enter(&seat).await;
        let chat = nia.until("chat").await;
        assert_eq!(chat["always_filtered"], always, "{audience}");
        let before = if always { "blocked-word" } else { "sent" };
        assert_eq!(nia.write(room(), bad).await, before, "{audience}");
        // Turning it off where minors can join changes nothing.
        for (filter, after) in [(true, "blocked-word"), (false, before)] {
            nia.say(&json!({ "set-chat-rules": { "filter": filter } }))
                .await;
            nia.settle().await;
            assert_eq!(nia.write(room(), bad).await, after, "{audience} {filter}");
        }
        // They're kept with the room, which is opened again from what's stored.
        nia.say(&json!({ "set-chat-rules": { "slow": 30, "filter": true } }))
            .await;
        nia.settle().await;
        drop(nia);
        while server.state.rooms.open_rooms() > 0 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let again = server.enter(&seat).await.until("chat").await;
        assert_eq!(again["rules"], json!({ "slow": 30, "filter": true }));
    }
}

#[tokio::test]
async fn whoever_wrote_a_message_can_change_it_for_a_minute() {
    let server = Server::start().await;
    let mut table = at_night(&server).await;
    let pack = || game("werewolves");
    assert_eq!(table.say(WOLF, pack(), "Eli tonite").await, "sent");
    let mine = table.screens[WOLF].message("Eli tonite");
    let left = mine["editable"].as_u64().unwrap();
    assert!((50..=60).contains(&left), "{left}");
    let theirs = table.screens[NARRATOR].message("Eli tonite");
    assert_eq!(
        (&theirs["editable"], &theirs["edited"]),
        (&Value::Null, &Value::Null)
    );
    let id = mine["id"].clone();

    // Nobody else can, and the new words are checked like any others.
    for (who, words, refused) in [
        (NARRATOR, "Dee tonight", "closed"),
        (SEER, "Dee tonight", "closed"),
        (WOLF, " ", "no-words"),
        (WOLF, "f4ggot", "blocked-word"),
    ] {
        assert_eq!(table.screens[who].edit(&id, words).await, refused, "{who}");
    }
    assert_eq!(table.screens[WOLF].edit(&id, "Eli tonight").await, "sent");
    table.settle().await;
    // Only whoever could read it hears, and nobody is told what it said.
    assert_eq!(table.heard("Eli tonight"), [NARRATOR, WOLF]);
    let told = table.screens[NARRATOR].last("edited").unwrap();
    assert_eq!((&told["id"], &told["edited"]), (&id, &json!(true)));
    assert_eq!(told["says"]["words"]["words"], "Eli tonight");
    let chat = server
        .enter(&table.seats[NARRATOR])
        .await
        .until("chat")
        .await;
    assert_eq!(words(&chat), ["Eli tonight"]);
    assert_eq!(chat["messages"][0]["edited"], true);
    assert!(!chat.to_string().contains("tonite"), "{chat}");
    let kept: Vec<String> = sqlx::query_scalar("SELECT unnest(earlier_words) FROM room_messages")
        .fetch_all(&server.owner)
        .await
        .unwrap();
    assert_eq!(kept, ["Eli tonite"]);
    // The database won't have them lost, whoever asks.
    let lost = sqlx::query("UPDATE room_messages SET words = 'Me', earlier_words = '{}'")
        .execute(&server.owner)
        .await;
    assert!(lost.is_err());

    // Someone who's joined or left the channel since would learn something from it.
    server
        .sql("UPDATE room_messages SET readers = '{1,2}'")
        .await;
    assert_eq!(table.screens[WOLF].edit(&id, "Ben").await, "closed");
    server.sql("UPDATE room_messages SET readers = '{1}'").await;
    let mute = |muted: bool| json!({ "mute": { "about": person(1), "muted": muted } });
    table.screens[NARRATOR].say(&mute(true)).await;
    table.settle().await;
    assert_eq!(table.screens[WOLF].edit(&id, "Ben").await, "muted");
    table.screens[NARRATOR].say(&mute(false)).await;
    table.settle().await;
    server
        .sql("UPDATE room_messages SET sent_at = sent_at - interval '61 seconds'")
        .await;
    assert_eq!(table.screens[WOLF].edit(&id, "Ben").await, "too-late");
    let mut back = server.enter(&table.seats[WOLF]).await;
    assert_eq!(
        back.until("chat").await["messages"][0]["editable"],
        Value::Null
    );
}

#[tokio::test]
async fn a_message_thats_been_taken_down_cant_be_changed() {
    let server = Server::start().await;
    let mut table = server.lobby().await;
    assert_eq!(table.say(1, room(), "One").await, "sent");
    let id = table.screens[1].message("One")["id"].clone();
    let unsay = json!({ "unsay": { "message": id } });
    table.screens[NARRATOR].say(&unsay).await;
    table.settle().await;
    assert_eq!(table.screens[1].edit(&id, "Two").await, "closed");
    // Each change counts towards how fast they can write.
    assert_eq!(table.say(1, room(), "Three").await, "sent");
    let id = table.screens[1].message("Three")["id"].clone();
    let mut outcomes = Vec::new();
    for n in 0..8 {
        outcomes.push(table.screens[1].edit(&id, &format!("Three {n}")).await);
    }
    assert_eq!(outcomes.last().unwrap(), "too-fast");
}

fn react(message: &Value, reaction: &str, on: bool) -> Value {
    json!({ "react": { "message": message, "reaction": reaction, "on": on } })
}

/// The reactions to a message, as someone was last told them: each, how many, and the names.
fn reactions(screen: &Screen) -> Value {
    let told = screen.last("reacted").map(|t| t["reactions"].clone());
    let told = told.unwrap_or_default();
    let each = told.as_array().into_iter().flatten();
    each.map(|r| json!([r["reaction"], r["count"], r["yours"], r["names"]]))
        .collect()
}

#[tokio::test]
async fn a_reaction_reaches_only_whoever_can_read_the_message() {
    let server = Server::start().await;
    let mut table = at_night(&server).await;
    assert_eq!(table.say(WOLF, line(0), "Eli tonight?").await, "sent");
    let id = table.screens[NARRATOR].message("Eli tonight?")["id"].clone();
    // Someone who can't read it can't react to it, and nor can the Narrator with something that isn't one.
    table.screens[SEER].say(&react(&id, "agree", true)).await;
    table.settle().await;
    assert_eq!(reactions(&table.screens[NARRATOR]), json!([]));

    for (who, reaction) in [(NARRATOR, "agree"), (WOLF, "agree"), (NARRATOR, "love")] {
        table.screens[who].say(&react(&id, reaction, true)).await;
        table.settle().await;
    }
    let to_wolf = json!([["agree", 2, true, ["Nia"]], ["love", 1, false, ["Nia"]]]);
    assert_eq!(reactions(&table.screens[WOLF]), to_wolf);
    let to_narrator = json!([["agree", 2, true, ["Ana"]], ["love", 1, true, []]]);
    assert_eq!(reactions(&table.screens[NARRATOR]), to_narrator);
    for who in [SEER, DEE] {
        assert!(table.screens[who].last("reacted").is_none(), "{who}");
    }
    table.screens[WOLF].say(&react(&id, "agree", false)).await;
    table.settle().await;
    let left = json!([["agree", 1, false, ["Nia"]], ["love", 1, false, ["Nia"]]]);
    assert_eq!(reactions(&table.screens[WOLF]), left);

    // They're there for whoever comes back, and gone once the message is.
    let mut back = server.enter(&table.seats[WOLF]).await;
    let chat = back.until("chat").await;
    assert_eq!(chat["messages"][0]["reactions"][1]["reaction"], "love");
    // In a channel without names, only the Narrator is told whose each is.
    table.screens[WOLF].say(&react(&id, "agree", true)).await;
    table.settle().await;
    server.sql("UPDATE room_reactions SET unnamed = true").await;
    let unnamed = [(WOLF, json!([])), (NARRATOR, json!(["Ana"]))];
    for (who, names) in unnamed {
        let mut back = server.enter(&table.seats[who]).await;
        let chat = back.until("chat").await;
        let messages = chat["messages"].as_array().unwrap();
        assert_eq!(messages[0]["reactions"][0]["names"], names, "{who}");
    }
    table.screens[WOLF]
        .say(&json!({ "unsay": { "message": id } }))
        .await;
    table.settle().await;
    let mut back = server.enter(&table.seats[WOLF]).await;
    let chat = back.until("chat").await;
    assert_eq!(chat["messages"][0]["reactions"], Value::Null);
}

#[tokio::test]
async fn nobody_who_cant_write_to_the_same_people_can_react() {
    let server = Server::start().await;
    let mut table = at_night(&server).await;
    assert_eq!(table.say(WOLF, game("werewolves"), "Eli").await, "sent");
    let id = table.screens[WOLF].message("Eli")["id"].clone();
    let mute = |muted: bool| json!({ "mute": { "about": person(1), "muted": muted } });
    table.screens[NARRATOR].say(&mute(true)).await;
    table.settle().await;
    table.screens[WOLF].say(&react(&id, "agree", true)).await;
    table.settle().await;
    assert!(table.screens[NARRATOR].last("reacted").is_none());

    table.screens[NARRATOR].say(&mute(false)).await;
    table.settle().await;
    server
        .sql("UPDATE room_messages SET readers = '{1,2}'")
        .await;
    table.screens[WOLF].say(&react(&id, "agree", true)).await;
    table.settle().await;
    assert!(table.screens[SEER].last("reacted").is_none());
    server.sql("UPDATE room_messages SET readers = '{1}'").await;
    // Each counts towards how fast they can write.
    for n in 0..9 {
        table.screens[WOLF]
            .say(&react(&id, "agree", n % 2 == 0))
            .await;
    }
    table.settle().await;
    let told = table.screens[NARRATOR].heard.iter();
    let told = told.filter(|m| m.get("reacted").is_some()).count();
    assert!((1..9).contains(&told), "{told}");
}

/// Has someone claim a role, and returns what became of it.
async fn claim(table: &mut Table, who: usize, channel: Value, role: &str, words: &str) -> String {
    let said = json!({ "reference": 5, "channel": channel, "words": words, "claim": role });
    let screen = &mut table.screens[who];
    screen.say(&json!({ "say": said })).await;
    let outcome = loop {
        let message = screen.read().await.unwrap();
        if message["sent"]["reference"] == 5 {
            let refused = message["sent"]["refused"].as_str();
            break refused.unwrap_or("sent").to_owned();
        }
    };
    table.settle().await;
    outcome
}

/// The roles someone can claim, as they were last told.
fn claims(screen: &Screen) -> Vec<String> {
    let mut told = screen.heard.iter().rev();
    let last = told.find_map(|m| m.get("chat").or(m.get("channels")));
    serde_json::from_value(last.unwrap()["claims"].clone()).unwrap()
}

#[tokio::test]
async fn a_player_claims_any_role_the_game_could_have_to_whoever_reads_the_message() {
    let server = Server::start().await;
    let mut table = at_night(&server).await;
    // Everyone with a seat is offered the same ones, whatever they were dealt.
    let offered = claims(&table.screens[WOLF]);
    assert!(ROLES.iter().all(|role| offered.iter().any(|r| r == role)));
    for player in &table.screens[SEER..] {
        assert_eq!(claims(player), offered);
    }
    assert_eq!(claims(&table.screens[NARRATOR]), Vec::<String>::new());

    // It needs no words, and only whoever can read the message hears of it.
    let pack = game("werewolves");
    let outcome = claim(&mut table, WOLF, pack.clone(), "seer", "").await;
    assert_eq!(outcome, "sent");
    let outcome = claim(&mut table, WOLF, pack.clone(), "hunter", "Or this").await;
    assert_eq!(outcome, "sent");
    for who in [NARRATOR, WOLF] {
        let said = table.screens[who].message("")["says"]["words"].clone();
        assert_eq!(said, json!({ "words": "", "links": [], "claim": "seer" }));
        let said = table.screens[who].message("Or this");
        assert_eq!(said["says"]["words"]["claim"], "hunter");
    }
    for who in [SEER, DEE] {
        assert!(table.screens[who].last("message").is_none(), "{who}");
    }

    // Not a role of another game's, nor one said by somebody without a seat, nor where they can't write.
    let outcome = claim(&mut table, WOLF, pack.clone(), "nonesuch", "No").await;
    assert_eq!(outcome, "closed");
    let outcome = claim(&mut table, NARRATOR, line(0), "seer", "No").await;
    assert_eq!(outcome, "closed");
    let outcome = claim(&mut table, SEER, pack.clone(), "seer", "").await;
    assert_eq!(outcome, "closed");
    // A message without a claim still needs words.
    assert_eq!(table.say(WOLF, pack, " ").await, "no-words");
    assert_eq!(table.heard("No"), Vec::<usize>::new());

    // It's kept, and changing the words leaves it. Taking it down takes it all.
    let id = table.screens[WOLF].message("Or this")["id"].clone();
    assert_eq!(table.screens[WOLF].edit(&id, "And this").await, "sent");
    let mut back = server.enter(&table.seats[WOLF]).await;
    let chat = back.until("chat").await;
    let kept = [0, 1].map(|n| chat["messages"][n]["says"]["words"]["claim"].clone());
    assert_eq!(kept, [json!("seer"), json!("hunter")]);
    let unsay = json!({ "unsay": { "message": id } });
    table.screens[WOLF].say(&unsay).await;
    table.settle().await;
    let mut back = server.enter(&table.seats[WOLF]).await;
    let chat = back.until("chat").await;
    assert_eq!(chat["messages"][1]["says"], json!({ "removed": "writer" }));
}

#[tokio::test]
async fn nobody_claims_a_role_before_a_game_starts() {
    let server = Server::start().await;
    let mut table = server.lobby().await;
    table.settle().await;
    assert_eq!(claims(&table.screens[WOLF]), Vec::<String>::new());
    let outcome = claim(&mut table, WOLF, room(), "seer", "Me").await;
    assert_eq!(outcome, "closed");
}

/// Whether each channel the Narrator can turn on or off is on.
fn switches(screen: &Screen) -> Vec<(String, bool)> {
    let mut told = screen.heard.iter().rev();
    let last = told.find_map(|m| m.get("chat").or(m.get("channels")));
    let channels = last.unwrap()["channels"].as_array().unwrap().iter();
    let switch = |c: &Value| Some((c["channel"]["id"].as_str()?.to_owned(), c["on"].as_bool()?));
    channels.filter_map(switch).collect()
}

#[tokio::test]
async fn a_channel_the_narrator_turns_off_goes_from_its_members_and_comes_back_as_it_was() {
    let server = Server::start().await;
    let mut table = at_night(&server).await;
    let pack = || game("werewolves");
    assert_eq!(table.say(WOLF, pack(), "Eli tonight").await, "sent");
    let before: Vec<usize> = table.screens.iter().map(|s| s.heard.len()).collect();
    let switch = |on: bool| json!({ "switch-channel": { "channel": "werewolves", "on": on } });
    table.act(switch(false)).await;

    // Only the Narrator still knows of it, and they can read it but not write.
    let on = [
        can("dead", true),
        can("side-rooms", false),
        can("square", true),
        can("werewolves", false),
        can("whispers", false),
    ];
    assert_eq!(switches(&table.screens[NARRATOR]), on);
    assert!(
        table.screens[NARRATOR]
            .channels()
            .contains(&can("werewolves", false))
    );
    assert_eq!(table.say(NARRATOR, pack(), "Psst").await, "closed");
    assert_eq!(table.say(WOLF, pack(), "Psst").await, "closed");
    let left = [
        can("room", false),
        can("narrator 0", true),
        can("square", false),
    ];
    assert_eq!(table.screens[WOLF].channels(), left);
    let mut back = server.enter(&table.seats[WOLF]).await;
    back.until("chat").await;
    assert_eq!(back.channels(), left);
    // Nobody who wasn't in it hears about a channel.
    for who in [SEER, DEE] {
        let since = &table.screens[who].heard[before[who]..];
        assert!(since.iter().all(|m| m.get("channels").is_none()), "{who}");
    }

    table.act(switch(true)).await;
    assert!(
        table.screens[WOLF]
            .channels()
            .contains(&can("werewolves", true))
    );
    let mut back = server.enter(&table.seats[WOLF]).await;
    assert_eq!(words(&back.until("chat").await), ["Eli tonight"]);
    assert_eq!(switches(&table.screens[WOLF]), Vec::new());

    // A player can't turn one off.
    let act = json!({ "act": { "reference": 9, "action": switch(false) } });
    table.screens[WOLF].say(&act).await;
    table.settle().await;
    assert!(
        table.screens[WOLF]
            .channels()
            .contains(&can("werewolves", true))
    );
}
