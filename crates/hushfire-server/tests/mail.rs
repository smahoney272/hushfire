//! Sending email through an SMTP server, here a small one that keeps what it's sent (instances.md
//! section 6).

#![allow(clippy::unwrap_used, reason = "tests may panic on setup failures")]

use std::time::{Duration, Instant};

use hushfire_server::config::{InstanceConfig, MailConfig, MailTransport, Secret};
use hushfire_server::mail::{Mail, MailError, Mailer};

#[path = "common/smtp.rs"]
mod smtp;

use smtp::smtp;

fn config(port: u16) -> MailConfig {
    MailConfig {
        from: "Lantern Club <play@lantern.example>".parse().unwrap(),
        transport: MailTransport::Smtp(Secret::new(format!("smtp://127.0.0.1:{port}"))),
    }
}

fn mail(to: &str) -> Mail {
    Mail {
        to: to.parse().unwrap(),
        subject: "Your code".to_owned(),
        body: "In plain words.".to_owned(),
        html: "<p>In colour.</p>".to_owned(),
        stop: Some("https://lantern.example/api/news/stop/x".parse().unwrap()),
    }
}

#[tokio::test]
async fn a_message_has_both_kinds_of_body_and_the_headers_mail_services_expect() {
    let (port, mut kept) = smtp(true).await;
    let mailer = Mailer::new(&config(port)).unwrap();
    assert_eq!(mailer.answers().await, Some(true));
    mailer.send(mail("ada@example.org")).await.unwrap();
    let sent = kept.recv().await.unwrap();
    for expected in [
        "Content-Type: multipart/alternative",
        "In plain words.",
        "<p>In colour.</p>",
        "Auto-Submitted: auto-generated",
        "List-Unsubscribe: <https://lantern.example/api/news/stop/x>",
        "List-Unsubscribe-Post: List-Unsubscribe=One-Click",
        "To: ada@example.org",
    ] {
        assert!(sent.contains(expected), "{expected} in {sent}");
    }
    // The plain text is first, because apps show the last kind they can.
    assert!(sent.find("In plain words.") < sent.find("In colour."));
    let id = sent.lines().find(|l| l.starts_with("Message-ID:")).unwrap();
    assert!(id.ends_with("@lantern.example>"), "{id}");
}

#[tokio::test]
async fn a_server_that_says_nothing_is_given_up_on() {
    let (port, _kept) = smtp(false).await;
    let patience = Duration::from_millis(300);
    let mailer = Mailer::new(&config(port)).unwrap().with_patience(patience);
    let started = Instant::now();
    let failed = mailer.send(mail("ada@example.org")).await.unwrap_err();
    assert!(matches!(failed, MailError::Slow), "{failed}");
    assert_eq!(mailer.answers().await, Some(false));
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[tokio::test]
async fn an_operator_can_send_a_test() {
    let (port, mut kept) = smtp(true).await;
    let example = include_str!("../../../deploy/instance.example.toml");
    let mut instance = InstanceConfig::from_toml(example, |key| match key {
        "DATABASE_URL" => Some("postgres://nobody@127.0.0.1:1/none".to_owned()),
        "VALKEY_URL" => Some("redis://127.0.0.1:1".to_owned()),
        _ => None,
    })
    .unwrap();
    instance.mail = Some(config(port));
    // It needs neither the database nor Valkey.
    hushfire_server::test_mail(&instance, "ada@example.org")
        .await
        .unwrap();
    let sent = kept.recv().await.unwrap();
    assert!(sent.contains("Subject: A test from Hushfire"), "{sent}");

    let refused = hushfire_server::test_mail(&instance, "refused@example.org").await;
    let why = format!("{:?}", refused.unwrap_err());
    assert!(why.contains("no such person"), "{why}");
    instance.mail = None;
    let none = hushfire_server::test_mail(&instance, "ada@example.org").await;
    assert!(none.unwrap_err().to_string().contains("[mail]"));
}
