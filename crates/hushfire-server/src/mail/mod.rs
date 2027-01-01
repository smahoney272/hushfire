//! Sending email: sign-in codes, and notices when an account's sign-in methods change
//! ([ADR 0026](../../../docs/adr/0026-accounts-and-sign-in.md)).
//!
//! An instance sends through an SMTP server. In development it can write each message to the
//! server's log instead, and tests read what was sent from a [`Mailer::outbox`].
//! A [`Letter`] is written in the instance's name and colours.

mod letter;

use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lettre::message::header::{Header, HeaderName, HeaderValue};
use lettre::message::{Mailbox, MultiPart};
use url::Url;

use lettre::{AsyncSmtpTransport, AsyncTransport as _, Message, Tokio1Executor};

use crate::config::{MailConfig, MailTransport};
pub use letter::{Letter, Why};

/// How long the SMTP server has to take a message. Someone signing in is waiting for it.
const PATIENCE: Duration = Duration::from_secs(15);

/// How long it has to say it's there.
const PING_PATIENCE: Duration = Duration::from_secs(5);

/// Why a message couldn't be sent.
#[derive(Debug, thiserror::Error)]
pub enum MailError {
    /// The SMTP URL couldn't be read.
    #[error("the SMTP URL is not valid: {0}")]
    Url(#[source] lettre::transport::smtp::Error),
    /// The message couldn't be built.
    #[error("could not build the message: {0}")]
    Build(#[from] lettre::error::Error),
    /// The SMTP server refused it, or couldn't be reached.
    #[error("could not send the message: {}", without_words(.0))]
    Send(#[source] lettre::transport::smtp::Error),
    /// The SMTP server took too long.
    #[error("the SMTP server took too long to answer")]
    Slow,
}

/// What went wrong, without what the SMTP server said about it, which often repeats the address. The
/// whole of it is still in [`MailError::Send`]'s source, for an operator sending a test.
fn without_words(error: &lettre::transport::smtp::Error) -> String {
    match error.status() {
        Some(code) => format!("the SMTP server refused it, with {code}"),
        None if error.is_response() => "the SMTP server's answer couldn't be read".to_owned(),
        None => error.to_string(),
    }
}

/// One message, as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mail {
    /// Who it's to: one address.
    pub to: Mailbox,
    /// Its subject line.
    pub subject: String,
    /// The whole message in plain text, for apps and people who prefer it.
    pub body: String,
    /// The same in HTML, which loads nothing.
    pub html: String,
    /// Where a mail app can say that they want no more like it, if it's one they can stop (RFC 8058).
    pub stop: Option<Url>,
}

/// Sends the instance's email. Cloning it is cheap.
#[derive(Clone)]
pub struct Mailer {
    from: Mailbox,
    how: How,
    patience: Duration,
}

#[derive(Clone)]
enum How {
    Smtp(AsyncSmtpTransport<Tokio1Executor>),
    Log,
    Outbox(Arc<Mutex<Vec<Mail>>>),
}

impl fmt::Debug for Mailer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let how = match self.how {
            How::Smtp(_) => "smtp",
            How::Log => "log",
            How::Outbox(_) => "outbox",
        };
        f.debug_struct("Mailer")
            .field("from", &self.from.to_string())
            .field("how", &how)
            .field("patience", &self.patience)
            .finish()
    }
}

impl Mailer {
    /// A mailer as the configuration says.
    ///
    /// # Errors
    ///
    /// Returns an error if the SMTP URL can't be read.
    pub fn new(config: &MailConfig) -> Result<Self, MailError> {
        let how = match &config.transport {
            MailTransport::Smtp(url) => How::Smtp(
                AsyncSmtpTransport::<Tokio1Executor>::from_url(url.expose())
                    .map_err(MailError::Url)?
                    .build(),
            ),
            MailTransport::Log => How::Log,
        };
        Ok(Self {
            from: config.from.clone(),
            how,
            patience: PATIENCE,
        })
    }

    /// A mailer that keeps what it sends, for tests to read with [`Mailer::outbox`].
    #[must_use]
    pub fn outbox(from: Mailbox) -> (Self, Outbox) {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let mailer = Self {
            from,
            how: How::Outbox(Arc::clone(&sent)),
            patience: PATIENCE,
        };
        (mailer, Outbox(sent))
    }

    /// The same, giving the SMTP server only so long to take a message.
    #[must_use]
    pub fn with_patience(mut self, patience: Duration) -> Self {
        self.patience = patience;
        self
    }

    /// Whether the SMTP server answers and lets the instance in, or `None` if there isn't one.
    pub async fn answers(&self) -> Option<bool> {
        let How::Smtp(transport) = &self.how else {
            return None;
        };
        let patience = self.patience.min(PING_PATIENCE);
        let answer = tokio::time::timeout(patience, transport.test_connection()).await;
        Some(match answer {
            Ok(Ok(well)) => well,
            Ok(Err(error)) => {
                let error = without_words(&error);
                tracing::warn!(%error, "the SMTP server didn't let this instance in");
                false
            }
            Err(_) => {
                tracing::warn!("the SMTP server took too long to answer");
                false
            }
        })
    }

    /// Sends a message nobody is waiting for, after this returns if it takes an SMTP server. One that
    /// can't be sent is logged.
    pub async fn send_later(&self, mail: Mail) {
        let sending = async |mailer: &Self, mail| {
            if let Err(error) = mailer.send(mail).await {
                tracing::warn!(%error, "could not send a notice by email");
            }
        };
        if let How::Smtp(_) = self.how {
            let mailer = self.clone();
            tokio::spawn(async move { sending(&mailer, mail).await });
        } else {
            sending(self, mail).await;
        }
    }

    /// Sends one message.
    ///
    /// # Errors
    ///
    /// Returns an error if it can't be built or sent, or that takes too long.
    pub async fn send(&self, mail: Mail) -> Result<(), MailError> {
        match &self.how {
            How::Smtp(transport) => {
                let mut message = Message::builder()
                    .from(self.from.clone())
                    .to(mail.to)
                    .subject(mail.subject)
                    .message_id(Some(format!(
                        "<{}@{}>",
                        uuid::Uuid::new_v4(),
                        self.from.email.domain()
                    )))
                    .header(AutoSubmitted);
                if let Some(stop) = &mail.stop {
                    message = message
                        .header(ListUnsubscribe(stop.clone()))
                        .header(OneClick);
                }
                let message =
                    message.multipart(MultiPart::alternative_plain_html(mail.body, mail.html))?;
                tokio::time::timeout(self.patience, transport.send(message))
                    .await
                    .map_err(|_| MailError::Slow)?
                    .map_err(MailError::Send)?;
            }
            How::Log => {
                // Development only: the configuration refuses this away from localhost.
                tracing::info!(
                    to = %mail.to,
                    subject = %mail.subject,
                    body = %mail.body,
                    "email not sent: [mail] provider is \"log\""
                );
            }
            How::Outbox(sent) => {
                if let Ok(mut sent) = sent.lock() {
                    sent.push(mail);
                }
            }
        }
        Ok(())
    }
}

/// Says a program sent the message (RFC 3834), so nobody's out-of-office reply answers it.
#[derive(Clone)]
struct AutoSubmitted;

impl Header for AutoSubmitted {
    fn name() -> HeaderName {
        HeaderName::new_from_ascii_str("Auto-Submitted")
    }

    fn parse(_: &str) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        Ok(Self)
    }

    fn display(&self) -> HeaderValue {
        HeaderValue::new(Self::name(), "auto-generated".to_owned())
    }
}

/// Where to say that they want no more of these.
#[derive(Clone)]
struct ListUnsubscribe(Url);

impl Header for ListUnsubscribe {
    fn name() -> HeaderName {
        HeaderName::new_from_ascii_str("List-Unsubscribe")
    }

    fn parse(value: &str) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        Ok(Self(value.trim_matches(['<', '>']).parse()?))
    }

    fn display(&self) -> HeaderValue {
        HeaderValue::new(Self::name(), format!("<{}>", self.0))
    }
}

/// Says that one request there is enough.
#[derive(Clone)]
struct OneClick;

impl Header for OneClick {
    fn name() -> HeaderName {
        HeaderName::new_from_ascii_str("List-Unsubscribe-Post")
    }

    fn parse(_: &str) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        Ok(Self)
    }

    fn display(&self) -> HeaderValue {
        HeaderValue::new(Self::name(), "List-Unsubscribe=One-Click".to_owned())
    }
}

/// What a test mailer has sent.
#[derive(Debug, Clone)]
pub struct Outbox(Arc<Mutex<Vec<Mail>>>);

impl Outbox {
    /// Everything sent so far, oldest first.
    #[must_use]
    pub fn sent(&self) -> Vec<Mail> {
        self.0.lock().map_or_default(|sent| sent.clone())
    }

    /// The last message sent, if any.
    #[must_use]
    pub fn last(&self) -> Option<Mail> {
        self.sent().pop()
    }
}
