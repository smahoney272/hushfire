//! Whether there's a newer release ([ADR 0173](../../../docs/adr/0173-releases-and-update-checks.md)).
//!
//! Asking is the only thing an instance sends out that nobody set up. It's asked only when an operator looks at the
//! console, and says nothing about the instance.

use std::sync::Arc;
use std::time::Duration;

use semver::Version;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use tokio::time::Instant;
use url::Url;

/// What the project's latest release says about itself.
pub const FEED: &str =
    "https://github.com/smahoney272/hushfire/releases/latest/download/release.json";

/// How long to wait for an answer: an operator is waiting too.
const PATIENCE: Duration = Duration::from_secs(5);
/// How long an answer is kept for.
const KEPT: Duration = Duration::from_hours(24);
/// How long after a failure it's asked again.
const AGAIN: Duration = Duration::from_mins(15);
/// The most that's read of an answer, which is a line or two.
const MOST_BYTES: usize = 4096;

/// The `[updates]` section.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct UpdatesConfig {
    /// Whether to look for newer releases.
    pub check: bool,
    /// Where they're announced: another place for an instance that runs a version of its own.
    pub feed: Url,
}

impl Default for UpdatesConfig {
    fn default() -> Self {
        #[expect(clippy::unwrap_used, reason = "a constant, which a test reads")]
        let feed = Url::parse(FEED).unwrap();
        Self { check: true, feed }
    }
}

/// What the feed says.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Release {
    version: Version,
    /// The latest one that fixed a security problem, if any has.
    #[serde(default)]
    security: Option<Version>,
    /// What's in it, on the feed's own site.
    #[serde(default)]
    notes: Option<Url>,
}

/// `GET /api/console/update`: whether there's a newer release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum UpdateCheck {
    /// The instance file says not to look.
    Off,
    /// The releases couldn't be read.
    Unknown,
    /// This is the latest.
    Current,
    /// There's a newer one.
    Newer {
        /// Which.
        version: String,
        /// Whether a security problem has been fixed since the version this server runs.
        security: bool,
        /// Where to read what's in it.
        notes: Option<String>,
    },
}

/// Looks for newer releases, and remembers the answer.
#[derive(Debug, Clone)]
pub struct Updates(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    config: UpdatesConfig,
    /// Held while asking, so that two operators ask once.
    last: Mutex<Option<(Instant, Option<Release>)>>,
}

impl Updates {
    /// Looks where `config` says.
    #[must_use]
    pub fn new(config: UpdatesConfig) -> Self {
        let last = Mutex::new(None);
        Self(Arc::new(Inner { config, last }))
    }

    /// Whether there's a release newer than `running`.
    pub async fn check(&self, running: &str) -> UpdateCheck {
        let Inner { config, last } = &*self.0;
        if !config.check {
            return UpdateCheck::Off;
        }
        let mut last = last.lock().await;
        let known = last
            .as_ref()
            .filter(|(asked, found)| asked.elapsed() < if found.is_some() { KEPT } else { AGAIN });
        let found = if let Some((_, found)) = known {
            found.clone()
        } else {
            let found = match ask(&config.feed).await {
                Ok(release) => Some(release),
                Err(error) => {
                    tracing::warn!(%error, "couldn't look for a newer release");
                    None
                }
            };
            *last = Some((Instant::now(), found.clone()));
            found
        };
        drop(last);
        match (found, running.parse()) {
            (Some(release), Ok(running)) => release.beside(&running, &config.feed),
            _ => UpdateCheck::Unknown,
        }
    }
}

impl Release {
    fn beside(self, running: &Version, feed: &Url) -> UpdateCheck {
        if self.version <= *running {
            return UpdateCheck::Current;
        }
        UpdateCheck::Newer {
            security: self.security.is_some_and(|fixed| fixed > *running),
            // An operator follows it, so it can't lead away from where they get releases.
            notes: self
                .notes
                .filter(|notes| notes.origin() == feed.origin())
                .map(String::from),
            version: self.version.to_string(),
        }
    }
}

/// Why the releases couldn't be read.
#[derive(Debug, thiserror::Error)]
enum FeedError {
    #[error(transparent)]
    Reach(#[from] reqwest::Error),
    #[error("the answer is too long to be a release")]
    TooLong,
    #[error("the answer isn't a release: {0}")]
    Unreadable(#[from] serde_json::Error),
}

async fn ask(feed: &Url) -> Result<Release, FeedError> {
    let client = reqwest::Client::builder()
        // Not which version, or whose.
        .user_agent("Hushfire")
        .timeout(PATIENCE)
        .build()?;
    let mut answer = client.get(feed.clone()).send().await?.error_for_status()?;
    let mut body = Vec::new();
    while let Some(part) = answer.chunk().await? {
        body.extend_from_slice(&part);
        if body.len() > MOST_BYTES {
            return Err(FeedError::TooLong);
        }
    }
    Ok(serde_json::from_slice(&body)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beside(running: &str, release: &str) -> UpdateCheck {
        let release: Release = serde_json::from_str(release).unwrap();
        release.beside(
            &running.parse().unwrap(),
            &"https://example.org/feed.json".parse().unwrap(),
        )
    }

    #[test]
    fn its_newer_only_by_the_order_of_versions() {
        let release = r#"{"version":"1.10.0","security":"1.9.2"}"#;
        for (running, newer, security) in [
            ("1.9.1", true, true),
            ("1.9.2", true, false),
            ("1.10.0-rc.1", true, false),
            ("1.10.0", false, false),
            ("2.0.0", false, false),
        ] {
            let found = beside(running, release);
            let expected = if newer {
                UpdateCheck::Newer {
                    version: "1.10.0".to_owned(),
                    security,
                    notes: None,
                }
            } else {
                UpdateCheck::Current
            };
            assert_eq!(found, expected, "{running}");
        }
    }

    #[test]
    fn its_notes_are_where_the_feed_is() {
        for (notes, kept) in [
            ("https://example.org/notes/2", true),
            ("https://example.com/notes/2", false),
            ("http://example.org/notes/2", false),
            ("javascript:alert(1)", false),
        ] {
            let release = format!(r#"{{"version":"2.0.0","notes":"{notes}"}}"#);
            let UpdateCheck::Newer { notes: shown, .. } = beside("1.0.0", &release) else {
                panic!("2.0.0 is newer");
            };
            assert_eq!(shown.is_some(), kept, "{notes}");
        }
    }

    #[test]
    fn it_looks_unless_told_not_to() {
        let config = UpdatesConfig::default();
        assert!(config.check);
        assert_eq!(config.feed.as_str(), FEED);
    }
}
