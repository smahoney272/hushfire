//! Bans from spaces and groups, and appeals against what their moderators did (ADR 0057), over the server's own
//! routes: who can ban whom, what a ban stops, and who hears each appeal.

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
use club::{Club, NONE, club};
use serde_json::{Value, json};
use spaces::id_of;
use team::{SignedIn, born};

const WHY: &str = "You kept shouting at people.";

impl Club {
    /// Which member someone is, as Ana sees them.
    async fn member(&self, name: &str) -> String {
        id_of(&self.server.space(&self.ana, &self.space).await, name)
    }

    fn bans(&self) -> String {
        format!("/api/spaces/{}/bans", self.space)
    }

    async fn banning(&self, name: &str) -> Value {
        json!({ "member": self.member(name).await, "rule": "abuse", "reason": WHY })
    }

    /// Mo bans someone from the space, and this is the ban.
    async fn ban(&self, name: &str) -> String {
        let body = self.banning(name).await;
        self.server.done(&self.bans(), &self.mo, body).await;
        let view = self.server.space(&self.mo, &self.space).await;
        view["bans"][0]["action"].as_str().unwrap().to_owned()
    }

    async fn appeal(&self, action: &str) -> Value {
        let path = format!("/api/actions/{action}/appeal");
        let words = json!({ "words": "It wasn't me." });
        let (status, told) = self.server.stranger(Method::POST, &path, words).await;
        assert_eq!(status, StatusCode::CREATED, "{told}");
        told
    }

    async fn told(&self, action: &str) -> Value {
        let path = format!("/api/actions/{action}");
        self.server
            .stranger(Method::GET, &path, Value::Null)
            .await
            .1
    }

    /// The appeals waiting in the space, as someone who moderates it sees them.
    async fn appeals(&self, who: &SignedIn) -> Value {
        let path = format!("/api/spaces/{}/moderation", self.space);
        self.server.get(&path, who).await.1["appeals"].clone()
    }

    async fn team_appeals(&self) -> Value {
        self.server.get("/api/moderation", &self.op).await.1["appeals"].clone()
    }

    async fn sees(&self, who: &SignedIn) -> (StatusCode, Value) {
        let path = format!("/api/spaces/{}", self.space);
        self.server.get(&path, who).await
    }
}

fn decide(action: &str) -> String {
    format!("/api/moderation/appeals/{action}")
}

fn says(overturn: bool) -> Value {
    json!({ "overturn": overturn, "reason": "We looked again." })
}

#[tokio::test]
async fn a_ban_keeps_someone_out_of_the_space_its_groups_and_its_rooms_until_it_ends() {
    let club = club().await;
    let group = club.group().await;
    let mut room = club.room().await;
    let private = club.server.open("Nia").await;
    let ban = club.ban("Cai").await;

    // They're out of the room at once, and told why.
    let told = room.screens[2].ends().await;
    assert!(told.to_string().contains(WHY), "{told}");
    let (status, no) = club.sees(&club.cai).await;
    assert_eq!(
        (status, &no["reason"]),
        (StatusCode::FORBIDDEN, &json!("banned-here"))
    );
    let (_, no) = club
        .server
        .get(&format!("/api/groups/{group}"), &club.cai)
        .await;
    assert_eq!(no["reason"], "banned-here");
    let body = json!({ "name": "Cai" });
    assert_eq!(
        club.server.refused(&club.link, &club.cai, body).await,
        "banned-here"
    );
    let body = json!({ "who": { "name": "Cai" }, "born": born() });
    let people = format!("/api/rooms/{}/people", room.id);
    let (status, _) = club.server.post(&people, &club.cai, body.clone()).await;
    assert!(!status.is_success());
    // It's only from the space.
    let elsewhere = format!("/api/rooms/{}/people", private.room);
    let (status, _) = club.server.post(&elsewhere, &club.cai, body).await;
    assert_eq!(status, StatusCode::CREATED);

    // The members don't see them there, or that they're banned. Its moderators do.
    let bos = club.server.space(&club.bo, &club.space).await;
    assert!(!bos.to_string().contains("Cai"), "{bos}");
    assert_eq!(bos["bans"], Value::Null);
    let mos = club.server.space(&club.mo, &club.space).await;
    let shown = &mos["bans"][0];
    assert_eq!(
        (&shown["name"], &shown["reason"]),
        (&json!("Cai"), &json!(WHY))
    );
    let (_, told) = club.server.get("/api/account/actions", &club.cai).await;
    assert_eq!(
        told[0]["place"],
        json!({ "name": "Night Owls", "group": false })
    );

    let lift = format!("/api/moderation/actions/{ban}/lift");
    let why = json!({ "reason": "They said sorry." });
    assert_eq!(
        club.server.refused(&lift, &club.bo, why.clone()).await,
        "not-found"
    );
    club.server.done(&lift, &club.ana, why).await;
    let back = club.server.space(&club.cai, &club.space).await;
    id_of(&back, "Cai");
    let (status, _) = club
        .server
        .get(&format!("/api/groups/{group}"), &club.cai)
        .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn only_its_moderators_ban_and_never_each_other() {
    let club = club().await;
    let of_cai = club.banning("Cai").await;
    for who in [&club.nia, &club.bo, &club.op] {
        assert_eq!(
            club.server.refused(&club.bans(), who, of_cai.clone()).await,
            "not-found"
        );
    }
    for name in ["Ana", "Mo"] {
        let body = club.banning(name).await;
        assert_eq!(
            club.server.refused(&club.bans(), &club.mo, body).await,
            "not-allowed"
        );
    }
    let mut body = of_cai.clone();
    body["reason"] = json!(" ");
    assert_eq!(
        club.server.refused(&club.bans(), &club.mo, body).await,
        "no-reason"
    );
    let mut body = of_cai.clone();
    body["days"] = json!(0);
    assert_eq!(
        club.server.refused(&club.bans(), &club.mo, body).await,
        "not-offered"
    );
    let mut body = of_cai;
    body["member"] = json!("00000000-0000-4000-8000-000000000000");
    assert_eq!(
        club.server.refused(&club.bans(), &club.mo, body).await,
        "not-found"
    );

    // A Narrator can be banned, and is one again afterwards.
    let mut body = club.banning("Nia").await;
    body["days"] = json!(7);
    club.server.done(&club.bans(), &club.mo, body).await;
    assert_eq!(club.sees(&club.nia).await.1["reason"], "banned-here");
    club.server
        .sql(
            "UPDATE moderation_actions SET given_at = given_at - interval '8 days', \
              ends_at = ends_at - interval '8 days'",
        )
        .await;
    let nias = club.server.space(&club.nia, &club.space).await;
    assert_eq!(nias["runs_games"], true);
    let mos = club.server.space(&club.mo, &club.space).await;
    assert_eq!(mos["bans"], json!([]));
}

#[tokio::test]
async fn a_group_bans_from_itself_alone_and_only_who_is_in_it() {
    let club = club().await;
    let group = club.group().await;
    let bans = format!("/api/groups/{group}/bans");
    let body = club.banning("Cai").await;
    club.server.done(&bans, &club.mo, body).await;
    let (_, no) = club
        .server
        .get(&format!("/api/groups/{group}"), &club.cai)
        .await;
    assert_eq!(no["reason"], "banned-here");
    let join = format!("/api/groups/{group}/join");
    assert_eq!(
        club.server.refused(&join, &club.cai, json!({})).await,
        "banned-here"
    );
    assert_eq!(club.sees(&club.cai).await.0, StatusCode::OK);
    // Mo looks after the group and isn't in it.
    let body = club.banning("Bo").await;
    let leave = format!("/api/groups/{group}/leave");
    club.server.done(&leave, &club.bo, json!({})).await;
    assert_eq!(
        club.server.refused(&bans, &club.mo, body).await,
        "not-found"
    );
}

#[tokio::test]
async fn a_ban_in_a_case_is_from_the_place_and_shows_in_its_history() {
    let club = club().await;
    let direct = club.ban("Cai").await;
    let lift = format!("/api/moderation/actions/{direct}/lift");
    club.server
        .done(&lift, &club.mo, json!({ "reason": "Sorry." }))
        .await;
    let id = club.room().await.report("abuse").await;
    let case = club.server.claim(&club.mo, &id).await;
    let more = json!({ "days": 7 });
    club.server.act(&club.mo, &case, "ban", more).await;
    let (_, view) = club.case(&club.mo, &id).await;
    // The one with no report too.
    let past = view["history"].as_array().unwrap().iter();
    let kinds: Vec<_> = past.map(|past| (&past["kind"], &past["place"])).collect();
    let ban = (&json!("ban"), &json!("Night Owls"));
    assert_eq!(kinds, [ban, ban]);
    assert_eq!(club.sees(&club.cai).await.1["reason"], "banned-here");
    // Their account isn't banned.
    let (_, account) = club.server.get("/api/account", &club.cai).await;
    assert_eq!(account["banned"], false);
}

#[tokio::test]
async fn another_moderator_hears_an_appeal_then_the_operator_hears_a_second() {
    let club = club().await;
    let ban = club.ban("Cai").await;
    assert_eq!(club.told(&ban).await["can_appeal"], true);
    let told = club.appeal(&ban).await;
    assert_eq!(told["appeals"][0]["in_place"], true);
    assert_eq!(told["can_appeal"], false);
    assert_eq!(club.team_appeals().await, json!([]));
    let view = club.server.space(&club.ana, &club.space).await;
    assert_eq!(view["reports"], 1);

    // Not whoever gave it, or anyone who doesn't moderate it, or the team.
    assert_eq!(club.appeals(&club.mo).await[0]["someone_else"], true);
    assert_eq!(club.appeals(&club.ana).await[0]["someone_else"], false);
    for (who, why) in [
        (&club.mo, "someone-else"),
        (&club.bo, "not-allowed"),
        (&club.cai, "not-allowed"),
    ] {
        let refused = club.server.refused(&decide(&ban), who, says(true)).await;
        assert_eq!(refused, why);
    }
    club.server
        .done(&decide(&ban), &club.ana, says(false))
        .await;

    let told = club.told(&ban).await;
    assert_eq!(told["appeals"][0]["decision"]["overturned"], false);
    assert_eq!(told["appeals"][0]["decision"]["same_person"], false);
    assert_eq!(told["can_appeal"], true);
    club.appeal(&ban).await;
    // It's the instance's now.
    assert_eq!(club.appeals(&club.ana).await, json!([]));
    assert_eq!(club.team_appeals().await[0]["someone_else"], false);
    assert_eq!(
        club.server
            .refused(&decide(&ban), &club.ana, says(false))
            .await,
        "not-allowed"
    );
    club.server.done(&decide(&ban), &club.op, says(true)).await;
    assert_eq!(club.sees(&club.cai).await.0, StatusCode::OK);
    let told = club.told(&ban).await;
    assert_eq!(told["appeals"].as_array().unwrap().len(), 2);
    assert_eq!(told["can_appeal"], false);
    let path = format!("/api/actions/{ban}/appeal");
    let words = json!({ "words": "Again." });
    let (_, no) = club.server.stranger(Method::POST, &path, words).await;
    assert_eq!(no["reason"], "already-appealed");

    // Each decision is in the log of whoever made it.
    let levels: Vec<String> = sqlx::query_scalar(
        "SELECT level FROM audit_log WHERE action = 'appeal-decided' ORDER BY entry",
    )
    .fetch_all(&club.server.owner)
    .await
    .unwrap();
    assert_eq!(levels, ["space", "instance"]);
    // Both are in what Cai can download.
    let (_, data) = club.server.get("/api/account/data", &club.cai).await;
    assert_eq!(data["actions"][0]["appeals"][1]["outcome"], "overturned");
}

#[tokio::test]
async fn a_warning_or_a_groups_ban_is_appealed_once() {
    let club = club().await;
    let id = club.room().await.report("abuse").await;
    let case = club.server.claim(&club.mo, &id).await;
    // Even one that counts only in the room is the space's to look at again.
    for kind in ["warning", "remove-from-game"] {
        let action = club.server.act(&club.mo, &case, kind, json!({})).await;
        assert_eq!(club.appeal(&action).await["appeals"][0]["in_place"], true);
        club.server
            .done(&decide(&action), &club.ana, says(false))
            .await;
        assert_eq!(club.told(&action).await["can_appeal"], false, "{kind}");
    }
    let group = club.group().await;
    let body = club.banning("Bo").await;
    let bans = format!("/api/groups/{group}/bans");
    club.server.done(&bans, &club.mo, body).await;
    let path = format!("/api/groups/{group}");
    let (_, view) = club.server.get(&path, &club.mo).await;
    let ban = view["bans"][0]["action"].as_str().unwrap().to_owned();
    assert_eq!(club.appeal(&ban).await["appeals"][0]["in_place"], true);
    club.server
        .done(&decide(&ban), &club.ana, says(false))
        .await;
    assert_eq!(club.told(&ban).await["can_appeal"], false);
}

#[tokio::test]
async fn an_appeal_nobody_there_could_hear_goes_to_the_instance() {
    let club = club().await;
    // Ana gave it, so only Mo could, until Mo stops moderating.
    let body = club.banning("Cai").await;
    club.server.done(&club.bans(), &club.ana, body).await;
    let view = club.server.space(&club.ana, &club.space).await;
    let first = view["bans"][0]["action"].as_str().unwrap().to_owned();
    club.appeal(&first).await;
    assert_eq!(club.sweep().await, 0);
    club.role("Mo", "moderator", false).await;
    assert_eq!(club.sweep().await, 1);
    assert_eq!(club.appeals(&club.ana).await, json!([]));
    assert_eq!(club.team_appeals().await.as_array().unwrap().len(), 1);
    club.server
        .done(&decide(&first), &club.op, says(false))
        .await;
    // The instance has decided, so there's nobody left to ask.
    assert_eq!(club.told(&first).await["can_appeal"], false);

    // With nobody else from the start, it goes there at once.
    let body = club.banning("Bo").await;
    club.server.done(&club.bans(), &club.ana, body).await;
    let view = club.server.space(&club.ana, &club.space).await;
    let second = view["bans"][0]["action"].as_str().unwrap().to_owned();
    assert_eq!(club.appeal(&second).await["appeals"][0]["in_place"], false);
}

#[tokio::test]
async fn an_appeal_left_too_long_or_whose_place_is_gone_moves_up() {
    let club = club().await;
    let ban = club.ban("Cai").await;
    club.appeal(&ban).await;
    club.server
        .sql("UPDATE appeals SET made_at = made_at - interval '13 days'")
        .await;
    assert_eq!(club.sweep().await, 0);
    club.server
        .sql("UPDATE appeals SET made_at = made_at - interval '2 days'")
        .await;
    assert_eq!(club.sweep().await, 1);
    assert_eq!(club.team_appeals().await.as_array().unwrap().len(), 1);
    assert!(club.server.log().await.contains(&"appeal-moved".to_owned()));

    let other = club.ban("Bo").await;
    club.appeal(&other).await;
    club.server
        .change(&club.ana, &club.space, "delete", json!({}))
        .await;
    assert_eq!(club.team_appeals().await.as_array().unwrap().len(), 2);
    assert_eq!(club.told(&other).await["place"]["name"], Value::Null);
}

#[tokio::test]
async fn whoever_heard_the_first_appeal_leaves_the_second_to_someone_else() {
    let club = club().await;
    // Ana hears the first for the space, and is in the instance's team too.
    club.server
        .sql(
            "INSERT INTO instance_team (tenant, account, role) \
              SELECT tenant, account, 'operator' FROM scope_roles WHERE role = 'owner'",
        )
        .await;
    let ban = club.ban("Cai").await;
    club.appeal(&ban).await;
    club.server
        .done(&decide(&ban), &club.ana, says(false))
        .await;
    club.appeal(&ban).await;
    assert_eq!(
        club.server
            .refused(&decide(&ban), &club.ana, says(false))
            .await,
        "someone-else"
    );
    club.server.done(&decide(&ban), &club.op, says(false)).await;
    assert_eq!(club.queue(&club.mo).await.unwrap(), NONE);
}
