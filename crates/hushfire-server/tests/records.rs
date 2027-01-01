//! Whether people come to the listed games they have a seat in (ADR 0127): what goes on someone's record, what doesn't,
//! and who's shown it.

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

use axum::http::StatusCode;
use hushfire_server::{db, listings};
use serde_json::{Value, json};

use listed::{Listing, game_saying};
use team::SignedIn;

const SOON: &str = "
    UPDATE listings SET starts_at = now() + interval '10 minutes';
    UPDATE listing_seats SET coming_at = coming_at - interval '2 days', given_at = given_at - interval '2 days'";
const STARTED: &str = "UPDATE listings SET starts_at = now() - interval '1 hour'";
const A_DAY_LATER: &str = "UPDATE listings SET starts_at = now() - interval '25 hours'";
const PLAYED: &str =
    "INSERT INTO room_games (tenant, room, game, header) SELECT tenant, id, 1, '{}' FROM rooms";
const BO_BLOCKS_CAI: &str = "INSERT INTO blocks (tenant, blocker, blocked, known_as)
    SELECT o.tenant, o.account, t.account, 'Someone' FROM account_methods AS o
    JOIN account_methods AS t ON t.tenant = o.tenant
    WHERE o.subject = 'bo@example.org' AND t.subject = 'cai@example.org'";

async fn seated(listing: &Listing, who: &SignedIn, path: &str, called: &str) {
    let body = json!({ "called": called, "note": "" });
    let seat = format!("{path}/seat");
    listing.club.server.done(&seat, who, body).await;
}

/// Someone goes to the game's room, and this is why they can't come in, if they can't.
async fn goes(listing: &Listing, who: &SignedIn, path: &str, name: &str) -> Value {
    let body = json!({ "name": name });
    let server = &listing.club.server;
    let (_, answer) = server.post(&format!("{path}/room"), who, body).await;
    answer["reason"].clone()
}

async fn leaves(listing: &Listing, who: &SignedIn, path: &str) {
    let leave = format!("{path}/leave");
    listing.club.server.done(&leave, who, Value::Null).await;
}

async fn sql(listing: &Listing, sql: &'static str) {
    listing.club.server.sql(sql).await;
}

/// A club whose people have nothing on their records.
async fn nobodys_played() -> Listing {
    let listing = Listing::new().await;
    sql(&listing, "DELETE FROM game_records").await;
    listing
}

/// The listings of games that are over go.
async fn sweep(listing: &Listing) {
    let state = &listing.club.server.state;
    let mut tx = db::begin(&state.db, &state.tenant.id).await.unwrap();
    listings::sweep(&mut tx, &state.tenant.id).await.unwrap();
    tx.commit().await.unwrap();
}

/// What someone did about each game on their own record.
async fn became(listing: &Listing, who: &SignedIn) -> Vec<String> {
    let (status, own) = listing.club.server.get("/api/record", who).await;
    assert_eq!(status, StatusCode::OK, "{own}");
    let games = own["games"].as_array().unwrap().iter();
    games
        .map(|game| game["became"].as_str().unwrap().to_owned())
        .collect()
}

/// What Nia's told of the people in her game, by what they're called.
async fn told(listing: &Listing, path: &str, called: &str) -> Value {
    let club = &listing.club;
    let (_, all) = club.server.get(&format!("{path}/seats"), &club.nia).await;
    let mut all = all.as_array().unwrap().iter();
    all.find(|seat| seat["called"] == called).unwrap().clone()
}

async fn counts(listing: &Listing, path: &str, called: &str, counts: bool) {
    let id = told(listing, path, called).await["id"].clone();
    let at = format!("{path}/seats/{}/turnout", id.as_str().unwrap());
    let club = &listing.club;
    let body = json!({ "counts": counts });
    club.server.done(&at, &club.nia, body).await;
}

/// Whether giving up someone's seat would go on their record.
async fn would_count(listing: &Listing, who: &SignedIn, path: &str) -> Value {
    let (_, page) = listing.club.server.get(path, who).await;
    page["late_to_leave"].clone()
}

#[tokio::test]
async fn those_who_dont_come_to_a_game_thats_played_have_it_on_their_record() {
    let listing = nobodys_played().await;
    let club = &listing.club;
    let (sol, bo, cai, mo) = (&listing.sol, &club.bo, &club.cai, &club.mo);
    let path = listing.made(game_saying(48, "Ash", json!({}))).await;
    for (who, name) in [(sol, "Sol"), (bo, "Bo"), (cai, "Cai"), (mo, "Mo")] {
        seated(&listing, who, &path, name).await;
    }
    sql(&listing, SOON).await;
    assert_eq!(told(&listing, &path, "Sol").await["turnout"], Value::Null);
    let id = told(&listing, &path, "Sol").await["id"].clone();
    let early = format!("{path}/seats/{}/turnout", id.as_str().unwrap());
    let body = json!({ "counts": false });
    assert_eq!(listing.no(&club.nia, &early, body).await, "not-found");

    assert_eq!(goes(&listing, &club.nia, &path, "Nia").await, Value::Null);
    assert_eq!(goes(&listing, bo, &path, "Bo").await, Value::Null);
    // Bo keeps Cai out. Cai came all the same, and Nia isn't told of it.
    sql(&listing, BO_BLOCKS_CAI).await;
    assert_ne!(goes(&listing, cai, &path, "Cai").await, Value::Null);
    sql(&listing, STARTED).await;
    sql(&listing, PLAYED).await;
    for (name, turnout) in [("Bo", "here"), ("Cai", "here"), ("Sol", "absent")] {
        let seat = told(&listing, &path, name).await;
        assert_eq!(seat["turnout"], turnout, "{name}");
    }
    counts(&listing, &path, "Mo", false).await;
    assert_eq!(told(&listing, &path, "Mo").await["turnout"], "excused");
    counts(&listing, &path, "Sol", false).await;
    counts(&listing, &path, "Sol", true).await;

    // Nothing's written while Nia can still say.
    sweep(&listing).await;
    assert_eq!(became(&listing, sol).await, [""; 0]);
    sql(&listing, A_DAY_LATER).await;
    sweep(&listing).await;
    assert_eq!(became(&listing, sol).await, ["absent"]);
    for who in [&club.nia, bo, cai] {
        assert_eq!(became(&listing, who).await, ["came"]);
    }
    assert_eq!(became(&listing, mo).await, [""; 0]);

    // The space has only how many came and how many didn't, without Nia, who ran it.
    let counted: (i32, i32, i32) = sqlx::query_as("SELECT came, gave_up, absent FROM turnouts")
        .fetch_one(&club.server.owner)
        .await
        .unwrap();
    assert_eq!(counted, (2, 0, 1));
}

#[tokio::test]
async fn a_game_nobody_played_counts_for_nobody() {
    let listing = nobodys_played().await;
    let club = &listing.club;
    let (sol, bo) = (&listing.sol, &club.bo);
    let path = listing.made(game_saying(48, "Ash", json!({}))).await;
    seated(&listing, sol, &path, "Sol").await;
    seated(&listing, bo, &path, "Bo").await;
    sql(&listing, SOON).await;
    sql(&listing, STARTED).await;
    // Nia never opened the room, so leaving now isn't giving up late either.
    leaves(&listing, bo, &path).await;
    assert_eq!(goes(&listing, &club.nia, &path, "Nia").await, Value::Null);
    sql(&listing, A_DAY_LATER).await;
    sweep(&listing).await;
    for who in [&club.nia, sol, bo] {
        assert_eq!(became(&listing, who).await, [""; 0]);
    }
}

#[tokio::test]
async fn in_person_its_whoever_runs_the_game_who_says_someone_didnt_come() {
    let listing = nobodys_played().await;
    let club = &listing.club;
    let (server, ana, sol, bo) = (&club.server, &club.ana, &listing.sol, &club.bo);
    let at = format!("/api/spaces/{}/listings", listing.adults().await);
    let game = game_saying(48, "Round the fire", json!({ "area": "North Leeds" }));
    let made = server.post(&at, ana, game).await.1;
    let path = format!("/api/listings/{}", made["id"].as_str().unwrap());
    seated(&listing, sol, &path, "Sol").await;
    seated(&listing, bo, &path, "Bo").await;
    sql(&listing, SOON).await;
    sql(&listing, STARTED).await;
    let seats = async || server.get(&format!("{path}/seats"), ana).await.1;
    let first = seats().await[0].clone();
    assert_eq!([&first["called"], &first["turnout"]], ["Sol", "here"]);
    let say = format!("{path}/seats/{}/turnout", first["id"].as_str().unwrap());
    for (counts, turnout) in [(true, "absent"), (false, "here"), (true, "absent")] {
        server.done(&say, ana, json!({ "counts": counts })).await;
        assert_eq!(seats().await[0]["turnout"], turnout);
    }
    // Giving the seat up afterwards doesn't undo it.
    leaves(&listing, sol, &path).await;
    sql(&listing, A_DAY_LATER).await;
    sweep(&listing).await;
    assert_eq!(became(&listing, sol).await, ["absent"]);
    assert_eq!(became(&listing, bo).await, ["came"]);
}

#[tokio::test]
async fn giving_up_a_seat_counts_only_in_the_last_day() {
    let listing = nobodys_played().await;
    let club = &listing.club;
    let sol = &listing.sol;
    let path = listing.made(game_saying(48, "Ash", json!({}))).await;
    seated(&listing, sol, &path, "Sol").await;
    assert_eq!(would_count(&listing, sol, &path).await, false);
    leaves(&listing, sol, &path).await;
    assert_eq!(became(&listing, sol).await, [""; 0]);

    seated(&listing, sol, &path, "Sol").await;
    sql(&listing, SOON).await;
    assert_eq!(would_count(&listing, sol, &path).await, true);
    assert_eq!(would_count(&listing, &club.bo, &path).await, false);
    leaves(&listing, sol, &path).await;
    assert_eq!(became(&listing, sol).await, ["gave-up"]);
    // Coming after all undoes it.
    seated(&listing, sol, &path, "Sol").await;
    assert_eq!(became(&listing, sol).await, [""; 0]);
}

#[tokio::test]
async fn each_space_says_when_its_late_and_a_game_keeps_what_it_was_listed_with() {
    let listing = nobodys_played().await;
    let club = &listing.club;
    let (server, sol) = (&club.server, &listing.sol);
    let set = format!("/api/spaces/{}/late-hours", club.space);
    let hours = |hours: u8| json!({ "hours": hours });
    assert_eq!(listing.no(&club.nia, &set, hours(6)).await, "not-allowed");
    assert_eq!(listing.no(&club.ana, &set, hours(7)).await, "bad-listing");
    server
        .change(&club.ana, &club.space, "late-hours", hours(6))
        .await;
    assert_eq!(server.space(&club.ana, &club.space).await["late_hours"], 6);
    let path = listing.made(game_saying(8, "Ash", json!({}))).await;
    seated(&listing, sol, &path, "Sol").await;
    let told = async || server.get(&path, sol).await.1["late_hours"].clone();
    assert_eq!(told().await, 6);
    assert_eq!(would_count(&listing, sol, &path).await, false);

    // It's what people were told when they took a seat.
    server
        .change(&club.ana, &club.space, "late-hours", hours(48))
        .await;
    assert_eq!(told().await, 6);
    assert_eq!(would_count(&listing, sol, &path).await, false);
    leaves(&listing, sol, &path).await;
    assert_eq!(became(&listing, sol).await, [""; 0]);
    let longer = listing.made(game_saying(40, "Embers", json!({}))).await;
    seated(&listing, sol, &longer, "Sol").await;
    leaves(&listing, sol, &longer).await;
    assert_eq!(became(&listing, sol).await, ["gave-up"]);
}

#[tokio::test]
async fn nobody_is_held_to_a_time_they_never_agreed_to() {
    let listing = nobodys_played().await;
    let club = &listing.club;
    let (server, nia, sol) = (&club.server, &club.nia, &listing.sol);
    let path = listing.made(game_saying(48, "Ash", json!({}))).await;
    seated(&listing, sol, &path, "Sol").await;
    // Nia moves it, and Sol hasn't said they can come then.
    let moved = game_saying(5, "Ash", json!({}));
    server.done(&path, nia, moved).await;
    assert_eq!(would_count(&listing, sol, &path).await, false);
    let coming = format!("{path}/coming");
    server.done(&coming, sol, Value::Null).await;
    assert_eq!(would_count(&listing, sol, &path).await, true);

    // Someone given a seat in the last day may not have seen that they were.
    let asks = json!({ "taking": "request" });
    let path = listing.made(game_saying(5, "Embers", asks)).await;
    seated(&listing, sol, &path, "Sol").await;
    let id = told(&listing, &path, "Sol").await["id"].clone();
    let accept = format!("{path}/seats/{}/accept", id.as_str().unwrap());
    server.done(&accept, nia, Value::Null).await;
    assert_eq!(would_count(&listing, sol, &path).await, false);
    leaves(&listing, sol, &path).await;
    assert_eq!(became(&listing, sol).await, [""; 0]);
}

#[tokio::test]
async fn whoever_runs_a_game_sees_totals_of_those_who_asked_and_nobody_elses() {
    let listing = nobodys_played().await;
    let club = &listing.club;
    let (server, nia, sol) = (&club.server, &club.nia, &listing.sol);
    // Three that Sol and Bo came to, one of them long ago, one they gave up and one they missed.
    server
        .sql(
            "INSERT INTO game_records (tenant, account, listing, game, starts_at, became)
             SELECT m.tenant, m.account, gen_random_uuid(), 'werewolf', now() - g.days * interval '1 day', g.became
             FROM account_methods AS m CROSS JOIN (VALUES
                 (10, 'came'), (20, 'came'), (30, 'came'), (200, 'came'), (200, 'absent'),
                 (40, 'gave-up'), (50, 'absent')) AS g (days, became)
             WHERE m.subject IN ('sol@example.org', 'bo@example.org')",
        )
        .await;
    let asks = json!({ "taking": "request" });
    let path = listing.made(game_saying(48, "Ash", asks)).await;
    seated(&listing, sol, &path, "Sol").await;
    seated(&listing, &club.cai, &path, "Cai").await;
    let record = json!({ "experience": "some", "gave_up": 1, "absent": 1 });
    assert_eq!(told(&listing, &path, "Sol").await["record"], record);
    let none = json!({ "experience": "new", "gave_up": 0, "absent": 0 });
    assert_eq!(told(&listing, &path, "Cai").await["record"], none);

    // Inviting someone isn't a way to look at theirs.
    let (_, people) = server.get(&format!("{path}/invitations"), nia).await;
    let people = people["people"].as_array().unwrap().iter();
    let bo = people.clone().find(|one| one["name"] == "Bo").unwrap();
    let invite = json!({ "member": bo["id"] });
    server.done(&format!("{path}/invite"), nia, invite).await;
    assert_eq!(told(&listing, &path, "Bo").await["record"], Value::Null);

    // Sol sees each game, and what Nia is shown.
    let (_, own) = server.get("/api/record", sol).await;
    assert_eq!(own["record"], record);
    assert_eq!(
        became(&listing, sol).await,
        ["came", "came", "came", "gave-up", "absent"]
    );
    let (status, _) = server
        .stranger(axum::http::Method::GET, "/api/record", Value::Null)
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    // What's over six months old goes.
    sweep(&listing).await;
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM game_records WHERE tenant = $1")
        .bind(server.state.tenant.id.as_str())
        .fetch_one(
            &mut *db::begin(&server.state.db, &server.state.tenant.id)
                .await
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(left, 10);
}
