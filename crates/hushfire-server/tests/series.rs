//! Listed games that repeat (ADR 0138): each session is listed by itself, one can be moved or called off without the
//! rest, and only whoever runs them is told how they're going. Regulars are kept a seat in each (ADR 0139).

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
use hushfire_server::listings::move_waitlists;
use serde_json::{Value, json};

use listed::{HOUR, Listing, game, in_hours};
use team::SignedIn;

const WEEK: u64 = 7 * 24 * HOUR;

/// A game in two hours that repeats.
fn weekly(weeks: u8) -> Value {
    let mut game = game();
    game["repeats"] = json!({ "weeks": weeks, "zone": "UTC" });
    game
}

impl Listing {
    /// The server does what it does by itself.
    async fn tick(&self) {
        move_waitlists(&self.club.server.state).await.unwrap();
    }

    /// Everything listed happens this many hours sooner.
    async fn wait(&self, hours: u32) {
        for sql in [
            "UPDATE listings SET starts_at = starts_at - $1 * interval '1 hour'",
            "UPDATE game_series SET starts = starts - $1 * interval '1 hour', tried_at = tried_at - $1 * interval '1 hour',
                 stuck_since = stuck_since - $1 * interval '1 hour'",
        ] {
            let ran = sqlx::query(sql).bind(f64::from(hours));
            ran.execute(&self.club.server.owner).await.unwrap();
        }
    }

    /// When the games Sol sees start.
    async fn times(&self) -> Vec<u64> {
        let seen = self.directory(&self.sol).await;
        seen.iter()
            .map(|l| l["starts_at"].as_u64().unwrap())
            .collect()
    }

    async fn series(&self, who: &SignedIn) -> Vec<Value> {
        let (status, series) = self.club.server.get("/api/series", who).await;
        assert_eq!(status, StatusCode::OK, "{series}");
        series.as_array().unwrap().clone()
    }

    /// Someone takes a seat, and this is where Nia acts on it.
    async fn seat(&self, who: &SignedIn, path: &str, called: &str) -> String {
        let body = json!({ "called": called, "note": "" });
        let server = &self.club.server;
        server.done(&format!("{path}/seat"), who, body).await;
        let (_, all) = server.get(&format!("{path}/seats"), &self.club.nia).await;
        let mut all = all.as_array().unwrap().iter();
        let seat = all.find(|seat| seat["called"] == called).unwrap();
        format!("{path}/seats/{}", seat["id"].as_str().unwrap())
    }

    /// The one session Sol or whoever's looking sees, and where it is.
    async fn next(&self, who: &SignedIn) -> (String, Value) {
        let mut seen = self.directory(who).await;
        assert_eq!(seen.len(), 1, "{seen:?}");
        let one = seen.remove(0);
        (
            format!("/api/listings/{}", one["id"].as_str().unwrap()),
            one,
        )
    }

    async fn only(&self) -> Value {
        let mut series = self.series(&self.club.nia).await;
        assert_eq!(series.len(), 1, "{series:?}");
        series.remove(0)
    }
}

#[tokio::test]
async fn each_session_is_listed_once_the_last_ones_time_comes() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let first = in_hours(2);
    let path = listing.made(weekly(2)).await;
    listing.tick().await;
    let times = listing.times().await;
    assert_eq!(times.len(), 1);
    assert!(times[0].abs_diff(first) < 60);
    // Anyone who sees it is told that it repeats, and how it's going is its host's to know.
    let (_, seen) = club.server.get(&path, &listing.sol).await;
    assert_eq!(seen["weeks"], 2);
    let one = listing.only().await;
    let id = path.rsplit('/').next().unwrap();
    assert_eq!(one["title"], "Night of Ash");
    assert_eq!((&one["weeks"], &one["listings"]), (&json!(2), &json!([id])));
    assert_eq!(
        (&one["stuck"], &one["hidden"]),
        (&Value::Null, &json!(false))
    );
    assert_eq!(listing.series(&club.ana).await, Vec::<Value>::new());
    let (status, _) = club
        .server
        .stranger(Method::GET, "/api/series", Value::Null)
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    listing.wait(3).await;
    listing.tick().await;
    listing.tick().await;
    let times = listing.times().await;
    assert_eq!(times.len(), 1);
    assert!((times[0] + 3 * HOUR).abs_diff(first + 2 * WEEK) < 60);
    // It says the same, and nobody has a seat in it yet.
    let next = &listing.directory(&listing.sol).await[0];
    assert_ne!(next["id"], id);
    assert_eq!((&next["says"], &next["weeks"]), (&seen["says"], &json!(2)));
    // One nobody was up for in time is skipped.
    listing.wait(24 * 40).await;
    listing.tick().await;
    let times = listing.times().await;
    assert_eq!(times.len(), 1);
    assert!((times[0] + 963 * HOUR).abs_diff(first + 6 * WEEK) < 60);
    let (_, data) = club.server.get("/api/account/data", &club.nia).await;
    assert_eq!(data["repeating"][0]["weeks"], 2);
}

#[tokio::test]
async fn it_keeps_to_the_same_time_on_the_clock_when_the_clocks_change() {
    let listing = Listing::new().await;
    listing.made(weekly(1)).await;
    // Eight in the evening in London, since each of these times ago. At least one was on the other side of a change.
    for weeks in [13, 26, 39] {
        let since = "UPDATE game_series SET zone = 'Europe/London', session = 0, tried_at = NULL,
             starts = date_trunc('day', now() AT TIME ZONE 'Europe/London') + interval '20 hours' - $1 * interval '7 days'";
        let ran = sqlx::query(since).bind(f64::from(weeks));
        ran.execute(&listing.club.server.owner).await.unwrap();
        listing.club.server.sql("DELETE FROM listings").await;
        listing.tick().await;
        let clock =
            "SELECT to_char(starts_at AT TIME ZONE 'Europe/London', 'HH24:MI') FROM listings";
        let shown: Vec<String> = sqlx::query_scalar(clock)
            .fetch_all(&listing.club.server.owner)
            .await
            .unwrap();
        assert_eq!(shown, ["20:00"]);
    }
}

#[tokio::test]
async fn one_session_is_moved_or_called_off_without_the_rest() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let first = in_hours(2);
    let path = listing.made(weekly(1)).await;
    let mut moved = game();
    moved["starts_at"] = json!(in_hours(30));
    moved["says"]["title"] = json!("Just this once");
    let (status, _) = club.server.post(&path, &club.nia, moved).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    listing.tick().await;
    assert_eq!(listing.times().await.len(), 1);
    // The one after it comes when it would have, with the old name.
    listing.wait(3).await;
    listing.tick().await;
    let times = listing.times().await;
    assert_eq!(times.len(), 2);
    assert!((times[1] + 3 * HOUR).abs_diff(first + WEEK) < 60);
    let next = listing.directory(&listing.sol).await.remove(1);
    assert_eq!(next["says"]["title"], "Night of Ash");

    // Called off, the one after that is listed, and the series carries on.
    let next = format!("/api/listings/{}/remove", next["id"].as_str().unwrap());
    club.server.done(&next, &club.nia, Value::Null).await;
    let first_too = format!("{path}/remove");
    club.server.done(&first_too, &club.nia, Value::Null).await;
    listing.tick().await;
    let times = listing.times().await;
    assert_eq!(times.len(), 1);
    assert!((times[0] + 3 * HOUR).abs_diff(first + 2 * WEEK) < 60);
}

#[tokio::test]
async fn a_change_can_be_for_every_session_after_it_too() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = listing.made(weekly(1)).await;
    let at = in_hours(5);
    let mut change = game();
    change["starts_at"] = json!(at);
    change["says"]["title"] = json!("Night of Embers");
    change["later"] = json!(true);
    let (status, _) = club.server.post(&path, &club.nia, change).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    listing.wait(6).await;
    listing.tick().await;
    let next = &listing.directory(&listing.sol).await[0];
    assert_eq!(next["says"]["title"], "Night of Embers");
    let starts = next["starts_at"].as_u64().unwrap();
    assert!((starts + 6 * HOUR).abs_diff(at + WEEK) < 60);
}

#[tokio::test]
async fn it_stops_when_its_host_a_moderator_or_the_space_says() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = listing.made(weekly(1)).await;
    let stop = async || {
        let id = listing.only().await["id"].as_str().unwrap().to_owned();
        format!("/api/series/{id}/stop")
    };
    let own = stop().await;
    for who in [&club.ana, &listing.sol] {
        assert_eq!(listing.no(who, &own, Value::Null).await, "not-found");
    }
    club.server.done(&own, &club.nia, Value::Null).await;
    // The one that's listed stays, and is an ordinary game now.
    let (_, seen) = club.server.get(&path, &listing.sol).await;
    assert_eq!(seen["weeks"], Value::Null);
    listing.wait(3).await;
    listing.tick().await;
    assert_eq!(listing.times().await.len(), 0);

    let path = listing.made(weekly(1)).await;
    club.server
        .done(&format!("{path}/remove"), &club.mo, Value::Null)
        .await;
    listing.tick().await;
    assert_eq!(listing.times().await.len(), 0);
    assert_eq!(listing.series(&club.nia).await.len(), 0);

    listing.made(weekly(1)).await;
    listing.switch(false).await;
    listing.switch(true).await;
    listing.tick().await;
    assert_eq!(listing.times().await.len(), 0);
}

#[tokio::test]
async fn a_hidden_one_holds_the_rest_back_until_thats_undone() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = listing.made(weekly(1)).await;
    let report = json!({ "category": "spam", "words": "" });
    let to = format!("{path}/report");
    let made = club.server.done(&to, &listing.sol, report).await;
    let case = club
        .server
        .claim(&club.mo, made["report"].as_str().unwrap())
        .await;
    let action = club
        .server
        .act(&club.mo, &case, "hide-listing", json!({}))
        .await;
    listing.wait(3).await;
    listing.tick().await;
    assert_eq!(listing.times().await.len(), 0);
    assert_eq!(listing.only().await["hidden"], true);
    let lift = format!("/api/moderation/actions/{action}/lift");
    let because = json!({ "reason": "It was fine." });
    club.server.done(&lift, &club.op, because).await;
    listing.tick().await;
    assert_eq!(listing.times().await.len(), 1);
}

#[tokio::test]
async fn one_that_cant_be_listed_says_why_and_is_tried_again() {
    let listing = Listing::new().await;
    let club = &listing.club;
    listing.made(weekly(1)).await;
    // Nia doesn't run games there for now.
    club.server
        .sql("CREATE TABLE kept AS SELECT * FROM scope_roles")
        .await;
    club.server
        .sql("DELETE FROM scope_roles WHERE role = 'narrator'")
        .await;
    listing.wait(3).await;
    listing.tick().await;
    assert_eq!(listing.times().await.len(), 0);
    let one = listing.only().await;
    assert_eq!(
        (&one["stuck"], &one["next"]),
        (&json!("not-allowed"), &Value::Null)
    );
    club.server
        .sql("INSERT INTO scope_roles SELECT * FROM kept WHERE role = 'narrator'")
        .await;
    listing.tick().await;
    assert_eq!(listing.times().await.len(), 0);
    listing.wait(2).await;
    listing.tick().await;
    assert_eq!(listing.times().await.len(), 1);
    assert_eq!(listing.only().await["stuck"], Value::Null);
}

#[tokio::test]
async fn how_often_it_repeats_is_checked() {
    let listing = Listing::new().await;
    for weeks in [0, 5] {
        let no = listing
            .no(&listing.club.nia, &listing.at(), weekly(weeks))
            .await;
        assert_eq!(no, "bad-listing");
    }
    // Nothing was listed either.
    assert_eq!(listing.times().await.len(), 0);
}

/// A game with two seats that repeats every week.
fn small() -> Value {
    let mut game = weekly(1);
    game["says"]["seats"] = json!(2);
    game
}

#[tokio::test]
async fn regulars_are_kept_a_seat_in_each_session_until_two_days_before() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, sol, bo, cai) = (&club.server, &listing.sol, &club.bo, &club.cai);
    let path = listing.made(small()).await;
    for (who, called) in [(sol, "Sol"), (bo, "Bo")] {
        let seat = listing.seat(who, &path, called).await;
        // It's Nia's to say.
        assert_eq!(
            listing
                .no(sol, &format!("{seat}/regular"), Value::Null)
                .await,
            "not-found"
        );
        for _ in 0..2 {
            server
                .done(&format!("{seat}/regular"), &club.nia, Value::Null)
                .await;
        }
    }
    let regulars = listing.only().await["regulars"].clone();
    let called: Vec<&Value> = regulars
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["called"])
        .collect();
    assert_eq!(called, ["Sol", "Bo"]);
    // Each is told that they are, and nobody else.
    assert_eq!(listing.next(sol).await.1["regular"], true);
    let (_, other) = listing.next(cai).await;
    assert_eq!(other["regular"], false);

    listing.wait(3).await;
    listing.tick().await;
    let (next, seen) = listing.next(sol).await;
    assert_eq!(
        (&seen["seat"], &seen["free"]),
        (&json!("offered"), &json!(0))
    );
    let kept = seen["starts_at"].as_u64().unwrap() - seen["until"].as_u64().unwrap();
    assert!(kept.abs_diff(48 * HOUR) < 60, "{kept}");
    let (_, news) = server.get("/api/news", sol).await;
    assert_eq!(news[0]["kind"], "offered", "{news}");
    // Someone else waits, and has the seat of whoever says nothing.
    listing.seat(cai, &next, "Cai").await;
    server
        .done(&format!("{next}/take-offer"), sol, Value::Null)
        .await;
    listing.wait(24 * 5).await;
    server
        .sql("UPDATE listing_seats SET offered_until = now() WHERE state = 'offered'")
        .await;
    listing.tick().await;
    assert_eq!(listing.next(sol).await.1["seat"], "playing");
    assert_eq!(listing.next(bo).await.1["seat"], "missed");
    assert_eq!(listing.next(cai).await.1["seat"], "offered");
    // Bo is a regular still, and that's not on anyone's record.
    listing.wait(24 * 2).await;
    listing.tick().await;
    assert_eq!(listing.next(bo).await.1["seat"], "offered");
    let (_, data) = server.get("/api/account/data", bo).await;
    assert_eq!(data["regular_in"][0]["game"], "Night of Ash");
}

#[tokio::test]
async fn someone_stops_being_a_regular_when_either_says_or_theyre_kept_apart() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, sol, bo) = (&club.server, &listing.sol, &club.bo);
    let path = listing.made(weekly(1)).await;
    for (who, called) in [(sol, "Sol"), (bo, "Bo"), (&club.cai, "Cai")] {
        let seat = listing.seat(who, &path, called).await;
        server
            .done(&format!("{seat}/regular"), &club.nia, Value::Null)
            .await;
    }
    let one = listing.only().await;
    let remove = |at: usize| {
        let id = |value: &Value| value["id"].as_str().unwrap().to_owned();
        format!(
            "/api/series/{}/regulars/{}/remove",
            id(&one),
            id(&one["regulars"][at])
        )
    };
    assert_eq!(listing.no(sol, &remove(1), Value::Null).await, "not-found");
    server.done(&remove(1), &club.nia, Value::Null).await;
    let stop = format!("{path}/stop-regular");
    server.done(&stop, sol, Value::Null).await;
    assert_eq!(listing.no(sol, &stop, Value::Null).await, "not-found");
    // They keep the seats they have.
    assert_eq!(listing.next(sol).await.1["seat"], "playing");
    let block = "INSERT INTO blocks (tenant, blocker, blocked, known_as)
                 SELECT o.tenant, o.account, t.account, 'Someone' FROM account_methods AS o
                 JOIN account_methods AS t ON t.tenant = o.tenant
                 WHERE (o.subject, t.subject) = ('cai@example.org', 'nia@example.org')";
    server.sql(block).await;
    listing.wait(3).await;
    listing.tick().await;
    let (_, next) = listing.next(sol).await;
    // Cai couldn't be shown it, so nothing is kept.
    assert_eq!((&next["seat"], &next["free"]), (&Value::Null, &json!(12)));
}

#[tokio::test]
async fn only_someone_with_a_seat_in_a_game_that_repeats_is_a_regular_and_no_more_than_fit() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, nia) = (&club.server, &club.nia);
    let once = listing.made(game()).await;
    let seat = listing.seat(&club.bo, &once, "Bo").await;
    assert_eq!(
        listing
            .no(nia, &format!("{seat}/regular"), Value::Null)
            .await,
        "not-found"
    );
    server
        .done(&format!("{once}/remove"), nia, Value::Null)
        .await;

    let path = listing.made(small()).await;
    for (who, called) in [(&club.bo, "Bo"), (&club.cai, "Cai")] {
        let seat = listing.seat(who, &path, called).await;
        server
            .done(&format!("{seat}/regular"), nia, Value::Null)
            .await;
    }
    let waits = listing.seat(&listing.sol, &path, "Sol").await;
    assert_eq!(
        listing
            .no(nia, &format!("{waits}/regular"), Value::Null)
            .await,
        "not-found"
    );
    server
        .done(&format!("{path}/leave"), &club.cai, Value::Null)
        .await;
    server
        .done(&format!("{path}/take-offer"), &listing.sol, Value::Null)
        .await;
    let no = listing
        .no(nia, &format!("{waits}/regular"), Value::Null)
        .await;
    assert_eq!(no, "too-many-regulars");
}

#[tokio::test]
async fn a_kept_seat_goes_in_time_when_its_session_moves_sooner() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let path = listing.made(weekly(1)).await;
    let seat = listing.seat(&club.bo, &path, "Bo").await;
    let regular = format!("{seat}/regular");
    club.server.done(&regular, &club.nia, Value::Null).await;
    listing.wait(3).await;
    listing.tick().await;
    let (next, _) = listing.next(&club.bo).await;
    club.server
        .done(
            &next,
            &club.nia,
            listed::game_saying(10, "Night of Ash", json!({})),
        )
        .await;
    let (_, seen) = listing.next(&club.bo).await;
    let left = seen["starts_at"].as_u64().unwrap() - seen["until"].as_u64().unwrap();
    assert_eq!(seen["seat"], "offered");
    assert!(left.abs_diff(5 * HOUR) < 60, "{left}");
}
