//! Seeing more than the table while watching ([ADR 0166](../../../docs/adr/0166-seeing-more-than-the-table.md)): who's
//! shown what a player sees or the whole truth, when, and who's told.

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

use std::time::Duration;

use axum::http::{Method, StatusCode};
use hushfire_server::room::protocol::Admission;
use serde_json::{Value, json};

use club::Club;
use spaces::teen;
use team::{Screen, Server, SignedIn, Table, born};

const NARRATOR: usize = 0;
/// In seat 0.
const BO: usize = 1;
const CAI: usize = 2;

/// A game in a space, which Eve watches.
struct Watched {
    /// Keeps the server running.
    _club: Club,
    table: Table,
    eve: Screen,
    /// Eve's number in the room.
    person: Value,
}

impl Watched {
    /// Where each minute of the delay lasts this long.
    async fn new(minute: Duration) -> Self {
        let server = Server::start_timed(|t| t.delay_minute = minute).await;
        let club = Box::pin(Club::on(server)).await;
        let dee = club.server.sign_up("dee").await;
        club.server.join(&dee, &club.link, "Dee").await;
        let table = club.big_game(&dee, None).await;
        let eve = club.server.sign_up("eve").await;
        club.server.join(&eve, &club.link, "Eve").await;
        Box::pin(Self::by(club, table, &eve)).await
    }

    async fn by(club: Club, mut table: Table, eve: &SignedIn) -> Self {
        table.screens[NARRATOR]
            .say(&json!({ "watching": "open" }))
            .await;
        let told = table.screens[NARRATOR].until("watching").await;
        let link = told["desk"]["link"].as_str().unwrap().to_owned();
        let body = json!({ "who": { "name": "Eve" }, "born": born() });
        let path = format!("/api/watch/{link}/people");
        let seat = club.admitted(&path, eve, body).await;
        let seat = Admission {
            room: format!("watch/{link}"),
            key: seat.key,
        };
        let eve = club.server.enter(&seat).await;
        let mut watched = Self {
            _club: club,
            table,
            eve,
            person: Value::Null,
        };
        watched.settle().await;
        let desk = watched.told(NARRATOR)["desk"].clone();
        watched.person = desk["people"][0]["id"].clone();
        watched
    }

    async fn settle(&mut self) {
        for screen in &mut self.table.screens {
            screen.settle().await;
        }
        self.eve.settle().await;
    }

    async fn ask(&mut self, who: usize, ask: Value) {
        let ask = json!({ "watching": ask });
        self.table.screens[who].say(&ask).await;
        self.settle().await;
    }

    async fn rules(&mut self, follow: bool, live: bool) {
        let rules = json!({ "follow": follow, "live": live, "minutes": 1 });
        self.ask(NARRATOR, json!({ "set-rules": rules })).await;
    }

    async fn show(&mut self, truth: Value) {
        let show = json!({ "show": { "person": self.person, "truth": truth } });
        self.ask(NARRATOR, show).await;
    }

    async fn follow(&mut self, seat: Value) {
        self.eve
            .say(&json!({ "watching": { "follow": { "seat": seat } } }))
            .await;
        self.settle().await;
    }

    /// Bo's answer.
    async fn lets(&mut self, who: usize, may: bool) {
        let answer = json!({ "let": { "person": self.person, "may": may } });
        self.ask(who, answer).await;
    }

    fn told(&self, who: usize) -> Value {
        self.table.screens[who].last("watching").unwrap()
    }

    /// What Eve sees.
    fn view(&self) -> Value {
        self.eve.last("view").unwrap()["view"].clone()
    }

    /// Whether Eve sees the public table and nothing else.
    fn is_public(&self) -> bool {
        let view = self.view();
        view.get("you").is_none() && view.get("narrator").is_none()
    }

    /// The Narrator puts a player out of the game or back in it.
    async fn alive(&mut self, seat: u16, alive: bool) {
        let action = json!({ "set-alive": { "seat": seat, "alive": alive } });
        let act = json!({ "act": { "reference": 8, "action": action } });
        self.table.screens[NARRATOR].say(&act).await;
        self.settle().await;
    }

    /// Whether the seat is alive on the table that Eve sees.
    fn sees_alive(&self, seat: usize) -> bool {
        self.view()["table"]["seats"][seat]["alive"] == true
    }

    /// Waits until Eve is sent something that this is true of.
    async fn until(&mut self, so: impl Fn(&Self) -> bool) {
        while !so(self) {
            assert!(self.eve.read().await.is_some());
        }
    }
}

#[tokio::test]
async fn a_player_is_followed_only_once_they_say_yes_and_can_stop_it() {
    let mut w = Box::pin(Watched::new(Duration::from_mins(1))).await;
    // It's off until the Narrator lets people ask.
    w.follow(json!(0)).await;
    assert!(w.told(BO).get("asks").is_none());
    w.rules(true, true).await;
    w.follow(json!(0)).await;
    let eve = w.told(BO)["asks"][0].clone();
    assert_eq!((&eve["id"], &eve["name"]), (&w.person, &json!("Eve")));
    assert_eq!(w.eve.last("watching").unwrap()["asked"], 0);
    assert!(w.is_public());
    // Nobody else can answer for Bo, or is told of it.
    w.lets(CAI, true).await;
    w.lets(NARRATOR, true).await;
    assert!(w.is_public());
    assert!(!format!("{:?}", w.table.screens[CAI].heard).contains("Eve"));

    w.lets(BO, true).await;
    let bos = w.table.screens[BO].last("view").unwrap()["view"].clone();
    assert_eq!(w.view()["you"], bos["you"], "exactly what Bo sees");
    assert_eq!(w.view()["you"]["seat"], 0);
    assert!(w.view().get("narrator").is_none());
    assert_eq!(w.told(BO)["followers"][0]["id"], w.person);
    let shown = json!([{ "person": w.person, "watches": { "follows": 0 } }]);
    assert_eq!(w.told(NARRATOR)["desk"]["shown"], shown);
    assert!(w.told(CAI).get("followers").is_none());
    assert!(!format!("{:?}", w.table.screens[CAI].heard).contains("Eve"));
    // They can answer nothing.
    let nias = w.table.screens[NARRATOR].last("view").unwrap();
    let prompt = nias["view"]["narrator"]["prompts"][0]["id"].clone();
    assert!(!prompt.is_null());
    let answer = json!({ "prompt": prompt, "answer": "acknowledge" });
    w.eve
        .say(&json!({ "answer": { "reference": 3, "answer": answer } }))
        .await;
    loop {
        let read = w.eve.read().await.unwrap();
        if read["reply"]["reference"] == 3 {
            assert_eq!(read["reply"]["outcome"]["refused"]["reason"], "not-allowed");
            break;
        }
    }

    w.lets(BO, false).await;
    assert!(w.is_public());
    // And Bo isn't asked again.
    w.follow(json!(0)).await;
    assert!(w.told(BO).get("asks").is_none());
    // Turning it off ends it for anyone else at once.
    w.follow(json!(1)).await;
    w.lets(CAI, true).await;
    assert_eq!(w.view()["you"]["seat"], 1);
    w.rules(false, false).await;
    assert!(w.is_public());

    // Whoever agreed to being followed on a delay is asked again before it's live.
    w.rules(true, false).await;
    w.follow(json!(1)).await;
    w.lets(CAI, true).await;
    assert_eq!(w.told(CAI)["followers"][0]["id"], w.person);
    w.rules(true, true).await;
    assert!(w.told(CAI).get("followers").is_none() && w.is_public());
}

#[tokio::test]
async fn what_is_seen_late_holds_nothing_newer_than_the_delay() {
    let mut w = Box::pin(Watched::new(Duration::from_secs(4))).await;
    w.rules(true, false).await;
    w.follow(json!(0)).await;
    w.lets(BO, true).await;
    w.show(json!("delayed")).await;
    // The truth goes before following someone.
    w.until(|w| w.view().get("narrator").is_some()).await;
    let view = w.view();
    assert_eq!(view["narrator"]["prompts"], json!([]));
    assert!(view.get("you").is_none());
    assert!(w.sees_alive(1));
    w.alive(1, false).await;
    assert!(w.sees_alive(1), "it hasn't come yet");
    assert!(w.view().get("narrator").is_some());
    let sent = tokio::time::Instant::now();
    w.until(|w| !w.sees_alive(1)).await;
    assert!(sent.elapsed() > Duration::from_secs(2));

    // Following is as late.
    w.show(Value::Null).await;
    w.until(|w| w.view().get("you").is_some()).await;
    w.alive(1, true).await;
    assert!(!w.sees_alive(1) && w.view().get("narrator").is_none());
    w.until(|w| w.sees_alive(1)).await;
}

#[tokio::test]
async fn everyone_is_told_that_someone_sees_the_truth_and_only_the_narrator_who() {
    let mut w = Box::pin(Watched::new(Duration::from_mins(1))).await;
    // Only the Narrator can show it.
    let show = json!({ "show": { "person": w.person, "truth": "live" } });
    w.ask(BO, show.clone()).await;
    w.eve.say(&json!({ "watching": show })).await;
    w.settle().await;
    assert!(w.is_public());
    assert!(w.told(CAI).get("truth").is_none());

    w.show(json!("live")).await;
    let view = w.view();
    assert_eq!(view["narrator"]["seats"].as_array().unwrap().len(), 5);
    assert_eq!(view["narrator"]["prompts"], json!([]));
    w.alive(1, false).await;
    assert!(!w.sees_alive(1), "as it happens");
    assert_eq!(w.told(CAI)["truth"], true);
    assert!(!format!("{:?}", w.table.screens[CAI].heard).contains("Eve"));
    let shown = json!({ "truth": "live" });
    assert_eq!(w.eve.last("watching").unwrap()["shown"], shown);
    // On a delay, there's only the table until it has passed.
    w.show(json!("delayed")).await;
    assert!(w.is_public());
    w.show(Value::Null).await;
    assert!(w.is_public());
    assert!(w.told(CAI).get("truth").is_none());
}

#[tokio::test]
async fn a_game_with_someone_under_eighteen_in_it_shows_the_truth_late_to_nobody() {
    let server = Server::start_timed(|t| t.delay_minute = Duration::from_millis(1)).await;
    let club = Box::pin(Club::on(server)).await;
    let tia = club.server.sign_up_born("tia", teen()).await;
    club.server.join(&tia, &club.link, "Tia").await;
    let room = club.room().await;
    let path = format!("/api/rooms/{}/people", room.id);
    let who = json!({ "who": { "name": "Tia" }, "born": teen() });
    club.admitted(&path, &tia, who).await;
    let table = Table {
        seats: Vec::new(),
        screens: room.screens,
    };
    let eve = club.server.sign_up("eve").await;
    club.server.join(&eve, &club.link, "Eve").await;
    let mut w = Box::pin(Watched::by(club, table, &eve)).await;
    w.show(json!("delayed")).await;
    let desk = w.told(NARRATOR)["desk"].clone();
    assert_eq!(desk["refused"], w.person);
    assert!(desk.get("shown").is_none());
    assert!(!format!("{:?}", w.table.screens[BO].heard).contains("refused"));
    w.show(json!("live")).await;
    let desk = w.told(NARRATOR)["desk"].clone();
    assert!(desk.get("refused").is_none());
    assert_eq!(desk["shown"][0]["watches"], json!({ "truth": "live" }));
}

#[tokio::test]
async fn a_room_in_no_space_or_a_game_the_rules_run_shows_nobody_more() {
    let server = Server::start_timed(|t| t.delay_minute = Duration::from_millis(1)).await;
    let mut table = server.lobby().await;
    let nia = &mut table.screens[NARRATOR];
    nia.say(&json!({ "watching": "open" })).await;
    let told = nia.until("watching").await;
    assert!(told.get("rules").is_none());
    let link = told["desk"]["link"].as_str().unwrap().to_owned();
    let body = json!({ "who": { "name": "Eve" }, "born": born() });
    let path = format!("/api/watch/{link}/people");
    let (joined, _) = server.stranger(Method::POST, &path, body).await;
    assert_eq!(joined, StatusCode::CREATED);
    nia.settle().await;
    let person = nia.last("watching").unwrap()["desk"]["people"][0]["id"].clone();
    let rules = json!({ "follow": true, "live": true, "minutes": 1 });
    for ask in [
        json!({ "set-rules": rules }),
        json!({ "show": { "person": person, "truth": "live" } }),
    ] {
        nia.say(&json!({ "watching": ask })).await;
        nia.settle().await;
        let told = nia.last("watching").unwrap();
        assert!(told.get("rules").is_none() && told.get("truth").is_none());
        assert!(told["desk"].get("shown").is_none());
    }

    let club = Box::pin(Club::on(server)).await;
    let body = json!({
        "who": { "name": "Nia" }, "born": born(), "game": "werewolf", "rules": true,
        "place": { "space": club.space },
    });
    let nia = club.admitted("/api/rooms", &club.nia, body).await;
    let screens = vec![club.server.enter(&nia).await];
    let table = Table {
        seats: vec![nia],
        screens,
    };
    let eve = club.server.sign_up("eve").await;
    club.server.join(&eve, &club.link, "Eve").await;
    let mut w = Box::pin(Watched::by(club, table, &eve)).await;
    for truth in ["live", "delayed"] {
        w.show(json!(truth)).await;
        let told = w.told(NARRATOR);
        assert!(told["desk"].get("shown").is_none() && told.get("truth").is_none());
    }
    // Players can still be followed.
    w.rules(true, false).await;
    assert_eq!(w.told(NARRATOR)["rules"]["follow"], true);
}

#[tokio::test]
async fn what_someone_points_out_is_theirs_alone() {
    let mut w = Box::pin(Watched::new(Duration::from_mins(1))).await;
    let points = |seats: Value, arrows: Value| json!({ "watching": { "mark": { "seats": seats, "arrows": arrows } } });
    let arrow = |from: u16, to: u16| json!({ "from": from, "to": to });
    // Nobody's in seat 90, and an arrow has to go somewhere.
    let marks = points(
        json!([1, 90]),
        json!([arrow(0, 1), arrow(2, 2), arrow(0, 90)]),
    );
    w.eve.say(&marks).await;
    w.settle().await;
    let told = w.eve.last("watching").unwrap();
    assert_eq!(
        told["marks"],
        json!({ "seats": [1], "arrows": [arrow(0, 1)] })
    );
    for who in [NARRATOR, BO, CAI] {
        assert!(w.told(who).get("marks").is_none());
    }
    // A player has no overlays to point on.
    w.table.screens[BO].say(&marks).await;
    w.settle().await;
    assert!(w.told(BO).get("marks").is_none());
    w.eve.say(&points(json!([]), json!([]))).await;
    w.settle().await;
    assert!(w.eve.last("watching").unwrap().get("marks").is_none());
}
