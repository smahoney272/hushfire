//! Checking names, pronouns and other text people write for words that don't belong
//! ([ADR 0048](../../../../docs/adr/0048-name-and-text-checks.md)).
//!
//! There are three outcomes ([`Verdict`]): allowed, allowed and shown to a moderator, or blocked with
//! the reason and a way to ask for a [`review`]. What moderators have said about a name is in
//! [`store`], and comes before any list.

pub mod fold;
pub mod review;
pub mod store;
pub mod words;

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::safety::NameRules;
use fold::Reading;
use words::{LANGUAGES, Language};

/// Which of the things someone gives when they introduce themself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "kebab-case")]
pub enum Part {
    /// Their name.
    Name,
    /// Their pronouns.
    Pronouns,
}

/// What a check decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Nothing is wrong with it.
    Allow,
    /// It can be used, and a moderator looks at it.
    Flag,
    /// It has a word that's never allowed here.
    Block,
    /// It says they're someone they aren't: the instance's team, or whoever runs the game.
    Impersonates,
}

/// The `[names]` section: which lists are used, and the instance's own words. It's never sent to a
/// browser, so nobody can read what's on them there.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct NamesConfig {
    /// The languages whose lists are used, by their codes.
    pub languages: Vec<String>,
    /// Words that aren't allowed here, besides the lists'.
    pub block: Vec<String>,
    /// Words moderators want to see, besides the lists'.
    pub flag: Vec<String>,
    /// Words that are fine here, whatever a list says.
    pub allow: Vec<String>,
}

impl Default for NamesConfig {
    fn default() -> Self {
        Self {
            languages: LANGUAGES.iter().map(|l| l.code.to_owned()).collect(),
            block: Vec::new(),
            flag: Vec::new(),
            allow: Vec::new(),
        }
    }
}

/// Why the `[names]` section can't be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InvalidNames {
    /// There's no list for a language.
    #[error("there's no word list for `{0}`")]
    NoLanguage(String),
    /// An entry isn't one word.
    #[error("`{0}` isn't one word: each entry is matched as a whole word")]
    NotAWord(String),
    /// The Narrator would be called what the instance's team is.
    #[error("`{0}` can't be what the Narrator is called: it's what the instance's team is called")]
    Team(String),
}

/// An instance's words, in the form they're compared in.
#[derive(Debug, Clone, Default)]
struct Lists {
    block: Vec<String>,
    flag: Vec<String>,
    crude: Vec<String>,
    team: Vec<String>,
    narrator: Vec<String>,
    /// What the instance calls the Narrator, each as its words.
    titles: Vec<Vec<String>>,
}

/// The checks as an instance has them. Clones share their lists.
#[derive(Debug, Clone)]
pub struct Names(Arc<Lists>);

impl Default for Names {
    /// Every language's list, with nothing of an instance's own.
    fn default() -> Self {
        Self::of(LANGUAGES, &[], &[], &[])
    }
}

impl Names {
    /// The checks an instance file asks for.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidNames`] if it names a language there's no list for, or an entry isn't a word.
    pub fn new(config: &NamesConfig) -> Result<Self, InvalidNames> {
        let languages = config
            .languages
            .iter()
            .map(|code| {
                let mut known = LANGUAGES.iter().copied();
                let found = known.find(|l| l.code == code);
                found.ok_or_else(|| InvalidNames::NoLanguage(code.clone()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let own = [&config.block, &config.flag, &config.allow];
        for word in own.into_iter().flatten() {
            if word.is_empty() || !word.chars().all(char::is_alphanumeric) {
                return Err(InvalidNames::NotAWord(word.clone()));
            }
        }
        let [block, flag, allow] = own;
        Ok(Self::of(&languages, block, flag, allow))
    }

    /// The same checks, for an instance that calls the Narrator something of its own too.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidNames::Team`] if that's what its team is called.
    pub fn with_narrators(self, titles: &[String]) -> Result<Self, InvalidNames> {
        let mut lists = Arc::unwrap_or_clone(self.0);
        for title in titles {
            let reading = Reading::of(title);
            if lists.team.iter().any(|word| reading.has(word)) {
                return Err(InvalidNames::Team(title.clone()));
            }
            let words = title.split(|c: char| !c.is_alphanumeric());
            let words: Vec<_> = words.filter(|w| !w.is_empty()).map(fold::listed).collect();
            if words.len() > 1 {
                lists.titles.push(vec![words.concat()]);
            }
            if !words.is_empty() {
                lists.titles.push(words);
            }
        }
        Ok(Self(Arc::new(lists)))
    }

    fn of(languages: &[Language], block: &[String], flag: &[String], allow: &[String]) -> Self {
        let allowed: Vec<String> = allow.iter().map(|w| fold::listed(w)).collect();
        let list = |pick: fn(&Language) -> &'static [&'static str], own: &[String]| {
            let listed = languages.iter().flat_map(|l| pick(l).iter().copied());
            let all = listed.chain(own.iter().map(String::as_str));
            all.map(fold::listed)
                .filter(|word| !allowed.contains(word))
                .collect()
        };
        Self(Arc::new(Lists {
            block: list(|l| l.block, block),
            flag: list(|l| l.flag, flag),
            crude: list(|l| l.crude, &[]),
            team: list(|l| l.team, &[]),
            narrator: list(|l| l.narrator, &[]),
            titles: Vec::new(),
        }))
    }

    /// Checks any text, such as pronouns or a pack's.
    #[must_use]
    pub fn text(&self, text: &str, rules: NameRules) -> Verdict {
        self.words(&Reading::of(text), rules)
    }

    /// Checks a name. Only whoever runs the game may be called what that person is called.
    #[must_use]
    pub fn name(&self, name: &str, rules: NameRules, narrator: bool) -> Verdict {
        let reading = Reading::of(name);
        let has = |list: &[String]| list.iter().any(|word| reading.has(word));
        let is = |title: &Vec<String>| title.iter().all(|word| reading.has(word));
        let titled = self.0.titles.iter().any(is);
        match self.words(&reading, rules) {
            Verdict::Block => Verdict::Block,
            _ if has(&self.0.team) || (!narrator && (has(&self.0.narrator) || titled)) => {
                Verdict::Impersonates
            }
            verdict => verdict,
        }
    }

    fn words(&self, reading: &Reading, rules: NameRules) -> Verdict {
        let has = |list: &[String]| list.iter().any(|word| reading.has(word));
        if has(&self.0.block) || (rules == NameRules::Strict && has(&self.0.crude)) {
            Verdict::Block
        } else if has(&self.0.flag) {
            Verdict::Flag
        } else {
            Verdict::Allow
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOTH: [NameRules; 2] = [NameRules::Standard, NameRules::Strict];

    fn name(name: &str, rules: NameRules) -> Verdict {
        Names::default().name(name, rules, false)
    }

    #[test]
    fn everything_the_games_that_come_with_the_app_say_is_allowed() {
        let catalog = hushfire_board::catalog::built_in().unwrap();
        for game in catalog.games() {
            for (language, messages) in &game.pack().text {
                for (id, text) in messages {
                    let verdict = Names::default().text(text, NameRules::Strict);
                    assert_eq!(verdict, Verdict::Allow, "{} {language} {id}", game.id());
                }
            }
        }
    }

    #[test]
    fn innocent_names_are_allowed_whatever_is_inside_them() {
        for innocent in [
            // Places and surnames that filters are known to refuse.
            "Scunthorpe",
            "Penistone",
            "Clitheroe",
            "Essex Girl",
            "Middlesex",
            "Lightwater",
            "Cockburn",
            "Hancock",
            "Dickens",
            "Dick",
            "Moby Dick",
            "Cummings",
            "Butts",
            "Assad",
            "Lipschitz",
            "Shitake",
            "Raper",
            "Niger",
            "Nigeria",
            "Nigel",
            "Montenegro",
            "Pakistan",
            "Japan",
            "Titus",
            "Analise",
            "Canal",
            "Bass Player",
            "Classic",
            "Grape",
            "Therapist",
            "Phuc",
            "Bich",
            "Dong",
            "Wang",
            "Fanny",
            "Randy",
            "Gaylord",
            "Modesto",
            "Badminton",
            "Flagstaff",
            "Modern",
            "Matsushita",
            "Sussex",
            "Spice",
            "Hello Kitty",
            // Names people really type here.
            "Ana1",
            "Ana",
            "Zoë",
            "王伟",
            "Вера",
            "Σοφία",
            "Ana ✨",
            "xX_Wolf_Xx",
            "Player 7",
            "R2D2",
            "J. R. R.",
            "O'Brien",
            "محمد",
            "प्रिया",
        ] {
            for rules in BOTH {
                assert_eq!(
                    name(innocent, rules),
                    Verdict::Allow,
                    "{innocent:?} {rules:?}"
                );
            }
        }
    }

    #[test]
    fn words_people_use_for_themselves_are_allowed() {
        for word in [
            "ace",
            "aro",
            "bi",
            "bisexual",
            "black",
            "butch",
            "crip",
            "deaf",
            "disabled",
            "dyke",
            "enby",
            "femme",
            "gay",
            "homo",
            "intersex",
            "jew",
            "jewish",
            "lesbian",
            "mad",
            "muslim",
            "nonbinary",
            "pan",
            "poof",
            "queer",
            "roma",
            "sapphic",
            "trans",
            "transgender",
            "transsexual",
            "twink",
            "two-spirit",
        ] {
            for rules in BOTH {
                assert_eq!(name(word, rules), Verdict::Allow, "{word}");
                assert_eq!(
                    name(&format!("Proud{word}"), rules),
                    Verdict::Allow,
                    "{word}"
                );
            }
        }
        for pronouns in [
            "they/them",
            "she/her",
            "he/him",
            "it/its",
            "xe/xem",
            "any",
            "fae/faer",
        ] {
            let names = Names::default();
            assert_eq!(names.text(pronouns, NameRules::Strict), Verdict::Allow);
        }
    }

    #[test]
    fn slurs_are_blocked_and_doubtful_words_flagged_under_either_rules() {
        for rules in BOTH {
            for listed in words::ENGLISH.block {
                assert_eq!(name(listed, rules), Verdict::Block, "{listed}");
            }
            for listed in words::ENGLISH.flag {
                assert_eq!(name(listed, rules), Verdict::Flag, "{listed}");
            }
        }
        assert_eq!(name("H1tl3r fan", NameRules::Standard), Verdict::Flag);
    }

    #[test]
    fn swearing_is_blocked_only_by_the_strict_rules() {
        for listed in words::ENGLISH.crude {
            assert_eq!(
                name(listed, NameRules::Standard),
                Verdict::Allow,
                "{listed}"
            );
            assert_eq!(name(listed, NameRules::Strict), Verdict::Block, "{listed}");
        }
    }

    #[test]
    fn only_the_narrator_is_called_what_the_instance_calls_them() {
        let own = ["Game Master".to_owned(), "Game Masters".to_owned()];
        let names = Names::default().with_narrators(&own).unwrap();
        let verdict = |name, narrator| names.name(name, NameRules::Standard, narrator);
        for taken in [
            "Game Master",
            "GameMaster",
            "gamemaster",
            "The G4me Masters",
            "Narrator",
        ] {
            assert_eq!(verdict(taken, false), Verdict::Impersonates, "{taken}");
            assert_eq!(verdict(taken, true), Verdict::Allow, "{taken}");
        }
        for free in ["Master", "Game Boy", "Ana"] {
            assert_eq!(verdict(free, false), Verdict::Allow, "{free}");
        }
        let team = Names::default().with_narrators(&["Head Moderator".to_owned()]);
        assert_eq!(
            team.unwrap_err(),
            InvalidNames::Team("Head Moderator".to_owned())
        );
    }

    #[test]
    fn nobody_is_called_the_team_and_only_the_narrator_is_called_the_narrator() {
        for title in [
            "Admin",
            "M0derator",
            "Mod Ana",
            "TheMod",
            "Staff",
            "Νarrator Bo",
            "narrator",
        ] {
            assert_eq!(
                name(title, NameRules::Standard),
                Verdict::Impersonates,
                "{title}"
            );
        }
        let names = Names::default();
        let opener = |name| names.name(name, NameRules::Standard, true);
        assert_eq!(opener("Narrator Nia"), Verdict::Allow);
        assert_eq!(opener("Admin"), Verdict::Impersonates);
        // Only a name can say who someone is.
        assert_eq!(names.text("moderator", NameRules::Standard), Verdict::Allow);
    }

    #[test]
    fn an_instance_adds_words_and_takes_them_away() {
        let own = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        let config = NamesConfig {
            block: own(&["Tapioca"]),
            flag: own(&["semolina"]),
            allow: own(&["Gypsy", "admin"]),
            ..NamesConfig::default()
        };
        let names = Names::new(&config).unwrap();
        let check = |name| names.name(name, NameRules::Standard, false);
        assert_eq!(check("tap1oca"), Verdict::Block);
        assert_eq!(check("Semolina"), Verdict::Flag);
        assert_eq!(check("Gypsy Rose"), Verdict::Allow);
        assert_eq!(check("Admin"), Verdict::Allow);
        assert_eq!(check("Nazi"), Verdict::Flag);
        let none = NamesConfig {
            languages: Vec::new(),
            ..NamesConfig::default()
        };
        let none = Names::new(&none).unwrap();
        assert_eq!(none.name("Nazi", NameRules::Strict, false), Verdict::Allow);
    }

    #[test]
    fn a_section_that_cant_work_is_refused() {
        let unknown = NamesConfig {
            languages: vec!["tlh".to_owned()],
            ..NamesConfig::default()
        };
        assert_eq!(
            Names::new(&unknown).unwrap_err(),
            InvalidNames::NoLanguage("tlh".to_owned())
        );
        for bad in ["", "two words", "w*"] {
            let config = NamesConfig {
                block: vec![bad.to_owned()],
                ..NamesConfig::default()
            };
            let refused = Names::new(&config).unwrap_err();
            assert_eq!(refused, InvalidNames::NotAWord(bad.to_owned()));
        }
    }
}
