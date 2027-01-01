//! When a game the rules run goes wrong: a gone player's seat is offered to whoever waits, and a moderator of the space puts the
//! game right ([ADR 0179](../../../docs/adr/0179-when-a-game-without-a-narrator-goes-wrong.md)). Docker must be running.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

#[path = "common/team.rs"]
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod team;

#[path = "common/spaces.rs"]
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod spaces;

#[path = "common/club.rs"]
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod club;

use std::time::Duration;

use club::Club;
use serde_json::{Value, json};
use team::*;

/// How long someone is gone before the table sees it, and how long each minute is before their seat is offered, in these tests.
const GONE: Duration = Duration::from_millis(200);

/// A game the rules run in the club's space, with Bo hosting, and Mo, who moderates the space, waiting.
struct Night {
    club: Club,
    /// Bo, Cai, Nia, Ana and Dee, by seat.
    screens: Vec<Screen>,
    mo: Screen,
}

impl Night {
    async fn new() -> Self {
        let server = Server::start_timed(|t| {
            t.absence = GONE;
            t.offer_minute = GONE;
        });
        let club = Box::pin(Club::on(server.await)).await;
        let dee = club.server.sign_up("dee").await;
        club.server.join(&dee, &club.link, "Dee").await;
        let named = |name: &str| json!({ "who": { "name": name }, "born": born() });
        // Whoever opens a room in a space needs its role for running games.
        club.role("Bo", "narrator", true).await;
        let mut body = named("Bo");
        body["place"] = json!({ "space": club.space });
        body["rules"] = json!(true);
        let opened = club.admitted("/api/rooms", &club.bo, body).await;
        let path = format!("/api/rooms/{}/people", opened.room);
        let mut screens = vec![club.server.enter(&opened).await];
        for (who, name) in [
            (&club.cai, "Cai"),
            (&club.nia, "Nia"),
            (&club.ana, "Ana"),
            (&dee, "Dee"),
        ] {
            let seat = club.admitted(&path, who, named(name)).await;
            screens.push(club.server.enter(&seat).await);
        }
        screens[0].say(&json!("start")).await;
        for screen in &mut screens {
            screen.until("view").await;
        }
        let mo = club.admitted(&path, &club.mo, named("Mo")).await;
        let mut mo = club.server.enter(&mo).await;
        mo.settle().await;
        Self { club, screens, mo }
    }

    async fn settle(&mut self) {
        for screen in self.screens.iter_mut().chain([&mut self.mo]) {
            screen.settle().await;
        }
    }

    /// Has everyone read their role, so that the first night begins.
    async fn sleep(&mut self) {
        for screen in &mut self.screens {
            let prompts = view(screen)["you"]["prompts"].clone();
            let find = |p: &&Value| p["label"] == "see-role";
            let prompt = prompts.as_array().unwrap().iter().find(find).unwrap()["id"].clone();
            let answer = json!({ "answer": { "prompt": prompt, "answer": "acknowledge" } });
            assert_eq!(ask(screen, "answer", answer).await, "accepted");
        }
        self.settle().await;
        assert_ne!(view(&self.mo)["table"]["night"], Value::Null);
    }
}

/// Asks for something that's answered with a reply, and returns what became of it.
async fn ask(screen: &mut Screen, what: &str, mut body: Value) -> String {
    body["reference"] = json!(7);
    screen.say(&json!({ what: body })).await;
    loop {
        let message = screen.read().await.unwrap();
        if message["reply"]["reference"] == 7 {
            let reason = message["reply"]["outcome"]["refused"]["reason"].as_str();
            return reason.unwrap_or("accepted").to_owned();
        }
    }
}

async fn put_right(screen: &mut Screen, what: Value, why: &str) -> String {
    ask(screen, "put-right", json!({ "what": what, "why": why })).await
}

fn view(screen: &Screen) -> Value {
    screen.last("view").unwrap()["view"].clone()
}

fn dead(seat: u16) -> Value {
    json!({ "set-alive": { "seat": seat, "alive": false } })
}

async fn until(screen: &mut Screen, so: impl Fn(&Screen) -> bool) {
    while !so(screen) {
        assert!(screen.read().await.is_some(), "it never came");
    }
}

#[tokio::test]
async fn a_gone_players_seat_is_offered_only_to_those_who_wait_and_the_first_has_it() {
    let mut night = Box::pin(Night::new()).await;
    let take = |seat: u16| json!({ "seat": seat });
    // Nobody has gone.
    assert_eq!(ask(&mut night.mo, "take-seat", take(4)).await, "not-now");
    let told = view(&night.screens[4])["you"]["facts"].clone();
    drop(night.screens.remove(4));
    let offered = |mo: &Screen| mo.last("offered").is_some_and(|o| o["seats"] == json!([4]));
    until(&mut night.mo, offered).await;
    assert_eq!(
        ask(&mut night.screens[1], "take-seat", take(4)).await,
        "not-waiting"
    );
    assert_eq!(ask(&mut night.mo, "take-seat", take(4)).await, "accepted");
    until(&mut night.mo, |mo| view(mo)["you"]["seat"] == 4).await;
    assert_eq!(view(&night.mo)["you"]["facts"], told);
    // They hold a seat now, so there's nothing left to offer them.
    let none = |mo: &Screen| mo.last("offered").is_some_and(|o| o["seats"] == json!([]));
    until(&mut night.mo, none).await;
    night.settle().await;
    for screen in &night.screens {
        assert_eq!(screen.last("offered"), None);
    }
}

#[tokio::test]
async fn no_seat_is_offered_at_night_or_once_its_player_is_back() {
    let mut night = Box::pin(Night::new()).await;
    night.sleep().await;
    drop(night.screens.remove(4));
    tokio::time::sleep(GONE * 5).await;
    night.mo.settle().await;
    assert_eq!(night.mo.last("offered"), None);
    let take = json!({ "seat": 4 });
    assert_eq!(ask(&mut night.mo, "take-seat", take).await, "not-now");
}

#[tokio::test]
async fn a_moderator_who_isnt_playing_puts_a_game_right_and_everyone_is_told_why() {
    let mut night = Box::pin(Night::new()).await;
    night.settle().await;
    // Only they're told they can, and it's nothing the table doesn't know.
    let begun = night.mo.last("puts-right").unwrap()["begun"].clone();
    assert_eq!(begun, json!([{ "phase": "setup" }]));
    for screen in &night.screens {
        assert_eq!(screen.last("puts-right"), None);
    }
    assert_eq!(view(&night.mo)["narrator"], Value::Null);

    let why = "Dee's phone died before they could vote.";
    assert_eq!(put_right(&mut night.mo, dead(4), " ").await, "bad-answer");
    let too_long = "a".repeat(201);
    assert_eq!(
        put_right(&mut night.mo, dead(4), &too_long).await,
        "bad-answer"
    );
    for screen in &mut night.screens[..2] {
        assert_eq!(put_right(screen, dead(4), why).await, "not-allowed");
    }
    // Ana could moderate the space, and is playing.
    let ana = &mut night.screens[3];
    assert_eq!(put_right(ana, dead(4), why).await, "you-played");

    assert_eq!(put_right(&mut night.mo, dead(4), why).await, "accepted");
    night.settle().await;
    let expected = json!({ "what": dead(4), "why": why });
    for screen in night.screens.iter().chain([&night.mo]) {
        assert_eq!(view(screen)["table"]["seats"][4]["alive"], false);
        assert_eq!(screen.last("corrected").unwrap(), expected);
    }
    // Nobody dies twice.
    assert_eq!(put_right(&mut night.mo, dead(4), why).await, "not-now");

    let path = format!("/api/spaces/{}/log", night.club.space);
    let (_, log) = night.club.server.get(&path, &night.club.ana).await;
    let entry = &log["page"]["entries"][0]["says"];
    assert_eq!(entry["action"], "game-corrected", "{log}");
    assert_eq!(entry["reason"], why);
    assert_eq!(entry["after"], dead(4));
}

#[tokio::test]
async fn a_moderator_goes_back_to_when_a_night_began_and_sees_nothing_hidden() {
    let mut night = Box::pin(Night::new()).await;
    night.sleep().await;
    let begun = night.mo.last("puts-right").unwrap()["begun"].clone();
    let last = begun.as_array().unwrap().last().unwrap().clone();
    let back = json!({ "back-to": last });
    // Nothing has been done since it began.
    assert_eq!(put_right(&mut night.mo, back, "Again").await, "not-now");
    let first = json!({ "back-to": begun[0] });
    assert_eq!(put_right(&mut night.mo, first, "Again").await, "accepted");
    night.settle().await;
    for screen in night.screens.iter().chain([&night.mo]) {
        let view = view(screen);
        assert_eq!(view["table"]["night"], Value::Null);
        assert_eq!(view["narrator"], Value::Null);
    }
    // Everyone reads their role again.
    let prompts = view(&night.screens[1])["you"]["prompts"].clone();
    assert_eq!(prompts[0]["label"], "see-role");
    assert_eq!(view(&night.mo)["you"], Value::Null);
}
