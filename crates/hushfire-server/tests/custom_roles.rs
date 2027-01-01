//! Roles a space makes for itself (ADR 0061), over the server's own routes: who makes them, who gives them,
//! what they let people do, and what anyone else is shown.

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

use std::slice::from_ref;

use axum::http::StatusCode;
use club::{Club, club};
use hushfire_server::spaces::custom::MOST_ROLES;
use serde_json::{Value, json};
use spaces::{id_of, teen};
use team::SignedIn;

impl Club {
    /// Makes a role in the space, and returns its id.
    async fn make_role(&self, name: &str, can: Value) -> String {
        let body = json!({ "name": name, "can": can });
        self.server
            .change(&self.ana, &self.space, "custom-roles", body)
            .await;
        let view = self.server.space(&self.ana, &self.space).await;
        let made = view["roles"]["custom"].as_array().unwrap();
        let made = made.iter().find(|role| role["name"] == name).unwrap();
        made["id"].as_str().unwrap().to_owned()
    }

    async fn giving(&self, name: &str, role: &str, has: bool) -> Value {
        let view = self.server.space(&self.ana, &self.space).await;
        json!({ "member": id_of(&view, name), "role": role, "has": has })
    }

    async fn give(&self, name: &str, role: &str, has: bool) {
        let body = self.giving(name, role, has).await;
        self.server
            .change(&self.ana, &self.space, "give-custom", body)
            .await;
    }

    /// Why someone can't give or take one.
    async fn cant_give(&self, who: &SignedIn, name: &str, role: &str, has: bool) -> String {
        let body = self.giving(name, role, has).await;
        self.server
            .cant(who, &self.space, "give-custom", body)
            .await
    }

    /// The custom roles the others see someone has.
    async fn has(&self, name: &str) -> Value {
        let view = self.server.space(&self.cai, &self.space).await;
        let members = view["members"].as_array().unwrap();
        let one = members.iter().find(|m| m["name"] == name).unwrap();
        one["custom"].clone()
    }

    /// The last entry in the space's log, as its owner reads it.
    async fn logged(&self) -> Value {
        let path = format!("/api/spaces/{}/log", self.space);
        let (status, log) = self.server.get(&path, &self.ana).await;
        assert_eq!(status, StatusCode::OK, "{log}");
        log["page"]["entries"][0]["says"].clone()
    }
}

#[tokio::test]
async fn an_owner_makes_a_role_and_whoever_has_it_can_do_what_it_says() {
    let club = club().await;
    let before = club.server.space(&club.bo, &club.space).await;
    assert_eq!(before["runs_games"], false);
    let host = club
        .make_role("Trainee host", json!(["run-games", "add-groups"]))
        .await;
    assert_eq!(club.logged().await["action"], "role-made");
    club.give("Bo", &host, true).await;
    let entry = club.logged().await;
    assert_eq!(entry["action"], "role-changed");
    assert_eq!(entry["before"], json!({ "custom": [] }));
    assert_eq!(entry["after"], json!({ "custom": ["Trainee host"] }));

    let view = club.server.space(&club.bo, &club.space).await;
    let can = |view: &Value| {
        let shown = [
            "runs_games",
            "adds_groups",
            "manages_members",
            "changes_settings",
        ];
        shown.map(|what| view[what].as_bool().unwrap())
    };
    assert_eq!(can(&view), [true, true, false, false]);
    // Everyone sees who has it, and what it does.
    assert_eq!(club.has("Bo").await, json!([host]));
    let seen = club.server.space(&club.cai, &club.space).await;
    let role = json!({ "id": host, "name": "Trainee host", "can": ["run-games", "add-groups"] });
    assert_eq!(seen["roles"], json!({ "named": [], "custom": [role] }));

    // Changing it changes what they can do, and deleting it takes it from them.
    let path = format!("custom-roles/{host}");
    let body = json!({ "name": "Host", "can": ["run-games"] });
    club.server
        .change(&club.ana, &club.space, &path, body)
        .await;
    let view = club.server.space(&club.bo, &club.space).await;
    assert_eq!(can(&view), [true, false, false, false]);
    let entry = club.logged().await;
    assert_eq!(entry["action"], "role-edited");
    assert_eq!(entry["before"]["name"], "Trainee host");
    assert_eq!(
        entry["after"],
        json!({ "name": "Host", "can": ["run-games"] })
    );
    club.server
        .change(&club.ana, &club.space, &format!("{path}/delete"), json!({}))
        .await;
    let view = club.server.space(&club.bo, &club.space).await;
    assert_eq!(can(&view), [false; 4]);
    assert_eq!(club.has("Bo").await, json!([]));
    assert_eq!(club.logged().await["action"], "role-deleted");
}

#[tokio::test]
async fn only_an_owner_makes_changes_or_names_them() {
    let club = club().await;
    let host = club.make_role("Host", json!(["run-games"])).await;
    club.role("Cai", "admin", true).await;
    let everything = club
        .make_role(
            "Deputy",
            json!(["moderate", "manage-members", "change-settings", "read-log"]),
        )
        .await;
    club.give("Bo", &everything, true).await;
    let body = json!({ "name": "Mine", "can": [] });
    let asks = [
        ("custom-roles".to_owned(), body.clone()),
        (format!("custom-roles/{host}"), body),
        (format!("custom-roles/{host}/delete"), json!({})),
        (
            "role-names".to_owned(),
            json!({ "role": "narrator", "name": "Host" }),
        ),
    ];
    for (what, body) in asks {
        for who in [&club.cai, &club.bo, &club.mo] {
            let why = club.server.cant(who, &club.space, &what, body.clone());
            assert_eq!(why.await, "not-allowed", "{what}");
        }
        // The instance's team isn't in it, so they aren't told it's there.
        let why = club.server.cant(&club.op, &club.space, &what, body.clone());
        assert_eq!(why.await, "not-found", "{what}");
    }
    for (who, changes) in [(&club.ana, true), (&club.cai, false), (&club.bo, false)] {
        let view = club.server.space(who, &club.space).await;
        assert_eq!(view["changes_roles"], changes);
    }
}

#[tokio::test]
async fn nobody_gives_a_role_that_does_more_than_theirs() {
    let club = club().await;
    let games = club
        .make_role("Referee", json!(["run-games", "moderate"]))
        .await;
    let people = club.make_role("Greeter", json!(["manage-members"])).await;
    club.role("Cai", "admin", true).await;
    let view = club.server.space(&club.cai, &club.space).await;
    assert_eq!(view["gives_custom"], json!([games]));
    let body = club.giving("Bo", &games, true).await;
    club.server
        .change(&club.cai, &club.space, "give-custom", body)
        .await;
    let why = club.cant_give(&club.cai, "Bo", &people, true).await;
    assert_eq!(why, "not-allowed");

    // Having one gives nobody the right to pass it on, but anyone can give up their own.
    club.give("Bo", &people, true).await;
    let why = club.cant_give(&club.bo, "Mo", &people, true).await;
    assert_eq!(why, "not-allowed");
    // An admin can't take out someone who can do what the admin can't give.
    let bo = json!({ "member": id_of(&view, "Bo") });
    let why = club.server.cant(&club.cai, &club.space, "remove", bo).await;
    assert_eq!(why, "not-allowed");
    // Whoever lets people in can take out only those with no role.
    let nia = json!({ "member": id_of(&view, "Nia") });
    let why = club.server.cant(&club.bo, &club.space, "remove", nia);
    assert_eq!(why.await, "not-allowed");
    let body = club.giving("Bo", &people, false).await;
    club.server
        .change(&club.bo, &club.space, "give-custom", body)
        .await;
    assert_eq!(club.has("Bo").await, json!([games]));

    // Another space's role is no role here.
    let other = club.server.make(&club.ana, "Day Larks", "Ana").await;
    let body = json!({ "name": "Lark", "can": ["run-games"] });
    club.server
        .change(&club.ana, &other, "custom-roles", body)
        .await;
    let view = club.server.space(&club.ana, &other).await;
    let lark = view["roles"]["custom"][0]["id"].as_str().unwrap();
    let why = club.cant_give(&club.ana, "Bo", lark, true).await;
    assert_eq!(why, "no-such-role");
}

#[tokio::test]
async fn anything_but_running_games_takes_an_adult() {
    let club = club().await;
    let dee = club.server.sign_up_born("dee", teen()).await;
    club.server.join(&dee, &club.link, "Dee").await;
    let host = club.make_role("Host", json!(["run-games"])).await;
    club.give("Dee", &host, true).await;
    for can in [
        "moderate",
        "manage-members",
        "change-settings",
        "add-groups",
        "read-log",
    ] {
        let role = club.make_role(&format!("Can {can}"), json!([can])).await;
        let why = club.cant_give(&club.ana, "Dee", &role, true).await;
        assert_eq!(why, "under-18", "{can}");
        // Nor can a role they have come to do it.
        let body = json!({ "name": "Host", "can": ["run-games", can] });
        let path = format!("custom-roles/{host}");
        let why = club.server.cant(&club.ana, &club.space, &path, body);
        assert_eq!(why.await, "held-by-minor", "{can}");
    }
    let view = club.server.space(&dee, &club.space).await;
    assert_eq!(view["runs_games"], true);
    assert_eq!(view["reports"], Value::Null);
}

#[tokio::test]
async fn a_role_reaches_groups_but_a_label_doesnt() {
    let club = club().await;
    let path = format!("/api/spaces/{}/groups", club.space);
    let body = json!({ "name": "Quiet table", "joining": "by-link" });
    let (_, made) = club.server.post(&path, &club.ana, body).await;
    let group = made["group"].as_str().unwrap();
    let label = club.make_role("Regular", json!([])).await;
    let host = club.make_role("Host", json!(["run-games"])).await;
    club.give("Bo", &label, true).await;
    let at = format!("/api/groups/{group}");
    // A label says nothing about a group that's only for those with its link.
    let view = club.server.space(&club.bo, &club.space).await;
    assert_eq!(view["groups"], json!([]));
    let (status, _) = club.server.get(&at, &club.bo).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    club.give("Bo", &host, true).await;
    let (status, view) = club.server.get(&at, &club.bo).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(view["runs_games"], true);

    // Given in a group, it counts there and nowhere else.
    let open = club.group().await;
    let body = club.giving("Cai", &host, true).await;
    let give = format!("/api/groups/{open}/give-custom");
    club.server.done(&give, &club.ana, body).await;
    let (_, view) = club
        .server
        .get(&format!("/api/groups/{open}"), &club.cai)
        .await;
    assert_eq!(view["runs_games"], true);
    let view = club.server.space(&club.cai, &club.space).await;
    assert_eq!(view["runs_games"], false);
    assert_eq!(club.has("Cai").await, json!([]));
}

#[tokio::test]
async fn whoever_has_a_role_that_moderates_gets_the_reports() {
    let club = club().await;
    // With no built-in moderator, or an owner who isn't part of it.
    club.role("Mo", "moderator", false).await;
    let keeper = club.make_role("Keeper", json!(["moderate"])).await;
    club.give("Mo", &keeper, true).await;
    club.server
        .sql("DELETE FROM scope_roles WHERE role = 'owner'")
        .await;
    let mut room = club.room().await;
    let id = room.report("abuse").await;
    assert_eq!(club.queue(&club.mo).await.unwrap(), from_ref(&id));
    let case = club.server.claim(&club.mo, &id).await;
    club.server.act(&club.mo, &case, "warning", json!({})).await;
    // Someone who moderates can't be banned by another who does.
    club.server
        .sql(
            "INSERT INTO scope_roles (tenant, scope, account, role)
              SELECT tenant, scope, account, 'moderator' FROM scope_members WHERE name = 'Bo'",
        )
        .await;
    let view = club.server.space(&club.bo, &club.space).await;
    let ban = json!({ "member": id_of(&view, "Mo"), "rule": "abuse", "reason": "Go.", "days": 1 });
    let path = format!("/api/spaces/{}/bans", club.space);
    assert_eq!(
        club.server.refused(&path, &club.bo, ban).await,
        "not-allowed"
    );
}

#[tokio::test]
async fn names_are_checked_and_each_is_one_roles_alone() {
    let club = club().await;
    let host = club.make_role("Host", json!(["run-games"])).await;
    let cant =
        async |what: &str, body: Value| club.server.cant(&club.ana, &club.space, what, body).await;
    let role = |name: &str| json!({ "name": name, "can": [] });
    let named = |which: &str, name: Value| json!({ "role": which, "name": name });
    for (name, why) in [
        ("", "bad-name"),
        (&"x".repeat(31), "bad-name"),
        ("Site staff", "impersonates"),
        // It looks the same.
        ("H\u{043e}st", "role-name-taken"),
        ("Owner", "role-name-taken"),
        ("narrator", "role-name-taken"),
    ] {
        assert_eq!(cant("custom-roles", role(name)).await, why, "{name}");
    }
    assert_eq!(
        cant("role-names", named("narrator", json!("Host"))).await,
        "role-name-taken"
    );
    let name = async |name: Value| {
        club.server
            .change(
                &club.ana,
                &club.space,
                "role-names",
                named("narrator", name),
            )
            .await;
        club.server.space(&club.bo, &club.space).await["roles"]["named"].clone()
    };
    let shown = name(json!("Lantern")).await;
    assert_eq!(shown, json!([{ "role": "narrator", "name": "Lantern" }]));
    assert_eq!(club.logged().await["action"], "role-renamed");
    assert_eq!(
        cant("custom-roles", role("lantern")).await,
        "role-name-taken"
    );
    // A role keeps its own name when only what it does changes.
    let path = format!("custom-roles/{host}");
    club.server
        .change(&club.ana, &club.space, &path, role("Host"))
        .await;
    assert_eq!(name(Value::Null).await, json!([]));

    for n in 1..MOST_ROLES {
        club.make_role(&format!("Role {n}"), json!([])).await;
    }
    assert_eq!(
        cant("custom-roles", role("One more")).await,
        "too-many-roles"
    );
}
