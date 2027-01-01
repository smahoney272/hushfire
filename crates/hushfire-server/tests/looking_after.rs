//! Looking after a space (ADR 0181): what its moderators note about a member and who reads that, and people learning
//! to run games beside someone who may.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
#[path = "common/club.rs"]
mod club;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
#[path = "common/spaces.rs"]
mod spaces;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
#[path = "common/team.rs"]
mod team;

use axum::http::StatusCode;
use club::{Club, club};
use serde_json::{Value, json};
use spaces::id_of;
use team::{Screen, SignedIn, Table, born};

impl Club {
    async fn id(&self, name: &str) -> String {
        id_of(&self.server.space(&self.ana, &self.space).await, name)
    }

    async fn notes_on(&self, name: &str) -> String {
        let member = self.id(name).await;
        format!("/api/spaces/{}/members/{member}/notes", self.space)
    }

    /// What someone's shown of the notes about a member: who wrote each and what, or why not.
    async fn read(&self, who: &SignedIn, name: &str) -> Value {
        let path = self.notes_on(name).await;
        let (status, notes) = self.server.get(&path, who).await;
        if status != StatusCode::OK {
            return notes["reason"].clone();
        }
        let notes = notes.as_array().unwrap().iter();
        notes.map(|n| json!([n["by"], n["words"]])).collect()
    }

    async fn note(&self, who: &SignedIn, name: &str, words: &str) {
        let path = self.notes_on(name).await;
        self.server
            .done(&path, who, json!({ "words": words }))
            .await;
    }

    /// Gives someone a role that lets them do this.
    async fn lets(&self, name: &str, role: &str, can: Value) {
        let change = async |what: &str, body| {
            self.server.change(&self.ana, &self.space, what, body).await;
        };
        change("custom-roles", json!({ "name": role, "can": can })).await;
        let view = self.server.space(&self.ana, &self.space).await;
        let made = view["roles"]["custom"].as_array().unwrap();
        let made = made.iter().find(|one| one["name"] == role).unwrap();
        let give = json!({ "member": id_of(&view, name), "role": made["id"], "has": true });
        change("give-custom", give).await;
    }

    /// What the space's log says was done, as someone reads it, the latest first. Nothing for an entry kept from them.
    async fn logged(&self, who: &SignedIn) -> Vec<Value> {
        let path = format!("/api/spaces/{}/log", self.space);
        let (status, log) = self.server.get(&path, who).await;
        assert_eq!(status, StatusCode::OK, "{log}");
        let entries = log["page"]["entries"].as_array().unwrap().iter();
        entries.map(|e| e["says"].clone()).collect()
    }

    /// A lobby someone opened in the space, with the others in it.
    async fn lobby_of(&self, people: &[(&SignedIn, &str)]) -> Table {
        let named = |name: &str| json!({ "who": { "name": name }, "born": born() });
        let mut seats = Vec::new();
        let mut screens = Vec::new();
        for (who, name) in people {
            let mut body = named(name);
            let path = if seats.is_empty() {
                body["place"] = json!({ "space": self.space });
                "/api/rooms".to_owned()
            } else {
                let first: &hushfire_server::room::protocol::Admission = &seats[0];
                format!("/api/rooms/{}/people", first.room)
            };
            let seat = self.admitted(&path, who, body).await;
            screens.push(self.server.enter(&seat).await);
            seats.push(seat);
        }
        Table { seats, screens }
    }
}

/// Asks for a change of who runs the game, and says why it's refused, if it is.
async fn asks(screen: &mut Screen, kind: &str, reference: u32, mut body: Value) -> Value {
    body["reference"] = json!(reference);
    screen.say(&json!({ kind: body })).await;
    loop {
        let heard = screen.read().await.unwrap();
        let handed = &heard["handed"];
        if handed["reference"] == reference {
            return handed["refused"].clone();
        }
    }
}

#[tokio::test]
async fn only_a_spaces_moderators_read_what_they_noted_about_a_member() {
    let club = club().await;
    club.note(&club.mo, "Bo", "Asked twice to let others speak.")
        .await;
    club.note(&club.ana, "Bo", "  Better this week.  ").await;
    let both = json!([
        ["Ana", "Better this week."],
        ["Mo", "Asked twice to let others speak."],
    ]);
    assert_eq!(club.read(&club.mo, "Bo").await, both);
    assert_eq!(club.read(&club.ana, "Bo").await, both);
    // Not whom it's about, whoever runs games or plays there, or the instance's team.
    for who in [&club.bo, &club.nia, &club.cai, &club.op] {
        assert_eq!(club.read(who, "Bo").await, json!("not-found"));
    }
    // Nor another space's moderators.
    let dee = club.server.sign_up("dee").await;
    club.server.make(&dee, "Early Birds", "Dee").await;
    assert_eq!(club.read(&dee, "Bo").await, json!("not-found"));
    // Nothing else they're sent says there's a note.
    let (_, seen) = club.server.get("/api/account/data", &club.bo).await;
    assert!(!seen.to_string().contains("let others speak"), "{seen}");
}

#[tokio::test]
async fn nobody_reads_or_writes_one_about_themself_even_once_they_moderate() {
    let club = club().await;
    club.note(&club.mo, "Bo", "Talks over people.").await;
    club.role("Bo", "moderator", true).await;
    assert_eq!(club.read(&club.bo, "Bo").await, json!("not-a-member"));
    let path = club.notes_on("Bo").await;
    let body = json!({ "words": "Lovely." });
    assert_eq!(
        club.server.refused(&path, &club.bo, body).await,
        "not-a-member"
    );
    // Nor removes it, by its id.
    let (_, notes) = club.server.get(&path, &club.mo).await;
    let note = notes[0]["id"].as_str().unwrap();
    let remove = format!("/api/spaces/{}/notes/{note}/remove", club.space);
    let refused = club.server.refused(&remove, &club.bo, json!({})).await;
    assert_eq!(refused, "not-found");
    club.server.done(&remove, &club.ana, json!({})).await;
    assert_eq!(club.read(&club.mo, "Bo").await, json!([]));
}

#[tokio::test]
async fn the_log_says_there_was_a_note_but_not_what_it_said_and_not_to_whom_its_about() {
    let club = club().await;
    club.lets("Bo", "Reader", json!(["read-log"])).await;
    club.note(&club.mo, "Bo", "Talks over people.").await;
    let last = club.logged(&club.ana).await[0].clone();
    assert_eq!(last["action"], "member-noted");
    assert!(!last.to_string().contains("Talks over"), "{last}");
    let theirs = club.logged(&club.bo).await;
    assert_eq!(theirs[0], Value::Null);
    assert!(theirs.iter().all(|says| says["action"] != "member-noted"));
}

#[tokio::test]
async fn a_note_has_to_say_something_and_goes_after_a_year() {
    let club = club().await;
    let path = club.notes_on("Bo").await;
    for words in ["   ".to_owned(), "a".repeat(501)] {
        let refused = club
            .server
            .refused(&path, &club.mo, json!({ "words": words }));
        assert_eq!(refused.await, "bad-member-note");
    }
    club.note(&club.mo, "Bo", &"a".repeat(500)).await;
    let state = &club.server.state;
    let keeping = hushfire_server::retention::Keeping::from(state.tenant.settings.rooms);
    let sweep = || hushfire_server::retention::sweep(&state.db, &state.tenant.id, keeping);
    sweep().await.unwrap();
    assert_eq!(club.read(&club.mo, "Bo").await.as_array().unwrap().len(), 1);
    club.server
        .sql("UPDATE member_notes SET written_at = now() - interval '366 days'")
        .await;
    sweep().await.unwrap();
    assert_eq!(club.read(&club.mo, "Bo").await, json!([]));
}

#[tokio::test]
async fn someone_learning_to_run_games_starts_one_only_beside_someone_who_may() {
    let club = club().await;
    club.lets("Bo", "Trainee", json!(["run-beside"])).await;
    let view = club.server.space(&club.bo, &club.space).await;
    assert_eq!(
        (&view["opens_rooms"], &view["runs_games"]),
        (&json!(true), &json!(false))
    );
    let view = club.server.space(&club.cai, &club.space).await;
    assert_eq!(view["opens_rooms"], false);

    let mut others = Vec::new();
    for name in ["Dee", "Ed", "Fay"] {
        let who = club.server.sign_up(&name.to_lowercase()).await;
        club.server.join(&who, &club.link, name).await;
        others.push(who);
    }
    let mut table = Box::pin(club.lobby_of(&[
        (&club.bo, "Bo"),
        (&club.nia, "Nia"),
        (&club.cai, "Cai"),
        (&club.ana, "Ana"),
        (&others[0], "Dee"),
        (&others[1], "Ed"),
        (&others[2], "Fay"),
    ]))
    .await;
    let [bo, nia, cai, ..] = &mut table.screens[..] else {
        panic!("everyone's there");
    };
    for screen in [&mut *bo, &mut *nia] {
        screen.settle().await;
    }
    assert_eq!(bo.last("lobby").unwrap()["needs_another"], true);
    // It's nobody else's business.
    assert_eq!(nia.last("lobby").unwrap()["needs_another"], Value::Null);
    bo.say(&json!("start")).await;
    bo.settle().await;
    assert_eq!(bo.last("view"), None);

    // Another who may not run games doesn't make up for it.
    let cais = json!({ "person": 2, "helps": true });
    assert_eq!(asks(bo, "help", 1, cais).await, Value::Null);
    bo.settle().await;
    assert_eq!(bo.last("lobby").unwrap()["needs_another"], true);
    let back = json!({ "person": 2, "helps": false });
    assert_eq!(asks(bo, "help", 2, back).await, Value::Null);

    let nias = |helps: bool| json!({ "person": 1, "helps": helps });
    assert_eq!(asks(bo, "help", 3, nias(true)).await, Value::Null);
    bo.settle().await;
    assert_eq!(bo.last("lobby").unwrap()["needs_another"], Value::Null);
    bo.say(&json!("start")).await;
    bo.until("view").await;
    cai.until("view").await;

    // They stay beside them until it's over, and can take over at any time.
    assert_eq!(asks(bo, "help", 4, nias(false)).await, "teaching");
    assert_eq!(asks(nia, "help", 5, nias(false)).await, "teaching");
    let over = json!({ "to": { "person": 1 } });
    assert_eq!(asks(nia, "hand-over", 6, over).await, Value::Null);
    // And give it back.
    let back = json!({ "to": { "person": 0 } });
    assert_eq!(asks(nia, "hand-over", 7, back).await, Value::Null);
}
