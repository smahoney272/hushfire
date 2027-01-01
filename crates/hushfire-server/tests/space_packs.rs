//! Packs a space adds for itself (ADR 0100): who can, which words they can have, and where they're played.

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
#[path = "common/zips.rs"]
mod zips;

use axum::http::{Method, StatusCode};
use hushfire_server::names::{Names, NamesConfig};
use hushfire_server::packs::PackRules;
use serde_json::{Value, json};

use club::{Club, club};
use team::{SignedIn, born};
use zips::{GAME, lantern, scripted, scripted_at, send};

fn packs_of(space: &str) -> String {
    format!("/api/spaces/{space}/packs")
}

async fn look(club: &Club, who: &SignedIn, file: Vec<u8>) -> (StatusCode, Value) {
    let path = format!("{}/check", packs_of(&club.space));
    send(&club.server, Method::POST, &path, Some(who), file).await
}

/// Checks a pack and adds it, as the screen does.
async fn add(club: &Club, who: &SignedIn, file: Vec<u8>) -> String {
    let (status, report) = look(club, who, file.clone()).await;
    assert_eq!((status, &report["refused"]), (StatusCode::OK, &Value::Null));
    let fingerprint = report["pack"]["fingerprint"].as_str().unwrap().to_owned();
    let path = format!("{}/{fingerprint}", packs_of(&club.space));
    let (status, answer) = send(&club.server, Method::PUT, &path, Some(who), file).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    fingerprint
}

/// Opens a room for the pack's game, as Nia, in a place or in none.
async fn open(club: &Club, place: Value) -> (StatusCode, Value) {
    let mut body = json!({ "who": { "name": "Nia" }, "born": born(), "game": GAME });
    if !place.is_null() {
        body["place"] = place;
    }
    club.server.post("/api/rooms", &club.nia, body).await
}

#[tokio::test]
async fn a_spaces_pack_is_played_there_and_in_its_groups_and_nowhere_else() {
    let club = club().await;
    let group = club.group().await;
    let version = add(&club, &club.ana, lantern("", "")).await;
    let here = json!({ "space": club.space });
    assert_eq!(open(&club, here).await.0, StatusCode::CREATED);
    assert_eq!(
        open(&club, json!({ "group": group })).await.0,
        StatusCode::CREATED
    );
    let (status, refusal) = open(&club, Value::Null).await;
    let why = (StatusCode::BAD_REQUEST, &json!("bad-game"));
    assert_eq!((status, &refusal["reason"]), why);
    let other = club.server.make(&club.nia, "Early Birds", "Nia").await;
    let (status, refusal) = open(&club, json!({ "space": other })).await;
    assert_eq!((status, &refusal["reason"]), why);

    // Everyone in it is told, to name its games. Nobody else is.
    let bos = club.server.space(&club.bo, &club.space).await;
    assert_eq!(
        (&bos["games"], &bos["packs"]),
        (&json!([GAME]), &json!([version]))
    );
    assert_eq!(bos["adds_packs"], false);
    let (_, bos) = club
        .server
        .get(&format!("/api/groups/{group}"), &club.bo)
        .await;
    assert_eq!(
        (&bos["games"], &bos["packs"]),
        (&json!([GAME]), &json!([version]))
    );
    let others = club.server.space(&club.nia, &other).await;
    assert_eq!(
        (&others["games"], &others["packs"]),
        (&json!([]), &json!([]))
    );
    let asked = club
        .server
        .stranger(Method::GET, "/api/instance", Value::Null);
    let told = asked.await.1["content"].to_string();
    assert!(!told.contains(GAME) && !told.contains(&version), "{told}");

    // A lobby there is told of an update, and starts with it.
    let mut room = club.room_in(json!({ "space": club.space })).await;
    let lobby = room.screens[0].until("lobby").await;
    assert_eq!(lobby["game"], "werewolf");
}

#[tokio::test]
async fn only_those_who_run_a_space_and_whoever_they_let_add_packs() {
    let club = club().await;
    let at = packs_of(&club.space);
    for who in [&club.mo, &club.nia, &club.bo] {
        let (status, refusal) = look(&club, who, lantern("", "")).await;
        let why = (StatusCode::FORBIDDEN, &json!("not-allowed"));
        assert_eq!((status, &refusal["reason"]), why);
        assert_eq!(club.server.get(&at, who).await.0, StatusCode::FORBIDDEN);
    }
    // Nobody outside it is told it's there, the instance's team among them.
    assert_eq!(
        club.server.get(&at, &club.op).await.0,
        StatusCode::NOT_FOUND
    );
    let (status, _) = send(
        &club.server,
        Method::POST,
        &format!("{at}/check"),
        None,
        vec![],
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let role = json!({ "name": "Librarian", "can": ["add-packs"] });
    let path = format!("/api/spaces/{}/custom-roles", club.space);
    let (status, _) = club.server.post(&path, &club.ana, role).await;
    assert!(status.is_success());
    let view = club.server.space(&club.ana, &club.space).await;
    let role = &view["roles"]["custom"][0]["id"];
    let member = spaces::id_of(&view, "Bo");
    let giving = json!({ "member": member, "role": role, "has": true });
    let path = format!("/api/spaces/{}/give-custom", club.space);
    let (status, answer) = club.server.post(&path, &club.ana, giving).await;
    assert!(status.is_success(), "{answer}");
    let version = add(&club, &club.bo, lantern("", "")).await;
    let (_, packs) = club.server.get(&at, &club.bo).await;
    assert_eq!(packs[0]["fingerprint"], json!(version));

    let gone = json!({ "pack": "lantern" });
    let (status, _) = club
        .server
        .post(&format!("{at}/remove"), &club.bo, gone)
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(club.server.get(&at, &club.bo).await.1, json!([]));
    let path = format!("/api/spaces/{}/log", club.space);
    let (_, log) = club.server.get(&path, &club.ana).await;
    let entries = log["page"]["entries"].as_array().unwrap();
    let packs = entries
        .iter()
        .filter(|entry| entry["says"]["thing"] == "lantern");
    let packs: Vec<_> = packs.map(|entry| &entry["says"]["action"]).collect();
    assert_eq!(packs, ["pack-removed", "pack-installed"]);
}

#[tokio::test]
async fn a_pack_with_words_that_arent_allowed_isnt_added() {
    let mut club = club().await;
    let names = Names::new(&NamesConfig {
        block: vec!["tapioca".to_owned()],
        ..NamesConfig::default()
    });
    club.server.state = club.server.state.clone().with_names(names.unwrap());
    let from = "provenance:\n  adapted:\n    title: The tapioca watch\n    author: Someone\n    \
        url: https://example.org\n    licence: CC-BY-4.0\n";
    let (status, report) = look(&club, &club.ana, lantern("provenance: original\n", from)).await;
    assert_eq!(status, StatusCode::OK);
    let refused = json!({ "why": "words", "texts": ["The tapioca watch"] });
    assert_eq!(report["refused"], refused, "{report}");
}

#[tokio::test]
async fn the_instances_pack_comes_before_a_spaces_with_its_name() {
    let club = club().await;
    let (status, report) = look(&club, &club.ana, lantern("id: lantern", "id: werewolf")).await;
    let taken = json!({ "why": "name-taken" });
    assert_eq!((status, &report["refused"]), (StatusCode::OK, &taken));

    let own = add(&club, &club.ana, lantern("", "")).await;
    let everyones = lantern("1.0.0", "2.0.0");
    let path = "/api/console/packs";
    let check = format!("{path}/check");
    let (_, report) = send(
        &club.server,
        Method::POST,
        &check,
        Some(&club.op),
        everyones.clone(),
    )
    .await;
    let version = report["pack"]["fingerprint"].as_str().unwrap().to_owned();
    let put = format!("{path}/{version}");
    let (status, _) = send(&club.server, Method::PUT, &put, Some(&club.op), everyones).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let view = club.server.space(&club.bo, &club.space).await;
    assert_eq!(view["games"], json!([]));
    let (_, room) = open(&club, json!({ "space": club.space })).await;
    let mut nia = club
        .server
        .enter(&serde_json::from_value(room).unwrap())
        .await;
    assert_eq!(nia.until("lobby").await["pack"], json!(version));
    // The space still has its own, to take out.
    let (_, packs) = club.server.get(&packs_of(&club.space), &club.ana).await;
    assert_eq!(packs[0]["fingerprint"], json!(own));
    // It can't be updated, as it isn't what's played.
    let (_, report) = look(&club, &club.ana, lantern("1.0.0", "3.0.0")).await;
    assert_eq!(report["refused"], taken);
}

#[tokio::test]
async fn an_instance_can_keep_packs_to_its_operators() {
    let mut club = club().await;
    add(&club, &club.ana, lantern("", "")).await;
    let rules = PackRules {
        in_spaces: false,
        ..PackRules::default()
    };
    club.server.state = club.server.state.clone().with_packs(rules);
    let view = club.server.space(&club.ana, &club.space).await;
    assert_eq!(
        (&view["games"], &view["adds_packs"]),
        (&json!([]), &json!(false))
    );
    let (status, _) = look(&club, &club.ana, lantern("", "")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(
        open(&club, json!({ "space": club.space })).await.0,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn a_deleted_spaces_packs_are_deleted_once_nobody_could_need_them() {
    let club = club().await;
    let version = add(&club, &club.ana, lantern("", "")).await;
    let state = &club.server.state;
    let path = format!("/api/spaces/{}/delete", club.space);
    let (status, answer) = club.server.post(&path, &club.ana, json!({})).await;
    assert!(status.is_success(), "{answer}");
    let sweep = || hushfire_server::packs::sweep(&state.db, &state.tenant.id, 30);
    assert_eq!(sweep().await.unwrap(), 0);
    let fetch = format!("/api/packs/{version}");
    assert_eq!(
        club.server
            .stranger(Method::GET, &fetch, Value::Null)
            .await
            .0,
        StatusCode::OK
    );
    club.server
        .sql("UPDATE packs SET unused_since = unused_since - interval '31 days'")
        .await;
    assert_eq!(sweep().await.unwrap(), 1);
}

/// Asks for the pack to be offered to everyone, or stops.
async fn ask(club: &Club, who: &SignedIn, ask: bool) -> StatusCode {
    let path = format!("{}/ask", packs_of(&club.space));
    let body = json!({ "pack": "lantern", "ask": ask });
    club.server.post(&path, who, body).await.0
}

const ASKED: &str = "/api/console/packs/asked";

async fn waiting(club: &Club) -> Value {
    let (status, packs) = club.server.get(ASKED, &club.op).await;
    assert_eq!(status, StatusCode::OK, "{packs}");
    packs
}

/// Answers a space that asked for everyone to have its pack.
async fn answer(club: &Club, version: &str, refuse: Option<&str>) -> (StatusCode, Value) {
    let (space, everyone) = (&club.space, true);
    let body =
        json!({ "space": space, "fingerprint": version, "everyone": everyone, "refuse": refuse });
    club.server.post(ASKED, &club.op, body).await
}

/// Answers a space that asked for a pack with scripts for itself.
async fn decide(club: &Club, version: &str, refuse: Option<&str>) -> (StatusCode, Value) {
    let (space, everyone) = (&club.space, false);
    let body =
        json!({ "space": space, "fingerprint": version, "everyone": everyone, "refuse": refuse });
    club.server.post(ASKED, &club.op, body).await
}

#[tokio::test]
async fn a_space_asks_for_its_pack_to_be_everyones_and_an_operator_decides() {
    let club = club().await;
    let first = add(&club, &club.ana, lantern("", "")).await;
    assert_eq!(waiting(&club).await, json!([]));
    assert_eq!(ask(&club, &club.bo, true).await, StatusCode::FORBIDDEN);
    assert_eq!(ask(&club, &club.ana, true).await, StatusCode::NO_CONTENT);
    let asked = waiting(&club).await;
    assert_eq!(asked[0]["space_name"], "Night Owls");
    assert_eq!(asked[0]["report"]["pack"]["id"], "lantern");
    assert_eq!(asked[0]["report"]["refused"], Value::Null);
    let (_, dashboard) = club.server.get("/api/console", &club.op).await;
    assert_eq!(dashboard["packs"], 1);
    // Only an operator sees them or answers.
    assert_eq!(
        club.server.get(ASKED, &club.ana).await.0,
        StatusCode::FORBIDDEN
    );
    let body = json!({ "space": club.space, "fingerprint": first, "refuse": null });
    assert_eq!(
        club.server.post(ASKED, &club.ana, body).await.0,
        StatusCode::FORBIDDEN
    );

    assert_eq!(
        answer(&club, &first, Some("  ")).await.1["reason"],
        "no-reason"
    );
    let (status, _) = answer(&club, &first, Some("It needs a French translation.")).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(waiting(&club).await, json!([]));
    let (_, packs) = club.server.get(&packs_of(&club.space), &club.ana).await;
    let refused = json!({ "at": "refused", "because": "It needs a French translation." });
    assert_eq!(packs[0]["asked"], refused);

    // They ask again with a new version. An answer about the old one isn't about that.
    let second = add(&club, &club.ana, lantern("1.0.0", "1.0.1")).await;
    ask(&club, &club.ana, true).await;
    assert_eq!(
        answer(&club, &first, None).await.1["reason"],
        "pack-changed"
    );
    assert_eq!(answer(&club, &second, None).await.0, StatusCode::NO_CONTENT);
    let asked = club
        .server
        .stranger(Method::GET, "/api/instance", Value::Null);
    assert_eq!(asked.await.1["content"]["packs"], json!([second]));
    let (_, packs) = club.server.get(&packs_of(&club.space), &club.ana).await;
    assert_eq!(packs, json!([]));
    assert_eq!(open(&club, Value::Null).await.0, StatusCode::CREATED);
}

#[tokio::test]
async fn a_space_can_stop_asking() {
    let club = club().await;
    let version = add(&club, &club.ana, lantern("", "")).await;
    ask(&club, &club.ana, true).await;
    assert_eq!(ask(&club, &club.ana, false).await, StatusCode::NO_CONTENT);
    assert_eq!(waiting(&club).await, json!([]));
    assert_eq!(answer(&club, &version, None).await.0, StatusCode::CONFLICT);
    let (_, packs) = club.server.get(&packs_of(&club.space), &club.ana).await;
    assert_eq!(packs[0]["asked"], Value::Null);
}

async fn count(club: &Club, query: &'static str) -> i64 {
    let counted = sqlx::query_scalar(query).fetch_one(&club.server.owner);
    counted.await.unwrap()
}

/// Reports a pack on the web form, as someone who isn't signed in.
async fn report(club: &Club, version: &str, category: &str) -> (StatusCode, Value) {
    let words = "It names a real person.";
    let body = json!({ "category": category, "words": words, "pack": version });
    let sent = club.server.stranger(Method::POST, "/api/reports", body);
    sent.await
}

#[tokio::test]
async fn a_reported_pack_is_taken_down_everywhere_and_can_only_come_back_if_thats_undone() {
    let club = club().await;
    let version = add(&club, &club.ana, lantern("", "")).await;
    let here = json!({ "space": club.space });
    let (status, room) = open(&club, here.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{room}");
    let mut nia = club
        .server
        .enter(&serde_json::from_value(room).unwrap())
        .await;
    assert_eq!(nia.until("lobby").await["pack"], version.as_str());
    assert_eq!(
        report(&club, "sha256:none", "other").await.0,
        StatusCode::BAD_REQUEST
    );
    // Anyone can report one, so that alone holds nobody.
    let (status, made) = report(&club, &version, "child-safety").await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let holds = "SELECT count(*) FROM moderation_actions WHERE kind = 'protective-hold'";
    assert_eq!(count(&club, holds).await, 0);
    report(&club, &version, "content-policy").await;
    nia.settle().await;
    nia.heard.clear();
    let case = format!("/api/moderation/cases/{}", made["report"].as_str().unwrap());

    let claim = club
        .server
        .post(&format!("{case}/claim"), &club.mo, json!({}))
        .await;
    assert_eq!(
        claim.0,
        StatusCode::NOT_FOUND,
        "it's for the instance's team"
    );
    let claim = club
        .server
        .post(&format!("{case}/claim"), &club.op, json!({}))
        .await;
    let (status, view) = claim;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(view["reports"].as_array().unwrap().len(), 2);
    let kept = &view["reports"][0]["evidence"]["pack"];
    assert_eq!(
        (&kept["id"], &kept["whole"]),
        (&json!("lantern"), &json!(true))
    );
    assert!(kept["words"].as_str().unwrap().contains("[en] "));
    let measures = view["measures"].as_array().unwrap();
    assert!(measures.contains(&json!("unpublish-pack")), "{view}");

    let act = json!({ "kind": "unpublish-pack", "reason": "It names a real person." });
    let (status, view) = club
        .server
        .post(&format!("{case}/actions"), &club.op, act)
        .await;
    assert_eq!(status, StatusCode::OK, "{view}");
    let measures = view["measures"].as_array().unwrap();
    assert!(!measures.contains(&json!("unpublish-pack")), "{view}");
    assert_eq!(open(&club, here).await.0, StatusCode::BAD_REQUEST);
    let fetched = format!("/api/packs/{version}");
    let fetched = club.server.stranger(Method::GET, &fetched, Value::Null);
    assert_eq!(fetched.await.0, StatusCode::NOT_FOUND);
    let (_, look) = look(&club, &club.ana, lantern("", "")).await;
    assert_eq!(look["refused"]["why"], "taken-down");
    // The lobby that was going to play it is told at once.
    let lobby = nia.until("lobby").await;
    assert_eq!((&lobby["most"], &lobby["pack"]), (&json!(0), &Value::Null));
    // Whoever added it is told why, and the space's log says it went.
    let told = "SELECT count(*) FROM moderation_actions
                WHERE kind = 'unpublish-pack' AND subject IS NOT NULL";
    assert_eq!(count(&club, told).await, 1);
    let logged = "SELECT count(*) FROM audit_log WHERE action = 'pack-removed' AND level = 'space'";
    assert_eq!(count(&club, logged).await, 1);
}

#[tokio::test]
async fn only_whoever_added_a_pack_has_it_in_their_accounts_data() {
    let club = club().await;
    add(&club, &club.ana, lantern("", "")).await;
    let download = "/api/account/data";
    let (_, anas) = club.server.get(download, &club.ana).await;
    let name = &anas["spaces"][0]["name"];
    assert!(name.is_string(), "{anas}");
    assert_eq!(
        anas["packs"],
        json!([{ "space": name, "pack": "lantern", "asked": false }])
    );
    // The rest of the space can play it, but aren't told who added it.
    let (_, bos) = club.server.get(download, &club.bo).await;
    assert_eq!(bos["packs"], json!([]));
}

/// The packs with scripts a space has asked for, as version and where each is.
async fn requests(club: &Club) -> Vec<(Value, Value)> {
    let path = format!("{}/requests", packs_of(&club.space));
    let (status, all) = club.server.get(&path, &club.ana).await;
    assert_eq!(status, StatusCode::OK, "{all}");
    let each = all.as_array().unwrap().iter();
    let of = |r: &Value| (r["report"]["pack"]["version"].clone(), r["asked"].clone());
    each.map(of).collect()
}

/// Asks for a pack with scripts, as the screen does.
async fn want(club: &Club, file: Vec<u8>) -> String {
    let (status, report) = look(club, &club.ana, file.clone()).await;
    let found = (&report["refused"], &report["waits"]);
    assert_eq!(
        (status, found),
        (StatusCode::OK, (&Value::Null, &json!(true)))
    );
    let version = report["pack"]["fingerprint"].as_str().unwrap().to_owned();
    let path = format!("{}/{version}", packs_of(&club.space));
    let (status, said) = send(&club.server, Method::PUT, &path, Some(&club.ana), file).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{said}");
    version
}

#[tokio::test]
async fn a_space_has_a_pack_with_scripts_once_an_operator_agrees() {
    let club = club().await;
    let version = want(&club, scripted("1 + 1")).await;
    // Nobody plays it yet, and only those who add packs are told it's been asked for.
    assert_eq!(
        club.server.space(&club.bo, &club.space).await["games"],
        json!([])
    );
    let game = json!({ "space": club.space });
    assert_eq!(open(&club, game.clone()).await.0, StatusCode::BAD_REQUEST);
    let waits = json!({ "at": "waiting" });
    assert_eq!(requests(&club).await, [(json!("1.0.0"), waits.clone())]);
    let path = format!("{}/requests", packs_of(&club.space));
    assert_eq!(
        club.server.get(&path, &club.mo).await.0,
        StatusCode::FORBIDDEN
    );
    let (_, data) = club.server.get("/api/account/data", &club.ana).await;
    assert_eq!(data["packs"][0]["asked"], json!(true), "{data}");

    // The operator reads it.
    let queue = waiting(&club).await;
    assert_eq!(queue[0]["everyone"], json!(false));
    let scripts = &queue[0]["report"]["pack"]["scripts"];
    assert_eq!(scripts[0]["source"], json!("1 + 1"), "{queue}");
    let (_, dashboard) = club.server.get("/api/console", &club.op).await;
    assert_eq!(dashboard["packs"], json!(1));
    // Agreeing to offer it to everyone isn't what was asked.
    assert_eq!(answer(&club, &version, None).await.0, StatusCode::CONFLICT);
    assert_eq!(
        decide(&club, &version, None).await.0,
        StatusCode::NO_CONTENT
    );

    // The space has it, and nobody else does.
    assert_eq!(open(&club, game).await.0, StatusCode::CREATED);
    assert_eq!(open(&club, Value::Null).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(requests(&club).await, []);
    assert_eq!(waiting(&club).await, json!([]));
    let (_, data) = club.server.get("/api/account/data", &club.ana).await;
    assert_eq!(data["packs"][0]["asked"], json!(false), "{data}");

    // The version it has carries on while another waits, and when that's refused.
    let newer = want(&club, scripted_at("2.0.0", "2 + 2")).await;
    let refused = decide(&club, &newer, Some("It does nothing new.")).await;
    assert_eq!(refused.0, StatusCode::NO_CONTENT, "{}", refused.1);
    let no = json!({ "at": "refused", "because": "It does nothing new." });
    assert_eq!(requests(&club).await, [(json!("2.0.0"), no)]);
    let (_, has) = club.server.get(&packs_of(&club.space), &club.ana).await;
    assert_eq!(has[0]["version"], json!("1.0.0"));
    // Asking again takes the no's place, and asking can be taken back.
    want(&club, scripted_at("2.0.0", "2 + 3")).await;
    assert_eq!(requests(&club).await, [(json!("2.0.0"), waits)]);
    let gone = json!({ "pack": "lantern" });
    let withdrawn = club.server.post(&path, &club.ana, gone).await;
    assert_eq!(withdrawn.0, StatusCode::NO_CONTENT);
    assert_eq!(requests(&club).await, []);
    assert_eq!(waiting(&club).await, json!([]));

    let path = format!("/api/spaces/{}/log", club.space);
    let (_, log) = club.server.get(&path, &club.ana).await;
    let entries = log["page"]["entries"].as_array().unwrap().iter();
    let packs = entries.filter(|entry| entry["says"]["thing"] == "lantern");
    let said: Vec<_> = packs.map(|entry| &entry["says"]["action"]).collect();
    let asked = ["pack-wanted", "pack-refused", "pack-wanted"];
    assert_eq!(said[..3], asked);
    assert_eq!(said[3..], ["pack-installed", "pack-wanted"]);
}

#[tokio::test]
async fn a_pack_that_cant_be_added_isnt_asked_for_either() {
    let club = club().await;
    let (_, report) = look(&club, &club.ana, scripted("sleep(60)")).await;
    assert_eq!(report["refused"], json!({ "why": "broken" }));
    assert_eq!(report["waits"], json!(false));
    // One with no scripts doesn't wait for anyone.
    let (_, report) = look(&club, &club.ana, lantern("", "")).await;
    assert_eq!(report["waits"], json!(false));
    // Once the whole instance has one of the name, a yes is too late.
    let version = want(&club, scripted("1 + 1")).await;
    let everyones = lantern("1.0.0", "3.0.0");
    let path = "/api/console/packs";
    let check = format!("{path}/check");
    let sent = send(
        &club.server,
        Method::POST,
        &check,
        Some(&club.op),
        everyones.clone(),
    )
    .await;
    let theirs = sent.1["pack"]["fingerprint"].as_str().unwrap();
    let put = format!("{path}/{theirs}");
    let sent = send(&club.server, Method::PUT, &put, Some(&club.op), everyones).await;
    assert_eq!(sent.0, StatusCode::NO_CONTENT);
    assert_eq!(decide(&club, &version, None).await.0, StatusCode::CONFLICT);
}

const PUBLISHERS: &str = "/api/console/publishers";

/// Trusts Ana, who owns the space, or stops.
async fn trust(club: &Club, trusted: bool) {
    let body = json!({ "who": "ana@example.org", "trusted": trusted });
    let (status, said) = club.server.post(PUBLISHERS, &club.op, body).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{said}");
}

/// The packs everyone here can play, which is nothing if there are none.
async fn everyones(club: &Club) -> Value {
    let path = "/api/instance";
    let (_, instance) = club.server.stranger(Method::GET, path, Value::Null).await;
    instance["content"]["packs"].clone()
}

#[tokio::test]
async fn only_operators_see_and_change_whos_trusted() {
    let club = club().await;
    let body = json!({ "who": "ana@example.org", "trusted": true });
    for who in [&club.ana, &club.mo, &club.bo] {
        let asked = club.server.get(PUBLISHERS, who).await;
        assert_eq!(asked.0, StatusCode::FORBIDDEN);
        let sent = club.server.post(PUBLISHERS, who, body.clone()).await;
        assert_eq!(sent.0, StatusCode::FORBIDDEN);
    }
    let nobody = json!({ "who": "nobody@example.org", "trusted": true });
    let (status, refusal) = club.server.post(PUBLISHERS, &club.op, nobody).await;
    let why = (StatusCode::NOT_FOUND, &json!("no-account"));
    assert_eq!((status, &refusal["reason"]), why);

    // Trusting someone twice is said once.
    trust(&club, true).await;
    trust(&club, true).await;
    let (_, trusted) = club.server.get(PUBLISHERS, &club.op).await;
    assert_eq!(trusted.as_array().unwrap().len(), 1);
    assert_eq!(trusted[0]["address"], "ana@example.org");
    let (_, data) = club.server.get("/api/account/data", &club.ana).await;
    assert_eq!(data["trusted_publisher"], true);
    trust(&club, false).await;
    let (_, trusted) = club.server.get(PUBLISHERS, &club.op).await;
    assert_eq!(trusted, json!([]));
    let (_, log) = club.server.get("/api/console/log", &club.op).await;
    let entries = log["entries"].as_array().unwrap().iter();
    let said = entries.map(|entry| &entry["says"]["action"]);
    let said: Vec<_> = said
        .filter(|a| a.to_string().contains("publisher"))
        .collect();
    assert_eq!(said, ["publisher-untrusted", "publisher-trusted"]);
}

#[tokio::test]
async fn a_trusted_publishers_scripts_dont_wait() {
    let club = club().await;
    // One that was waiting is out of the queue once they add it themselves.
    want(&club, scripted("1 + 1")).await;
    trust(&club, true).await;
    let (_, report) = look(&club, &club.ana, scripted("1 + 1")).await;
    assert_eq!(
        (&report["waits"], &report["trusted"]),
        (&json!(false), &json!(true))
    );
    add(&club, &club.ana, scripted("1 + 1")).await;
    assert_eq!(waiting(&club).await, json!([]));
    assert_eq!(requests(&club).await, []);
    let here = json!({ "space": club.space });
    assert_eq!(open(&club, here).await.0, StatusCode::CREATED);
    // It's still checked, and it's still the space's alone.
    let (_, report) = look(&club, &club.ana, scripted("sleep(60)")).await;
    assert_eq!(report["refused"], json!({ "why": "broken" }));
    assert_eq!(report["trusted"], false);
    assert_eq!(open(&club, Value::Null).await.0, StatusCode::BAD_REQUEST);

    // What they published stays once they aren't trusted, and the next one waits.
    trust(&club, false).await;
    let (_, has) = club.server.get(&packs_of(&club.space), &club.ana).await;
    assert_eq!(has[0]["version"], "1.0.0");
    want(&club, scripted_at("2.0.0", "2 + 2")).await;
}

#[tokio::test]
async fn a_trusted_publisher_offers_a_pack_to_everyone_at_once() {
    let club = club().await;
    let version = add(&club, &club.ana, lantern("", "")).await;
    let (_, has) = club.server.get(&packs_of(&club.space), &club.ana).await;
    assert_eq!(has[0]["trusted"], false);
    trust(&club, true).await;
    let (_, has) = club.server.get(&packs_of(&club.space), &club.ana).await;
    assert_eq!(has[0]["trusted"], true);
    assert_eq!(ask(&club, &club.ana, true).await, StatusCode::NO_CONTENT);
    assert_eq!(everyones(&club).await, json!([version]));
    assert_eq!(waiting(&club).await, json!([]));
    let (_, has) = club.server.get(&packs_of(&club.space), &club.ana).await;
    assert_eq!(has, json!([]));
    assert_eq!(open(&club, Value::Null).await.0, StatusCode::CREATED);
    // The instance's log says who, for its operators.
    let (_, log) = club.server.get("/api/console/log", &club.op).await;
    let says = &log["entries"][0]["says"];
    assert_eq!(
        (&says["action"], &says["thing"]),
        (&json!("pack-installed"), &json!("lantern"))
    );
    let (_, trusted) = club.server.get(PUBLISHERS, &club.op).await;
    assert_eq!(says["by"]["account"], trusted[0]["account"]);
}

#[tokio::test]
async fn a_trusted_publishers_pack_waits_if_it_would_replace_the_instances() {
    let club = club().await;
    add(&club, &club.ana, lantern("1.0.0", "2.0.0")).await;
    // The instance has one with its name now.
    let theirs = lantern("", "");
    let check = "/api/console/packs/check";
    let op = Some(&club.op);
    let (_, report) = send(&club.server, Method::POST, check, op, theirs.clone()).await;
    let version = report["pack"]["fingerprint"].clone();
    let put = format!("/api/console/packs/{}", version.as_str().unwrap());
    let (status, _) = send(&club.server, Method::PUT, &put, op, theirs).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    trust(&club, true).await;
    assert_eq!(ask(&club, &club.ana, true).await, StatusCode::NO_CONTENT);
    assert_eq!(everyones(&club).await, json!([version]));
    assert_eq!(waiting(&club).await.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_trusted_publishers_pack_waits_if_strict_places_wouldnt_have_its_words() {
    let mut club = club().await;
    let from = "provenance:\n  adapted:\n    title: The tapioca watch\n    author: Someone\n    \
        url: https://example.org\n    licence: CC-BY-4.0\n";
    add(&club, &club.ana, lantern("provenance: original\n", from)).await;
    trust(&club, true).await;
    let names = Names::new(&NamesConfig {
        block: vec!["tapioca".to_owned()],
        ..NamesConfig::default()
    });
    club.server.state = club.server.state.clone().with_names(names.unwrap());
    assert_eq!(ask(&club, &club.ana, true).await, StatusCode::NO_CONTENT);
    assert_eq!(everyones(&club).await, Value::Null);
    assert_eq!(waiting(&club).await.as_array().unwrap().len(), 1);
}
