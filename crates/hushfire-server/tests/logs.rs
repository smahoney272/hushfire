//! Nothing private in the server's log, however much of it an operator asks for: whole games are played
//! with everything logged, and then the log is searched. Docker must be running, unless `pnpm check`
//! shares its services.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod common;

#[path = "common/collector.rs"]
mod collector;

#[path = "common/smtp.rs"]
mod smtp;

#[path = "common/team.rs"]
#[allow(dead_code, reason = "these tests need only part of the shared helpers")]
mod team;

use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::http::{Method, StatusCode};
use hushfire_server::account::Accounts;
use hushfire_server::config::{MailConfig, MailTransport, Secret};
use hushfire_server::logging;
use hushfire_server::mail::Mailer;
use hushfire_server::traces::Traces;
use hushfire_sim::client::Server as Simulated;
use hushfire_sim::game::{self, Options};
use hushfire_sim::player::Style;
use serde_json::{Value, json};
use tracing_subscriber::util::SubscriberInitExt as _;

use team::*;

/// Somewhere to write a log that a test can read.
#[derive(Clone, Default)]
struct Kept(Arc<Mutex<Vec<u8>>>);

impl io::Write for Kept {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Kept {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

/// What mustn't be in the log, and what it is.
#[derive(Default)]
struct Private(Vec<(&'static str, String)>);

impl Private {
    fn add(&mut self, what: &'static str, value: impl Into<String>) {
        self.0.push((what, value.into()));
    }

    /// The lines that hold any of it. A single word has to be there as a word of its own.
    fn found_in(&self, log: &str) -> Vec<String> {
        let word = |c: char| c.is_alphanumeric();
        let holds = |line: &str, value: &str| {
            if value.chars().all(word) {
                line.split(|c| !word(c)).any(|w| w == value)
            } else {
                line.contains(value)
            }
        };
        let mut found = Vec::new();
        for (what, value) in &self.0 {
            let line = log.lines().find(|line| holds(line, value));
            found.extend(line.map(|line| format!("{what}: {line}")));
        }
        found
    }
}

/// Signs in by email through a mail server, and then tries an address that server refuses by name.
async fn sign_in_by_email(server: &mut Server, private: &mut Private) {
    let (port, mut inbox) = smtp::smtp(true).await;
    let mailer = Mailer::new(&MailConfig {
        from: "Lantern Club <play@lantern.example>".parse().unwrap(),
        transport: MailTransport::Smtp(Secret::new(format!("smtp://127.0.0.1:{port}"))),
    })
    .unwrap();
    let accounts = Accounts::new(ORIGIN.parse().unwrap(), Some(mailer));
    server.state = server.state.clone().with_accounts(accounts);

    let address = "marigold@example.org";
    private.add("an email address", address);
    let asked = json!({ "address": address });
    let (status, body) = server
        .stranger(Method::POST, "/api/auth/email", asked)
        .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    // Long lines are folded with a trailing `=` on their way through the mail.
    let mail = inbox.recv().await.unwrap().replace("=\n", "");
    let link = mail.lines().find(|l| l.starts_with(ORIGIN)).unwrap();
    let (challenge, code) = link.split_once('#').unwrap().1.split_once('.').unwrap();
    private.add("a sign-in code", code);
    private.add("a sign-in link", challenge);
    let answer = json!({ "challenge": challenge, "code": code });
    let (status, verified) = server
        .stranger(Method::POST, "/api/auth/email/verify", answer)
        .await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    private.add("a sign-up token", verified["signup"].as_str().unwrap());

    let address = "refused@example.org";
    private.add("an address a mail server refused", address);
    let asked = json!({ "address": address });
    let (status, _) = server
        .stranger(Method::POST, "/api/auth/email", asked)
        .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
}

/// Writes in a channel, which has to be allowed.
async fn say(screen: &mut Screen, mut what: Value) {
    what["reference"] = json!(5);
    screen.heard.retain(|m| m.get("sent").is_none());
    screen.say(&json!({ "say": what })).await;
    let sent = screen.until("sent").await;
    assert_eq!(sent.get("refused"), None, "{what}: {sent}");
}

/// People talk, whisper, send things that can't be read, and report each other. Returns the room's link.
async fn talk(server: &Server, private: &mut Private) -> String {
    let who = server.sign_up("wren").await;
    private.add("an account's address", "wren@example.org");
    private.add("a session", who.cookie.split_once('=').unwrap().1);
    assert_eq!(server.get("/api/account", &who).await.0, StatusCode::OK);

    // The room's own chat is for the lobby.
    let mut table = server.lobby().await;
    private.add("chat", "meet by the well");
    let chat = json!({ "channel": {}, "words": "meet by the well" });
    say(&mut table.screens[1], chat).await;
    table.screens[0].say(&json!("start")).await;
    for screen in &mut table.screens {
        screen.until("view").await;
    }
    for (seat, name) in table.seats.iter().zip(["Nia"].into_iter().chain(PLAYERS)) {
        private.add("a name", name);
        private.add("a key to a room", seat.key.clone());
    }
    let whispers = json!({ "switch-channel": { "channel": "whispers", "on": true } });
    let act = json!({ "act": { "reference": 8, "action": whispers } });
    table.screens[0].say(&act).await;
    for screen in &mut table.screens {
        screen.settle().await;
    }

    private.add("a whisper", "keep this quiet");
    let whisper = json!({ "channel": { "id": "whispers" }, "to": 1, "words": "keep this quiet" });
    say(&mut table.screens[1], whisper).await;

    // Neither of these can be read, and saying why could repeat them.
    private.add("a message that can't be read", "unreadable-saffron");
    let unread =
        json!({ "say": { "words": "unreadable-saffron", "reference": "unreadable-saffron" } });
    table.screens[1].say(&unread).await;
    table.screens[1].settle().await;
    let unread = json!({ "who": "unreadable-saffron", "born": "unreadable-saffron" });
    let (status, _) = server.stranger(Method::POST, "/api/rooms", unread).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    private.add("what a report says", "It hurt.");
    table.screens[1].report(person(2), "abuse").await;
    table.seats[0].room.clone()
}

#[tokio::test]
async fn whole_games_leave_nothing_private_in_the_log() {
    let log = Kept::default();
    let writer = log.clone();
    let traces = Traces::default();
    logging::subscriber(Some("trace"), move || writer.clone(), &traces).init();
    let (collector, sent) = collector::start().await;
    traces.send(&collector).unwrap();
    let mut private = Private::default();

    let mut server = Server::start().await;
    private.add(
        "the database's address",
        server.config.database.url.expose(),
    );
    private.add("Valkey's address", server.config.valkey.url.expose());
    // The migrations are logged too, and their comments name a game.
    let ready = log.text().len();
    sign_in_by_email(&mut server, &mut private).await;
    let room = talk(&server, &mut private).await;

    let options = Options {
        players: 8,
        seed: 2,
        style: Style::instant(),
        limit: Duration::from_secs(120),
    };
    let simulated = Simulated::new(server.address.to_string());
    let report = game::play(&simulated, &options).await.unwrap();
    assert!(report.winner.is_some());
    for name in &game::NAMES[..8] {
        private.add("a simulated player's name", *name);
    }
    let mut roles = Private::default();
    for role in ["werewolf", "seer", "protector", "hunter", "villager"] {
        roles.add("a role", role);
    }

    // It's the server's own log, and the libraries' lines are in it, or this would show nothing.
    let text = log.text();
    for expected in [
        "a report was made",
        "ignored a message that can't be read",
        "the SMTP server refused it, with 550",
        "sqlx",
        "tungstenite",
    ] {
        assert!(text.contains(expected), "no `{expected}` in the log");
    }
    let mut found = private.found_in(&text);

    // What's sent to an operator's monitoring holds none of it either, or the room a request was for.
    let steps = sent.settled().await;
    for expected in ["POST /api/rooms", "/api/rooms/{room}/people", "room update"] {
        assert!(steps.contains(expected), "no `{expected}` in the traces");
    }
    private.add("a room", room);
    found.extend(private.found_in(&steps));
    found.extend(roles.found_in(&steps));
    found.extend(roles.found_in(&text[ready..]));
    assert!(found.is_empty(), "in the log:\n{}", found.join("\n"));
}
