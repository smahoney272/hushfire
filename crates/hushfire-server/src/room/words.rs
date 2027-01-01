//! What a chat message says: tidying it, and which links in it work
//! ([safety.md section 7](../../../../docs/design/safety.md#7-minors)).

use unicode_normalization::UnicodeNormalization;
use url::{Host, Url};

use super::identity::showable;
use super::protocol::{MOST_WORDS, SayRefused};

/// The most lines a message can have, so one can't push the rest off the screen.
const MOST_LINES: usize = 12;

/// Tidies a message and checks it can be shown: the spaces round each line go, and no more than one
/// empty line stays between two others.
///
/// # Errors
///
/// Returns why it can't be sent.
pub fn check(given: &str) -> Result<String, SayRefused> {
    let mut lines: Vec<String> = Vec::new();
    for line in given.lines() {
        // Emoji are joined with a character that's otherwise invisible.
        let line: String = line.split_whitespace().collect::<Vec<_>>().join(" ");
        let line: String = line.nfc().collect();
        if !showable(&line.replace('\u{200D}', "")) {
            return Err(SayRefused::NoWords);
        }
        let after_empty = lines.last().is_none_or(String::is_empty);
        if !line.is_empty() || !after_empty {
            lines.push(line);
        }
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    let words = lines.join("\n");
    if words.chars().all(|c| c.is_whitespace() || c == '\u{200D}') {
        return Err(SayRefused::NoWords);
    }
    if words.chars().count() > MOST_WORDS || lines.len() > MOST_LINES {
        return Err(SayRefused::TooLong);
    }
    Ok(words)
}

/// The sites whose links work in every chat, as the instance file lists them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListedSites(Vec<String>);

/// An entry isn't the name of a site.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0:?} isn't the name of a site, such as \"example.org\"")]
pub struct NotASite(pub String);

impl ListedSites {
    /// Reads a list of sites, such as `example.org`.
    ///
    /// # Errors
    ///
    /// Returns [`NotASite`] for an entry with anything more than a site's name in it.
    pub fn new(sites: &[String]) -> Result<Self, NotASite> {
        let read = |site: &String| match Host::parse(site) {
            Ok(Host::Domain(name)) if name.contains('.') => Ok(name),
            _ => Err(NotASite(site.clone())),
        };
        sites.iter().map(read).collect::<Result<_, _>>().map(Self)
    }

    /// Whether a link goes to one of them, or to a part of one, such as `www.example.org`.
    fn has(&self, link: &Url) -> bool {
        let Some(host) = link.domain() else {
            return false;
        };
        self.0.iter().any(|site| {
            let before = host.strip_suffix(site.as_str());
            before.is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
        })
    }
}

/// The links in a message that `works` allows, given whether each is to a listed site. Only `https`
/// ones count, and one with a name in it to sign in as never does, because it hides where it goes.
pub fn links(said: &str, listed: &ListedSites, works: impl Fn(bool) -> bool) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for word in said.split_whitespace() {
        let start = word.trim_start_matches(['(', '[', '"', '\'', '<', '“', '‘']);
        let link = start.trim_end_matches([
            '.', ',', '!', '?', ':', ';', ')', ']', '"', '\'', '>', '”', '’', '…',
        ]);
        let Ok(url) = Url::parse(link) else {
            continue;
        };
        let plain =
            url.scheme() == "https" && url.username().is_empty() && url.password().is_none();
        if plain && url.has_host() && works(listed.has(&url)) && !found.iter().any(|l| l == link) {
            found.push(link.to_owned());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sites(names: &[&str]) -> ListedSites {
        let names: Vec<String> = names.iter().map(|&n| n.to_owned()).collect();
        ListedSites::new(&names).unwrap()
    }

    #[test]
    fn a_message_is_tidied_and_checked() {
        let tidied = |text: &str| check(text).unwrap();
        assert_eq!(tidied("  I'm   the seer "), "I'm the seer");
        assert_eq!(tidied("\n\none\n\n\n\ntwo\n \n"), "one\n\ntwo");
        // A family, joined with invisible characters.
        let family = "👩\u{200D}👧";
        assert_eq!(tidied(family), family);
        assert_eq!(tidied(&"x".repeat(500)).len(), 500);
        for nothing in ["", "  \n ", "\u{200D}", "a\u{202E}b", "a\0", "\u{200B}"] {
            assert_eq!(check(nothing), Err(SayRefused::NoWords), "{nothing:?}");
        }
        for long in ["x".repeat(501), "x\n".repeat(13)] {
            assert_eq!(check(&long), Err(SayRefused::TooLong));
        }
    }

    #[test]
    fn only_plain_https_links_are_found_as_they_were_written() {
        let all = |words: &str| links(words, &ListedSites::default(), |_| true);
        assert_eq!(
            all("See https://example.org/a?b=1, or (https://example.net)."),
            ["https://example.org/a?b=1", "https://example.net"]
        );
        assert_eq!(
            all("https://a.example https://a.example"),
            ["https://a.example"]
        );
        for none in [
            "http://example.org",
            "javascript:alert(1)",
            "example.org",
            "https://",
            "https://bank.example@evil.example/",
            "data:text/html,hi",
        ] {
            assert_eq!(all(none), Vec::<String>::new(), "{none}");
        }
    }

    #[test]
    fn a_listed_site_covers_its_own_parts_and_no_other() {
        let listed = sites(&["example.org"]);
        let listed_only = |words: &str| links(words, &listed, |listed| listed).len();
        assert_eq!(
            listed_only("https://example.org/x https://www.example.org"),
            2
        );
        assert_eq!(listed_only("https://EXAMPLE.org/"), 1);
        for other in ["https://badexample.org", "https://example.org.evil.example"] {
            assert_eq!(listed_only(other), 0, "{other}");
        }
    }

    #[test]
    fn a_list_takes_only_the_names_of_sites() {
        for wrong in [
            "https://example.org",
            "example.org/x",
            "org",
            "",
            "127.0.0.1",
        ] {
            let given = [wrong.to_owned()];
            assert_eq!(ListedSites::new(&given), Err(NotASite(wrong.to_owned())));
        }
    }
}
