//! Overseeing spaces (ADR 0058), over the server's own routes: what a space's admins read of the audit log, and
//! how an operator gives an owner to a space that has lost its own.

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
use hushfire_server::moderation::Role;
use serde_json::{Value, json};
use spaces::{id_of, teen};
use team::{SignedIn, person};

impl Club {
    /// What a place's log says to someone, latest first, or why they can't read it.
    async fn read(&self, who: &SignedIn, place: &str) -> Result<Vec<Value>, String> {
        let (status, body) = self.server.get(&format!("/api/{place}/log"), who).await;
        if status != StatusCode::OK {
            return Err(body["reason"].as_str().unwrap_or("").to_owned());
        }
        Ok(body["page"]["entries"].as_array().unwrap().clone())
    }

    fn at(&self) -> String {
        format!("spaces/{}", self.space)
    }

    async fn ownerless(&self) -> Value {
        self.server.get("/api/console/spaces", &self.op).await.1
    }

    /// Ana's account goes, as when she deletes it.
    async fn lose_ana(&self) {
        sqlx::query("DELETE FROM accounts WHERE id = $1")
            .bind(self.ana.account)
            .execute(&self.server.owner)
            .await
            .unwrap();
    }

    fn owner_at(&self) -> String {
        format!("/api/console/spaces/{}/owner", self.space)
    }
}

/// What each entry says was done.
fn actions(entries: &[Value]) -> Vec<&str> {
    let each = entries.iter();
    each.map(|entry| entry["says"]["action"].as_str().unwrap_or("kept"))
        .collect()
}

#[tokio::test]
async fn owners_and_admins_read_their_spaces_log_and_nobody_else_does() {
    let club = club().await;
    club.role("Bo", "admin", true).await;
    for who in [&club.ana, &club.bo] {
        let entries = club.read(who, &club.at()).await.unwrap();
        let says = &entries[0]["says"];
        assert_eq!(says["action"], "role-changed");
        assert_eq!(says["by"]["name"], "Ana");
        assert_eq!(says["by"]["role"], "admin");
        assert_eq!(says["target"]["name"], "Bo");
        assert_eq!(says["after"], json!({ "roles": ["admin"] }));
        assert_eq!(club.server.space(who, &club.space).await["reads_log"], true);
        // Nothing that says whose account anyone's is.
        let all = json!(entries).to_string();
        assert!(!all.contains(&club.bo.account.to_string()), "{all}");
        assert!(!all.contains('@'), "{all}");
    }
    let mos = club.server.space(&club.mo, &club.space).await;
    assert_eq!(mos["reads_log"], false);
    // The instance's team reads the whole log instead, where that's logged.
    for who in [&club.mo, &club.nia, &club.cai, &club.op] {
        assert_eq!(club.read(who, &club.at()).await.unwrap_err(), "not-allowed");
    }
    let elsewhere = club.server.make(&club.cai, "Elsewhere", "Cai").await;
    let theirs = club.read(&club.cai, &format!("spaces/{elsewhere}")).await;
    assert_eq!(actions(&theirs.unwrap()), ["place-made"]);
    let ours = club.read(&club.ana, &club.at()).await.unwrap();
    assert!(!json!(ours).to_string().contains("Elsewhere"));
}

#[tokio::test]
async fn a_spaces_log_has_what_was_done_in_its_rooms_and_groups_even_once_deleted() {
    let club = club().await;
    let group = club.group().await;
    let mut room = club.room().await;
    let id = room.report("abuse").await;
    let case = club.server.claim(&club.mo, &id).await;
    let out = club
        .server
        .act(&club.mo, &case, "remove-from-game", json!({}))
        .await;
    let lift = format!("/api/moderation/actions/{out}/lift");
    let why = json!({ "reason": "Sorry." });
    club.server.done(&lift, &club.mo, why).await;
    room.screens[0]
        .say(&json!({ "lock": { "locked": true } }))
        .await;
    room.screens[0].until("locked").await;
    // What the instance's team does about another room isn't the space's to read.
    let mut lobby = club.server.lobby().await;
    let other = lobby.screens[0].report(person(1), "abuse").await;
    let theirs = club.server.claim(&club.op, &other).await;
    club.server
        .act(&club.op, &theirs, "remove-from-game", json!({}))
        .await;

    let entries = club.read(&club.ana, &club.at()).await.unwrap();
    let said = actions(&entries);
    assert_eq!(said[..3], ["lock-changed", "action-lifted", "action-taken"]);
    assert_eq!(entries[0]["says"]["by"]["role"], "narrator");
    assert_eq!(entries[2]["says"]["target"]["name"], "Cai");
    assert!(!json!(entries).to_string().contains(&room.id));

    let made = entries
        .iter()
        .find(|e| e["says"]["action"] == "place-made")
        .unwrap();
    assert!(made["says"]["group"].is_string(), "{made}");
    assert_eq!(entries[0]["says"]["group"], Value::Null);

    let at = format!("groups/{group}");
    let inside = club.read(&club.ana, &at).await.unwrap();
    assert_eq!(actions(&inside), ["place-made"]);
    let path = format!("/api/groups/{group}/delete");
    club.server.done(&path, &club.ana, json!({})).await;
    let entries = club.read(&club.ana, &club.at()).await.unwrap();
    let deleted = &entries[0]["says"];
    assert_eq!(deleted["action"], "place-deleted");
    assert_eq!(deleted["before"].as_object().unwrap().len(), 1);
    let made = actions(&entries);
    assert_eq!(made.iter().filter(|a| **a == "place-made").count(), 2);
}

#[tokio::test]
async fn an_admin_isnt_shown_a_case_theyre_part_of_or_who_acted_against_them() {
    let club = club().await;
    let mut room = club.room().await;
    let id = room.report("abuse").await;
    let case = club.server.claim(&club.mo, &id).await;
    club.server.act(&club.mo, &case, "note", json!({})).await;
    // Bo was banned before being made an admin.
    let view = club.server.space(&club.ana, &club.space).await;
    let ban = json!({ "member": id_of(&view, "Bo"), "rule": "spam", "reason": "Adverts." });
    let bans = format!("/api/spaces/{}/bans", club.space);
    club.server.done(&bans, &club.mo, ban).await;
    let view = club.server.space(&club.ana, &club.space).await;
    let action = view["bans"][0]["action"].as_str().unwrap();
    let lift = format!("/api/moderation/actions/{action}/lift");
    let why = json!({ "reason": "Sorry." });
    club.server.done(&lift, &club.mo, why).await;
    for name in ["Cai", "Bo"] {
        club.role(name, "admin", true).await;
    }

    let anas = club.read(&club.ana, &club.at()).await.unwrap();
    assert!(!actions(&anas).contains(&"kept"));
    let bos = club.read(&club.bo, &club.at()).await.unwrap();
    assert!(!json!(bos).to_string().contains("Adverts."));
    let cais = club.read(&club.cai, &club.at()).await.unwrap();
    assert!(json!(cais).to_string().contains("Adverts."));
    for entry in cais {
        assert_ne!(entry["says"]["report"], *id, "{entry}");
    }
}

#[tokio::test]
async fn a_place_shows_its_log_a_page_at_a_time() {
    let club = club().await;
    for time in 0..26 {
        club.role("Bo", "narrator", time % 2 == 0).await;
        club.role("Cai", "narrator", time % 2 == 0).await;
    }
    let path = format!("/api/{}/log", club.at());
    let (_, first) = club.server.get(&path, &club.ana).await;
    let first = &first["page"];
    assert_eq!(first["entries"].as_array().unwrap().len(), 50);
    let from = &first["earlier"];
    assert_eq!(*from, first["entries"][49]["number"]);
    let (_, next) = club
        .server
        .get(&format!("{path}?before={from}"), &club.ana)
        .await;
    let next = &next["page"];
    assert!(next["entries"][0]["number"].as_i64() < from.as_i64());
    assert_eq!(next["earlier"], Value::Null);
}

#[tokio::test]
async fn an_operator_finds_a_space_with_no_owner_and_gives_it_one() {
    let club = club().await;
    let teen = club.server.sign_up_born("tia", teen()).await;
    club.server.join(&teen, &club.link, "Tia").await;
    assert_eq!(club.ownerless().await, json!([]));
    let view = club.server.space(&club.ana, &club.space).await;
    let (mo, tia) = (id_of(&view, "Mo"), id_of(&view, "Tia"));
    let to = |member: &str| json!({ "member": member });
    let refused = club
        .server
        .refused(&club.owner_at(), &club.op, to(&mo))
        .await;
    assert_eq!(refused, "has-owner");

    club.lose_ana().await;
    let (_, dashboard) = club.server.get("/api/console", &club.op).await;
    assert_eq!(dashboard["ownerless"], 1);
    let found = club.ownerless().await;
    let space = &found[0];
    assert_eq!(space["name"], "Night Owls");
    assert_eq!(space["owner_banned"], false);
    let people = space["candidates"].as_array().unwrap();
    let names: Vec<_> = people.iter().map(|one| &one["name"]).collect();
    // Those who can do the most come first, and only adults.
    assert_eq!(names, ["Mo", "Nia", "Bo", "Cai"]);
    assert_eq!(people[0]["role"], "moderator");

    let auditor = club.server.hire("aud", Role::Auditor).await;
    for who in [&club.mo, &auditor] {
        let (status, _) = club.server.get("/api/console/spaces", who).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let refused = club.server.refused(&club.owner_at(), who, to(&mo)).await;
        assert_eq!(refused, "not-allowed");
    }
    let refused = club
        .server
        .refused(&club.owner_at(), &club.op, to(&tia))
        .await;
    assert_eq!(refused, "cant-own");
    club.server.done(&club.owner_at(), &club.op, to(&mo)).await;
    assert_eq!(club.ownerless().await, json!([]));
    let mos = club.server.space(&club.mo, &club.space).await;
    assert_eq!(mos["deletes"], true);
    // Mo can see who did it, without knowing whose account it was.
    let entries = club.read(&club.mo, &club.at()).await.unwrap();
    let by = &entries[0]["says"]["by"];
    assert_eq!(
        (&by["role"], &by["name"]),
        (&json!("operator"), &Value::Null)
    );
}

#[tokio::test]
async fn a_space_whose_owner_is_banned_can_have_another_or_be_deleted() {
    let club = club().await;
    club.server
        .sql(
            "INSERT INTO moderation_actions (tenant, id, level, kind, subject, given_by_kind, reason)
             SELECT tenant, gen_random_uuid(), 'instance', 'ban', account, 'system', 'Threats.'
             FROM scope_roles WHERE role = 'owner'",
        )
        .await;
    let found = club.ownerless().await;
    assert_eq!(found[0]["owner_banned"], true);
    // The owner, who's banned, isn't one of those who could.
    assert!(!found[0]["candidates"].to_string().contains("Ana"));
    let path = format!("/api/spaces/{}/delete", club.space);
    club.server.done(&path, &club.op, json!({})).await;
    assert_eq!(club.ownerless().await, json!([]));
}
