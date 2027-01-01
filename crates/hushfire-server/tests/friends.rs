//! Friends, and whom someone played with lately (ADR 0134): who can ask whom, what each is told, and what nobody is.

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

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use club::{Club, club};
use spaces::{id_of, teen};
use team::{Server, SignedIn};

const NOBODY: [&str; 0] = [];

/// The names in one of the lists someone sees.
async fn names(server: &Server, who: &SignedIn, list: &str) -> Vec<String> {
    let all = page(server, who).await;
    let names = all[list].as_array().unwrap().iter();
    names
        .map(|one| one["name"].as_str().unwrap().to_owned())
        .collect()
}

async fn page(server: &Server, who: &SignedIn) -> Value {
    let (status, all) = server.get("/api/friends", who).await;
    assert_eq!(status, StatusCode::OK, "{all}");
    all
}

/// The id of someone in one of those lists.
async fn id(server: &Server, who: &SignedIn, list: &str, name: &str) -> String {
    let all = page(server, who).await;
    let found = all[list]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["name"] == name);
    found.unwrap()["id"].as_str().unwrap().to_owned()
}

/// What someone's news is, as what kind and about whom.
async fn news(server: &Server, who: &SignedIn) -> Vec<Value> {
    let (status, all) = server.get("/api/news", who).await;
    assert_eq!(status, StatusCode::OK, "{all}");
    let one = |one: &Value| json!([one["kind"], one["title"]]);
    all.as_array().unwrap().iter().map(one).collect()
}

const NO_NEWS: [Value; 0] = [];

/// The member of the space with this name, for asking them.
async fn member(club: &Club, name: &str) -> Value {
    let view = club.server.space(&club.ana, &club.space).await;
    json!({ "member": { "space": club.space, "member": id_of(&view, name) } })
}

async fn act(server: &Server, who: &SignedIn, list: &str, name: &str, act: &str) {
    let id = id(server, who, list, name).await;
    server
        .done(&format!("/api/friends/{id}/{act}"), who, Value::Null)
        .await;
}

const ASK: &str = "/api/friends/ask";

/// Everyone with an account has just played with everyone else, by the start of their address.
const ALL_PLAYED: &str = "INSERT INTO tablemates (tenant, account, mate, known_as)
    SELECT a.tenant, a.account, b.account, split_part(b.subject, '@', 1) FROM account_methods AS a
    JOIN account_methods AS b ON b.tenant = a.tenant AND b.account <> a.account
    WHERE a.kind = 'email' AND b.kind = 'email'";

#[tokio::test]
async fn members_of_a_space_become_friends_if_both_want_to() {
    let club = club().await;
    let (server, ana, bo) = (&club.server, &club.ana, &club.bo);
    let to_bo = member(&club, "Bo").await;
    server.done(ASK, ana, to_bo.clone()).await;
    server.done(ASK, ana, to_bo).await;
    assert_eq!(names(server, ana, "asked").await, ["Bo"]);
    assert_eq!(names(server, bo, "asking").await, ["Ana"]);
    assert_eq!(news(server, bo).await, [json!(["befriend", "Ana"])]);
    for list in ["friends", "asked", "asking"] {
        assert_eq!(names(server, &club.cai, list).await, NOBODY);
    }
    // Nobody can answer for them, or for whoever asked.
    let theirs = id(server, bo, "asking", "Ana").await;
    let accept = format!("/api/friends/{theirs}/accept");
    for who in [ana, &club.cai] {
        assert_eq!(server.refused(&accept, who, Value::Null).await, "not-found");
    }
    let anas = id(server, ana, "asked", "Bo").await;
    let accept = format!("/api/friends/{anas}/accept");
    assert_eq!(server.refused(&accept, ana, Value::Null).await, "not-found");

    act(server, bo, "asking", "Ana", "accept").await;
    assert_eq!(names(server, ana, "friends").await, ["Bo"]);
    assert_eq!(names(server, bo, "friends").await, ["Ana"]);
    assert_eq!(news(server, ana).await, [json!(["befriended", "Bo"])]);
    assert_eq!(news(server, bo).await, NO_NEWS);

    // Either can end it, and the other isn't told.
    act(server, bo, "friends", "Ana", "remove").await;
    assert_eq!(names(server, ana, "friends").await, NOBODY);
    assert_eq!(news(server, ana).await, NO_NEWS);
}

#[tokio::test]
async fn whoever_is_told_no_isnt_told_so_and_cant_ask_over_and_over() {
    let club = club().await;
    let (server, ana, bo) = (&club.server, &club.ana, &club.bo);
    let to_bo = member(&club, "Bo").await;
    server.done(ASK, ana, to_bo.clone()).await;
    act(server, bo, "asking", "Ana", "remove").await;
    assert_eq!(names(server, bo, "asking").await, NOBODY);
    assert_eq!(names(server, ana, "asked").await, ["Bo"]);

    act(server, ana, "asked", "Bo", "remove").await;
    assert_eq!(names(server, ana, "asked").await, NOBODY);
    server.done(ASK, ana, to_bo).await;
    assert_eq!(names(server, ana, "asked").await, ["Bo"]);
    assert_eq!(names(server, bo, "asking").await, NOBODY);
    assert_eq!(news(server, bo).await, NO_NEWS);
    // Bo can still think again.
    server.done(ASK, bo, member(&club, "Ana").await).await;
    assert_eq!(names(server, bo, "friends").await, ["Ana"]);

    // Two who ask each other are friends at once.
    server.done(ASK, ana, member(&club, "Cai").await).await;
    server
        .done(ASK, &club.cai, member(&club, "Ana").await)
        .await;
    assert_eq!(names(server, ana, "friends").await, ["Bo", "Cai"]);
}

#[tokio::test]
async fn strangers_who_played_together_can_ask_and_a_block_ends_all_of_it() {
    let club = club().await;
    let (server, bo) = (&club.server, &club.bo);
    let sol = server.sign_up("sol").await;
    let eve = server.sign_up("eve").await;
    server.sql(ALL_PLAYED).await;
    let played = names(server, &sol, "played").await;
    assert_eq!(played, ["ana", "bo", "cai", "eve", "mo", "nia", "op"]);
    let sols_bo = json!({ "played": id(server, &sol, "played", "bo").await });
    // It's only for the one whose list it's on.
    assert_eq!(
        server.refused(ASK, &eve, sols_bo.clone()).await,
        "not-found"
    );
    server.done(ASK, &sol, sols_bo.clone()).await;
    assert!(
        !names(server, &sol, "played")
            .await
            .contains(&"bo".to_owned())
    );
    assert_eq!(names(server, bo, "asking").await, ["sol"]);
    act(server, bo, "asking", "sol", "accept").await;

    let block = "INSERT INTO blocks (tenant, blocker, blocked, known_as)
               SELECT o.tenant, o.account, t.account, 'Someone' FROM account_methods AS o
               JOIN account_methods AS t ON t.tenant = o.tenant
               WHERE o.subject = 'bo@example.org' AND t.subject = 'eve@example.org'";
    server.sql(block).await;
    assert!(
        !names(server, &eve, "played")
            .await
            .contains(&"bo".to_owned())
    );
    // One made in a room parts friends too.
    let mut room = club.room().await;
    server.sql(ALL_PLAYED_AGAIN).await;
    act_befriend(server, bo, &club.cai).await;
    let block = json!({ "block": { "reference": 9, "about": team::person(2) } });
    room.screens[1].say(&block).await;
    room.screens[1].until("blocked").await;
    for who in [bo, &club.cai] {
        assert!(
            names(server, who, "played")
                .await
                .iter()
                .all(|name| name != "bo" && name != "cai")
        );
    }
    assert_eq!(names(server, bo, "friends").await, ["sol"]);
    assert_eq!(names(server, &club.cai, "friends").await, NOBODY);
}

const ALL_PLAYED_AGAIN: &str = "UPDATE tablemates SET played_at = now()";

async fn act_befriend(server: &Server, one: &SignedIn, other: &SignedIn) {
    let to = json!({ "played": id(server, one, "played", "cai").await });
    server.done(ASK, one, to).await;
    act(server, other, "asking", "bo", "accept").await;
    assert!(
        names(server, one, "friends")
            .await
            .contains(&"cai".to_owned())
    );
}

#[tokio::test]
async fn adults_and_minors_cant_ask_each_other_and_it_isnt_said_why() {
    let club = club().await;
    let (server, bo) = (&club.server, &club.bo);
    let (kit, ash) = (
        server.sign_up_born("kit", teen()).await,
        server.sign_up_born("ash", teen()).await,
    );
    let lone = server.sign_up_born("lone", teen()).await;
    for (who, name) in [(&kit, "Kit"), (&ash, "Ash")] {
        server.join(who, &club.link, name).await;
    }
    server.sql(ALL_PLAYED).await;
    // No minor is on anyone's list, and nor is an adult on a minor's.
    assert_eq!(
        names(server, bo, "played").await,
        ["ana", "cai", "mo", "nia", "op"]
    );
    assert_eq!(names(server, &kit, "played").await, NOBODY);

    let refused = server.refused(ASK, bo, member(&club, "Kit").await).await;
    assert_eq!(refused, "cant-befriend");
    let to_bo = member(&club, "Bo").await;
    assert_eq!(server.refused(ASK, &kit, to_bo.clone()).await, refused);
    // The same as for someone who's blocked.
    let block = "INSERT INTO blocks (tenant, blocker, blocked, known_as)
               SELECT o.tenant, o.account, t.account, 'Someone' FROM account_methods AS o
               JOIN account_methods AS t ON t.tenant = o.tenant
               WHERE o.subject = 'bo@example.org' AND t.subject = 'cai@example.org'";
    server.sql(block).await;
    assert_eq!(server.refused(ASK, &club.cai, to_bo).await, refused);

    // Two minors can if they share a space.
    server.done(ASK, &kit, member(&club, "Ash").await).await;
    act(server, &ash, "asking", "Kit", "accept").await;
    assert_eq!(names(server, &kit, "friends").await, ["Ash"]);
    assert_eq!(names(server, &lone, "played").await, NOBODY);
}

#[tokio::test]
async fn someone_can_ask_only_so_many_in_a_day_and_only_when_signed_in() {
    let club = club().await;
    let (server, ana) = (&club.server, &club.ana);
    for at in 0..20 {
        let who = server.sign_up(&format!("extra{at}")).await;
        server.join(&who, &club.link, &format!("Extra {at}")).await;
        server
            .done(ASK, ana, member(&club, &format!("Extra {at}")).await)
            .await;
    }
    let refused = server.refused(ASK, ana, member(&club, "Bo").await).await;
    assert_eq!(refused, "asked-too-many");
    let me = member(&club, "Ana").await;
    assert_eq!(server.refused(ASK, ana, me).await, "not-found");
    let outsider = server.sign_up("sol").await;
    let bo = member(&club, "Bo").await;
    assert_eq!(server.refused(ASK, &outsider, bo).await, "not-found");
    let (status, _) = server
        .stranger(Method::GET, "/api/friends", Value::Null)
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
