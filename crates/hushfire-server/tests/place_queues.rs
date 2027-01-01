//! Reports from rooms in spaces and groups (ADR 0056), over the server's own routes: whose queue each goes
//! to, who can see and handle it, what they can do, and when it moves up.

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
use club::{NONE, club, ids};
use serde_json::{Value, json};
use spaces::id_of;
use team::{born, person};

#[tokio::test]
async fn a_report_goes_to_the_space_and_only_its_moderators_see_it() {
    let club = club().await;
    let mut room = club.room().await;
    let id = room.report("abuse").await;
    assert_eq!(club.queue(&club.mo).await.unwrap(), from_ref(&id));
    assert_eq!(club.queue(&club.ana).await.unwrap(), from_ref(&id));
    // Narrators and members aren't told there's a queue.
    for who in [&club.nia, &club.bo, &club.cai] {
        assert_eq!(club.queue(who).await, None);
        assert_eq!(club.case(who, &id).await.0, StatusCode::NOT_FOUND);
        assert_eq!(
            club.server.space(who, &club.space).await["reports"],
            Value::Null
        );
    }
    let view = club.server.space(&club.mo, &club.space).await;
    assert_eq!(view["reports"], 1);
    // The instance's team can see where it is, and it isn't in their own queue.
    assert_eq!(club.instance().await, (vec![], vec![id.clone()]));

    let case = club.server.claim(&club.mo, &id).await;
    let (_, view) = club.case(&club.mo, &id).await;
    let place = json!({ "id": club.space, "name": "Night Owls", "group": false });
    assert_eq!(
        (&view["acting_for"], &view["row"]["place"]),
        (&place, &place)
    );
    // Nothing that counts across the instance, or that only operators know.
    assert_eq!(
        view["measures"],
        json!([
            "note",
            "warning",
            "mute-chat",
            "remove-from-game",
            "lock-room",
            "ban"
        ])
    );
    assert_eq!(view["referrals"], Value::Null);
    let act = format!("{case}/actions");
    let rename = json!({ "kind": "force-rename", "reason": "Go." });
    assert_eq!(
        club.server.refused(&act, &club.mo, rename).await,
        "not-offered"
    );

    let warned = club.server.act(&club.mo, &case, "warning", json!({})).await;
    let (_, told) = club.server.get("/api/account/actions", &club.cai).await;
    assert_eq!(told[0]["action"], *warned);
    assert_eq!(
        told[0]["place"],
        json!({ "name": "Night Owls", "group": false })
    );
    club.server
        .done(
            &format!("{case}/close"),
            &club.mo,
            json!({ "reason": "Done." }),
        )
        .await;
    assert_eq!(club.queue(&club.mo).await.unwrap(), NONE);
    let scopes: Vec<(String, Option<String>)> =
        sqlx::query_as("SELECT DISTINCT level, scope FROM audit_log WHERE report IS NOT NULL")
            .fetch_all(&club.server.owner)
            .await
            .unwrap();
    assert_eq!(scopes, [("space".to_owned(), Some(club.space.clone()))]);
}

#[tokio::test]
async fn an_urgent_report_goes_straight_to_the_instance_and_takes_its_case_along() {
    let club = club().await;
    let mut room = club.room().await;
    let id = room.report("abuse").await;
    let case = club.server.claim(&club.mo, &id).await;
    room.screens[0].report(person(2), "child-safety").await;
    assert_eq!(club.instance().await, (vec![id.clone()], vec![]));
    assert_eq!(club.queue(&club.mo).await.unwrap(), NONE);
    assert_eq!(club.case(&club.mo, &id).await.0, StatusCode::NOT_FOUND);
    let close = format!("{case}/close");
    let why = json!({ "reason": "Nothing here." });
    let refused = club.server.refused(&close, &club.mo, why);
    assert_eq!(refused.await, "not-found");
    // A later one joins it there, urgent or not.
    room.report("spam").await;
    let (_, view) = club.case(&club.op, &id).await;
    assert_eq!(view["row"]["reports"], 3);
    assert_eq!(view["row"]["status"], "open");
    assert_eq!(club.queue(&club.mo).await.unwrap(), NONE);
}

#[tokio::test]
async fn a_report_goes_where_someone_can_handle_it() {
    let club = club().await;
    let mut room = club.room().await;
    // About a moderator: not to the people they moderate with.
    let path = format!("/api/rooms/{}/people", room.id);
    let body = json!({ "who": { "name": "Mo" }, "born": born() });
    club.admitted(&path, &club.mo, body).await;
    let about_mo = room.screens[1].report(person(3), "abuse").await;
    assert_eq!(club.instance().await.0, [about_mo]);
    // Mo is in the room, and Ana could still handle this one. Mo isn't told it's there.
    let about_cai = room.report("abuse").await;
    assert_eq!(club.queue(&club.ana).await.unwrap(), from_ref(&about_cai));
    assert_eq!(club.queue(&club.mo).await.unwrap(), NONE);
    assert_eq!(
        club.case(&club.mo, &about_cai).await.0,
        StatusCode::NOT_FOUND
    );
    // With both of them in the room, nobody could.
    let body = json!({ "who": { "name": "Ana" }, "born": born() });
    club.admitted(&path, &club.ana, body).await;
    let about_nia = room.screens[1].report(person(0), "abuse").await;
    assert!(club.instance().await.0.contains(&about_nia));
}

#[tokio::test]
async fn a_groups_case_is_its_moderators_and_its_spaces_and_moves_up_by_level() {
    let club = club().await;
    let group = club.group().await;
    let gil = club.server.sign_up("gil").await;
    club.server.join(&gil, &club.link, "Gil").await;
    let join = format!("/api/groups/{group}/join");
    club.server.post(&join, &gil, json!({})).await;
    let view = club.server.space(&club.ana, &club.space).await;
    for (name, role) in [("Gil", "moderator"), ("Nia", "narrator")] {
        let body = json!({ "member": id_of(&view, name), "role": role, "has": true });
        let path = format!("/api/groups/{group}/roles");
        club.server.post(&path, &club.ana, body).await;
    }
    let mut room = club.room_in(json!({ "group": group })).await;
    let id = room.report("abuse").await;
    assert_eq!(club.group_queue(&gil, &group).await.unwrap(), from_ref(&id));
    // The space's moderators see it too, but Gil only moderates the group.
    assert_eq!(club.queue(&club.mo).await.unwrap(), from_ref(&id));
    assert_eq!(club.queue(&gil).await, None);
    let elsewhere = club.room().await.report("abuse").await;
    assert_eq!(club.group_queue(&gil, &group).await.unwrap(), from_ref(&id));
    assert_eq!(club.case(&gil, &elsewhere).await.0, StatusCode::NOT_FOUND);

    // Gil passes it to the space, and Mo to the instance, each with a note.
    let up = format!("/api/moderation/cases/{id}/up");
    let why = |words: &str| json!({ "reason": words });
    let refused = club.server.refused(&up, &gil, why("Too big for us."));
    assert_eq!(refused.await, "not-yours");
    club.server.claim(&gil, &id).await;
    club.server.done(&up, &gil, why("Too big for us.")).await;
    assert_eq!(club.group_queue(&gil, &group).await.unwrap(), NONE);
    assert_eq!(club.case(&gil, &id).await.0, StatusCode::NOT_FOUND);
    club.server.claim(&club.mo, &id).await;
    let (_, view) = club.case(&club.mo, &id).await;
    assert_eq!(view["history"][0]["reason"], "Too big for us.");
    club.server.done(&up, &club.mo, why("For us too.")).await;
    assert_eq!(club.case(&club.mo, &id).await.0, StatusCode::NOT_FOUND);
    assert_eq!(club.instance().await, (vec![id.clone()], vec![elsewhere]));
    // There's nowhere above the instance.
    club.server.claim(&club.op, &id).await;
    let refused = club.server.refused(&up, &club.op, why("Up."));
    assert_eq!(refused.await, "not-offered");
    let moves = club.server.log().await;
    assert_eq!(moves.iter().filter(|m| *m == "case-moved").count(), 2);
}

#[tokio::test]
async fn a_case_nobody_claims_in_time_moves_up() {
    let club = club().await;
    let mut room = club.room().await;
    let waiting = room.report("abuse").await;
    let claimed = room.screens[2].report(person(1), "abuse").await;
    club.server.claim(&club.mo, &claimed).await;
    assert_eq!(club.sweep().await, 0);
    club.server
        .sql("UPDATE reports SET created_at = created_at - interval '71 hours'")
        .await;
    assert_eq!(club.sweep().await, 0);
    club.server
        .sql("UPDATE reports SET created_at = created_at - interval '2 hours'")
        .await;
    assert_eq!(club.sweep().await, 1);
    assert_eq!(
        club.instance().await,
        (vec![waiting], vec![claimed.clone()])
    );
    // Mo stops moderating, so nobody has the other.
    club.role("Mo", "moderator", false).await;
    assert_eq!(club.sweep().await, 1);
    let (_, view) = club.case(&club.op, &claimed).await;
    assert_eq!(view["row"]["status"], "open");
    assert_eq!(view["row"]["place"], Value::Null);
}

#[tokio::test]
async fn a_case_left_by_a_former_moderator_is_anyones_to_claim() {
    let club = club().await;
    let id = club.room().await.report("abuse").await;
    club.server.claim(&club.mo, &id).await;
    club.role("Mo", "moderator", false).await;
    assert_eq!(club.sweep().await, 0);
    let (_, view) = club.case(&club.ana, &id).await;
    assert_eq!(view["row"]["status"], "open");
}

#[tokio::test]
async fn deleting_a_place_leaves_its_cases_to_whoever_is_above() {
    let club = club().await;
    let group = club.group().await;
    let view = club.server.space(&club.ana, &club.space).await;
    let body = json!({ "member": id_of(&view, "Nia"), "role": "narrator", "has": true });
    let path = format!("/api/groups/{group}/roles");
    club.server.post(&path, &club.ana, body).await;
    let id = club
        .room_in(json!({ "group": group }))
        .await
        .report("abuse")
        .await;
    let path = format!("/api/groups/{group}/delete");
    club.server.post(&path, &club.ana, json!({})).await;
    let (_, view) = club.case(&club.mo, &id).await;
    assert_eq!(view["row"]["place"]["name"], "Night Owls");
    club.server
        .change(&club.ana, &club.space, "delete", json!({}))
        .await;
    assert_eq!(club.instance().await, (vec![id], vec![]));
}

#[tokio::test]
async fn the_instances_team_can_take_a_case_over_for_good() {
    let club = club().await;
    let id = club.room().await.report("abuse").await;
    let case = club.server.claim(&club.mo, &id).await;
    club.server.act(&club.mo, &case, "note", json!({})).await;
    club.server.claim(&club.op, &id).await;
    assert_eq!(club.instance().await, (vec![id.clone()], vec![]));
    assert_eq!(club.case(&club.mo, &id).await.0, StatusCode::NOT_FOUND);
    let (_, view) = club.case(&club.op, &id).await;
    assert_eq!(view["acting_for"], Value::Null);
    assert!(view["measures"].as_array().unwrap().contains(&json!("ban")));
    // The space can't end what the instance did, though it was in its room.
    let removed = club
        .server
        .act(&club.op, &case, "remove-from-game", json!({}));
    let lift = format!("/api/moderation/actions/{}/lift", removed.await);
    let why = json!({ "reason": "A friend." });
    let refused = club.server.refused(&lift, &club.mo, why.clone()).await;
    assert_eq!(refused, "not-found");
    club.server.done(&lift, &club.op, why).await;
}

#[tokio::test]
async fn a_moderator_sees_what_was_done_in_their_space_and_nothing_from_elsewhere() {
    let club = club().await;
    // One case the instance dealt with, and one in another space.
    let mut room = club.room().await;
    let urgent = room.report("threats").await;
    let case = club.server.claim(&club.op, &urgent).await;
    club.server.act(&club.op, &case, "warning", json!({})).await;
    club.server
        .done(
            &format!("{case}/close"),
            &club.op,
            json!({ "reason": "Done." }),
        )
        .await;
    let first = club.room().await.report("abuse").await;
    let case = club.server.claim(&club.mo, &first).await;
    let warned = club.server.act(&club.mo, &case, "warning", json!({})).await;

    let second = club.room().await.report("spam").await;
    let history = |view: Value| -> Vec<String> { ids(&view["history"]) };
    let (_, mos) = club.case(&club.mo, &second).await;
    assert_eq!(mos["others"], 1);
    assert_eq!(history(mos), [warned]);
    let (_, ops) = club.case(&club.op, &second).await;
    assert_eq!(ops["others"], 2);
    // Both warnings.
    assert_eq!(history(ops).len(), 2);
}

#[tokio::test]
async fn what_a_space_did_leaves_its_history_with_a_case_it_passed_up() {
    let club = club().await;
    let first = club.room().await.report("abuse").await;
    let case = club.server.claim(&club.mo, &first).await;
    club.server.act(&club.mo, &case, "warning", json!({})).await;
    let why = json!({ "reason": "It's more than us." });
    club.server.done(&format!("{case}/up"), &club.mo, why).await;

    let second = club.room().await.report("spam").await;
    let (_, mos) = club.case(&club.mo, &second).await;
    assert_eq!(mos["others"], 0);
    assert_eq!(mos["history"], json!([]));
    // The instance has the case, so it sees the warning and the note.
    let (_, ops) = club.case(&club.op, &second).await;
    assert_eq!(ops["history"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn an_admin_can_take_over_and_a_new_moderator_cant_be_acted_on() {
    let club = club().await;
    let id = club.room().await.report("abuse").await;
    let case = club.server.claim(&club.mo, &id).await;
    club.server.claim(&club.ana, &id).await;
    let (_, view) = club.case(&club.ana, &id).await;
    assert_eq!(view["row"]["place"]["name"], "Night Owls");
    let claim = format!("{case}/claim");
    assert_eq!(
        club.server.refused(&claim, &club.mo, json!({})).await,
        "not-yours"
    );
    club.role("Cai", "moderator", true).await;
    let act = format!("{case}/actions");
    let warn = json!({ "kind": "warning", "reason": "Be kind." });
    assert_eq!(
        club.server.refused(&act, &club.ana, warn).await,
        "not-allowed"
    );
}

#[tokio::test]
async fn a_mute_in_a_case_counts_in_the_places_rooms_and_nowhere_else() {
    let club = club().await;
    let mut room = club.room().await;
    let private = club.server.open("Nia").await;
    let people = format!("/api/rooms/{}/people", private.room);
    let cai = json!({ "who": { "name": "Cai" }, "born": born() });
    let outside = club.admitted(&people, &club.cai, cai).await;

    let id = room.report("abuse").await;
    let case = club.server.claim(&club.mo, &id).await;
    let days = json!({ "days": 1 });
    club.server.act(&club.mo, &case, "mute-chat", days).await;
    assert_eq!(
        room.screens[2].until("channels").await["silenced"],
        json!(true)
    );
    let group = club.group().await;
    let mut in_group = club.room_in(json!({ "group": group })).await;
    in_group.screens[2].settle().await;
    let there = in_group.screens[2].last("chat").unwrap();
    assert_eq!(there["silenced"], json!(true));
    let mut elsewhere = club.server.enter(&outside).await;
    elsewhere.settle().await;
    let chat = elsewhere.last("chat").unwrap();
    assert_eq!(chat["silenced"], json!(false));
    assert_eq!(chat["channels"][0]["write"], json!(true));
}

fn complaint(category: &str) -> Value {
    json!({ "category": category, "words": "Look at its name." })
}

#[tokio::test]
async fn a_space_is_reported_to_the_instance_and_not_to_whoever_runs_it() {
    let club = club().await;
    let path = format!("/api/spaces/{}/report", club.space);
    let made = club
        .server
        .done(&path, &club.bo, complaint("identity-harassment"))
        .await;
    let id = made["report"].as_str().unwrap().to_owned();
    assert_eq!(club.queue(&club.mo).await, Some(vec![]));
    assert_eq!(club.instance().await, (vec![id.clone()], vec![]));
    for who in [&club.ana, &club.mo, &club.bo] {
        assert_eq!(club.case(who, &id).await.0, StatusCode::NOT_FOUND);
    }
    let (_, view) = club.case(&club.op, &id).await;
    assert_eq!(
        view["reports"][0]["evidence"]["place"],
        json!({ "name": "Night Owls", "roles": [], "leagues": [] })
    );
}

#[tokio::test]
async fn a_group_is_reported_to_its_space_unless_its_urgent() {
    let club = club().await;
    let group = club.group().await;
    let path = format!("/api/groups/{group}/report");
    let made = club.server.done(&path, &club.bo, complaint("spam")).await;
    let id = made["report"].as_str().unwrap().to_owned();
    assert_eq!(club.queue(&club.mo).await.unwrap(), from_ref(&id));
    let (_, view) = club.case(&club.mo, &id).await;
    assert_eq!(
        view["reports"][0]["evidence"]["place"],
        json!({ "name": "Quiet table", "space": "Night Owls" })
    );
    let urgent = club
        .server
        .done(&path, &club.cai, complaint("child-safety"));
    urgent.await;
    assert_eq!(club.instance().await.0.len(), 1);
}

#[tokio::test]
async fn only_someone_in_a_place_can_report_it() {
    let club = club().await;
    let group = club.group().await;
    let sol = club.server.sign_up("sol").await;
    let space = format!("/api/spaces/{}/report", club.space);
    let quiet = format!("/api/groups/{group}/report");
    // Mo looks after the space, and isn't in the group.
    for (path, who) in [(&space, &sol), (&quiet, &sol), (&quiet, &club.mo)] {
        let (_, no) = club.server.post(path, who, complaint("spam")).await;
        assert_eq!(no["reason"], "not-here", "{path}");
    }
}
