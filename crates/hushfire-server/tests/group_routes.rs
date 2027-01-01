//! Groups as the app uses them, over the server's own routes: who's told about each one, how people get
//! in, and who can change what.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
#[path = "common/spaces.rs"]
mod spaces;
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
#[path = "common/team.rs"]
mod team;

use axum::http::{Method, StatusCode};
use hushfire_server::moderation::Role;
use serde_json::{Value, json};
use spaces::{id_of, teen};
use team::{Server, SignedIn};

/// A space with its owner Ana, and Bo and Dee, who's 16.
struct Club {
    server: Server,
    ana: SignedIn,
    bo: SignedIn,
    dee: SignedIn,
    space: String,
}

impl Club {
    async fn new() -> Self {
        let server = Server::start().await;
        let ana = server.sign_up("ana").await;
        let bo = server.sign_up("bo").await;
        let dee = server.sign_up_born("dee", teen()).await;
        let space = server.make(&ana, "Night Owls", "Ana").await;
        let link = server.link(&ana, &space).await;
        server.join(&bo, &link, "Bo").await;
        server.join(&dee, &link, "Dee").await;
        Self {
            server,
            ana,
            bo,
            dee,
            space,
        }
    }

    async fn group(&self, name: &str, joining: &str) -> String {
        let path = format!("/api/spaces/{}/groups", self.space);
        let body = json!({ "name": name, "joining": joining });
        let (status, made) = self.server.post(&path, &self.ana, body).await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        made["group"].as_str().unwrap().to_owned()
    }

    async fn view(&self, who: &SignedIn, group: &str) -> (StatusCode, Value) {
        self.server.get(&format!("/api/groups/{group}"), who).await
    }

    async fn ask(&self, who: &SignedIn, group: &str, what: &str, body: Value) {
        let path = format!("/api/groups/{group}/{what}");
        let (status, body) = self.server.post(&path, who, body).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{what}: {body}");
    }

    async fn cant(&self, who: &SignedIn, group: &str, what: &str, body: Value) -> String {
        let path = format!("/api/groups/{group}/{what}");
        self.server.refused(&path, who, body).await
    }

    /// The groups someone sees in the space, with whether they're in each.
    async fn seen(&self, who: &SignedIn) -> Vec<(String, bool)> {
        let view = self.server.space(who, &self.space).await;
        let groups = view["groups"].as_array().unwrap().iter();
        let seen = groups.map(|group| {
            let name = group["name"].as_str().unwrap().to_owned();
            (name, group["joined"].as_bool().unwrap())
        });
        seen.collect()
    }

    /// Gives someone a role in the space, or takes it away.
    async fn space_role(&self, name: &str, role: &str, has: bool) {
        let view = self.server.space(&self.ana, &self.space).await;
        let body = json!({ "member": id_of(&view, name), "role": role, "has": has });
        self.server
            .change(&self.ana, &self.space, "roles", body)
            .await;
    }
}

fn seen(groups: &[(&str, bool)]) -> Vec<(String, bool)> {
    let owned = groups
        .iter()
        .map(|(name, joined)| ((*name).to_owned(), *joined));
    owned.collect()
}

#[tokio::test]
async fn anyone_in_the_space_joins_an_open_group_and_leaves_it() {
    let club = Club::new().await;
    let group = club.group(" Tuesday  crew ", "open").await;
    assert_eq!(club.seen(&club.bo).await, seen(&[("Tuesday crew", false)]));
    // Who's in it is for the people in it.
    let (status, _) = club.view(&club.bo, &group).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    club.ask(&club.bo, &group, "join", json!({})).await;
    club.ask(&club.bo, &group, "join", json!({})).await;
    let (_, view) = club.view(&club.bo, &group).await;
    assert_eq!(view["name"], "Tuesday crew");
    assert_eq!(view["space"], club.space);
    assert_eq!(view["space_name"], "Night Owls");
    // They're who they are in the space.
    let space = club.server.space(&club.bo, &club.space).await;
    assert_eq!(view["me"], space["me"]);
    let bo = json!({ "id": id_of(&space, "Bo"), "name": "Bo", "pronouns": null, "picture": null, "photo": null, "custom": [], "roles": [], "kept_out": false });
    assert_eq!(view["members"][1], bo);
    assert_eq!(view["members"][0]["roles"], json!(["owner"]));
    assert_eq!(view["members"].as_array().unwrap().len(), 2);

    club.ask(&club.bo, &group, "leave", json!({})).await;
    assert_eq!(
        club.cant(&club.bo, &group, "leave", json!({})).await,
        "not-found"
    );
    assert_eq!(club.seen(&club.bo).await, seen(&[("Tuesday crew", false)]));
    // Leaving the space leaves its groups.
    club.ask(&club.bo, &group, "join", json!({})).await;
    club.server
        .change(&club.bo, &club.space, "leave", json!({}))
        .await;
    let (_, view) = club.view(&club.ana, &group).await;
    assert_eq!(view["members"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_group_by_link_is_known_only_to_its_people_and_whoever_runs_the_space() {
    let club = Club::new().await;
    let group = club.group("Quiet table", "by-link").await;
    let cai = club.server.sign_up("cai").await;
    let nowhere = uuid::Uuid::new_v4().to_string();
    assert_eq!(club.seen(&club.bo).await, []);
    let text = club.server.space(&club.bo, &club.space).await.to_string();
    assert!(!text.contains("Quiet") && !text.contains(&group));
    let member = id_of(&club.server.space(&club.ana, &club.space).await, "Ana");
    for who in [&club.bo, &cai] {
        for id in [&group, &nowhere] {
            let (status, body) = club.view(who, id).await;
            assert_eq!(status, StatusCode::NOT_FOUND);
            assert_eq!(body, json!({ "reason": "not-found" }));
            for (what, body) in [
                ("name", json!({ "name": "Mine" })),
                ("joining", json!({ "joining": "open" })),
                ("invite", json!({ "open": true })),
                (
                    "roles",
                    json!({ "member": member, "role": "owner", "has": true }),
                ),
                ("remove", json!({ "member": member })),
                ("join", json!({})),
                ("leave", json!({})),
                ("delete", json!({})),
            ] {
                assert_eq!(club.cant(who, id, what, body).await, "not-found", "{what}");
            }
        }
    }
    let path = format!("/api/groups/{group}");
    let (status, _) = club.server.stranger(Method::GET, &path, json!({})).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // The link lets in people from the space, and tells anyone else nothing about it.
    club.ask(&club.ana, &group, "invite", json!({ "open": true }))
        .await;
    let (_, view) = club.view(&club.ana, &group).await;
    let link = format!("/api/invites/{}", view["invite"].as_str().unwrap());
    let (status, body) = club.server.get(&link, &cai).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body, json!({ "reason": "not-in-space" }));
    let refused = club
        .server
        .refused(&link, &cai, json!({ "name": "Cai" }))
        .await;
    assert_eq!(refused, "not-in-space");
    let (_, invited) = club.server.get(&link, &club.bo).await;
    let expected = json!({
        "space": club.space, "name": "Night Owls", "joined": false,
        "group": { "id": group, "name": "Quiet table" },
    });
    assert_eq!(invited, expected);
    let (status, entered) = club
        .server
        .post(&link, &club.bo, json!({ "name": null }))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(entered, json!({ "space": club.space, "group": group }));
    assert_eq!(club.seen(&club.bo).await, seen(&[("Quiet table", true)]));
    // Only whoever lets people in sees the link.
    assert_eq!(club.view(&club.bo, &group).await.1["invite"], Value::Null);
    assert_eq!(club.seen(&club.dee).await, []);

    // A role in the space reaches its groups, for as long as they have it.
    club.space_role("Dee", "narrator", true).await;
    assert_eq!(club.seen(&club.dee).await, seen(&[("Quiet table", false)]));
    let (status, view) = club.view(&club.dee, &group).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(view["invite"], Value::Null);
    club.space_role("Dee", "narrator", false).await;
    assert_eq!(club.seen(&club.dee).await, []);
}

#[tokio::test]
async fn whoever_runs_a_group_runs_only_that_one() {
    let club = Club::new().await;
    let group = club.group("Tuesdays", "open").await;
    let other = club.group("Thursdays", "open").await;
    for who in [&club.bo, &club.dee] {
        club.ask(who, &group, "join", json!({})).await;
        club.ask(who, &other, "join", json!({})).await;
    }
    let (_, view) = club.view(&club.ana, &group).await;
    let give =
        |name: &str, role: &str| json!({ "member": id_of(&view, name), "role": role, "has": true });
    let changes = [
        ("name", json!({ "name": "Bo's" })),
        ("joining", json!({ "joining": "by-link" })),
        ("invite", json!({ "open": true })),
        ("roles", give("Dee", "narrator")),
        ("remove", json!({ "member": id_of(&view, "Dee") })),
        ("delete", json!({})),
    ];
    for (what, body) in changes.clone() {
        assert_eq!(club.cant(&club.bo, &group, what, body).await, "not-allowed");
    }
    // Whoever moderates a group is an adult, as in a space.
    let refused = club
        .cant(&club.ana, &group, "roles", give("Dee", "moderator"))
        .await;
    assert_eq!(refused, "under-18");

    club.ask(&club.ana, &group, "roles", give("Bo", "owner"))
        .await;
    // An open group needs no link.
    let refused = club
        .cant(&club.bo, &group, "invite", json!({ "open": true }))
        .await;
    assert_eq!(refused, "not-allowed");
    for (what, body) in changes.clone() {
        if what != "delete" {
            club.ask(&club.bo, &group, what, body).await;
        }
    }
    let (_, view) = club.view(&club.bo, &group).await;
    assert_eq!(view["name"], "Bo's");
    assert_eq!(view["joining"], "by-link");
    assert!(view["invite"].is_string());
    // Letting everyone in stops the link.
    club.ask(&club.bo, &group, "joining", json!({ "joining": "open" }))
        .await;
    let link = format!("/api/invites/{}", view["invite"].as_str().unwrap());
    let (status, _) = club.server.get(&link, &club.dee).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // It gives them nothing in the space or its other groups.
    for (what, body) in changes {
        let refused = club.cant(&club.bo, &other, what, body.clone()).await;
        assert_eq!(refused, "not-allowed", "{what}");
        if what != "joining" {
            let refused = club.server.cant(&club.bo, &club.space, what, body).await;
            assert_eq!(refused, "not-allowed", "{what}");
        }
    }
    let path = format!("/api/spaces/{}/groups", club.space);
    let body = json!({ "name": "Mine", "joining": "open" });
    assert_eq!(
        club.server.refused(&path, &club.bo, body).await,
        "not-allowed"
    );
    club.ask(&club.bo, &group, "delete", json!({})).await;
    assert_eq!(club.seen(&club.bo).await, seen(&[("Thursdays", true)]));
}

#[tokio::test]
async fn a_groups_name_is_checked_and_a_space_has_only_so_many() {
    let club = Club::new().await;
    let path = format!("/api/spaces/{}/groups", club.space);
    for (name, why) in [("", "bad-name"), ("Official Moderators", "impersonates")] {
        let body = json!({ "name": name, "joining": "open" });
        assert_eq!(club.server.refused(&path, &club.ana, body).await, why);
    }
    let group = club.group("Tuesdays", "open").await;
    let body = json!({ "name": "Official Moderators" });
    assert_eq!(
        club.cant(&club.ana, &group, "name", body).await,
        "impersonates"
    );
    for n in 1..100 {
        club.group(&format!("Table {n}"), "by-link").await;
    }
    let body = json!({ "name": "One more", "joining": "open" });
    let refused = club.server.refused(&path, &club.ana, body).await;
    assert_eq!(refused, "too-many-groups");
}

#[tokio::test]
async fn the_log_says_how_a_group_changed() {
    let club = Club::new().await;
    let group = club.group("Tuesdays", "by-link").await;
    club.ask(&club.ana, &group, "joining", json!({ "joining": "open" }))
        .await;
    club.ask(&club.ana, &group, "delete", json!({})).await;
    let auditor = club.server.hire("audrey", Role::Auditor).await;
    let (status, log) = club.server.get("/api/console/log", &auditor).await;
    assert_eq!(status, StatusCode::OK, "{log}");
    let text = log.to_string();
    for action in ["place-made", "joining-changed", "place-deleted"] {
        assert!(text.contains(action), "{action}: {text}");
    }
}
