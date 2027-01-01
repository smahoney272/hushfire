//! Spaces as the app uses them, over the server's own routes: making one, joining by its link, what
//! each member is shown, and who can change what.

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
use team::Server;

#[tokio::test]
async fn someone_makes_a_space_and_others_join_by_its_link() {
    let server = Server::start().await;
    let ana = server.sign_up("ana").await;
    let bo = server.sign_up("bo").await;
    let space = server.make(&ana, "  Night   Owls ", "Ana").await;
    let view = server.space(&ana, &space).await;
    assert_eq!(view["name"], "Night Owls");
    assert_eq!(view["audience"], "mixed");
    assert_eq!(view["invite"], Value::Null);
    assert_eq!(view["me"], view["members"][0]["id"]);
    assert_eq!(view["members"][0]["roles"], json!(["owner"]));

    let link = server.link(&ana, &space).await;
    let (_, invited) = server.get(&link, &bo).await;
    assert_eq!(
        invited,
        json!({ "space": space, "name": "Night Owls", "group": null, "joined": false })
    );
    // Someone can't pass for a member.
    let same = server
        .refused(&link, &bo, json!({ "name": "AN\u{0410}" }))
        .await;
    assert_eq!(same, "name-taken");
    server.join(&bo, &link, "Bo").await;
    // Following the link again changes nothing.
    server.join(&bo, &link, "Bobby").await;
    let (_, mine) = server.get("/api/spaces", &bo).await;
    assert_eq!(
        mine["spaces"],
        json!([{ "id": space, "name": "Night Owls", "members": 2 }])
    );

    // A new link stops the last one, and turning it off stops both.
    let newer = server.link(&ana, &space).await;
    assert_ne!(newer, link);
    server
        .change(&ana, &space, "invite", json!({ "open": false }))
        .await;
    let cai = server.sign_up("cai").await;
    for old in [&link, &newer] {
        let (status, _) = server.get(old, &cai).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let refused = server.refused(old, &cai, json!({ "name": "Cai" })).await;
        assert_eq!(refused, "not-found");
    }
}

#[tokio::test]
async fn a_member_is_shown_names_and_roles_and_nothing_more() {
    let server = Server::start().await;
    let ana = server.sign_up("ana").await;
    let bo = server.sign_up_born("bo", teen()).await;
    let space = server.make(&ana, "Night Owls", "Ana").await;
    let link = server.link(&ana, &space).await;
    server.join(&bo, &link, "Bo").await;
    let view = server.space(&bo, &space).await;
    assert_eq!(view["invite"], Value::Null);
    assert_eq!(view["gives"], json!([]));
    // Whoever runs it sees no more about them.
    let owners = server.space(&ana, &space).await;
    for member in [&view, &owners]
        .into_iter()
        .flat_map(|view| view["members"].as_array().unwrap())
    {
        let mut keys: Vec<_> = member.as_object().unwrap().keys().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "custom", "id", "kept_out", "name", "photo", "picture", "pronouns", "roles"
            ]
        );
    }
    let text = format!("{view}{owners}");
    for secret in [&ana.account.to_string(), &bo.account.to_string()] {
        assert!(!text.contains(secret.as_str()));
    }

    // Anyone else is told the same as if there were no such space.
    let cai = server.sign_up("cai").await;
    let nowhere = uuid::Uuid::new_v4().to_string();
    for id in [&space, &nowhere] {
        let (status, body) = server.get(&format!("/api/spaces/{id}"), &cai).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body, json!({ "reason": "not-found" }));
        for (what, body) in [
            ("name", json!({ "name": "Mine" })),
            ("me", json!({ "name": "Cai" })),
            ("invite", json!({ "open": true })),
            ("leave", json!({})),
            ("delete", json!({})),
            ("remove", json!({ "member": view["me"] })),
            (
                "roles",
                json!({ "member": view["me"], "role": "owner", "has": true }),
            ),
        ] {
            assert_eq!(server.cant(&cai, id, what, body).await, "not-found");
        }
    }
    let (status, _) = server
        .stranger(Method::GET, &format!("/api/spaces/{space}"), json!({}))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn whoever_runs_a_space_changes_it_and_a_member_cant() {
    let server = Server::start().await;
    let ana = server.sign_up("ana").await;
    let bo = server.sign_up("bo").await;
    let dee = server.sign_up_born("dee", teen()).await;
    let space = server.make(&ana, "Night Owls", "Ana").await;
    let link = server.link(&ana, &space).await;
    server.join(&bo, &link, "Bo").await;
    server.join(&dee, &link, "Dee").await;
    let view = server.space(&ana, &space).await;
    let give = |member: &str, role: &str, has: bool| json!({ "member": id_of(&view, member), "role": role, "has": has });
    for (what, body) in [
        ("name", json!({ "name": "Bo's" })),
        ("invite", json!({ "open": true })),
        ("delete", json!({})),
        ("remove", json!({ "member": id_of(&view, "Dee") })),
        ("roles", give("Bo", "admin", true)),
    ] {
        assert_eq!(server.cant(&bo, &space, what, body).await, "not-allowed");
    }

    // Moderators, admins and owners are adults. A Narrator can be younger.
    for role in ["moderator", "admin", "owner"] {
        let refused = server
            .cant(&ana, &space, "roles", give("Dee", role, true))
            .await;
        assert_eq!(refused, "under-18");
    }
    server
        .change(&ana, &space, "roles", give("Dee", "narrator", true))
        .await;
    server
        .change(&ana, &space, "roles", give("Bo", "admin", true))
        .await;
    server
        .change(&bo, &space, "name", json!({ "name": "Early Birds" }))
        .await;
    let view = server.space(&bo, &space).await;
    assert_eq!(view["name"], "Early Birds");
    assert_eq!(
        view["gives"],
        json!(["moderator", "trusted-narrator", "narrator"])
    );
    assert_eq!(view["deletes"], false);

    server
        .change(
            &bo,
            &space,
            "remove",
            json!({ "member": id_of(&view, "Dee") }),
        )
        .await;
    let (status, _) = server.get(&format!("/api/spaces/{space}"), &dee).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    server
        .change(&bo, &space, "me", json!({ "name": "Bobby" }))
        .await;
    assert_eq!(
        server
            .cant(&bo, &space, "me", json!({ "name": "ana" }))
            .await,
        "name-taken"
    );
    assert_eq!(
        server.cant(&ana, &space, "leave", json!({})).await,
        "last-owner"
    );
    server.change(&bo, &space, "leave", json!({})).await;
    server.change(&ana, &space, "delete", json!({})).await;
    let (_, mine) = server.get("/api/spaces", &ana).await;
    assert_eq!(mine["spaces"], json!([]));
}

#[tokio::test]
async fn only_adults_make_spaces_and_only_so_many() {
    let server = Server::start().await;
    let dee = server.sign_up_born("dee", teen()).await;
    let body = |name: &str| json!({ "name": name, "audience": "mixed", "called": "Me" });
    let (_, mine) = server.get("/api/spaces", &dee).await;
    assert_eq!(mine["cant_make"], "under-18");
    let refused = server.refused("/api/spaces", &dee, body("Teens")).await;
    assert_eq!(refused, "under-18");

    let ana = server.sign_up("ana").await;
    for n in 0..5 {
        server.make(&ana, &format!("Club {n}"), "Ana").await;
    }
    let (_, mine) = server.get("/api/spaces", &ana).await;
    assert_eq!(mine["cant_make"], "too-many-spaces");
    let refused = server.refused("/api/spaces", &ana, body("One more")).await;
    assert_eq!(refused, "too-many-spaces");
}

#[tokio::test]
async fn with_none_allowed_an_operator_makes_one_and_hands_it_over() {
    let server = Server::start_with(|config| config.limits.spaces_an_account = 0).await;
    let ana = server.sign_up("ana").await;
    let (_, mine) = server.get("/api/spaces", &ana).await;
    assert_eq!(mine["cant_make"], "operators-only");
    let op = server.hire("op", Role::Operator).await;
    let space = server.make(&op, "Night Owls", "Op").await;
    let link = server.link(&op, &space).await;
    server.join(&ana, &link, "Ana").await;
    let member = id_of(&server.space(&op, &space).await, "Ana");
    let give = json!({ "member": member, "role": "owner", "has": true });
    server.change(&op, &space, "roles", give).await;
    server.change(&op, &space, "leave", json!({})).await;
    assert_eq!(server.space(&ana, &space).await["deletes"], true);
}

#[tokio::test]
async fn names_and_ages_are_checked_on_the_way_in() {
    let server = Server::start().await;
    let ana = server.sign_up("ana").await;
    let make = |name: &str, called: &str, audience: &str| json!({ "name": name, "called": called, "audience": audience });
    for (body, why) in [
        (make("", "Ana", "mixed"), "bad-name"),
        (make(&"x".repeat(61), "Ana", "mixed"), "bad-name"),
        (make("Owls\u{202E}", "Ana", "mixed"), "bad-name"),
        (make("Official Moderators", "Ana", "mixed"), "impersonates"),
        (make("Owls", "", "mixed"), "bad-name"),
        (make("Owls", "Moderator", "mixed"), "impersonates"),
        (make("Owls", "Ana", "teens-only"), "bad-audience"),
    ] {
        assert_eq!(server.refused("/api/spaces", &ana, body).await, why);
    }
    let (status, answer) = server
        .post("/api/spaces", &ana, make("Late Owls", "Ana", "adults-only"))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{answer}");
    let space = answer["space"].as_str().unwrap();
    assert_eq!(server.space(&ana, space).await["audience"], "adults-only");
    let link = server.link(&ana, space).await;
    let dee = server.sign_up_born("dee", teen()).await;
    let refused = server.refused(&link, &dee, json!({ "name": "Dee" })).await;
    assert_eq!(refused, "kept-out");
}

#[tokio::test]
async fn a_change_from_another_site_is_refused() {
    let server = Server::start().await;
    let ana = server.sign_up("ana").await;
    let (status, _) = server
        .request(
            Method::POST,
            "/api/spaces",
            Some(&ana),
            "https://elsewhere.example",
            json!({ "name": "Owls", "audience": "mixed", "called": "Ana" }),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}
