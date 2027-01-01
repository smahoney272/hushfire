//! What the instance's emails look like: its name, colours and links, in plain text and in HTML that
//! says the same ([instances.md section 4](../../../../docs/design/instances.md#4-branding)).
//!
//! The HTML loads nothing, so nobody can tell who opened a message, and no mail app has pictures to
//! block. Everything in it that someone else wrote, such as a passkey's name, is escaped.

use std::fmt::Write as _;

use lettre::message::Mailbox;
use url::Url;

use super::Mail;
use crate::config::{PublicConfig, ThemeToken};

/// Colours of the app's day theme, as `packages/ui/src/tokens.ts` has them.
const BACKGROUND: &str = "#F6EFE3";
const SURFACE: &str = "#FFF9F0";
const LINE: &str = "#D9CBB6";
const TEXT: &str = "#2A1F1A";
const MUTED: &str = "#6B5648";

/// Why someone is getting a message, which it says at its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// Someone gave this address, to sign in or to add it.
    Asked,
    /// The address is on an account.
    Account,
    /// They chose to have news by email.
    Chose,
    /// Whoever runs the instance is trying its email out.
    Test,
}

/// A part of a message.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Words(String),
    Code {
        code: String,
        about: String,
    },
    Link {
        lead: String,
        label: String,
        to: Url,
    },
}

/// A message to someone, before it has the instance's looks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Letter {
    subject: String,
    why: Why,
    parts: Vec<Part>,
    /// Where to stop these: a page, and what a mail app can ask by itself.
    stop: Option<(Url, Url)>,
}

impl Letter {
    /// A message with nothing in it yet.
    #[must_use]
    pub fn new(subject: impl Into<String>, why: Why) -> Self {
        Self {
            subject: subject.into(),
            why,
            parts: Vec::new(),
            stop: None,
        }
    }

    /// Adds a paragraph, or several with empty lines between them.
    #[must_use]
    pub fn says(mut self, words: impl Into<String>) -> Self {
        self.parts.push(Part::Words(words.into()));
        self
    }

    /// Adds a code to type in, and something about it.
    #[must_use]
    pub fn code(mut self, code: impl Into<String>, about: impl Into<String>) -> Self {
        self.parts.push(Part::Code {
            code: code.into(),
            about: about.into(),
        });
        self
    }

    /// Adds a link: words that lead to it, with no full stop, and what its button says.
    #[must_use]
    pub fn link(mut self, lead: impl Into<String>, label: impl Into<String>, to: Url) -> Self {
        self.parts.push(Part::Link {
            lead: lead.into(),
            label: label.into(),
            to,
        });
        self
    }

    /// Adds a way to have no more of these: a page for them, and where their mail app can say so.
    #[must_use]
    pub fn stops(mut self, page: Url, at_once: Url) -> Self {
        self.stop = Some((page, at_once));
        self
    }

    /// The message to `to`, as the instance at `site` sends it.
    #[must_use]
    pub fn to(&self, to: Mailbox, instance: &PublicConfig, site: &Url) -> Mail {
        Mail {
            to,
            subject: self.subject.clone(),
            body: self.text(instance, site),
            html: self.html(instance, site),
            stop: self.stop.as_ref().map(|(_, at_once)| at_once.clone()),
        }
    }

    /// The links at the end: how to stop these if they can, the instance, and what it has published.
    fn links<'a>(&'a self, instance: &'a PublicConfig, site: &'a Url) -> Vec<(String, &'a Url)> {
        let published = &instance.links;
        let others = [
            ("Get help", &published.support),
            ("Community rules", &published.community_rules),
            ("Terms", &published.terms),
            ("Privacy", &published.privacy),
        ];
        let stop = self.stop.as_ref();
        let stop = stop.map(|(page, _)| ("Stop or change these emails".to_owned(), page));
        let mut links: Vec<_> = stop.into_iter().collect();
        links.push((instance.identity.name.clone(), site));
        for (label, to) in others {
            links.extend(to.as_ref().map(|to| (label.to_owned(), to)));
        }
        links
    }

    fn why(&self, instance: &PublicConfig) -> String {
        let name = &instance.identity.name;
        match self.why {
            Why::Asked => format!("You got this because someone gave {name} this address."),
            Why::Account => format!("You got this because this address is on a {name} account."),
            Why::Chose => {
                format!("You got this because you chose to have news from {name} by email.")
            }
            Why::Test => {
                format!("You got this because someone who runs {name} is testing its email.")
            }
        }
    }

    fn text(&self, instance: &PublicConfig, site: &Url) -> String {
        let parts = self.parts.iter().map(|part| match part {
            Part::Words(words) => words.clone(),
            Part::Code { code, about } => format!("Your code is {code}. {about}"),
            Part::Link { lead, to, .. } => format!("{lead}:\n{to}"),
        });
        let mut text = parts.collect::<Vec<_>>().join("\n\n");
        // Mail apps know this line as where a signature starts.
        text.push_str("\n\n-- \n");
        text.push_str(&self.why(instance));
        if let Some(operator) = &instance.identity.operator {
            let _ = write!(text, "\nRun by {operator}.");
        }
        for (label, to) in self.links(instance, site) {
            let to = to.as_str();
            let _ = write!(
                text,
                "\n{label}: {}",
                to.strip_prefix("mailto:").unwrap_or(to)
            );
        }
        text.push('\n');
        text
    }

    fn html(&self, instance: &PublicConfig, site: &Url) -> String {
        let colour = |token, usual| instance.theme.day.get(&token).map_or(usual, String::as_str);
        let link = escaped(colour(ThemeToken::Ember, "#A63A0B"));
        let fill = escaped(colour(ThemeToken::EmberFill, "#E8692C"));
        let on = escaped(colour(ThemeToken::OnEmber, "#2A1F1A"));
        let name = escaped(&instance.identity.name);
        let subject = escaped(&self.subject);
        let mut parts = String::new();
        for part in &self.parts {
            let _ = match part {
                Part::Words(words) => write!(parts, "{}", paragraphs(words)),
                Part::Code { code, about } => write!(
                    parts,
                    "<p style=\"margin:0 0 8px\">Your code is</p>\n\
                     <p style=\"margin:0 0 16px;font:700 28px/1.3 Consolas,Menlo,monospace;\
                     letter-spacing:3px\">{}</p>\n{}",
                    escaped(code),
                    paragraphs(about)
                ),
                Part::Link { lead, label, to } => write!(
                    parts,
                    "<p style=\"margin:0 0 12px\">{}:</p>\n\
                     <p style=\"margin:0 0 24px\"><a href=\"{}\" style=\"display:inline-block;\
                     padding:12px 24px;background:{fill};color:{on};border:2px solid {TEXT};\
                     border-radius:24px;font-weight:700;text-decoration:none\">{}</a></p>\n",
                    escaped(lead),
                    escaped(to.as_str()),
                    escaped(label)
                ),
            };
        }
        let mut end = escaped(&self.why(instance));
        if let Some(operator) = &instance.identity.operator {
            let _ = write!(end, "<br>\nRun by {}.", escaped(operator));
        }
        for (label, to) in self.links(instance, site) {
            let _ = write!(
                end,
                "<br>\n<a href=\"{}\" style=\"display:inline-block;min-width:44px;\
                 padding:11px 0;color:{link}\">{}</a>",
                escaped(to.as_str()),
                escaped(&label)
            );
        }
        format!(
            "<!doctype html>\n\
             <html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
             <meta name=\"viewport\" content=\"width=device-width\">\n\
             <meta name=\"color-scheme\" content=\"light\">\n\
             <title>{subject}</title>\n</head>\n\
             <body style=\"margin:0;padding:24px 12px;background:{BACKGROUND};color:{TEXT};\
             font:16px/1.5 'Segoe UI',Helvetica,Arial,sans-serif\">\n\
             <main style=\"max-width:560px;margin:0 auto;overflow-wrap:anywhere\">\n\
             <p style=\"margin:0 0 16px;font:700 22px/1.3 Georgia,serif;color:{link}\">{name}</p>\n\
             <div style=\"padding:24px 20px 8px;background:{SURFACE};border:1px solid {LINE};\
             border-radius:12px\">\n\
             <h1 style=\"margin:0 0 16px;font:700 24px/1.3 Georgia,serif\">{subject}</h1>\n\
             {parts}</div>\n\
             <p style=\"margin:16px 0 0;font-size:14px;line-height:22px;color:{MUTED}\">{end}</p>\n\
             </main>\n</body>\n</html>\n"
        )
    }
}

/// Words as paragraphs, split at empty lines.
fn paragraphs(words: &str) -> String {
    let words = words.replace("\r\n", "\n");
    let mut html = String::new();
    for paragraph in words.split("\n\n").filter(|p| !p.trim().is_empty()) {
        let lines = escaped(paragraph.trim()).replace('\n', "<br>\n");
        let _ = writeln!(html, "<p style=\"margin:0 0 16px\">{lines}</p>");
    }
    html
}

/// Text that's safe inside an element or a quoted attribute.
fn escaped(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => safe.push_str("&amp;"),
            '<' => safe.push_str("&lt;"),
            '>' => safe.push_str("&gt;"),
            '"' => safe.push_str("&quot;"),
            '\'' => safe.push_str("&#39;"),
            _ => safe.push(c),
        }
    }
    safe
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::InstanceConfig;

    /// An instance that has published everything, with a colour of its own.
    fn instance() -> PublicConfig {
        let file = r##"
version = 1
[server]
public_url = "https://lantern.example"
[identity]
name = "Lantern & Co"
short_name = "Lantern"
description = "Games night."
operator = "The Lantern Club in Leeds"
[links]
source_code = "https://lantern.example/source"
terms = "https://lantern.example/terms"
privacy = "https://lantern.example/privacy"
community_rules = "https://lantern.example/rules"
support = "mailto:help@lantern.example"
[theme.day]
ember = "#7A2A08"
"##;
        let config = InstanceConfig::from_toml(file, |key| match key {
            "DATABASE_URL" => Some("postgres://db/hushfire".to_owned()),
            "VALKEY_URL" => Some("redis://valkey".to_owned()),
            _ => None,
        });
        config.unwrap().public
    }

    fn sent(letter: &Letter) -> Mail {
        let site = "https://lantern.example".parse().unwrap();
        letter.to("ada@example.org".parse().unwrap(), &instance(), &site)
    }

    /// Compares it with a file the browser tests check for accessibility. Set `UPDATE_MAIL` to write
    /// the file again after a change.
    #[test]
    fn a_sign_in_email_looks_like_this() {
        let link = "https://lantern.example/sign-in/email#c.ABCD2345";
        let letter = Letter::new("Your code for Lantern & Co", Why::Asked)
            .code("ABCD2345", "It works for 15 minutes.")
            .link("Or open this link", "Sign in", link.parse().unwrap())
            .says("If you didn't ask for this, you can ignore it.");
        let mail = sent(&letter);
        for (name, now) in [("sign-in.html", &mail.html), ("sign-in.txt", &mail.body)] {
            let path = format!("{}/tests/mail/{name}", env!("CARGO_MANIFEST_DIR"));
            if std::env::var_os("UPDATE_MAIL").is_some() {
                std::fs::write(&path, now).unwrap();
            }
            let kept = std::fs::read_to_string(&path).unwrap_or_default();
            assert_eq!(*now, kept.replace("\r\n", "\n"), "{name}");
        }
    }

    #[test]
    fn it_has_the_instances_name_colours_and_links_and_not_ours() {
        let mail = sent(&Letter::new("Hello", Why::Account).says("Words."));
        for expected in [
            "Lantern &amp; Co",
            "#7A2A08",
            "The Lantern Club in Leeds",
            "/rules",
        ] {
            assert!(mail.html.contains(expected), "{expected}");
        }
        assert!(!mail.html.to_lowercase().contains("hushfire"));
        assert!(!mail.body.to_lowercase().contains("hushfire"));
        for loads in ["<img", "src=", "url(", "<link", "<script"] {
            assert!(!mail.html.contains(loads), "{loads}");
        }
    }

    #[test]
    fn what_people_write_cant_change_the_page() {
        let nasty = "<a href=\"https://bad.example\">'Win'</a> & more\n<b>x</b>\r\n\r\nNext";
        let mail = sent(&Letter::new(nasty, Why::Account).says(nasty));
        assert!(!mail.html.contains("bad.example\">"));
        assert!(!mail.html.contains("<b>"));
        assert!(mail.html.contains("&lt;b&gt;x&lt;/b&gt;</p>"));
        assert!(mail.html.contains("<p style=\"margin:0 0 16px\">Next</p>"));
        assert!(
            mail.body.contains("<b>x</b>"),
            "plain text needs no escaping"
        );
    }

    #[test]
    fn the_colours_are_the_apps() {
        let tokens = include_str!("../../../../packages/ui/src/tokens.ts");
        let day = tokens.split("const day").nth(1).unwrap();
        for (token, colour) in [
            ("bg", BACKGROUND),
            ("surface", SURFACE),
            ("line", LINE),
            ("text", TEXT),
            ("\"text-muted\"", MUTED),
            ("ember", "#A63A0B"),
            ("\"ember-fill\"", "#E8692C"),
            ("\"on-ember\"", "#2A1F1A"),
        ] {
            assert!(day.contains(&format!(" {token}: \"{colour}\"")), "{token}");
        }
    }
}
