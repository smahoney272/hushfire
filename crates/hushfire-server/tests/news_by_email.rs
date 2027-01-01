//! News by email (ADR 0132): who's sent what, when nothing is sent, and stopping it from an email alone.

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

use axum::http::Method;
use hushfire_server::mail::Mail;
use hushfire_server::news::send_news;
use serde_json::{Value, json};

use listed::{Listing, game_saying};
use team::SignedIn;

const CHOICES: &str = "/api/news/choices";

fn paces(pace: &str) -> Value {
    json!({ "seats": pace, "answers": pace, "invitations": pace, "asking": pace, "reminders": pace, "changes": pace, "games": pace, "friends": pace, "messages": pace })
}

async fn chooses(listing: &Listing, who: &SignedIn, paces: Value, quiet: Value, zone: &str) {
    let body = json!({ "paces": paces, "quiet": quiet, "zone": zone });
    listing.club.server.done(CHOICES, who, body).await;
}

/// The hour it is by UTC.
async fn hour(listing: &Listing) -> i64 {
    let sql = "SELECT extract(hour FROM now() AT TIME ZONE 'UTC')::bigint";
    let owner = &listing.club.server.owner;
    sqlx::query_scalar(sql).fetch_one(owner).await.unwrap()
}

/// Time passes, and this is what's sent.
async fn sent(listing: &Listing, sql: &'static str) -> Vec<Mail> {
    let server = &listing.club.server;
    let before = server.outbox.sent().len();
    server.sql(sql).await;
    send_news(&server.state).await.unwrap();
    server.outbox.sent().split_off(before)
}

/// Everything happened ten minutes sooner, and so did the last email.
const LATER: &str = "UPDATE news SET at = at - interval '10 minutes';
                     UPDATE news_choices SET since = since - interval '1 day',
                                             mailed_at = mailed_at - interval '10 minutes'";

/// Sol asks for a seat in a game of Nia's.
async fn asks(listing: &Listing, title: &str) -> String {
    let request = json!({ "taking": "request" });
    let path = listing.made(game_saying(48, title, request)).await;
    let body = json!({ "called": "Sol", "note": "Hello" });
    let server = &listing.club.server;
    server
        .done(&format!("{path}/seat"), &listing.sol, body)
        .await;
    path
}

#[tokio::test]
async fn nobody_is_sent_anything_until_they_choose_it() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, nia) = (&club.server, &club.nia);
    let (_, now) = server.get(CHOICES, nia).await;
    let expected = json!({
        "sends": true, "address": "nia@example.org", "discord": null, "refused": false,
        "choices": { "paces": paces("never"), "quiet": null, "zone": "UTC", "way": "email" },
    });
    assert_eq!(now, expected);
    asks(&listing, "Embers").await;
    assert_eq!(sent(&listing, LATER).await, []);

    // What happened before they chose isn't sent.
    chooses(
        &listing,
        nia,
        paces("at-once"),
        Value::Null,
        "Europe/London",
    )
    .await;
    assert_eq!(sent(&listing, "SELECT 1").await, []);
    let path = asks(&listing, "Ash").await;
    assert_eq!(sent(&listing, "SELECT 1").await, [], "it waits a minute");
    let recent =
        "UPDATE news SET at = now() - interval '2 minutes' WHERE at = (SELECT max(at) FROM news);
                  UPDATE news_choices SET since = now() - interval '5 minutes'";
    let mail = sent(&listing, recent).await;
    assert_eq!(mail.len(), 1, "{mail:?}");
    let mail = &mail[0];
    assert_eq!(mail.to.email.to_string(), "nia@example.org");
    assert_eq!(mail.subject, "Someone is asking for a chair in Ash");
    let game = path.replace("/api/listings/", "/games/");
    for words in [
        "One person is waiting for your answer.",
        game.as_str(),
        "you chose to have news",
    ] {
        assert!(mail.body.contains(words), "{words}: {}", mail.body);
    }
    let later = "UPDATE news_choices SET mailed_at = mailed_at - interval '10 minutes'";
    assert_eq!(sent(&listing, later).await, [], "once is enough");
}

#[tokio::test]
async fn an_email_says_only_whats_still_true_and_unseen() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, nia, sol) = (&club.server, &club.nia, &listing.sol);
    for who in [nia, sol] {
        chooses(&listing, who, paces("at-once"), Value::Null, "Asia/Tokyo").await;
    }
    let paths = [asks(&listing, "Embers").await, asks(&listing, "Ash").await];
    // Nia sees that they were asked in the app, so there's nothing to send.
    let (_, news) = server.get("/api/news", nia).await;
    let news = news.as_array().unwrap();
    let ids: Vec<&Value> = news.iter().map(|one| &one["id"]).collect();
    server
        .done("/api/news/seen", nia, json!({ "ids": ids }))
        .await;
    for path in &paths {
        let (_, seats) = server.get(&format!("{path}/seats"), nia).await;
        let seat = seats[0]["id"].as_str().unwrap();
        server
            .done(&format!("{path}/seats/{seat}/accept"), nia, Value::Null)
            .await;
    }
    // Sol gives one up before anything's sent.
    server
        .done(&format!("{}/leave", paths[0]), sol, Value::Null)
        .await;
    let mail = sent(&listing, LATER).await;
    assert_eq!(mail.len(), 1, "{mail:?}");
    assert_eq!(mail[0].subject, "You have a chair in Ash");
    assert!(mail[0].body.contains("(Asia/Tokyo)"), "{}", mail[0].body);
    assert!(!mail[0].body.contains("Embers"));

    // Several go together, and not within five minutes of the last.
    server
        .done(&format!("{}/remove", paths[1]), nia, Value::Null)
        .await;
    let path = asks(&listing, "Flint").await;
    server
        .done(&format!("{path}/remove"), nia, Value::Null)
        .await;
    let soon = "UPDATE news SET at = at - interval '2 minutes'";
    assert_eq!(sent(&listing, soon).await, []);
    let mail = sent(&listing, LATER).await;
    assert_eq!(mail.len(), 1, "{mail:?}");
    assert_eq!(mail[0].subject, "Your news on Hushfire");
    for words in ["Ash was taken down", "Flint was taken down"] {
        assert!(mail[0].body.contains(words), "{words}: {}", mail[0].body);
    }
}

#[tokio::test]
async fn nothing_is_sent_in_quiet_hours_and_daily_news_waits_for_the_morning() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, nia) = (&club.server, &club.nia);
    for quiet in [
        json!({ "from": 7, "until": 7 }),
        json!({ "from": 24, "until": 7 }),
    ] {
        let body = json!({ "paces": paces("daily"), "quiet": quiet, "zone": "UTC" });
        assert_eq!(listing.no(nia, CHOICES, body).await, "bad-hours");
    }
    let hour = hour(&listing).await;
    let quiet = |from: i64, until: i64| json!({ "from": (hour + from).rem_euclid(24), "until": (hour + until).rem_euclid(24) });
    chooses(&listing, nia, paces("at-once"), quiet(0, 2), "UTC").await;
    asks(&listing, "Embers").await;
    assert_eq!(sent(&listing, LATER).await, []);
    chooses(&listing, nia, paces("at-once"), quiet(3, 5), "UTC").await;
    assert_eq!(sent(&listing, LATER).await.len(), 1);

    // Somewhere it's after 10 in the morning. What's happened since 9 waits for tomorrow.
    let ahead = (10 - hour + 12).rem_euclid(24) - 12;
    let zone = format!("Etc/GMT{:+}", -ahead);
    chooses(&listing, nia, paces("daily"), Value::Null, &zone).await;
    asks(&listing, "Ash").await;
    assert_eq!(sent(&listing, LATER).await, []);
    let earlier = "UPDATE news SET at = at - interval '3 hours'";
    assert_eq!(sent(&listing, earlier).await.len(), 1);

    // A time zone the server doesn't know is told as UTC.
    chooses(&listing, nia, paces("daily"), Value::Null, "Mars/Olympus").await;
    assert_eq!(server.get(CHOICES, nia).await.1["choices"]["zone"], "UTC");
}

#[tokio::test]
async fn an_email_can_be_stopped_with_what_it_says_and_nothing_else() {
    let listing = Listing::new().await;
    let club = &listing.club;
    let (server, nia) = (&club.server, &club.nia);
    chooses(&listing, nia, paces("at-once"), Value::Null, "UTC").await;
    asks(&listing, "Embers").await;
    let mail = sent(&listing, LATER).await.remove(0);
    let stop = mail.stop.unwrap();
    let key = stop.path().rsplit('/').next().unwrap().to_owned();
    let page = format!("/news/email#{key}");
    assert!(mail.body.contains(&page), "{}", mail.body);

    // A made-up one is answered the same, and stops nobody's.
    let wrong = format!("/api/news/stop/{}", "0".repeat(key.len()));
    for (path, still) in [(wrong.as_str(), "at-once"), (stop.path(), "never")] {
        let (status, _) = server.stranger(Method::POST, path, Value::Null).await;
        assert_eq!(status, 204);
        let (_, now) = server.get(CHOICES, nia).await;
        assert_eq!(now["choices"]["paces"], paces(still));
    }
    asks(&listing, "Ash").await;
    assert_eq!(sent(&listing, LATER).await, []);
}
