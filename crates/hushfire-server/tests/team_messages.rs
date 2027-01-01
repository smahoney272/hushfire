//! What a space's moderators write to a member as moderators (ADR 0141): who reads it, and who's told which of them it was.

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

use axum::http::StatusCode;
use serde_json::{Value, json};

use club::{Club, club};
use spaces::id_of;
use team::{Server, SignedIn};

const NOTHING: [Value; 0] = [];

async fn get(server: &Server, path: &str, who: &SignedIn) -> Value {
    let (status, body) = server.get(path, who).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

fn list(body: &Value) -> &[Value] {
    body.as_array().unwrap()
}

fn path(club: &Club) -> String {
    format!("/api/spaces/{}/team-messages", club.space)
}

/// Whom to write to, as a member of the club's space.
async fn member(club: &Club, name: &str) -> Value {
    let view = club.server.space(&club.ana, &club.space).await;
    json!({ "member": id_of(&view, name) })
}

/// A moderator opens the thread with a member, and this is where it is.
async fn open(club: &Club, who: &SignedIn, name: &str) -> String {
    let to = member(club, name).await;
    let opened = club.server.done(&path(club), who, to).await;
    format!("/api/team-messages/{}", opened["id"].as_str().unwrap())
}

async fn says(server: &Server, who: &SignedIn, at: &str, words: &str) {
    let body = json!({ "words": words });
    server.done(&format!("{at}/send"), who, body).await;
}

async fn cant_say(server: &Server, who: &SignedIn, at: &str, words: &str) -> String {
    let body = json!({ "words": words });
    server.refused(&format!("{at}/send"), who, body).await
}

/// What someone reads in a thread: whether it's from the moderators, theirs, by whom, and what it says.
async fn reads(server: &Server, who: &SignedIn, at: &str) -> Vec<Value> {
    let view = get(server, at, who).await;
    let one = |one: &Value| json!([one["from_team"], one["mine"], one["by"], one["words"]]);
    list(&view["messages"]).iter().map(one).collect()
}

async fn news(server: &Server, who: &SignedIn) -> Vec<Value> {
    let all = get(server, "/api/news", who).await;
    let one = |one: &Value| json!([one["kind"], one["title"]]);
    list(&all).iter().map(one).collect()
}

async fn has_read(server: &Server, who: &SignedIn, at: &str) {
    let view = get(server, at, who).await;
    let last = list(&view["messages"]).last().unwrap()["id"].clone();
    server
        .done(&format!("{at}/read"), who, json!({ "to": last }))
        .await;
}

#[tokio::test]
async fn a_member_hears_from_the_moderators_and_isnt_told_which() {
    let club = club().await;
    let (server, mo, bo) = (&club.server, &club.mo, &club.bo);
    let at = open(&club, mo, "Bo").await;
    // Nothing is there for the member until something's said.
    assert_eq!(server.get(&at, bo).await.0, StatusCode::NOT_FOUND);
    assert_eq!(list(&get(server, "/api/messages", bo).await), NOTHING);
    says(server, mo, &at, "Please keep it kind.").await;

    assert_eq!(
        news(server, bo).await,
        [json!(["team-wrote", "Night Owls"])]
    );
    let all = get(server, "/api/messages", bo).await;
    assert_eq!(all[0]["name"], "Night Owls");
    assert_eq!(all[0]["team"], true);
    assert_eq!(all[0]["unread"], true);
    assert_eq!(
        reads(server, bo, &at).await,
        [json!([true, false, null, "Please keep it kind."])]
    );
    // Nothing the member is sent names whoever wrote.
    let view = get(server, &at, bo).await;
    assert!(!view.to_string().contains("Mo"), "{view}");
    has_read(server, bo, &at).await;
    assert_eq!(news(server, bo).await, NOTHING);

    // The other moderators see who did, and what the member answers.
    says(server, bo, &at, "Sorry, I will.").await;
    assert_eq!(open(&club, &club.ana, "Bo").await, at);
    assert_eq!(
        reads(server, &club.ana, &at).await,
        [
            json!([true, false, "Mo", "Please keep it kind."]),
            json!([false, false, null, "Sorry, I will."])
        ]
    );
    let threads = get(server, &path(&club), &club.ana).await;
    assert_eq!(threads[0]["member"], "Bo");
    assert_eq!(threads[0]["unread"], true);
    // Whoever wrote is told, until one of them has read it.
    assert_eq!(news(server, mo).await, [json!(["team-answered", "Bo"])]);
    assert_eq!(news(server, &club.ana).await, NOTHING);
    has_read(server, &club.ana, &at).await;
    assert_eq!(news(server, mo).await, NOTHING);
    // That it was written is in the log, once for each, and what the member wrote isn't.
    let logged = server.log().await;
    let written = logged.iter().filter(|action| *action == "member-written");
    assert_eq!(written.count(), 1);
}

#[tokio::test]
async fn nobody_else_reads_it_or_hears_that_its_there() {
    let club = club().await;
    let (server, mo) = (&club.server, &club.mo);
    let at = open(&club, mo, "Bo").await;
    says(server, mo, &at, "Hello").await;
    let message = get(server, &at, mo).await["messages"][0]["id"].clone();
    let of = format!("{at}/of/{}", message.as_str().unwrap());
    for who in [&club.cai, &club.nia, &club.op] {
        assert_eq!(server.get(&at, who).await.0, StatusCode::NOT_FOUND);
        assert_eq!(server.get(&path(&club), who).await.0, StatusCode::NOT_FOUND);
        assert_eq!(cant_say(server, who, &at, "Hello").await, "not-found");
        let to = member(&club, "Bo").await;
        assert_eq!(server.refused(&path(&club), who, to).await, "not-found");
        let read = json!({ "to": message });
        assert_eq!(
            server.refused(&format!("{at}/read"), who, read).await,
            "not-found"
        );
        assert_eq!(
            server
                .refused(&format!("{of}/take-back"), who, json!({}))
                .await,
            "not-found"
        );
    }
    // The member can't open one, and only whoever wrote something takes it back.
    let to = member(&club, "Cai").await;
    assert_eq!(
        server.refused(&path(&club), &club.bo, to).await,
        "not-found"
    );
    for who in [&club.bo, &club.ana] {
        let path = format!("{of}/take-back");
        assert_eq!(server.refused(&path, who, json!({})).await, "not-found");
    }
    server.done(&format!("{of}/take-back"), mo, json!({})).await;
    assert_eq!(
        reads(server, &club.bo, &at).await,
        [json!([true, false, null, null])]
    );
    assert_eq!(news(server, &club.bo).await, NOTHING);
}

#[tokio::test]
async fn moderators_cant_be_written_to_and_one_who_stops_reads_no_more() {
    let club = club().await;
    let (server, mo) = (&club.server, &club.mo);
    for name in ["Ana", "Mo"] {
        let to = member(&club, name).await;
        assert_eq!(server.refused(&path(&club), mo, to).await, "cant-message");
    }
    let at = open(&club, mo, "Bo").await;
    says(server, mo, &at, "Hello").await;
    says(server, &club.bo, &at, "Hello yourself").await;
    assert_eq!(news(server, mo).await, [json!(["team-answered", "Bo"])]);
    let role =
        json!({ "member": member(&club, "Mo").await["member"], "role": "moderator", "has": false });
    server
        .done(
            &format!("/api/spaces/{}/roles", club.space),
            &club.ana,
            role,
        )
        .await;
    assert_eq!(server.get(&at, mo).await.0, StatusCode::NOT_FOUND);
    assert_eq!(news(server, mo).await, NOTHING);
    assert_eq!(cant_say(server, mo, &at, "One more").await, "not-found");
}

#[tokio::test]
async fn what_the_member_chose_doesnt_stop_them_and_leaving_does() {
    let club = club().await;
    let (server, mo, bo) = (&club.server, &club.mo, &club.bo);
    let at = open(&club, mo, "Bo").await;
    says(server, mo, &at, "Hello").await;
    // Someone the member blocked can't write to them. Another of the moderators still can.
    let direct =
        json!({ "member": { "space": club.space, "member": member(&club, "Mo").await["member"] } });
    let own = server.done("/api/messages", bo, direct).await;
    let own = format!("/api/messages/{}/block", own["id"].as_str().unwrap());
    server.done(&own, bo, json!({})).await;
    assert_eq!(cant_say(server, mo, &at, "Hello?").await, "cant-message");
    says(server, &club.ana, &at, "Are you there?").await;

    let leave = format!("/api/spaces/{}/leave", club.space);
    server.done(&leave, bo, json!({})).await;
    assert_eq!(
        cant_say(server, &club.ana, &at, "Hello?").await,
        "cant-message"
    );
    assert_eq!(cant_say(server, bo, &at, "Hello?").await, "cant-message");
    // Both can still read it.
    assert_eq!(reads(server, bo, &at).await.len(), 2);
    let threads = get(server, &path(&club), &club.ana).await;
    assert_eq!(threads[0]["member"], Value::Null);
}

#[tokio::test]
async fn a_member_can_report_one_to_the_instances_team() {
    let club = club().await;
    let (server, mo, bo) = (&club.server, &club.mo, &club.bo);
    let at = open(&club, mo, "Bo").await;
    says(server, mo, &at, "You tapioca").await;
    let said = get(server, &at, bo).await["messages"][0]["id"].clone();
    let path = format!("{at}/of/{}/report", said.as_str().unwrap());
    let given = json!({ "category": "abuse", "words": "" });
    assert_eq!(server.refused(&path, mo, given.clone()).await, "not-here");
    server.done(&path, bo, given).await;
    let (queue, _) = club.instance().await;
    let [id] = &queue[..] else {
        panic!("one case: {queue:?}")
    };
    server.claim(&club.op, id).await;
    let (_, case) = club.case(&club.op, id).await;
    let direct = &case["reports"][0]["evidence"]["direct"];
    assert_eq!(direct["reported"], "Mo");
    assert_eq!(direct["reporter"], "Bo");
    assert_eq!(direct["for_space"], "Night Owls");
    assert_eq!(direct["messages"][0]["words"], "You tapioca");
    // The space's own moderators aren't sent it.
    assert_eq!(club.queue(mo).await.unwrap(), club::NONE);

    // Each of them has what they wrote in their own download.
    let data = get(server, "/api/account/data", mo).await;
    assert_eq!(data["team_messages"][0]["words"], "You tapioca");
    assert_eq!(data["team_messages"][0]["as_moderator"], true);
}
