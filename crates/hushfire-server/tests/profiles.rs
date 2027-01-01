//! Profiles (ADR 0059), over the server's own routes: who sees what of someone's name, pronouns and picture, and
//! who reads the names they had before.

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

use axum::http::{Method, StatusCode};
use club::{Club, club};
use hushfire_server::account::store as accounts;
use hushfire_server::moderation::Role;
use serde_json::{Value, json};
use team::{ORIGIN, Server, SignedIn};

const PROFILE: &str = "/api/account/profile";

async fn put(server: &Server, who: &SignedIn, profile: Value) -> (StatusCode, Value) {
    let request = server.request(Method::PUT, PROFILE, Some(who), ORIGIN, profile);
    request.await
}

/// Sets a profile, and returns it as the server has it now.
async fn set(server: &Server, who: &SignedIn, profile: Value) -> Value {
    let (status, body) = put(server, who, profile).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["profile"].clone()
}

async fn refused(server: &Server, who: &SignedIn, profile: Value) -> String {
    let (status, body) = put(server, who, profile).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    body["reason"].as_str().unwrap().to_owned()
}

fn profile(name: &str, pronouns: &str, shown: &str, picture: &str) -> Value {
    json!({ "name": name, "pronouns": pronouns, "pronouns_for": shown, "picture": picture })
}

fn named(name: &str) -> Value {
    json!({ "name": name, "pronouns": null, "pronouns_for": "everyone", "picture": null })
}

impl Club {
    /// A member of the space, as someone in it sees them.
    async fn member(&self, seen_by: &SignedIn, name: &str) -> Value {
        let view = self.server.space(seen_by, &self.space).await;
        let members = view["members"].as_array().unwrap().iter();
        let mut found = members.filter(|member| member["name"] == name);
        found.next().unwrap().clone()
    }
}

#[tokio::test]
async fn a_profile_is_kept_as_its_owner_wrote_it_and_only_they_are_sent_it() {
    let server = Server::start().await;
    let ana = server.sign_up("ana").await;
    let (_, body) = server.get("/api/account", &ana).await;
    let empty =
        json!({ "name": null, "pronouns": null, "pronouns_for": "everyone", "picture": null });
    assert_eq!(body["profile"], empty);

    let kept = set(
        &server,
        &ana,
        profile("  Ana   B ", "she/her", "spaces", "owl"),
    )
    .await;
    assert_eq!(kept, profile("Ana B", "she/her", "spaces", "owl"));
    let (_, body) = server.get("/api/account", &ana).await;
    assert_eq!(body["profile"], kept);
    // Emptied fields are nothing at all.
    let cleared = json!({ "name": " ", "pronouns": "", "pronouns_for": "nobody", "picture": null });
    let kept = set(&server, &ana, cleared).await;
    assert_eq!(
        (&kept["name"], &kept["pronouns"]),
        (&Value::Null, &Value::Null)
    );

    let signed_out = server.request(Method::PUT, PROFILE, None, ORIGIN, named("Ana"));
    assert_eq!(signed_out.await.0, StatusCode::UNAUTHORIZED);
    let elsewhere = "https://evil.example";
    let forged = server.request(Method::PUT, PROFILE, Some(&ana), elsewhere, named("Eve"));
    assert_eq!(forged.await.0, StatusCode::FORBIDDEN);
    let odd = profile("Ana", "she/her", "everyone", "https://evil.example/a.png");
    assert_eq!(
        put(&server, &ana, odd).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[tokio::test]
async fn a_profiles_name_and_pronouns_are_checked_like_any_others() {
    let server = Server::start().await;
    let ana = server.sign_up("ana").await;
    assert_eq!(
        refused(&server, &ana, named(&"a".repeat(25))).await,
        "bad-profile"
    );
    assert_eq!(refused(&server, &ana, named("#3")).await, "bad-profile");
    assert_eq!(
        refused(&server, &ana, named("Narrator Noor")).await,
        "impersonates"
    );
    // Swearing is allowed in a room for adults, but a profile is seen in spaces with teens too.
    assert_eq!(refused(&server, &ana, named("Shit")).await, "name-blocked");
    let pronouns = profile("Ana", "shit", "nobody", "owl");
    assert_eq!(refused(&server, &ana, pronouns).await, "pronouns-blocked");
    let (_, body) = server.get("/api/account", &ana).await;
    assert_eq!(body["profile"]["name"], Value::Null);
}

#[tokio::test]
async fn a_doubtful_name_waits_for_a_moderator_to_allow_it() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let ana = server.sign_up("ana").await;
    // A room would let it in and have someone look at it.
    let doubtful = "Nazi Hunter";
    assert_eq!(
        refused(&server, &ana, named(doubtful)).await,
        "name-blocked"
    );
    let asked = json!({ "part": "name", "text": doubtful, "words": "" });
    let (_, body) = server.post("/api/names/reviews", &ana, asked).await;
    let case = server.claim(&op, body["report"].as_str().unwrap()).await;
    let fine = json!({ "allow": true, "reason": "It's a film." });
    server.done(&format!("{case}/name"), &op, fine).await;
    let kept = set(&server, &ana, named(doubtful)).await;
    assert_eq!(kept["name"], doubtful);
}

#[tokio::test]
async fn people_in_a_space_see_each_others_pictures_and_the_pronouns_they_share() {
    let club = club().await;
    let bos = club.member(&club.cai, "Bo").await;
    assert_eq!(
        (&bos["pronouns"], &bos["picture"]),
        (&Value::Null, &Value::Null)
    );
    for (shown, seen) in [
        ("everyone", json!("he/him")),
        ("spaces", json!("he/him")),
        ("nobody", Value::Null),
    ] {
        set(
            &club.server,
            &club.bo,
            profile("Bobby", "he/him", shown, "fish"),
        )
        .await;
        // They keep the name they have there.
        let bos = club.member(&club.cai, "Bo").await;
        assert_eq!(bos["pronouns"], seen, "{shown}");
        assert_eq!(bos["picture"], "fish");
        assert!(!bos.to_string().contains("Bobby"), "{bos}");
    }
}

#[tokio::test]
async fn a_room_keeps_the_picture_someone_came_in_with() {
    let club = club().await;
    let server = &club.server;
    set(
        server,
        &club.nia,
        profile("Nia", "she/her", "everyone", "comet"),
    )
    .await;
    set(
        server,
        &club.bo,
        profile("Bo", "he/him", "everyone", "fish"),
    )
    .await;
    let mut room = club.room().await;
    set(
        server,
        &club.bo,
        profile("Bo", "he/him", "everyone", "teapot"),
    )
    .await;
    // Someone else comes and goes, so everyone is told of the lobby again.
    let screen = &mut room.screens[2];
    screen.settle().await;
    let lobby = screen.last("lobby").unwrap();
    let text = lobby.to_string();
    assert!(text.contains(r#""picture":"comet""#), "{text}");
    assert!(text.contains(r#""picture":"fish""#), "{text}");
    assert!(!text.contains("teapot"), "{text}");
    // Nobody is told a profile's pronouns that they didn't give here.
    assert!(!text.contains("he/him"), "{text}");
    let kept: Vec<Option<String>> =
        sqlx::query_scalar("SELECT picture FROM room_people ORDER BY person")
            .fetch_all(&server.owner)
            .await
            .unwrap();
    assert_eq!(
        kept,
        [Some("comet".to_owned()), Some("fish".to_owned()), None]
    );
}

#[tokio::test]
async fn past_names_are_read_only_by_the_instances_team_from_a_case_and_that_is_logged() {
    let club = club().await;
    let server = &club.server;
    for name in ["Cy", "Cyrus", "Cyrus", "Cai"] {
        set(server, &club.cai, named(name)).await;
    }
    server
        .change(&club.cai, &club.space, "me", json!({ "name": "Cairo" }))
        .await;
    let mut room = club.room().await;
    let id = room.report("abuse").await;
    let why = json!({ "reason": "Is this the same person?" });

    // The space's own moderator handles the case, and still can't.
    let case = server.claim(&club.mo, &id).await;
    let names = format!("{case}/names");
    assert_eq!(
        server.refused(&names, &club.mo, why.clone()).await,
        "not-allowed"
    );
    assert_eq!(
        server.refused(&names, &club.cai, why.clone()).await,
        "not-allowed"
    );

    let case = server.claim(&club.op, &id).await;
    let silent = json!({ "reason": " " });
    assert_eq!(server.refused(&names, &club.op, silent).await, "no-reason");
    assert!(!server.log().await.contains(&"names-read".to_owned()));
    let names = format!("{case}/names");
    let known = server.done(&names, &club.op, why).await;
    let known = known["names"].as_array().unwrap();
    let list: Vec<(&str, Option<&str>, bool)> = known
        .iter()
        .map(|n| {
            let name = n["name"].as_str().unwrap();
            (name, n["place"].as_str(), n["until"].is_null())
        })
        .collect();
    assert_eq!(
        list[..2],
        [("Cai", None, true), ("Cairo", Some("Night Owls"), true)]
    );
    let owls = Some("Night Owls");
    assert_eq!(
        list[2..],
        [
            ("Cai", owls, false),
            ("Cyrus", None, false),
            ("Cy", None, false)
        ]
    );
    assert_eq!(server.log().await.last().unwrap(), "names-read");
}

#[tokio::test]
async fn a_name_a_moderator_takes_goes_from_the_profile_and_cant_come_back() {
    let club = club().await;
    let server = &club.server;
    set(server, &club.cai, named("Cai")).await;
    let mut room = club.room().await;
    let id = room.report("abuse").await;
    let case = server.claim(&club.op, &id).await;
    server.act(&club.op, &case, "force-rename", json!({})).await;
    let (_, body) = server.get("/api/account", &club.cai).await;
    assert_eq!(body["profile"]["name"], Value::Null);
    assert_eq!(
        refused(server, &club.cai, named("Cai")).await,
        "name-changed"
    );
    set(server, &club.cai, named("Cy")).await;
}

#[tokio::test]
async fn past_names_go_after_a_year_or_with_the_account() {
    let server = Server::start().await;
    let ana = server.sign_up("ana").await;
    let _op = server.hire("op", Role::Operator).await;
    for name in ["One", "Two", "Three"] {
        set(&server, &ana, named(name)).await;
    }
    server
        .sql("UPDATE past_names SET until = now() - interval '366 days' WHERE name = 'One'")
        .await;
    let sweep = || accounts::sweep(&server.state.db, &server.state.tenant.id);
    let left = || async {
        let names: Vec<String> = sqlx::query_scalar("SELECT name FROM past_names")
            .fetch_all(&server.owner)
            .await
            .unwrap();
        names
    };
    sweep().await.unwrap();
    assert_eq!(left().await, ["Two"]);
    let (_, data) = server.get("/api/account/data", &ana).await;
    assert_eq!(data["profile"]["name"], "Three");
    assert_eq!(data["past_names"][0]["name"], "Two");
    server.sql("UPDATE accounts SET deletion_due = now()").await;
    sweep().await.unwrap();
    assert_eq!(left().await, [] as [String; 0]);
}
