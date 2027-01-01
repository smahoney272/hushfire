//! Checking names and pronouns, asking for a review, and choosing another name when a moderator says
//! to (ADR 0048), over the server's own routes and rooms, against a real Postgres and Valkey: what's
//! refused, who is told, and what moderators can do about it.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

#[path = "common/team.rs"]
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod team;

use axum::http::{Method, StatusCode};
use hushfire_server::config::SafetyConfig;
use hushfire_server::moderation::Role;
use hushfire_server::names::{Names, NamesConfig, Verdict};
use hushfire_server::room::protocol::Admission;
use hushfire_server::safety::{NameRules, Preset};
use serde_json::{Value, json};

use team::{Screen, Server, SignedIn, Table, born, person};

/// Opens a room, or with one, joins it. Returns the seat, or why not.
async fn come(
    server: &Server,
    who: Option<&SignedIn>,
    room: Option<&str>,
    intro: Value,
) -> Result<Admission, String> {
    let path = room.map_or("/api/rooms".to_owned(), |r| {
        format!("/api/rooms/{r}/people")
    });
    let body = json!({ "who": intro, "born": born() });
    let (status, body) = server
        .request(Method::POST, &path, who, team::ORIGIN, body)
        .await;
    if status == StatusCode::CREATED {
        Ok(serde_json::from_value(body).unwrap())
    } else {
        Err(body["reason"].as_str().unwrap().to_owned())
    }
}

fn called(name: &str) -> Value {
    json!({ "name": name })
}

/// Asks for a refused name to be allowed. Returns the report's id, or why not.
async fn ask(server: &Server, part: &str, text: &str) -> Result<String, String> {
    let body = json!({ "part": part, "text": text, "words": "It's my surname." });
    let (status, body) = server
        .stranger(Method::POST, "/api/names/reviews", body)
        .await;
    if status == StatusCode::CREATED {
        Ok(body["report"].as_str().unwrap().to_owned())
    } else {
        Err(body["reason"].as_str().unwrap().to_owned())
    }
}

/// Everyone's names in a lobby, the Narrator's first, as a screen was last told.
fn names(screen: &Screen) -> Vec<String> {
    let lobby = screen.last("lobby").unwrap();
    let players = lobby["players"].as_array().unwrap().iter();
    let name = |p: &Value| p["name"].as_str().unwrap().to_owned();
    [&lobby["narrator"]]
        .into_iter()
        .chain(players)
        .map(name)
        .collect()
}

/// Chooses another name, and returns why it was refused, or `null`.
async fn rename(screen: &mut Screen, reference: u32, intro: Value) -> Value {
    screen
        .say(&json!({ "rename": { "reference": reference, "who": intro } }))
        .await;
    loop {
        let message = screen.read().await.unwrap();
        if message["renamed"]["reference"] == reference {
            return message["renamed"]["refused"].clone();
        }
    }
}

/// Has a moderator make a player choose another name, for a report about them. Returns the action.
async fn take_name(server: &Server, op: &SignedIn, table: &mut Table, player: u16) -> String {
    let reporter = if player == 1 { 2 } else { 1 };
    let report = table.screens[reporter].report(person(player), "abuse");
    let report = report.await;
    let case = server.claim(op, &report).await;
    server.act(op, &case, "force-rename", json!({})).await
}

#[tokio::test]
async fn a_name_that_isnt_allowed_opens_nothing_and_joins_nothing_and_says_why() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let room = server.open("Nia").await.room;
    let wrong = [
        (json!({ "name": "R3tard" }), "name-blocked"),
        (
            json!({ "name": "Bo", "pronouns": "retard" }),
            "pronouns-blocked",
        ),
        (json!({ "name": "Moderator Bo" }), "impersonates"),
        (json!({ "name": "#4" }), "bad-name"),
    ];
    for (n, (intro, why)) in wrong.into_iter().enumerate() {
        for room in [None, Some(room.as_str())] {
            let came = come(&server, None, room, intro.clone()).await;
            assert_eq!(came.err().unwrap_or_default(), why, "{n} {intro}");
        }
    }
    // Only whoever runs the game is its Narrator.
    let narrator = called("Narrator Bo");
    assert!(come(&server, None, None, narrator.clone()).await.is_ok());
    let came = come(&server, None, Some(&room), narrator).await;
    assert_eq!(came.err().unwrap(), "impersonates");
    // Refusing one isn't a report: it's for whoever tried to decide what to do.
    assert_eq!(server.cases(&op).await, [] as [Value; 0]);
}

#[tokio::test]
async fn nobody_can_pass_for_the_narrator_or_another_player() {
    let server = Server::start().await;
    let room = server.open("Nia").await.room;
    server.try_join(&room, "Ian").await.unwrap();
    for close in ["nia", "N.i.a", "Nіa", "~Nia~", "lan", "Iаn"] {
        let refused = server.try_join(&room, close).await.err();
        assert_eq!(refused.as_deref(), Some("name-taken"), "{close:?}");
    }
    // Marks tell two players apart.
    server.try_join(&room, "Ian ✨").await.unwrap();
}

#[tokio::test]
async fn a_flagged_name_comes_in_and_only_the_team_hears_of_it() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let nia = server.open("Nia").await;
    let mut narrator = server.enter(&nia).await;
    let bo = json!({ "name": "Nazi Hunter", "pronouns": "he/him" });
    let seat = come(&server, None, Some(&nia.room), bo).await.unwrap();
    let mut screen = server.enter(&seat).await;
    screen.settle().await;
    narrator.settle().await;
    for heard in [&screen, &narrator] {
        let text = json!(heard.heard).to_string();
        assert!(!text.contains("flagged"), "{text}");
        assert!(heard.last("told").is_none());
    }
    let cases = server.cases(&op).await;
    assert_eq!(cases.len(), 1);
    let case = server.claim(&op, cases[0]["id"].as_str().unwrap()).await;
    let (_, view) = server.get(&case, &op).await;
    let checked = json!({ "outcome": "flagged", "part": "name", "text": "Nazi Hunter" });
    assert_eq!(
        view["name"],
        json!({ "checked": checked, "allowed": false })
    );

    // What's done about it says that a check was involved, and that a person decided.
    let action = server.act(&op, &case, "force-rename", json!({})).await;
    let path = format!("/api/actions/{action}");
    let (_, told) = server.stranger(Method::GET, &path, Value::Null).await;
    assert_eq!(told["flagged"], true);
    assert_eq!(told["automatic"], false);
    assert_eq!(told["called"], "Nazi Hunter");
}

#[tokio::test]
async fn an_accounts_flagged_name_waits_in_the_queue_once() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let bo = server.sign_up("bo").await;
    for _ in 0..2 {
        let opened = come(&server, Some(&bo), None, called("Nazi Hunter")).await;
        opened.unwrap();
    }
    let cases = server.cases(&op).await;
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0]["reports"], 1);
    // Fine, says a moderator, so nobody is asked again.
    let case = server.claim(&op, cases[0]["id"].as_str().unwrap()).await;
    let fine = json!({ "allow": true, "reason": "It's a film." });
    server.done(&format!("{case}/name"), &op, fine).await;
    let close = json!({ "reason": "It's a film." });
    let view = server.done(&format!("{case}/close"), &op, close).await;
    assert_eq!(
        view["decision"]["acted"], false,
        "nothing was done to anyone"
    );
    come(&server, Some(&bo), None, called("Nazi Hunter"))
        .await
        .unwrap();
    assert_eq!(server.cases(&op).await, [] as [Value; 0]);
}

#[tokio::test]
async fn a_refused_name_can_be_reviewed_allowed_and_refused_again() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let room = server.open("Nia").await.room;
    assert_eq!(
        server.try_join(&room, "Ana Spic").await.err().unwrap(),
        "name-blocked"
    );
    let first = ask(&server, "name", "Ana  Spic").await.unwrap();
    let second = ask(&server, "name", "ana spic").await.unwrap();
    for fine in ["Ana", "", &"x".repeat(30)] {
        assert_eq!(ask(&server, "name", fine).await.unwrap_err(), "not-refused");
    }
    assert_eq!(
        ask(&server, "pronouns", "admin").await.unwrap_err(),
        "not-refused"
    );

    let cases = server.cases(&op).await;
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0]["reports"], 2);
    let case = server.claim(&op, &first).await;
    let allow = |allow: bool| json!({ "allow": allow, "reason": "A real surname." });
    let view = server.done(&format!("{case}/name"), &op, allow(true)).await;
    assert_eq!(view["name"]["allowed"], true);
    assert_eq!(view["measures"], json!(["note"]));
    // It's this name that's allowed, not the word.
    assert_eq!(
        server.try_join(&room, "Bo Spic").await.err().unwrap(),
        "name-blocked"
    );
    server.try_join(&room, "Ana Spic").await.unwrap();
    assert_eq!(
        ask(&server, "name", "Ana Spic").await.unwrap_err(),
        "not-refused"
    );

    let view = server
        .done(&format!("{case}/name"), &op, allow(false))
        .await;
    assert_eq!(view["name"]["allowed"], false);
    let other = server.open("Nia").await.room;
    assert_eq!(
        server.try_join(&other, "Ana Spic").await.err().unwrap(),
        "name-blocked"
    );
    server.done(&format!("{case}/name"), &op, allow(true)).await;

    // Both who asked hear it was allowed.
    let close = json!({ "reason": "You can use it now." });
    server.done(&format!("{case}/close"), &op, close).await;
    for report in [first, second] {
        let path = format!("/api/reports/{report}");
        let (_, told) = server.stranger(Method::GET, &path, Value::Null).await;
        assert_eq!(told["decision"]["acted"], true);
        assert_eq!(told["decision"]["reason"], "You can use it now.");
    }
    let log = server.log().await;
    assert_eq!(log.iter().filter(|a| *a == "name-allowed").count(), 3);
}

#[tokio::test]
async fn only_a_case_about_a_name_can_allow_one_and_only_for_whoever_claimed_it() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let other = server.hire("mod", Role::Moderator).await;
    let mut table = server.lobby().await;
    let allow = json!({ "allow": true, "reason": "Fine." });
    let report = table.screens[1].report(person(2), "abuse").await;
    let case = server.claim(&op, &report).await;
    let path = format!("{case}/name");
    assert_eq!(
        server.refused(&path, &op, allow.clone()).await,
        "not-offered"
    );
    let review = ask(&server, "name", "Ana Spic").await.unwrap();
    let path = format!("{}/name", server.claim(&op, &review).await);
    assert_eq!(
        server.refused(&path, &other, allow.clone()).await,
        "not-yours"
    );
    let outsider = server.sign_up("outsider").await;
    assert_eq!(server.refused(&path, &outsider, allow).await, "not-allowed");
}

#[tokio::test]
async fn someone_told_to_goes_by_a_number_until_they_choose_another_name() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mut table = server.lobby().await;
    let action = take_name(&server, &op, &mut table, 2).await;
    let told = table.screens[2].until("told").await;
    assert_eq!(told["statement"]["kind"], "force-rename");
    assert_eq!(told["statement"]["called"], "Cai");
    for at in [0, 1, 3] {
        while !names(&table.screens[at]).contains(&"#2".to_owned()) {
            table.screens[at].read().await.unwrap();
        }
        let heard = json!(table.screens[at].heard).to_string();
        assert!(!heard.contains("force-rename"), "{at}: {heard}");
    }

    // Reading it isn't choosing one, and coming back doesn't get out of it.
    let seen = json!({ "seen": { "action": action } });
    table.screens[2].say(&seen).await;
    let mut again = server.enter(&table.seats[2]).await;
    assert_eq!(again.until("told").await["statement"]["action"], action);

    let mut reference = 0;
    for (name, why) in [
        ("Cai", "name-changed"),
        ("CАІ", "name-changed"),
        ("Ana", "name-taken"),
        ("#2", "bad-name"),
        ("Retard", "name-blocked"),
        ("Narrator", "impersonates"),
    ] {
        reference += 1;
        let refused = rename(&mut again, reference, called(name)).await;
        assert_eq!(refused, why, "{name}");
    }
    let intro = json!({ "name": "Kit", "pronouns": "they/them" });
    assert_eq!(rename(&mut again, 9, intro).await, Value::Null);
    // Their other screen hears too.
    table.screens[2].until("renamed").await;
    for at in [0, 1] {
        while !names(&table.screens[at]).contains(&"Kit".to_owned()) {
            table.screens[at].read().await.unwrap();
        }
        assert!(table.screens[at].last("renamed").is_none());
    }
    // That was once. Nobody else can change theirs at all.
    let refused = rename(&mut again, 10, called("Lou")).await;
    assert_eq!(refused, "name-changed");
    let refused = rename(&mut table.screens[1], 1, called("Lou")).await;
    assert_eq!(refused, "name-changed");
    let mut back = server.enter(&table.seats[2]).await;
    back.settle().await;
    assert!(back.last("told").is_none());
}

#[tokio::test]
async fn a_name_is_changed_in_the_middle_of_a_game_without_stopping_it() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mut table = server.playing().await;
    let report = table.screens[1].report(json!({ "seat": 1 }), "abuse").await;
    let case = server.claim(&op, &report).await;
    let (_, view) = server.get(&case, &op).await;
    let was = view["reports"][0]["evidence"]["reported"].clone();
    let number = was["person"].as_u64().unwrap();
    server.act(&op, &case, "force-rename", json!({})).await;
    let at_table = |screen: &Screen, name: &str| {
        let room = screen.last("room").unwrap().to_string();
        room.contains(&format!("\"{name}\""))
    };
    let other = usize::from(number == 1) + 1;
    while !at_table(&table.screens[other], &format!("#{number}")) {
        table.screens[other].read().await.unwrap();
    }
    assert!(!at_table(
        &table.screens[other],
        was["name"].as_str().unwrap()
    ));
    let theirs = &mut table.screens[usize::try_from(number).unwrap()];
    assert_eq!(rename(theirs, 1, called("Kit")).await, Value::Null);
    while !at_table(&table.screens[other], "Kit") {
        table.screens[other].read().await.unwrap();
    }
}

#[tokio::test]
async fn the_narrator_can_be_told_to_and_can_still_say_what_they_are() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let mut table = server.lobby().await;
    take_name(&server, &op, &mut table, 0).await;
    let refused = rename(&mut table.screens[0], 1, called("Narrator Noor")).await;
    assert_eq!(refused, Value::Null);
    while names(&table.screens[1])[0] != "Narrator Noor" {
        table.screens[1].read().await.unwrap();
    }
}

#[tokio::test]
async fn an_account_loses_a_name_everywhere_until_that_is_undone() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let judge = server.hire("judge", Role::Operator).await;
    let cai = server.sign_up("cai").await;
    let mut table = server.lobby().await;
    assert!(server.keep(&cai, &table.seats[2]).await.0.is_success());
    // The same name in another room, and another name in a third.
    let mut rooms = Vec::new();
    for name in ["Cai", "Kit"] {
        let room = server.open("Nia").await.room;
        let seat = come(&server, Some(&cai), Some(&room), called(name)).await;
        rooms.push((room, server.enter(&seat.unwrap()).await));
    }
    let action = take_name(&server, &op, &mut table, 2).await;
    assert_eq!(rooms[0].1.until("told").await["statement"]["called"], "Cai");
    let (_, data) = server.get("/api/account/data", &cai).await;
    assert_eq!(data["actions"][0]["called"], "Cai");
    rooms[1].1.settle().await;
    assert_eq!(names(&rooms[1].1), ["Nia", "Kit"]);
    assert!(rooms[1].1.last("told").is_none());

    let fresh = server.open("Nia").await.room;
    let came = come(&server, Some(&cai), Some(&fresh), called("CAI")).await;
    assert_eq!(came.err().unwrap(), "name-changed");
    let came = come(&server, Some(&cai), None, called("Cai")).await;
    assert_eq!(came.err().unwrap(), "name-changed");
    // It's only theirs that's gone.
    server.try_join(&fresh, "Cai").await.unwrap();
    // They choose another in one room. Someone else takes the old one in the other.
    assert_eq!(
        rename(&mut table.screens[2], 1, called("Lou")).await,
        Value::Null
    );
    server.try_join(&rooms[0].0, "cai").await.unwrap();

    let appeal = json!({ "words": "That's my name." });
    let path = format!("/api/actions/{action}/appeal");
    let (status, _) = server.stranger(Method::POST, &path, appeal).await;
    assert_eq!(status, StatusCode::CREATED);
    let undo = json!({ "overturn": true, "reason": "So it is." });
    let path = format!("/api/moderation/appeals/{action}");
    server.done(&path, &judge, undo).await;
    while !names(&rooms[0].1).contains(&"Cai 1".to_owned()) {
        rooms[0].1.read().await.unwrap();
    }
    table.screens[2].settle().await;
    assert!(names(&table.screens[2]).contains(&"Lou".to_owned()));
    come(&server, Some(&cai), None, called("Cai"))
        .await
        .unwrap();
}

#[tokio::test]
async fn a_name_taken_back_before_another_is_chosen_is_given_back_with_its_pronouns() {
    let server = Server::start().await;
    let op = server.hire("op", Role::Operator).await;
    let nia = server.open("Nia").await;
    let intro = json!({ "name": "Cai", "pronouns": "he/him" });
    let seat = come(&server, None, Some(&nia.room), intro).await.unwrap();
    let mut table = Table {
        screens: vec![server.enter(&nia).await, server.enter(&seat).await],
        seats: vec![nia, seat],
    };
    let report = table.screens[0].report(person(1), "abuse").await;
    let case = server.claim(&op, &report).await;
    let action = server.act(&op, &case, "force-rename", json!({})).await;
    let screen = &mut table.screens[1];
    while names(screen) != ["Nia", "#1"] {
        screen.read().await.unwrap();
    }
    assert!(
        screen.last("lobby").unwrap()["players"][0]
            .get("pronouns")
            .is_none()
    );
    // They have no name to take now.
    let (_, view) = server.get(&case, &op).await;
    assert!(!view["measures"].to_string().contains("force-rename"));
    let path = format!("/api/moderation/actions/{action}/lift");
    let (status, _) = server
        .post(&path, &op, json!({ "reason": "My mistake." }))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    while names(screen) != ["Nia", "Cai"] {
        screen.read().await.unwrap();
    }
    assert_eq!(
        screen.last("lobby").unwrap()["players"][0]["pronouns"],
        "he/him"
    );
}

#[tokio::test]
async fn an_instance_for_minors_refuses_swearing_and_each_has_its_own_words() {
    let server = Server::start_with(|config| {
        config.public.safety = SafetyConfig::of(Preset::StrictForMinors);
        let own = NamesConfig {
            block: vec!["tapioca".to_owned()],
            ..NamesConfig::default()
        };
        config.names = Names::new(&own).unwrap();
    })
    .await;
    let room = server.open("Nia").await.room;
    for name in ["Bullsh1t", "Tapioca"] {
        assert_eq!(
            server.try_join(&room, name).await.err().unwrap(),
            "name-blocked"
        );
    }
    let usual = Server::start().await;
    let room = usual.open("Nia").await.room;
    for name in ["Bullsh1t", "Tapioca"] {
        usual.try_join(&room, name).await.unwrap();
    }
}

/// Every pack's words, by file: what a pack that's uploaded will be checked for.
#[test]
fn the_packs_that_come_with_hushfire_pass_the_checks() {
    fn read(folder: &std::path::Path, texts: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                read(&path, texts);
            } else if path.extension().is_some_and(|e| e == "ftl" || e == "yaml") {
                let text = std::fs::read_to_string(&path).unwrap();
                texts.push((path.display().to_string(), text));
            }
        }
    }
    let content = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let mut texts = Vec::new();
    read(&content, &mut texts);
    assert!(texts.len() > 10, "{}", texts.len());
    for (path, text) in texts {
        for line in text.lines() {
            let verdict = Names::default().text(line, NameRules::Strict);
            assert_eq!(verdict, Verdict::Allow, "{path}: {line}");
        }
    }
}
