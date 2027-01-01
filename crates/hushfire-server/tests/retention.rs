//! How long things are kept (ADR 0177): what an operator chooses, and a space keeping things for less.

#![allow(clippy::unwrap_used, reason = "tests may panic on setup failures")]

#[path = "common/club.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod club;
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod common;
#[path = "common/spaces.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod spaces;
#[path = "common/team.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod team;
#[path = "common/whole.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod whole;

use axum::http::StatusCode;
use club::{Club, club};
use hushfire_server::retention::{Keeping, Swept, sweep};
use serde_json::{Value, json};
use team::{Screen, Server, SignedIn, Table, born};

impl Club {
    fn keeping(&self) -> String {
        format!("/api/spaces/{}/keeping", self.space)
    }

    async fn keeps(&self, chat: Value, games: Value) {
        let body = json!({ "chat": chat, "games": games });
        self.server.done(&self.keeping(), &self.ana, body).await;
    }

    /// A room Nia opens in a place, and what they said in it.
    async fn says(&self, place: Value, words: &str) -> Table {
        let body = json!({ "who": { "name": "Nia" }, "born": born(), "place": place });
        let seat = self.admitted("/api/rooms", &self.nia, body).await;
        let mut table = Table {
            screens: vec![self.server.enter(&seat).await],
            seats: vec![seat],
        };
        table.says(0, words).await;
        table
    }

    /// A game of the club's, played to its reveal.
    async fn played(&self) {
        let dee = self.server.sign_up("dee").await;
        self.server.join(&dee, &self.link, "Dee").await;
        let mut table = Box::pin(self.big_game(&dee, None)).await;
        whole::play(&mut table).await;
        whole::reveal(&mut table).await;
    }
}

impl Table {
    /// Someone writes, and everyone hears it.
    async fn says(&mut self, who: usize, words: &str) {
        let say = json!({ "say": { "reference": 5, "channel": {}, "words": words } });
        self.screens[who].say(&say).await;
        loop {
            let heard = self.screens[who].read().await.unwrap();
            if heard["sent"]["reference"] == 5 {
                assert_eq!(heard["sent"]["refused"], Value::Null);
                return;
            }
        }
    }
}

async fn count(server: &Server, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql)
        .fetch_one(&server.owner)
        .await
        .unwrap()
}

async fn words(server: &Server) -> Vec<String> {
    sqlx::query_scalar("SELECT words FROM room_messages ORDER BY words")
        .fetch_all(&server.owner)
        .await
        .unwrap()
}

async fn tidy(server: &Server, keeping: Keeping) -> Swept {
    let state = &server.state;
    sweep(&state.db, &state.tenant.id, keeping).await.unwrap()
}

fn shown(screen: &Screen) -> Vec<Value> {
    let chat = screen.last("chat").unwrap();
    chat["messages"].as_array().unwrap().clone()
}

/// Everything written is this many days old.
const FIVE_DAYS: &str = "UPDATE room_messages SET sent_at = now() - interval '5 days'";

#[tokio::test]
async fn a_space_keeps_chat_for_less_and_its_groups_do_too() {
    let club = Box::pin(club()).await;
    let server = &club.server;
    let group = club.group().await;
    let mut there = club
        .says(json!({ "space": club.space }), "In the space")
        .await;
    club.says(json!({ "group": group }), "In the group").await;
    let mut lobby = server.lobby().await;
    lobby.says(1, "Elsewhere").await;
    server.sql(FIVE_DAYS).await;

    assert_eq!(tidy(server, Keeping::default()).await, Swept::default());
    // Six days still covers it.
    club.keeps(json!(6), Value::Null).await;
    assert_eq!(words(server).await.len(), 3);
    club.keeps(json!(5), Value::Null).await;
    assert_eq!(words(server).await, ["Elsewhere"]);

    // It isn't shown once it's due, even before it's deleted.
    there.says(0, "Another").await;
    server.sql(FIVE_DAYS).await;
    let mut back = server.enter(&there.seats[0]).await;
    back.until("chat").await;
    assert_eq!(shown(&back), Vec::<Value>::new());
    assert_eq!(tidy(server, Keeping::default()).await.others, 1);
    assert_eq!(words(server).await, ["Elsewhere"]);
}

#[tokio::test]
async fn a_space_cant_keep_things_for_longer_than_the_instance() {
    let club = Box::pin(club()).await;
    let server = &club.server;
    club.keeps(json!(300), json!(300)).await;
    club.says(json!({ "space": club.space }), "In the space")
        .await;
    server
        .sql("UPDATE room_messages SET sent_at = now() - interval '31 days'")
        .await;
    assert_eq!(tidy(server, Keeping::default()).await.others, 1);
    assert_eq!(words(server).await, [""; 0]);
}

#[tokio::test]
async fn an_operator_chooses_how_long_chat_and_unused_rooms_are_kept() {
    let server = Server::start_with(|config| {
        config.public.rooms.keep_chat_days = 3;
        config.public.rooms.keep_minors_games_days = 10;
    })
    .await;
    let club = Box::pin(Club::on(server)).await;
    let server = &club.server;
    let mut lobby = server.lobby().await;
    lobby.says(1, "Old").await;
    server.sql(FIVE_DAYS).await;
    let mut back = server.enter(&lobby.seats[1]).await;
    back.until("chat").await;
    assert_eq!(shown(&back), Vec::<Value>::new());
    let keeping = Keeping::from(server.state.tenant.settings.rooms);
    assert_eq!(
        tidy(server, keeping).await,
        Swept {
            rooms: 0,
            others: 1
        }
    );
    // A game anyone under 18 could be in goes by its own number.
    club.played().await;
    let days = "SELECT round(extract(epoch FROM until - now()) / 86400)::bigint FROM past_logs";
    assert_eq!(count(server, days).await, 10);

    server
        .sql("UPDATE rooms SET active_at = now() - interval '31 days'")
        .await;
    assert_eq!(tidy(server, keeping).await.rooms, 2);
}

#[tokio::test]
async fn a_space_keeps_how_its_games_went_for_less_and_the_summary_stays() {
    let club = Box::pin(club()).await;
    let server = &club.server;
    club.played().await;
    server
        .sql("UPDATE past_games SET started_at = started_at - interval '9 days', ended_at = ended_at - interval '9 days'")
        .await;
    let logs = "SELECT count(*) FROM past_logs";
    club.keeps(Value::Null, json!(10)).await;
    assert_eq!(count(server, logs).await, 1);
    club.keeps(Value::Null, json!(9)).await;
    assert_eq!(count(server, logs).await, 0);
    assert_eq!(count(server, "SELECT count(*) FROM past_games").await, 1);
}

#[tokio::test]
async fn what_moderators_and_members_write_each_other_goes_by_the_space_too() {
    let club = Box::pin(club()).await;
    let server = &club.server;
    let view = server.space(&club.mo, &club.space).await;
    let path = format!("/api/spaces/{}/team-messages", club.space);
    let to = json!({ "member": spaces::id_of(&view, "Bo") });
    let opened = server.done(&path, &club.mo, to).await;
    let send = format!("/api/team-messages/{}/send", opened["id"].as_str().unwrap());
    server
        .done(&send, &club.mo, json!({ "words": "Hello" }))
        .await;
    server
        .sql("UPDATE team_messages SET sent_at = now() - interval '5 days'")
        .await;
    let left = "SELECT count(*) FROM team_messages";
    club.keeps(json!(6), Value::Null).await;
    assert_eq!(count(server, left).await, 1);
    club.keeps(json!(4), Value::Null).await;
    assert_eq!(count(server, left).await, 0);
}

#[tokio::test]
async fn whoever_changes_the_settings_chooses_and_its_logged() {
    let club = Box::pin(club()).await;
    let server = &club.server;
    let path = club.keeping();
    let week = json!({ "chat": 7, "games": null });
    let other: &[(&SignedIn, &str)] = &[
        (&club.bo, "not-allowed"),
        (&club.nia, "not-allowed"),
        (&club.op, "not-found"),
    ];
    for (who, why) in other {
        assert_eq!(server.refused(&path, who, week.clone()).await, *why);
    }
    for bad in [0, -1, 366] {
        for body in [
            json!({ "chat": bad, "games": null }),
            json!({ "chat": null, "games": bad }),
        ] {
            assert_eq!(server.refused(&path, &club.ana, body).await, "bad-days");
        }
    }
    let (status, _) = server.post(&path, &club.ana, week.clone()).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    server.done(&path, &club.ana, week.clone()).await;
    // Every member can see what it is.
    let view = server.space(&club.bo, &club.space).await;
    assert_eq!(view["keeps"], week);
    let changes = server.log().await;
    let changes = changes.iter().filter(|action| *action == "keeping-changed");
    assert_eq!(changes.count(), 1);
}
