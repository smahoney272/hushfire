//! Seats in listed games (ADR 0116): who can have one, who's told of whom, and everyone who's kept out without being
//! told why.

#![allow(clippy::unwrap_used, reason = "tests may panic on setup failures")]

#[path = "common/club.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod club;
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod common;
#[path = "common/listed.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod listed;
#[path = "common/spaces.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod spaces;
#[path = "common/team.rs"]
#[allow(dead_code, reason = "shared with tests that need more of it")]
mod team;

use axum::http::{Method, StatusCode};
use hushfire_server::db;
use hushfire_server::moderation::blocks;
use serde_json::{Value, json};

use listed::{Listing, game_saying, search, titles};
use team::SignedIn;

/// Someone asking for a seat, or taking one.
async fn takes(listing: &Listing, who: &SignedIn, path: &str, called: &str) -> (StatusCode, Value) {
    let body = json!({ "called": called, "note": "" });
    let server = &listing.club.server;
    server.post(&format!("{path}/seat"), who, body).await
}

async fn seated(listing: &Listing, who: &SignedIn, path: &str, called: &str) {
    let (status, answer) = takes(listing, who, path, called).await;
    assert_eq!(status, StatusCode::CREATED, "{called}: {answer}");
}

async fn cant(listing: &Listing, who: &SignedIn, path: &str, called: &str) -> String {
    let (status, answer) = takes(listing, who, path, called).await;
    assert!(!status.is_success(), "{called}: {answer}");
    answer["reason"].as_str().unwrap().to_owned()
}

/// How many seats are free, and what became of theirs, as someone's shown it.
async fn sees(listing: &Listing, who: &SignedIn, path: &str) -> (u64, Value) {
    let (status, page) = listing.club.server.get(path, who).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    (page["free"].as_u64().unwrap(), page["seat"].clone())
}

/// Everyone with a seat or asking for one, as Nia sees them.
async fn coming(listing: &Listing, path: &str) -> Vec<(String, String)> {
    let nia = &listing.club.nia;
    let (status, all) = listing.club.server.get(&format!("{path}/seats"), nia).await;
    assert_eq!(status, StatusCode::OK, "{all}");
    let text = |seat: &Value, what: &str| seat[what].as_str().unwrap().to_owned();
    let one = |seat: &Value| (text(seat, "called"), text(seat, "state"));
    all.as_array().unwrap().iter().map(one).collect()
}

/// Nia answers someone.
async fn answers(listing: &Listing, path: &str, called: &str, act: &str) -> (StatusCode, Value) {
    let (server, nia) = (&listing.club.server, &listing.club.nia);
    let (_, all) = server.get(&format!("{path}/seats"), nia).await;
    let theirs = all.as_array().unwrap().iter();
    let seat = theirs.clone().find(|seat| seat["called"] == called);
    let id = seat.unwrap()["id"].as_str().unwrap();
    let act = format!("{path}/seats/{id}/{act}");
    server.post(&act, nia, Value::Null).await
}

fn is(called: &str, state: &str) -> (String, String) {
    (called.to_owned(), state.to_owned())
}

/// Someone who has an account, two days old.
async fn someone(listing: &Listing, name: &str) -> SignedIn {
    let who = listing.club.server.sign_up(name).await;
    listing.age_accounts().await;
    who
}

#[tokio::test]
async fn whoever_takes_a_free_seat_has_it_until_they_leave() {
    let listing = Listing::new().await;
    let (server, sol) = (&listing.club.server, &listing.sol);
    let path = listing
        .made(game_saying(3, "Two chairs", json!({ "seats": 2 })))
        .await;
    assert_eq!(sees(&listing, sol, &path).await, (2, Value::Null));
    seated(&listing, sol, &path, "Sol").await;
    assert_eq!(sees(&listing, sol, &path).await, (1, json!("playing")));
    assert_eq!(cant(&listing, sol, &path, "Sol").await, "has-seat");
    seated(&listing, &listing.club.bo, &path, "Bo").await;
    assert_eq!(
        coming(&listing, &path).await,
        [is("Sol", "playing"), is("Bo", "playing")]
    );

    // It's full, so it isn't found by anyone who wants a chair.
    let cai = &listing.club.cai;
    let free = search(&json!({ "free": true }));
    assert_eq!(titles(&listing.search(cai, free.clone()).await), [""; 0]);
    // It's last of those that fit best, however soon it is.
    listing
        .made(game_saying(24 * 20, "Far off", json!({})))
        .await;
    let mut fit = search(&json!({}));
    fit["order"] = json!("fit");
    let fit = titles(&listing.search(cai, fit).await);
    assert_eq!(fit, ["Far off", "Two chairs"]);
    listing
        .made(game_saying(4, "Later", json!({ "seats": 2 })))
        .await;

    let leave = format!("{path}/leave");
    server.done(&leave, sol, Value::Null).await;
    assert_eq!(listing.no(sol, &leave, Value::Null).await, "not-found");
    assert_eq!(sees(&listing, sol, &path).await, (1, Value::Null));
    assert_eq!(
        titles(&listing.search(cai, free).await),
        ["Two chairs", "Later", "Far off"]
    );
}

#[tokio::test]
async fn whoever_runs_the_game_answers_those_who_ask() {
    let listing = Listing::new().await;
    let (server, sol, bo) = (&listing.club.server, &listing.sol, &listing.club.bo);
    let asks = json!({ "seats": 2, "taking": "request" });
    let path = listing.made(game_saying(3, "Ask first", asks)).await;
    let body = json!({ "called": "Sol", "note": " I'm new,  teach me " });
    let asked = server.done(&format!("{path}/seat"), sol, body).await;
    assert_eq!(asked, json!({ "seat": "asked" }));
    seated(&listing, bo, &path, "Bo").await;
    // Nobody has a seat until they're given it.
    assert_eq!(sees(&listing, sol, &path).await, (2, json!("asked")));
    let (_, all) = server
        .get(&format!("{path}/seats"), &listing.club.nia)
        .await;
    assert_eq!(all[0]["note"], "I'm new, teach me");

    let (status, _) = answers(&listing, &path, "Sol", "accept").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = answers(&listing, &path, "Bo", "refuse").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(sees(&listing, sol, &path).await, (1, json!("playing")));
    assert_eq!(sees(&listing, bo, &path).await, (1, json!("refused")));
    assert_eq!(coming(&listing, &path).await, [is("Sol", "playing")]);
    // They can't ask again, even by leaving first.
    assert_eq!(cant(&listing, bo, &path, "Bo").await, "has-seat");
    let leave = format!("{path}/leave");
    assert_eq!(listing.no(bo, &leave, Value::Null).await, "not-found");

    // A seat can be taken back too.
    answers(&listing, &path, "Sol", "refuse").await;
    assert_eq!(sees(&listing, sol, &path).await, (2, json!("refused")));
}

#[tokio::test]
async fn nobody_else_learns_whos_coming() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = listing.made(game_saying(3, "Quiet", json!({}))).await;
    seated(&listing, &listing.sol, &path, "Sol").await;
    let (_, all) = club.server.get(&format!("{path}/seats"), &club.nia).await;
    let seat = all[0]["id"].as_str().unwrap().to_owned();
    // A seat's own id says nothing about whoever has it.
    let keys: Vec<&String> = all[0].as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "answers",
            "called",
            "id",
            "note",
            "record",
            "regular",
            "standby",
            "state",
            "still_coming",
            "turnout",
            "until"
        ]
    );
    // Not even the space's owner and moderator, or someone who has a seat.
    for who in [&listing.sol, &club.bo, &club.ana, &club.mo] {
        let (status, _) = club.server.get(&format!("{path}/seats"), who).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        for act in ["accept", "refuse", "turnout"] {
            let act = format!("{path}/seats/{seat}/{act}");
            let body = json!({ "counts": false });
            assert_eq!(listing.no(who, &act, body).await, "not-found");
        }
    }
    let (_, page) = club.server.get(&path, &club.bo).await;
    assert!(!page.to_string().contains("Sol"), "{page}");
    // Someone else's listing isn't a way to answer for this one.
    let other = listing.made(game_saying(4, "Other", json!({}))).await;
    let act = format!("{other}/seats/{seat}/refuse");
    assert_eq!(listing.no(&club.nia, &act, Value::Null).await, "not-found");
    for (method, end) in [
        (Method::GET, "seats"),
        (Method::POST, "seat"),
        (Method::POST, "leave"),
    ] {
        let body = json!({ "called": "Eve", "note": "" });
        let (status, _) = club
            .server
            .stranger(method, &format!("{path}/{end}"), body)
            .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{end}");
    }
}

#[tokio::test]
async fn someone_a_game_isnt_for_cant_have_a_seat_and_isnt_told_why() {
    let listing = Listing::new().await;
    let (server, sol) = (&listing.club.server, &listing.sol);
    let path = listing
        .made(game_saying(3, "Two chairs", json!({ "seats": 2 })))
        .await;
    assert_eq!(
        cant(&listing, &listing.club.nia, &path, "Me").await,
        "not-found"
    );
    seated(&listing, sol, &path, "Sol").await;
    seated(&listing, &listing.club.bo, &path, "Bo").await;

    // Nia and Sol are kept apart, so the seat goes to whoever wants it next.
    let block = "INSERT INTO blocks (tenant, blocker, blocked, known_as)
               SELECT o.tenant, o.account, t.account, 'Someone' FROM account_methods AS o
               JOIN account_methods AS t ON t.tenant = o.tenant
               WHERE o.subject = 'nia@example.org' AND t.subject = 'sol@example.org'";
    server.sql(block).await;
    let never = "/api/listings/0198c0de-0000-7000-8000-000000000000";
    assert_eq!(
        cant(&listing, sol, &path, "Sol").await,
        cant(&listing, sol, never, "Sol").await
    );
    let (_, games) = server.get("/api/seats", sol).await;
    assert_eq!(games, json!([]));
    seated(&listing, &listing.club.cai, &path, "Cai").await;
    assert_eq!(
        coming(&listing, &path).await,
        [is("Bo", "playing"), is("Cai", "playing")]
    );
    // It isn't theirs to give up any more.
    let leave = format!("{path}/leave");
    assert_eq!(listing.no(sol, &leave, Value::Null).await, "not-found");
}

#[tokio::test]
async fn members_of_the_space_can_be_let_in_at_once_while_others_ask() {
    let listing = Listing::new().await;
    let (server, sol, bo) = (&listing.club.server, &listing.sol, &listing.club.bo);
    let members = json!({ "taking": "members" });
    let path = listing.made(game_saying(3, "Ours first", members)).await;
    for (who, way, seat) in [(bo, "instant", "playing"), (sol, "request", "asked")] {
        let (_, page) = server.get(&path, who).await;
        assert_eq!(page["way"], way);
        // Looking for games that let them in at once finds it only if it does.
        let quick = search(&json!({ "taking": "instant" }));
        let found = titles(&listing.search(who, quick).await).len();
        assert_eq!(found, usize::from(way == "instant"));
        seated(&listing, who, &path, "Someone").await;
        assert_eq!(sees(&listing, who, &path).await.1, seat);
        server
            .done(&format!("{path}/leave"), who, Value::Null)
            .await;
    }
}

#[tokio::test]
async fn only_whoever_runs_the_game_reads_the_answers_to_its_questions() {
    let listing = Listing::new().await;
    let (server, sol) = (&listing.club.server, &listing.sol);
    let asks = json!({ "questions": [" Played  before? ", "", "Is a break all right?", "Played before?"] });
    let path = listing.made(game_saying(3, "Asks", asks)).await;
    let (_, page) = server.get(&path, sol).await;
    let asked = json!(["Played before?", "Is a break all right?"]);
    assert_eq!(page["says"]["questions"], asked);
    let answer = |question: &str, answer: &str| json!({ "question": question, "answer": answer });
    let wants = |answers: Value| json!({ "called": "Sol", "note": "", "answers": answers });
    let seat = format!("{path}/seat");
    let break_ = "Is a break all right?";
    for (said, why) in [
        ("a".repeat(201), "bad-note"),
        ("Tapioca".to_owned(), "note-blocked"),
    ] {
        let body = wants(json!([answer(break_, &said)]));
        assert_eq!(listing.no(sol, &seat, body).await, why);
    }
    // Something it doesn't ask, or that they left, isn't passed on.
    let said = [
        answer("Your address?", "Here"),
        answer(break_, " Yes "),
        answer("Played before?", " "),
    ];
    server.done(&seat, sol, wants(json!(said))).await;
    let (_, all) = server
        .get(&format!("{path}/seats"), &listing.club.nia)
        .await;
    assert_eq!(all[0]["answers"], json!([answer(break_, "Yes")]));
    for who in [sol, &listing.club.bo] {
        let (_, page) = server.get(&path, who).await;
        assert!(!page.to_string().contains("Yes"), "{page}");
    }
    // They go when they're told no.
    let refuse = format!("{path}/seats/{}/refuse", all[0]["id"].as_str().unwrap());
    server.done(&refuse, &listing.club.nia, Value::Null).await;
    let (_, data) = server.get("/api/account/data", sol).await;
    assert!(!data.to_string().contains("Is a break"), "{data}");
}

#[tokio::test]
async fn a_name_and_a_note_are_checked() {
    let listing = Listing::new().await;
    let sol = &listing.sol;
    let path = listing.made(game_saying(3, "Quiet", json!({}))).await;
    for (called, why) in [
        ("", "bad-name"),
        ("Tapioca", "name-blocked"),
        ("NIA", "name-taken"),
        ("Ana", "name-taken"),
    ] {
        assert_eq!(cant(&listing, sol, &path, called).await, why);
    }
    for (note, why) in [
        ("a".repeat(301), "bad-note"),
        ("Tapioca".to_owned(), "note-blocked"),
    ] {
        let body = json!({ "called": "Sol", "note": note });
        assert_eq!(listing.no(sol, &format!("{path}/seat"), body).await, why);
    }
}

#[tokio::test]
async fn someone_can_have_a_seat_in_ten_games_and_sees_their_own() {
    let listing = Listing::new().await;
    let (server, sol) = (&listing.club.server, &listing.sol);
    listing.played("sol").await;
    let mut paths = Vec::new();
    for at in 1..=10 {
        paths.push(listing.made(game_saying(at, "Many", json!({}))).await);
    }
    for path in &paths {
        seated(&listing, sol, path, "Sol").await;
    }
    let (_, games) = server.get("/api/seats", sol).await;
    let ids = games
        .as_array()
        .unwrap()
        .iter()
        .map(|game| game["id"].clone());
    let expected = paths
        .iter()
        .map(|path| json!(path.rsplit('/').next().unwrap()));
    assert!(ids.eq(expected), "{games}");
    let (_, none) = server.get("/api/seats", &listing.club.bo).await;
    assert_eq!(none, json!([]));

    // Nia has as many listed as they can, so one makes way.
    server
        .done(
            &format!("{}/remove", paths[0]),
            &listing.club.nia,
            Value::Null,
        )
        .await;
    let more = listing.made(game_saying(11, "More", json!({}))).await;
    seated(&listing, sol, &more, "Sol").await;
    let eve = someone(&listing, "eve").await;
    seated(&listing, &eve, &more, "Eve").await;
}

#[tokio::test]
async fn a_game_cant_have_fewer_seats_than_its_given_away() {
    let listing = Listing::new().await;
    let nia = &listing.club.nia;
    let path = listing
        .made(game_saying(3, "Three", json!({ "seats": 3 })))
        .await;
    for (who, called) in [
        (&listing.sol, "Sol"),
        (&listing.club.bo, "Bo"),
        (&listing.club.cai, "Cai"),
    ] {
        seated(&listing, who, &path, called).await;
    }
    let fewer = game_saying(3, "Two", json!({ "seats": 2 }));
    assert_eq!(listing.no(nia, &path, fewer).await, "seats-taken");
    let more = game_saying(3, "Four", json!({ "seats": 4 }));
    listing.club.server.done(&path, nia, more).await;
    assert_eq!(
        sees(&listing, &listing.sol, &path).await,
        (1, json!("playing"))
    );
}

#[tokio::test]
async fn blocking_someone_lets_go_their_seats_in_each_others_games() {
    let listing = Listing::new().await;
    let (state, club) = (&listing.club.server.state, &listing.club);
    let path = listing.made(game_saying(3, "Nia's", json!({}))).await;
    seated(&listing, &listing.sol, &path, "Sol").await;
    seated(&listing, &club.bo, &path, "Bo").await;
    let id = |who: &SignedIn| who.account;
    // The one who's playing blocks the one who runs it, and nobody else's seat goes.
    let mut tx = db::begin(&state.db, &state.tenant.id).await.unwrap();
    let (by, whom) = (id(&listing.sol), id(&club.nia));
    blocks::block(&mut tx, &state.tenant.id, by, whom, "Nia")
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(
        sees(&listing, &club.bo, &path).await,
        (11, json!("playing"))
    );
    assert_eq!(coming(&listing, &path).await, [is("Bo", "playing")]);
}

#[tokio::test]
async fn what_someone_wrote_is_reported_by_whoever_runs_the_game_alone() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, nia, sol) = (&club.server, &club.nia, &listing.sol);
    let says = json!({ "taking": "request", "questions": ["Played before?"] });
    let path = listing.made(game_saying(8, "By firelight", says)).await;
    let answers = json!([{ "question": "Played before?", "answer": "Guess." }]);
    let asks = json!({ "called": "Sol", "note": "You'd better.", "answers": answers });
    server.done(&format!("{path}/seat"), sol, asks).await;
    let (_, all) = server.get(&format!("{path}/seats"), nia).await;
    let seat = all[0]["id"].as_str().unwrap();
    let report = format!("{path}/seats/{seat}/report");
    let complaint = || json!({ "category": "abuse", "words": "Look at this." });

    // Nobody else was shown it, whoever they are.
    for who in [sol, &club.bo, &club.ana, &club.mo] {
        assert_eq!(listing.no(who, &report, complaint()).await, "not-here");
    }
    let (status, _) = server.stranger(Method::POST, &report, complaint()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    // A seat goes with its own game.
    let other = listing.made(game_saying(9, "Embers", json!({}))).await;
    let elsewhere = format!("{other}/seats/{seat}/report");
    assert_eq!(listing.no(nia, &elsewhere, complaint()).await, "not-here");
    let mut long = complaint();
    long["words"] = json!("x".repeat(5000));
    assert_eq!(listing.no(nia, &report, long).await, "too-long");

    let made = server.done(&report, nia, complaint()).await;
    let id = made["report"].as_str().unwrap();
    // Sol isn't told, and still waits for an answer.
    assert_eq!(sees(&listing, sol, &path).await.1, "asked");
    // It outlasts what they wrote.
    let leave = format!("{path}/leave");
    server.done(&leave, sol, Value::Null).await;
    assert_eq!(club.queue(&club.mo).await, Some(vec![id.to_owned()]));
    let (status, view) = club.case(&club.mo, id).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    let evidence = json!({
        "version": 1,
        "asked": { "title": "By firelight", "called": "Sol", "note": "You'd better.", "answers": answers },
    });
    assert_eq!(view["reports"][0]["evidence"], evidence);
    for who in [nia, sol, &club.bo] {
        assert_eq!(club.case(who, id).await.0, StatusCode::NOT_FOUND);
    }
}

#[tokio::test]
async fn someone_who_was_only_invited_wrote_nothing_to_report() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, nia) = (&club.server, &club.nia);
    let path = listing
        .made(game_saying(8, "By firelight", json!({})))
        .await;
    let (_, all) = server.get(&format!("{path}/invitations"), nia).await;
    let member = json!({ "member": all["people"][0]["id"] });
    server.done(&format!("{path}/invite"), nia, member).await;
    let (_, all) = server.get(&format!("{path}/seats"), nia).await;
    let report = format!("{path}/seats/{}/report", all[0]["id"].as_str().unwrap());
    let complaint = json!({ "category": "abuse", "words": "" });
    assert_eq!(listing.no(nia, &report, complaint).await, "not-here");
}
