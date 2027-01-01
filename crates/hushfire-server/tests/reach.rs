//! Who can reach someone, and who sees what they do (ADR 0136). That they're in a game is tested where one is played, in
//! `kudos.rs`.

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
use spaces::id_of;
use team::{Server, SignedIn};

const REACH: &str = "/api/account/reach";
const ASK: &str = "/api/friends/ask";
const MESSAGES: &str = "/api/messages";

async fn get(server: &Server, path: &str, who: &SignedIn) -> Value {
    let (status, body) = server.get(path, who).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

/// Someone chooses these, and what it usually is for the rest.
async fn chooses(server: &Server, who: &SignedIn, choice: Value) {
    let mut all = json!({
        "messages": "everyone", "requests": "everyone", "status": "friends", "friends": "nobody",
    });
    for (key, value) in choice.as_object().unwrap() {
        all[key] = value.clone();
    }
    server.done(REACH, who, all).await;
}

async fn member(club: &Club, name: &str) -> Value {
    let view = club.server.space(&club.ana, &club.space).await;
    json!({ "member": { "space": club.space, "member": id_of(&view, name) } })
}

/// Makes friends of two people in the club, each with their name there.
async fn befriend(club: &Club, one: (&SignedIn, &str), other: (&SignedIn, &str)) {
    let server = &club.server;
    server.done(ASK, one.0, member(club, other.1).await).await;
    server.done(ASK, other.0, member(club, one.1).await).await;
}

/// The friends someone has in common with one of theirs, as their list says.
async fn in_common(server: &Server, who: &SignedIn, friend: &str) -> Value {
    let page = get(server, "/api/friends", who).await;
    let all = page["friends"].as_array().unwrap();
    all.iter().find(|one| one["name"] == friend).unwrap()["in_common"].clone()
}

/// Everyone with an account has just played with everyone else.
const ALL_PLAYED: &str = "INSERT INTO tablemates (tenant, account, mate, known_as)
    SELECT a.tenant, a.account, b.account, split_part(b.subject, '@', 1) FROM account_methods AS a
    JOIN account_methods AS b ON b.tenant = a.tenant AND b.account <> a.account
    WHERE a.kind = 'email' AND b.kind = 'email'";

#[tokio::test]
async fn what_someone_chose_is_theirs_and_has_to_make_sense() {
    let club = club().await;
    let (server, ana) = (&club.server, &club.ana);
    let usual = json!({
        "messages": "everyone", "requests": "everyone", "status": "friends", "friends": "nobody",
    });
    assert_eq!(get(server, REACH, ana).await, usual);
    chooses(
        server,
        ana,
        json!({ "messages": "friends", "requests": "nobody" }),
    )
    .await;
    chooses(
        server,
        ana,
        json!({ "messages": "nobody", "status": "members" }),
    )
    .await;
    let now = get(server, REACH, ana).await;
    assert_eq!(now["messages"], "nobody");
    assert_eq!(now["requests"], "everyone");
    assert_eq!(now["status"], "members");
    assert_eq!(get(server, REACH, &club.bo).await, usual);
    // Nobody can show what they do to everyone, or be asked only by friends.
    for wrong in [
        json!({ "status": "everyone" }),
        json!({ "requests": "friends" }),
    ] {
        let mut all = usual.clone();
        for (key, value) in wrong.as_object().unwrap() {
            all[key] = value.clone();
        }
        let (status, _) = server.post(REACH, ana, all).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let (status, _) = server.stranger(Method::GET, REACH, Value::Null).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn whoever_chose_not_to_be_written_to_isnt_and_doesnt_write_either() {
    let club = club().await;
    let (server, ana, bo) = (&club.server, &club.ana, &club.bo);
    let to_bo = member(&club, "Bo").await;
    let opened = server.done(MESSAGES, ana, to_bo.clone()).await;
    let send = format!("{MESSAGES}/{}/send", opened["id"].as_str().unwrap());
    let words = json!({ "words": "Hello" });
    server.done(&send, ana, words.clone()).await;

    // It goes for conversations there are already, and says what a block would.
    chooses(server, bo, json!({ "messages": "friends" })).await;
    assert_eq!(
        server.refused(&send, ana, words.clone()).await,
        "cant-message"
    );
    assert_eq!(server.refused(&send, bo, words.clone()).await, "you-chose");
    // Someone else in the space can't begin one.
    assert_eq!(
        server.refused(MESSAGES, &club.cai, to_bo).await,
        "cant-message"
    );
    let page = get(server, "/api/friends", bo).await;
    assert_eq!(page["writes_to_friends"], true);

    befriend(&club, (ana, "Ana"), (bo, "Bo")).await;
    server.done(&send, ana, words.clone()).await;
    server.done(&send, bo, words.clone()).await;
    chooses(server, bo, json!({ "messages": "nobody" })).await;
    assert_eq!(server.refused(&send, ana, words).await, "cant-message");
    let page = get(server, "/api/friends", bo).await;
    assert_eq!(page["writes_to_friends"], false);
}

#[tokio::test]
async fn whoever_chose_not_to_be_asked_isnt_and_can_still_ask() {
    let club = club().await;
    let (server, ana, bo) = (&club.server, &club.ana, &club.bo);
    let sol = server.sign_up("sol").await;
    server.sql(ALL_PLAYED).await;
    let played = async |who| {
        let page = get(server, "/api/friends", who).await;
        let all = page["played"].as_array().unwrap().clone();
        all.iter().any(|one| one["name"] == "bo")
    };
    assert!(played(&sol).await);
    // Only those who share a space with Bo can ask now, and the rest aren't offered it.
    chooses(server, bo, json!({ "requests": "members" })).await;
    assert!(!played(&sol).await);
    assert!(played(ana).await);
    chooses(server, bo, json!({ "requests": "nobody" })).await;
    assert!(!played(ana).await);
    let to_bo = member(&club, "Bo").await;
    assert_eq!(
        server.refused(ASK, ana, to_bo.clone()).await,
        "cant-befriend"
    );
    // Someone Bo asks can say yes, by asking back too.
    server.done(ASK, bo, member(&club, "Ana").await).await;
    server.done(ASK, ana, to_bo).await;
    let page = get(server, "/api/friends", ana).await;
    assert_eq!(page["friends"][0]["name"], "Bo");
}

#[tokio::test]
async fn friends_in_common_show_only_if_both_of_the_others_show_them() {
    let club = club().await;
    let (server, ana, bo, cai) = (&club.server, &club.ana, &club.bo, &club.cai);
    befriend(&club, (ana, "Ana"), (bo, "Bo")).await;
    befriend(&club, (ana, "Ana"), (cai, "Cai")).await;
    befriend(&club, (bo, "Bo"), (cai, "Cai")).await;
    assert_eq!(in_common(server, ana, "Bo").await, json!([]));
    // That Bo and Cai are friends is for both of them to show.
    chooses(server, bo, json!({ "friends": "friends" })).await;
    assert_eq!(in_common(server, ana, "Bo").await, json!([]));
    chooses(server, cai, json!({ "friends": "friends" })).await;
    assert_eq!(in_common(server, ana, "Bo").await, json!(["Cai"]));
    assert_eq!(in_common(server, ana, "Cai").await, json!(["Bo"]));
    // Ana still shows nobody hers.
    assert_eq!(in_common(server, bo, "Cai").await, json!([]));

    // Mo shares the space with Bo, and is friends with Cai.
    let mo = &club.mo;
    befriend(&club, (mo, "Mo"), (cai, "Cai")).await;
    let view = server.space(ana, &club.space).await;
    let bos = format!(
        "/api/spaces/{}/members/{}/doing",
        club.space,
        id_of(&view, "Bo")
    );
    let nothing = json!({ "in_game": false, "in_common": [] });
    assert_eq!(get(server, &bos, mo).await, nothing);
    chooses(server, bo, json!({ "friends": "members" })).await;
    let common = json!({ "in_game": false, "in_common": ["Cai"] });
    assert_eq!(get(server, &bos, mo).await, common);
    // Nobody outside the space can look, and nor can anyone see it across a block.
    let sol = server.sign_up("sol").await;
    let (status, _) = server.get(&bos, &sol).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    server
        .sql(
            "INSERT INTO blocks (tenant, blocker, blocked, known_as)
             SELECT o.tenant, o.account, t.account, 'Someone' FROM account_methods AS o
             JOIN account_methods AS t ON t.tenant = o.tenant
             WHERE o.subject = 'bo@example.org' AND t.subject = 'mo@example.org'",
        )
        .await;
    assert_eq!(get(server, &bos, mo).await, nothing);
}
