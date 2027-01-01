//! The instance's team handling reports (safety.md section 5, ADR 0046), over the server's own
//! routes and rooms, against a real Postgres and Valkey (Docker must be running, unless
//! `pnpm check` shares them): who can see what, what each action does, and appeals.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

#[path = "common/team.rs"]
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod team;

use std::time::Duration;

use axum::http::{Method, StatusCode};
use hushfire_server::db;
use hushfire_server::moderation::Role;
use serde_json::{Value, json};
use uuid::Uuid;

use team::*;

#[tokio::test]
async fn only_the_team_sees_the_desk_and_only_the_owner_changes_the_team() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let outsider = server.sign_up("outsider").await;
    let desk = "/api/moderation";
    assert_eq!(server.get(desk, &op).await.1["role"], "operator");
    let (status, body) = server.get(desk, &outsider).await;
    assert_eq!(
        (status, &body["reason"]),
        (StatusCode::FORBIDDEN, &json!("not-allowed"))
    );
    let (status, body) = server.stranger(Method::GET, desk, Value::Null).await;
    assert_eq!(
        (status, &body["reason"]),
        (StatusCode::UNAUTHORIZED, &json!("signed-out"))
    );
    let team = |who: &'static str, role| {
        let config = server.config.clone();
        async move { hushfire_server::team(&config, Some((who, role))).await }
    };
    assert_eq!(server.get("/api/account", &op).await.1["team"], "operator");
    assert!(team("nobody@example.org", None).await.is_err());
    let members = team("outsider@example.org", Some(Role::Moderator)).await;
    assert_eq!(members.unwrap().len(), 2);
    assert_eq!(server.get(desk, &outsider).await.1["role"], "moderator");
    team("outsider@example.org", None).await.unwrap();
    assert_eq!(server.get(desk, &outsider).await.0, StatusCode::FORBIDDEN);
    assert_eq!(server.log().await, ["team-changed"; 3]);

    // Someone who took over the server couldn't join it.
    let mut tx = db::begin(&server.state.db, &server.state.tenant.id)
        .await
        .unwrap();
    let joined = hushfire_server::moderation::team::set_role(
        &mut tx,
        &server.state.tenant.id,
        outsider.account,
        Some(Role::Operator),
    );
    assert!(joined.await.is_err());

    // Another site can't act for them.
    let path = format!("/api/moderation/cases/{}/claim", Uuid::new_v4());
    let elsewhere = "https://elsewhere.example";
    let (status, _) = server
        .request(Method::POST, &path, Some(&op), elsewhere, json!({}))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn reports_of_one_person_are_one_case_and_urgent_ones_come_first() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mut table = server.lobby().await;
    let first = table.screens[1].report(person(2), "abuse").await;
    let other = table.screens[1].report(person(3), "spam").await;
    let second = table.screens[4].report(person(2), "cheating").await;
    let cases = server.cases(&op).await;
    let brief = |cases: &[Value]| -> Vec<Value> {
        let brief = |c: &Value| json!([c["id"], c["reports"], c["urgent"], c["category"]]);
        cases.iter().map(brief).collect()
    };
    assert_eq!(
        brief(&cases),
        [
            json!([first, 2, false, "abuse"]),
            json!([other, 1, false, "spam"])
        ]
    );
    let opened = cases[0]["opened"].as_i64().unwrap();
    assert_eq!(cases[0]["due"], opened + 72 * 3600);

    // One urgent report makes the whole case urgent, whichever it is.
    table.screens[5].report(person(3), "threats").await;
    let cases = server.cases(&op).await;
    assert_eq!(brief(&cases)[0], json!([other, 2, true, "threats"]));
    assert!(cases[0]["due"].as_i64().unwrap() <= opened + 25 * 3600);

    // Everyone who reported hears the same, and nothing until it's decided.
    let path = |id: &str| format!("/api/reports/{id}");
    let progress = |id: String| {
        let server = &server;
        async move { server.stranger(Method::GET, &path(&id), Value::Null).await }
    };
    assert_eq!(progress(second.clone()).await.1["decision"], Value::Null);
    let case = server.claim(&op, &first).await;
    let view = server
        .done(
            &format!("{case}/close"),
            &op,
            json!({ "reason": "Not enough to go on." }),
        )
        .await;
    assert_eq!(view["row"]["status"], "closed");
    for id in [&first, &second] {
        let (_, told) = progress(id.clone()).await;
        assert_eq!(told["decision"]["acted"], false);
        assert_eq!(told["decision"]["reason"], "Not enough to go on.");
    }
    assert_eq!(
        progress(Uuid::new_v4().to_string()).await.0,
        StatusCode::NOT_FOUND
    );
    // The next report starts afresh, and the case says what came before.
    let again = table.screens[4].report(person(2), "abuse").await;
    assert_ne!(again, first);
    let (_, view) = server
        .get(&format!("/api/moderation/cases/{again}"), &op)
        .await;
    assert_eq!(
        (&view["others"], &view["dismissed"]),
        (&json!(1), &json!(1))
    );
}

#[tokio::test]
async fn nobody_handles_a_case_from_their_own_game() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mut table = server.lobby().await;
    // Three of the team play: one reports, one is reported, and one only watches.
    let mut team = Vec::new();
    for (name, seat) in [("ana", 1), ("cai", 2), ("dee", 3)] {
        let who = server.hire(name, Role::Moderator).await;
        assert!(server.keep(&who, &table.seats[seat]).await.0.is_success());
        team.push(who);
    }
    let before = server.hire("before", Role::Moderator).await;
    let case = table.screens[1].report(person(2), "abuse").await;
    assert_eq!(server.cases(&op).await.len(), 1);
    assert_eq!(server.cases(&before).await.len(), 1);
    let path = format!("/api/moderation/cases/{case}");
    for who in &team {
        assert_eq!(server.cases(who).await, [] as [Value; 0]);
        assert_eq!(server.get(&path, who).await.0, StatusCode::NOT_FOUND);
        let refused = server
            .refused(&format!("{path}/claim"), who, json!({}))
            .await;
        assert_eq!(refused, "not-found");
    }
    // Nor can they undo what's done in it, or decide an appeal.
    let claimed = server.claim(&op, &case).await;
    let action = server.act(&op, &claimed, "warning", json!({})).await;
    let appeal = format!("/api/actions/{action}/appeal");
    let words = json!({ "words": "No." });
    server.stranger(Method::POST, &appeal, words).await;
    let lift = format!("/api/moderation/actions/{action}/lift");
    let decide = format!("/api/moderation/appeals/{action}");
    let why = json!({ "reason": "A friend." });
    let verdict = json!({ "overturn": true, "reason": "A friend." });
    // The operator may act on the team, and these are only that.
    sqlx::query("UPDATE instance_team SET role = 'operator'")
        .execute(&server.owner)
        .await
        .unwrap();
    for who in &team {
        assert_eq!(server.refused(&lift, who, why.clone()).await, "not-found");
        let refused = server.refused(&decide, who, verdict.clone()).await;
        assert_eq!(refused, "not-found");
        let (_, desk) = server.get("/api/moderation", who).await;
        assert_eq!(desk["appeals"], json!([]));
    }
    // It doesn't help to leave the room, or for the room to go.
    table.screens[3].say(&json!("leave")).await;
    table.screens[3].ends().await;
    table.screens[0].say(&json!("close")).await;
    table.screens[0].ends().await;
    for who in &team {
        assert_eq!(server.cases(who).await, [] as [Value; 0]);
    }
    assert_eq!(server.cases(&op).await.len(), 1);
}

#[tokio::test]
async fn someone_who_signs_in_to_their_seat_after_a_report_was_still_there_for_it() {
    let server = Server::start().await;
    let mo = server.hire("mo", Role::Moderator).await;
    let mut table = server.lobby().await;
    let case = table.screens[1].report(person(2), "abuse").await;
    assert_eq!(server.cases(&mo).await.len(), 1);
    server.keep(&mo, &table.seats[3]).await;
    table.screens[3].say(&json!("leave")).await;
    table.screens[3].ends().await;
    assert_eq!(server.cases(&mo).await, [] as [Value; 0]);
    let path = format!("/api/moderation/cases/{case}");
    assert_eq!(server.get(&path, &mo).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_case_is_claimed_before_anything_is_done() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let (mo, max) = (
        server.hire("mo", Role::Moderator).await,
        server.hire("max", Role::Moderator).await,
    );
    let mut table = server.lobby().await;
    let id = table.screens[1].report(person(2), "abuse").await;
    let case = format!("/api/moderation/cases/{id}");
    let warn = json!({ "kind": "warning", "reason": "Be kind." });
    let act = format!("{case}/actions");
    assert_eq!(server.refused(&act, &mo, warn.clone()).await, "not-yours");
    let (_, view) = server.get(&case, &mo).await;
    assert_eq!(view["measures"], json!([]));

    server.claim(&mo, &id).await;
    assert_eq!(server.refused(&act, &max, warn.clone()).await, "not-yours");
    let claim = format!("{case}/claim");
    assert_eq!(server.refused(&claim, &max, json!({})).await, "not-yours");
    let (_, view) = server.get(&case, &mo).await;
    // A guest has no account to ban.
    let offered = json!([
        "note",
        "warning",
        "mute-chat",
        "force-rename",
        "remove-from-game",
        "lock-room"
    ]);
    assert_eq!(view["measures"], offered);
    for (kind, reason, why) in [
        ("ban", "Enough.", "not-offered"),
        // A mute has to end, and there's no message to take down.
        ("mute-chat", "Enough.", "not-offered"),
        ("remove-message", "Enough.", "not-offered"),
        ("warning", "  ", "no-reason"),
        ("warning", &"x".repeat(1001), "too-long"),
    ] {
        let body = json!({ "kind": kind, "reason": reason });
        assert_eq!(server.refused(&act, &mo, body).await, why);
    }

    // An operator can take over any case, and whoever has one can give it back.
    server.claim(&op, &id).await;
    assert_eq!(server.refused(&act, &mo, warn).await, "not-yours");
    server
        .done(&format!("{case}/release"), &op, json!({}))
        .await;
    server.claim(&max, &id).await;
    let close = format!("{case}/close");
    let nothing = json!({ "reason": "" });
    assert_eq!(server.refused(&close, &max, nothing).await, "no-reason");
    let why = json!({ "reason": "Nothing in it." });
    server.done(&close, &max, why.clone()).await;
    assert_eq!(server.refused(&close, &max, why).await, "settled");
    assert_eq!(server.refused(&claim, &op, json!({})).await, "settled");
    // Reading the evidence is logged each time, claiming included, and so is the decision.
    let log = server.log().await;
    let mut expected = vec!["evidence-read"; 5];
    expected.push("case-closed");
    assert_eq!(log[3..], expected);
}

#[tokio::test]
async fn a_warning_reaches_only_the_person_and_only_until_theyve_seen_it() {
    let server = Server::start().await;
    let mo = server.hire("mo", Role::Moderator).await;
    let mut table = server.playing().await;
    let id = table.screens[1].report(person(2), "abuse").await;
    let case = server.claim(&mo, &id).await;
    server.act(&mo, &case, "note", json!({})).await;
    let warning = server.act(&mo, &case, "warning", json!({})).await;

    let told = table.screens[2].until("told").await["statement"].clone();
    assert_eq!(told["action"], *warning);
    assert_eq!(told["reason"], "Because: warning.");
    assert_eq!(told["rule"], "abuse");
    assert_eq!(told["automatic"], false);
    assert!(!told.to_string().contains(&mo.account.to_string()));
    for (at, screen) in table.screens.iter_mut().enumerate() {
        screen.settle().await;
        assert_eq!(screen.last("told").is_some(), at == 2, "{at}");
    }
    // It's there again when they come back, until they say they've seen it.
    let mut back = server.enter(&table.seats[2]).await;
    back.until("told").await;
    // Nobody else can say so for them.
    let seen = json!({ "seen": { "action": warning } });
    table.screens[3].say(&seen).await;
    table.screens[3].settle().await;
    let mut again = server.enter(&table.seats[2]).await;
    again.until("told").await;
    again.say(&seen).await;
    again.settle().await;
    let mut later = server.enter(&table.seats[2]).await;
    later.settle().await;
    assert!(later.last("told").is_none());
    // The link still says what it was. A note has none, for anyone.
    let link = |id: &str| format!("/api/actions/{id}");
    let (_, shown) = server
        .stranger(Method::GET, &link(&warning), Value::Null)
        .await;
    assert_eq!(shown, told);
    let (_, view) = server.get(&case, &mo).await;
    let history = view["history"].as_array().unwrap();
    let note = history.iter().find(|a| a["kind"] == "note").unwrap();
    let note = link(note["id"].as_str().unwrap());
    let (status, _) = server.stranger(Method::GET, &note, Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn someone_removed_is_told_why_and_cant_come_back_until_its_lifted() {
    let server = Server::start().await;
    let mo = server.hire("mo", Role::Moderator).await;
    let mut table = server.lobby().await;
    let fay = server.sign_up("fay").await;
    server.keep(&fay, &table.seats[5]).await;
    let rooms = || async { server.get("/api/account/rooms", &fay).await.1 };
    assert_eq!(rooms().await.as_array().unwrap().len(), 1);
    // Fay came last, so hers is the number a careless room would give out again.
    let id = table.screens[1].report(person(5), "abuse").await;
    let case = server.claim(&mo, &id).await;
    let action = server.act(&mo, &case, "remove-from-game", json!({})).await;
    let closed = table.screens[5].ends().await;
    assert_eq!(closed["reason"], "moderated");
    assert_eq!(closed["statement"]["action"], *action);
    let closed = server.enter(&table.seats[5]).await.ends().await;
    assert_eq!(closed["statement"]["reason"], "Because: remove-from-game.");

    // Nor is she sent back to it from the app's first screen.
    assert_eq!(rooms().await, json!([]));

    // To everyone else she's gone from the lobby, and nothing says why.
    let narrator = &mut table.screens[0];
    narrator.settle().await;
    let lobby = narrator.last("lobby").unwrap();
    assert_eq!(lobby["players"].as_array().unwrap().len(), 4);
    assert!(!format!("{:?}", narrator.heard).contains("moderated"));
    // Whoever joins next isn't her, and nothing done to her is done to them.
    let gus = server.try_join(&table.seats[0].room, "Gus").await.unwrap();
    let mut gus = server.enter(&gus).await;
    assert_eq!(gus.until("lobby").await["you"], 6);

    let lift = format!("/api/moderation/actions/{action}/lift");
    let why = json!({ "reason": "Wrong person." });
    server.done(&lift, &mo, why.clone()).await;
    assert_eq!(server.refused(&lift, &mo, why).await, "settled");
    assert_eq!(rooms().await.as_array().unwrap().len(), 1);
    let mut back = server.enter(&table.seats[5]).await;
    assert_eq!(back.until("lobby").await["you"], 5);
}

#[tokio::test]
async fn someone_a_moderator_took_out_doesnt_keep_out_whoever_blocked_them() {
    let server = Server::start().await;
    let mo = server.hire("mo", Role::Moderator).await;
    let mut table = server.lobby().await;
    let (ana, fay) = (server.sign_up("ana").await, server.sign_up("fay").await);
    server.keep(&ana, &table.seats[1]).await;
    server.keep(&fay, &table.seats[5]).await;
    let ana_screen = &mut table.screens[1];
    let id = ana_screen.report(person(5), "abuse").await;
    ana_screen
        .say(&json!({ "block": { "reference": 9, "about": person(5) } }))
        .await;
    assert_eq!(ana_screen.until("blocked").await, json!({ "reference": 9 }));
    ana_screen.say(&json!("leave")).await;
    ana_screen.ends().await;

    let path = format!("/api/rooms/{}/people", table.seats[0].room);
    let back = json!({ "who": { "name": "Ana" }, "born": born() });
    assert_eq!(server.refused(&path, &ana, back.clone()).await, "audience");
    let case = server.claim(&mo, &id).await;
    server.act(&mo, &case, "remove-from-game", json!({})).await;
    assert_eq!(table.screens[5].ends().await["reason"], "moderated");
    let (status, _) = server.post(&path, &ana, back).await;
    assert_eq!(status, StatusCode::CREATED);
}

#[tokio::test]
async fn a_number_isnt_used_again_after_its_person_has_left() {
    let server = Server::start().await;
    let mo = server.hire("mo", Role::Moderator).await;
    let mut table = server.lobby().await;
    let id = table.screens[1].report(person(5), "abuse").await;
    table.screens[5].say(&json!("leave")).await;
    table.screens[5].ends().await;
    let gus = server.try_join(&table.seats[0].room, "Gus").await.unwrap();
    let case = server.claim(&mo, &id).await;
    server.act(&mo, &case, "remove-from-game", json!({})).await;
    let mut gus = server.enter(&gus).await;
    assert_eq!(gus.until("lobby").await["you"], 6);
}

#[tokio::test]
async fn removing_someone_from_a_game_leaves_their_seat_to_the_narrator() {
    let server = Server::start().await;
    let mo = server.hire("mo", Role::Moderator).await;
    let mut table = server.playing().await;
    let id = table.screens[1].report(person(5), "abuse").await;
    let case = server.claim(&mo, &id).await;
    server.act(&mo, &case, "remove-from-game", json!({})).await;
    assert_eq!(table.screens[5].ends().await["reason"], "moderated");
    let narrator = &mut table.screens[0];
    narrator.settle().await;
    let people = narrator.last("room").unwrap()["people"].clone();
    assert_eq!(
        people.as_array().unwrap().len(),
        5,
        "the seat is still hers"
    );
    narrator
        .say(&json!({ "act": { "reference": 1, "action": { "leave": { "seat": 4 } } } }))
        .await;
    while narrator.read().await.unwrap()["reply"]["reference"] != 1 {}
    narrator.settle().await;
    let people = narrator.last("room").unwrap()["people"].clone();
    assert_eq!(people.as_array().unwrap().len(), 4);
    let waiting = narrator.last("waiting").unwrap()["people"].clone();
    assert_eq!(waiting, json!([]), "she can't be seated again");
}

#[tokio::test]
async fn a_banned_account_can_only_see_why_and_take_its_data() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mut table = server.lobby().await;
    let cai = server.sign_up("cai").await;
    server.keep(&cai, &table.seats[2]).await;
    let elsewhere = server.open("Cai").await;
    server.keep(&cai, &elsewhere).await;
    let id = table.screens[1].report(person(2), "threats").await;
    let case = server.claim(&op, &id).await;
    for days in [0, 3651, 65535] {
        let body = json!({ "kind": "ban", "days": days, "reason": "x" });
        let refused = server.refused(&format!("{case}/actions"), &op, body).await;
        assert_eq!(refused, "not-offered", "{days}");
    }
    let ban = server.act(&op, &case, "ban", json!({ "days": 7 })).await;

    // Out of every room, on a device with its key too.
    assert_eq!(table.screens[2].ends().await["statement"]["kind"], "ban");
    let there = server.enter(&elsewhere).await.ends().await;
    assert_eq!(there["reason"], "moderated");
    let ticket = server.refused("/api/auth/ticket", &cai, json!({}));
    assert_eq!(ticket.await, "banned");
    let spare = server.open("Eve").await;
    assert_eq!(server.keep(&cai, &spare).await.1["reason"], "banned");
    let who = json!({ "who": { "name": "Cy" }, "born": born() });
    let join = format!("/api/rooms/{}/people", spare.room);
    for path in ["/api/rooms", &join] {
        assert_eq!(server.refused(path, &cai, who.clone()).await, "banned");
    }

    // Its owner can see why, and take what's theirs.
    let mail = server.outbox.last().unwrap();
    assert!(mail.body.contains("Because: ban."));
    assert!(mail.body.contains(&format!("{ORIGIN}/decision/{ban}")));
    let (_, account) = server.get("/api/account", &cai).await;
    assert_eq!(
        (&account["banned"], &account["unseen"]),
        (&json!(true), &json!(1))
    );
    let (_, actions) = server.get("/api/account/actions", &cai).await;
    assert_eq!(actions[0]["action"], *ban);
    let given = actions[0]["given"].as_i64().unwrap();
    assert_eq!(actions[0]["ends"], given + 7 * 24 * 3600);
    let seen = format!("/api/account/actions/{ban}/seen");
    // Only its owner sees it for them.
    server.done(&seen, &op, json!({})).await;
    assert_eq!(server.get("/api/account", &cai).await.1["unseen"], 1);
    server.done(&seen, &cai, json!({})).await;
    assert_eq!(server.get("/api/account", &cai).await.1["unseen"], 0);
    let data = server.get("/api/account/data", &cai).await;
    assert_eq!(data.1["actions"][0]["rule"], "threats");

    // It ends by itself, in a room that's been open all along too.
    server
        .sql(
            "UPDATE moderation_actions SET given_at = given_at - interval '8 days',
                 ends_at = now() + interval '2 seconds'",
        )
        .await;
    let open = [elsewhere.room.clone()];
    server.state.rooms.refresh_all(&open).await;
    let there = server.enter(&elsewhere).await.ends().await;
    assert_eq!(there["reason"], "moderated", "not over yet");
    tokio::time::sleep(Duration::from_secs(3)).await;
    server.done("/api/auth/ticket", &cai, json!({})).await;
    server.enter(&elsewhere).await.until("lobby").await;
}

#[tokio::test]
async fn only_an_operator_can_act_on_the_team_and_a_banned_one_has_no_role() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mo = server.hire("mo", Role::Moderator).await;
    let cai = server.hire("cai", Role::Moderator).await;
    let mut table = server.lobby().await;
    server.keep(&cai, &table.seats[2]).await;
    let id = table.screens[1].report(person(2), "abuse").await;
    let case = server.claim(&mo, &id).await;
    let warn = json!({ "kind": "warning", "reason": "Be kind." });
    let act = format!("{case}/actions");
    assert_eq!(server.refused(&act, &mo, warn).await, "not-allowed");
    server.act(&mo, &case, "note", json!({})).await;

    server.claim(&op, &id).await;
    let ban = server.act(&op, &case, "ban", json!({})).await;
    let (status, _) = server.get("/api/moderation", &cai).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let lift = format!("/api/moderation/actions/{ban}/lift");
    let why = json!({ "reason": "A friend." });
    assert_eq!(server.refused(&lift, &mo, why.clone()).await, "not-allowed");
    server.done(&lift, &op, why).await;
    assert_eq!(server.cases(&cai).await, [] as [Value; 0]);
}

#[tokio::test]
async fn a_locked_room_takes_nobody_else_and_a_narrator_cant_undo_a_moderators_lock() {
    let server = Server::start().await;
    let mo = server.hire("mo", Role::Moderator).await;
    let mut table = server.lobby().await;
    let room = table.seats[0].room.clone();
    let lock = |locked: bool| json!({ "lock": { "locked": locked } });
    // Only the Narrator can.
    table.screens[1].say(&lock(true)).await;
    table.screens[1].settle().await;
    server.try_join(&room, "Gus").await.unwrap();

    table.screens[0].say(&lock(true)).await;
    assert_eq!(table.screens[3].until("locked").await["by"], "narrator");
    let refused = |name: &'static str| server.try_join(&room, name);
    assert_eq!(refused("Hal").await.err().unwrap(), "locked");
    // Whoever is in it already can come and go.
    let mut back = server.enter(&table.seats[2]).await;
    back.until("lobby").await;
    assert_eq!(back.until("locked").await["by"], "narrator");
    table.screens[0].say(&lock(false)).await;
    table.screens[0].settle().await;
    server.try_join(&room, "Hal").await.unwrap();

    let id = table.screens[1].report(person(0), "abuse").await;
    let case = server.claim(&mo, &id).await;
    let action = server.act(&mo, &case, "lock-room", json!({})).await;
    table.screens[0].say(&lock(false)).await;
    table.screens[0].settle().await;
    assert_eq!(table.screens[0].last("locked").unwrap()["by"], "moderator");
    assert_eq!(refused("Ivy").await.err().unwrap(), "locked");
    let lift = format!("/api/moderation/actions/{action}/lift");
    server.done(&lift, &mo, json!({ "reason": "Done." })).await;
    refused("Ivy").await.unwrap();
    let locks = server
        .log()
        .await
        .iter()
        .filter(|a| *a == "lock-changed")
        .count();
    assert_eq!(locks, 2, "each of the Narrator's");
}

#[tokio::test]
async fn an_appeal_is_decided_by_someone_else_and_can_undo_the_action() {
    let server = Server::start().await;
    let (mo, max) = (
        server.hire("mo", Role::Moderator).await,
        server.hire("max", Role::Moderator).await,
    );
    let mut table = server.lobby().await;
    let id = table.screens[1].report(person(2), "abuse").await;
    let case = server.claim(&mo, &id).await;
    let action = server.act(&mo, &case, "remove-from-game", json!({})).await;
    let appeal = format!("/api/actions/{action}/appeal");
    let words = json!({ "words": "It wasn't me.", "contact": "cai@example.org" });
    let send = |body: Value| server.stranger(Method::POST, &appeal, body);
    let blank = send(json!({ "words": " " })).await;
    assert_eq!(blank.1["reason"], "no-reason");
    let (status, told) = send(words.clone()).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(told["appeals"][0]["decision"], Value::Null);
    assert_eq!(send(words).await.1["reason"], "already-appealed");

    let waiting = |who: SignedIn| {
        let server = &server;
        async move { server.get("/api/moderation", &who).await.1["appeals"].clone() }
    };
    assert_eq!(waiting(mo.clone()).await[0]["someone_else"], true);
    let row = waiting(max.clone()).await[0].clone();
    assert_eq!(
        (&row["someone_else"], &row["words"]),
        (&json!(false), &json!("It wasn't me."))
    );
    assert_eq!(row["contact"], "cai@example.org");
    let made = row["statement"]["appeals"][0]["made"].as_i64().unwrap();
    assert_eq!(row["due"], made + 14 * 24 * 3600);

    let decide = format!("/api/moderation/appeals/{action}");
    let verdict = json!({ "overturn": true, "reason": "It was someone else." });
    let refused = server.refused(&decide, &mo, verdict.clone()).await;
    assert_eq!(refused, "someone-else");
    server.done(&decide, &max, verdict.clone()).await;
    assert_eq!(server.refused(&decide, &max, verdict).await, "settled");
    assert_eq!(waiting(max).await, json!([]));
    let link = format!("/api/actions/{action}");
    let (_, told) = server.stranger(Method::GET, &link, Value::Null).await;
    let decision = &told["appeals"][0]["decision"];
    assert_eq!(
        (&decision["overturned"], &decision["same_person"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(decision["reason"], "It was someone else.");
    assert!(told["lifted"].is_i64());
    // Cai can come back.
    server.enter(&table.seats[2]).await.until("lobby").await;
    let log = server.log().await;
    assert_eq!(log[log.len() - 2..], ["appeal-decided", "action-lifted"]);
}

#[tokio::test]
async fn a_team_of_one_decides_its_own_appeals_and_says_so_and_late_ones_are_refused() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    // An auditor can't decide anything.
    server.hire("ada", Role::Auditor).await;
    let mut table = server.lobby().await;
    let id = table.screens[1].report(person(2), "abuse").await;
    let case = server.claim(&op, &id).await;
    let action = server.act(&op, &case, "remove-from-game", json!({})).await;
    let warning = server.act(&op, &case, "warning", json!({})).await;
    let appeal = |id: &str| format!("/api/actions/{id}/appeal");
    let words = json!({ "words": "Please look again." });
    server
        .stranger(Method::POST, &appeal(&action), words.clone())
        .await;
    let decide = format!("/api/moderation/appeals/{action}");
    let verdict = json!({ "overturn": false, "reason": "It stands." });
    server.done(&decide, &op, verdict).await;
    let link = format!("/api/actions/{action}");
    let (_, told) = server.stranger(Method::GET, &link, Value::Null).await;
    assert_eq!(told["appeals"][0]["decision"]["same_person"], true);
    assert_eq!(told["appeals"][0]["decision"]["overturned"], false);
    assert_eq!(told["lifted"], Value::Null);

    server
        .sql("UPDATE moderation_actions SET given_at = given_at - interval '183 days'")
        .await;
    let link = format!("/api/actions/{warning}");
    let (_, told) = server.stranger(Method::GET, &link, Value::Null).await;
    assert!(told["appeal_by"].as_i64().unwrap() > told["given"].as_i64().unwrap() + 183 * 86400);
    server
        .sql("UPDATE moderation_actions SET given_at = given_at - interval '2 days'")
        .await;
    let (status, body) = server
        .stranger(Method::POST, &appeal(&warning), words)
        .await;
    assert_eq!(
        (status, &body["reason"]),
        (StatusCode::CONFLICT, &json!("too-late"))
    );
}

#[tokio::test]
async fn a_game_being_played_is_opened_only_for_an_urgent_case_and_with_a_reason() {
    let server = Server::start().await;
    let mo = server.hire("mo", Role::Moderator).await;
    let mut table = server.playing().await;
    let id = table.screens[1].report(person(2), "cheating").await;
    let case = server.claim(&mo, &id).await;
    let record = format!("{case}/record");
    let why = json!({ "reason": "To see who knew what." });
    assert_eq!(
        server.refused(&record, &mo, why.clone()).await,
        "still-playing"
    );
    table.screens[3].report(person(2), "threats").await;
    let blank = json!({ "reason": "" });
    assert_eq!(server.refused(&record, &mo, blank).await, "no-reason");
    let shown = server.done(&record, &mo, why.clone()).await;
    assert!(shown["screen"]["view"]["narrator"].is_object());
    let (action, reason): (String, String) =
        sqlx::query_as("SELECT action, reason FROM audit_log ORDER BY entry DESC LIMIT 1")
            .fetch_one(&server.owner)
            .await
            .unwrap();
    assert_eq!(
        (action.as_str(), reason.as_str()),
        ("record-read", "To see who knew what.")
    );
    table.screens[0].say(&json!("close")).await;
    table.screens[0].ends().await;
    assert_eq!(server.refused(&record, &mo, why).await, "gone");
}

#[tokio::test]
async fn closed_cases_go_after_a_year_unless_theyre_held_or_being_appealed() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mo = server.hire("mo", Role::Moderator).await;
    let mut table = server.lobby().await;
    let mut cases = Vec::new();
    for about in 2..=5 {
        let id = table.screens[1].report(person(about), "abuse").await;
        cases.push((server.claim(&op, &id).await, id));
    }
    // A second report goes with the first's case.
    table.screens[2].report(person(3), "abuse").await;
    let hold = json!({ "hold": true, "reason": "The police asked." });
    let path = format!("{}/hold", cases[0].0);
    let refused = server.refused(&path, &mo, hold.clone()).await;
    assert_eq!(refused, "not-allowed");
    server.done(&path, &op, hold).await;
    let warning = server.act(&op, &cases[2].0, "warning", json!({})).await;
    let appeal = format!("/api/actions/{warning}/appeal");
    let words = json!({ "words": "No." });
    server.stranger(Method::POST, &appeal, words).await;
    for (case, _) in &cases[..3] {
        let why = json!({ "reason": "Done." });
        server.done(&format!("{case}/close"), &op, why).await;
    }
    let tenant = &server.state.tenant.id;
    let clear = || async {
        let mut tx = db::begin(&server.state.db, tenant).await.unwrap();
        let cleared = hushfire_server::moderation::cases::clear(&mut tx).await;
        tx.commit().await.unwrap();
        cleared.unwrap()
    };
    assert_eq!(clear().await, 0);
    server
        .sql(
            "UPDATE reports SET closed_at = closed_at - interval '366 days',
                 created_at = created_at - interval '366 days' WHERE part_of IS NULL",
        )
        .await;
    assert_eq!(clear().await, 1);
    let left: Vec<String> = sqlx::query_scalar("SELECT id::text FROM reports ORDER BY created_at")
        .fetch_all(&server.owner)
        .await
        .unwrap();
    // Held, appealed, and never closed.
    let kept = [&cases[0].1, &cases[2].1, &cases[3].1];
    assert_eq!(left.iter().collect::<Vec<_>>(), kept);
}

#[tokio::test]
async fn what_moderators_did_goes_after_two_years_unless_it_still_holds() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let table = server.lobby().await;
    let fay = server.sign_up("fay").await;
    server.keep(&fay, &table.seats[5]).await;
    let mut table = table;
    let id = table.screens[1].report(person(5), "abuse").await;
    let case = server.claim(&op, &id).await;
    server.act(&op, &case, "warning", json!({})).await;
    server.act(&op, &case, "ban", json!({})).await;
    let tenant = &server.state.tenant.id;
    let state = &server.state;
    let clear = |days| async move {
        let mut tx = db::begin(&state.db, tenant).await.unwrap();
        let cleared = hushfire_server::moderation::actions::clear(&mut tx, days).await;
        tx.commit().await.unwrap();
        cleared
    };
    server
        .sql("UPDATE moderation_actions SET given_at = given_at - interval '731 days'")
        .await;
    assert_eq!(clear(730).await.unwrap(), 0, "their case is still kept");
    server.sql("DELETE FROM reports").await;
    let left = || async {
        let kinds = sqlx::query_scalar("SELECT kind FROM moderation_actions ORDER BY kind");
        let kinds: Vec<String> = kinds.fetch_all(&server.owner).await.unwrap();
        kinds
    };
    assert_eq!(clear(730).await.unwrap(), 1);
    assert_eq!(left().await, ["ban"], "a ban goes on");
    // Once the account's gone there's nobody to keep out.
    server
        .sql("DELETE FROM accounts WHERE id IN (SELECT subject FROM moderation_actions)")
        .await;
    assert_eq!(clear(730).await.unwrap(), 1);
    assert_eq!(left().await, [""; 0]);
    assert!(clear(364).await.is_err(), "less than a year");
}
